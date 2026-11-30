use super::{
    ActiveSelection, DraftEntity, DraftInput, DraftPreview, EntityKind, ReadMode, SelectionSession,
    SessionError,
};
use crate::drafts::field_value;
use managerhub_domain::{
    draft_presets::{PresetTarget, preset},
    drafts::{DraftError, DraftKey, DraftValue, MAX_TRANSACTION_FIELDS},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BatchScope {
    pub all: bool,
    pub search: String,
    pub club_uid: Option<i32>,
    pub maximum_age: Option<u16>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MassField {
    pub field: String,
    pub value: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum BatchRequest {
    Mass {
        kind: DraftEntity,
        scope: BatchScope,
        fields: Vec<MassField>,
    },
    Preset {
        kind: DraftEntity,
        uid: i32,
        preset: String,
    },
}

#[derive(Debug, Default, Serialize)]
pub struct BatchCounts {
    pub matched: usize,
    pub changed: usize,
    pub unavailable: usize,
    pub unchanged: usize,
}

#[derive(Debug, Serialize)]
pub struct BatchPreview {
    pub id: String,
    pub counts: BatchCounts,
    pub preview: Option<DraftPreview>,
}

#[derive(Default)]
struct Plan {
    counts: BatchCounts,
    inputs: Vec<DraftInput>,
}

fn current(
    active: &ActiveSelection,
    base: &Value,
    kind: DraftEntity,
    uid: i32,
    field: &str,
) -> Option<DraftValue> {
    let key = DraftKey::resolve(kind, uid, field)?;
    active
        .drafts
        .get(key)
        .cloned()
        .or_else(|| field_value(base, key))
}

impl Plan {
    fn record(
        &mut self,
        kind: DraftEntity,
        uid: i32,
        proposed: Option<Vec<(String, DraftValue, DraftValue)>>,
    ) -> Result<(), SessionError> {
        self.counts.matched += 1;
        let Some(proposed) = proposed.filter(|fields| !fields.is_empty()) else {
            self.counts.unavailable += 1;
            return Ok(());
        };
        let start = self.inputs.len();
        for (field, before, after) in proposed {
            if before == after {
                continue;
            }
            if self.inputs.len() == MAX_TRANSACTION_FIELDS {
                return Err(SessionError::Draft(DraftError::Limit));
            }
            self.inputs.push(DraftInput {
                kind,
                uid,
                field,
                value: after,
            });
        }
        if self.inputs.len() == start {
            self.counts.unchanged += 1;
        } else {
            self.counts.changed += 1;
        }
        Ok(())
    }

    fn mass(
        active: &ActiveSelection,
        kind: DraftEntity,
        scope: BatchScope,
        fields: Vec<MassField>,
    ) -> Result<Self, SessionError> {
        let entity = match kind {
            DraftEntity::Player => EntityKind::Player,
            DraftEntity::Staff => EntityKind::Staff,
            DraftEntity::Club => EntityKind::Club,
            _ => return Err(SessionError::InvalidQuery),
        };
        if scope.search.len() > 512
            || (scope.all && (!scope.search.trim().is_empty() || scope.club_uid.is_some()))
            || (!scope.all && scope.search.trim().is_empty() && scope.club_uid.is_none())
            || scope.club_uid.is_some_and(|uid| {
                kind == DraftEntity::Club || active.index.club_detail(uid).is_none()
            })
            || scope
                .maximum_age
                .is_some_and(|age| kind != DraftEntity::Player || !(14..=99).contains(&age))
            || fields.is_empty()
            || fields.len() > 2
            || (fields.len() > 1
                && (kind != DraftEntity::Player
                    || fields
                        .iter()
                        .any(|field| !matches!(field.field.as_str(), "actualCa" | "morale"))))
        {
            return Err(SessionError::InvalidQuery);
        }
        let mut seen = BTreeSet::new();
        for field in &fields {
            let key = DraftKey::resolve(kind, 0, &field.field)
                .ok_or(SessionError::Draft(DraftError::InvalidField))?;
            if key.field != field.field || !key.spec().mass_editable() {
                return Err(SessionError::Draft(DraftError::InvalidField));
            }
            if !seen.insert(key.field) {
                return Err(SessionError::Draft(DraftError::ConflictingFields));
            }
            if !key.spec().valid(&DraftValue::Number(field.value)) {
                return Err(SessionError::Draft(DraftError::InvalidValue));
            }
        }
        // Detect the quick fields once; bypass a full entity DTO for
        // all-record CA/morale scans. Changed fields still use the standard preview validator.
        let quick = kind == DraftEntity::Player
            && fields
                .iter()
                .all(|field| matches!(field.field.as_str(), "actualCa" | "morale"));
        let mut plan = Self::default();
        for uid in
            active
                .index
                .edit_candidates(entity, scope.search, scope.club_uid, scope.maximum_age)
        {
            let proposed = if quick {
                active
                    .index
                    .player_ca_morale(uid, ReadMode::Editor)
                    .and_then(|(ca, morale)| {
                        fields
                            .iter()
                            .map(|field| {
                                let key = DraftKey::resolve(kind, uid, &field.field)?;
                                let before = active.drafts.get(key).cloned().unwrap_or_else(|| {
                                    DraftValue::Number(if key.field == "actualCa" {
                                        i32::from(ca)
                                    } else {
                                        i32::from(morale)
                                    })
                                });
                                Some((field.field.clone(), before, DraftValue::Number(field.value)))
                            })
                            .collect()
                    })
            } else {
                active.base_record(kind, uid).and_then(|base| {
                    fields
                        .iter()
                        .map(|field| {
                            let before = current(active, &base, kind, uid, &field.field)?;
                            Some((field.field.clone(), before, DraftValue::Number(field.value)))
                        })
                        .collect()
                })
            };
            // Quick operations are all-or-none per record if any requested field is missing.
            plan.record(kind, uid, proposed)?;
        }
        Ok(plan)
    }

    fn preset(
        active: &ActiveSelection,
        kind: DraftEntity,
        uid: i32,
        id: &str,
    ) -> Result<Self, SessionError> {
        let spec = preset(id).ok_or(SessionError::InvalidQuery)?;
        let mut plan = Self::default();
        let mut propose = |kind, uid, base: Value| -> Result<(), SessionError> {
            let values = spec.propose(active.index.game_date(), |field| {
                current(active, &base, kind, uid, field)
            });
            let values = values
                .into_iter()
                .filter_map(|(field, after)| {
                    let before = current(active, &base, kind, uid, &field)?;
                    Some((field, before, after))
                })
                .collect();
            plan.record(kind, uid, Some(values))
        };
        match (kind, spec.target()) {
            (DraftEntity::Player, PresetTarget::Player)
            | (DraftEntity::Club, PresetTarget::Club) => {
                propose(
                    kind,
                    uid,
                    active
                        .base_record(kind, uid)
                        .ok_or(SessionError::InvalidQuery)?,
                )?;
            }
            (DraftEntity::Club, PresetTarget::Squad) => {
                active
                    .index
                    .club_detail(uid)
                    .ok_or(SessionError::InvalidQuery)?;
                for player in
                    active
                        .index
                        .edit_candidates(EntityKind::Player, String::new(), Some(uid), None)
                {
                    propose(
                        DraftEntity::Player,
                        player,
                        active
                            .base_record(DraftEntity::Player, player)
                            .ok_or(SessionError::InvalidQuery)?,
                    )?;
                }
            }
            _ => return Err(SessionError::InvalidQuery),
        }
        Ok(plan)
    }
}

impl SelectionSession {
    pub fn preview_batch_draft(
        &mut self,
        id: &str,
        request: BatchRequest,
    ) -> Result<BatchPreview, SessionError> {
        self.editor(id)?;
        self.active
            .as_mut()
            .ok_or(SessionError::StaleSelection)?
            .preview = None;
        let active = self.editor(id)?;
        let plan = match request {
            BatchRequest::Mass {
                kind,
                scope,
                fields,
            } => Plan::mass(active, kind, scope, fields)?,
            BatchRequest::Preset { kind, uid, preset } => Plan::preset(active, kind, uid, &preset)?,
        };
        let preview = if plan.inputs.is_empty() {
            None
        } else {
            Some(self.preview_draft(id, plan.inputs)?)
        };
        Ok(BatchPreview {
            id: id.to_owned(),
            counts: plan.counts,
            preview,
        })
    }
}
