use super::{
    ActiveSelection, DraftEntity, DraftInput, ReadMode, Selection, SelectionSession, SessionError,
};
use managerhub_domain::drafts::{DraftChange, DraftFieldChange, DraftKey, DraftValue, registry};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftFields {
    pub id: String,
    pub kind: DraftEntity,
    pub uid: i32,
    pub fields: Vec<DraftFieldChange>,
}

#[derive(Debug, Serialize)]
pub struct DraftPreview {
    pub id: String,
    pub token: String,
    pub changes: Vec<DraftChange>,
}

#[derive(Debug, Serialize)]
pub struct DraftPage {
    pub id: String,
    pub total: usize,
    pub offset: usize,
    pub changes: Vec<DraftFieldChange>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftAction {
    Undo,
    Redo,
    Discard,
}

impl ActiveSelection {
    pub(crate) fn has_player_draft(&self, uid: i32) -> bool {
        self.selection.context.mode == ReadMode::Editor
            && self.drafts.has_entity(DraftEntity::Player, uid)
    }
    pub(crate) fn working_rating(&self, uid: i32, group: &str, field: &str, original: u8) -> u8 {
        if self.selection.context.mode == ReadMode::Editor && self.selection.draft_pending {
            let field = format!("{group}.{field}");
            if let Some(DraftValue::Number(value)) =
                DraftKey::resolve(DraftEntity::Player, uid, &field)
                    .and_then(|key| self.drafts.get(key))
            {
                return u8::try_from(*value).unwrap_or(original);
            }
        }
        original
    }

    pub(super) fn update_draft_status(&mut self) {
        self.selection.draft_pending = self.drafts.has_work();
        self.selection.draft =
            (self.selection.context.mode == ReadMode::Editor).then(|| self.drafts.status());
    }

    // One selected entity DTO only. Reuse the reader's exact wire schema; no full DB serialization.
    pub(crate) fn base_record(&self, kind: DraftEntity, uid: i32) -> Option<Value> {
        match kind {
            DraftEntity::Player => {
                serde_json::to_value(self.index.player_detail(uid, ReadMode::Editor)?).ok()
            }
            DraftEntity::Staff => {
                serde_json::to_value(self.index.staff_detail(uid, ReadMode::Editor)?).ok()
            }
            DraftEntity::Club => serde_json::to_value(self.index.club_detail(uid)?).ok(),
            DraftEntity::Stadium => serde_json::to_value(self.index.stadium_detail(uid)?).ok(),
        }
    }
}

pub(crate) fn field_value(record: &Value, key: DraftKey) -> Option<DraftValue> {
    let mut value = record;
    for part in key.spec().path().split('.') {
        value = value.get(part)?;
    }
    if key.spec().range().is_some() {
        let number = i32::try_from(value.as_i64()?).ok()?;
        if matches!(key.field, "potentialAbility" | "staffPa") && number < 1 {
            return None;
        }
        Some(DraftValue::Number(number))
    } else {
        Some(DraftValue::Date(value.as_str()?.to_owned()))
    }
}

impl SelectionSession {
    pub fn has_pending_drafts(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.drafts.has_work())
    }

    pub(crate) fn editor(&self, id: &str) -> Result<&ActiveSelection, SessionError> {
        let active = self.active(id)?;
        if active.selection.context.mode != ReadMode::Editor {
            return Err(SessionError::EditorRequired);
        }
        Ok(active)
    }

    pub fn draft_fields(
        &self,
        id: &str,
        kind: DraftEntity,
        uid: i32,
    ) -> Result<DraftFields, SessionError> {
        let active = self.editor(id)?;
        let record = active
            .base_record(kind, uid)
            .ok_or(SessionError::InvalidQuery)?;
        let fields = registry(kind)
            .iter()
            .filter_map(|(id, spec)| {
                if !spec.canonical() {
                    return None;
                }
                let key = DraftKey::resolve(kind, uid, id)?;
                let original = field_value(&record, key)?;
                let value = active
                    .drafts
                    .get(key)
                    .cloned()
                    .unwrap_or_else(|| original.clone());
                Some(DraftFieldChange {
                    key,
                    original,
                    value,
                })
            })
            .collect();
        Ok(DraftFields {
            id: id.to_owned(),
            kind,
            uid,
            fields,
        })
    }

    pub fn draft_changes(
        &self,
        id: &str,
        offset: usize,
        limit: usize,
    ) -> Result<DraftPage, SessionError> {
        let active = self.editor(id)?;
        let changes = active
            .drafts
            .changes(offset, limit)
            .ok_or(SessionError::InvalidQuery)?;
        Ok(DraftPage {
            id: id.to_owned(),
            total: active.drafts.status().changed_fields,
            offset,
            changes,
        })
    }

    pub fn preview_draft(
        &mut self,
        id: &str,
        inputs: Vec<DraftInput>,
    ) -> Result<DraftPreview, SessionError> {
        self.editor(id)?;
        let token = self
            .next_preview_id
            .checked_add(1)
            .ok_or(SessionError::IdExhausted)?;
        let active = self.active.as_mut().ok_or(SessionError::StaleSelection)?;
        active.preview = None;
        // Sorted keys make one temporary entity projection sufficient even for a mass edit.
        let mut cache: Option<(DraftEntity, i32, Option<Value>)> = None;
        let prepared = active
            .drafts
            .preview(inputs, |key| {
                if cache
                    .as_ref()
                    .is_none_or(|(kind, uid, _)| *kind != key.kind || *uid != key.uid)
                {
                    cache = Some((key.kind, key.uid, active.base_record(key.kind, key.uid)));
                }
                field_value(cache.as_ref()?.2.as_ref()?, key)
            })
            .map_err(SessionError::Draft)?;
        let changes = prepared.changes().to_vec();
        active.preview = Some((token, prepared));
        self.next_preview_id = token;
        Ok(DraftPreview {
            id: id.to_owned(),
            token: token.to_string(),
            changes,
        })
    }

    pub fn apply_draft(&mut self, id: &str, token: &str) -> Result<&Selection, SessionError> {
        let active = self.editor(id)?;
        let token = token
            .parse::<u64>()
            .map_err(|_| SessionError::StalePreview)?;
        if active
            .preview
            .as_ref()
            .is_none_or(|(expected, _)| *expected != token)
        {
            return Err(SessionError::StalePreview);
        }
        let next_id = self.next_revision()?;
        let active = self.active.as_mut().ok_or(SessionError::StaleSelection)?;
        let (_, prepared) = active.preview.take().ok_or(SessionError::StalePreview)?;
        let changed = active.drafts.apply(prepared);
        self.finish_draft(next_id, changed)
    }

    pub fn draft_action(
        &mut self,
        id: &str,
        action: DraftAction,
    ) -> Result<&Selection, SessionError> {
        self.editor(id)?;
        let next_id = self.next_revision()?;
        let active = self.active.as_mut().ok_or(SessionError::StaleSelection)?;
        active.preview = None;
        let changed = match action {
            DraftAction::Undo => active.drafts.undo(),
            DraftAction::Redo => active.drafts.redo(),
            DraftAction::Discard => {
                let changed = active.drafts.has_work();
                active.drafts.discard();
                changed
            }
        };
        self.finish_draft(next_id, changed)
    }

    fn finish_draft(&mut self, next_id: u64, changed: bool) -> Result<&Selection, SessionError> {
        let active = self.active.as_mut().ok_or(SessionError::StaleSelection)?;
        if changed {
            active.selection.id = next_id.to_string();
            self.next_id = next_id;
        }
        active.update_draft_status();
        Ok(&active.selection)
    }
}
