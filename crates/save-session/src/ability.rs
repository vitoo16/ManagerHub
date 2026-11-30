use super::{ActiveSelection, DraftEntity, SelectionSession, SessionError};
use crate::drafts::field_value;
use managerhub_domain::{
    drafts::{DraftKey, DraftValue, registry},
    rca::{AbilitySnapshot, RcaPlayerInput, inspect_ability},
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionAbilityBudget {
    pub id: String,
    pub uid: i32,
    pub preview_token: Option<String>,
    pub source: AbilitySnapshot,
    /// Only returned when an RCA input differs from source.
    pub draft: Option<AbilitySnapshot>,
    /// Only returned when the exact pending preview differs from the working input.
    pub proposed: Option<AbilitySnapshot>,
}

fn ability_field(field: &str) -> bool {
    field.starts_with("attributes.")
        || field.starts_with("positions.")
        || matches!(
            field,
            "actualCa" | "potentialAbility" | "leftFoot" | "rightFoot"
        )
}

fn assign(player: &mut RcaPlayerInput, field: &str, value: &DraftValue) {
    let DraftValue::Number(value) = value else {
        return;
    };
    let value = f64::from(*value);
    match field {
        "actualCa" => player.actual_ca = Some(value),
        "potentialAbility" => player.potential_ability = Some(value),
        "leftFoot" => player.left_foot = Some(value),
        "rightFoot" => player.right_foot = Some(value),
        _ => {
            if let Some(key) = field.strip_prefix("attributes.") {
                player.attributes.insert(key.to_owned(), value);
            } else if let Some(key) = field.strip_prefix("positions.") {
                player.positions.insert(key.to_owned(), value);
            }
        }
    }
}

impl SelectionSession {
    /// Read-only projection for one Editor player. Uses only the authoritative source,
    /// applied draft, and (optionally) a matching already-validated transaction.
    pub fn ability_budget(
        &self,
        id: &str,
        uid: i32,
        preview_token: Option<&str>,
    ) -> Result<SessionAbilityBudget, SessionError> {
        let active = self.editor(id)?;
        let (source, draft, proposed) = active.ability_inputs(uid, preview_token)?;
        let build = active
            .selection
            .source
            .summary
            .as_ref()
            .map(|summary| summary.game_version.trim())
            .filter(|build| !build.is_empty());
        let inspect = |input: &RcaPlayerInput| inspect_ability(input, Some("FM2013"), build);
        Ok(SessionAbilityBudget {
            id: id.to_owned(),
            uid,
            preview_token: preview_token.map(str::to_owned),
            source: inspect(&source),
            draft: (draft != source).then(|| inspect(&draft)),
            proposed: (proposed != draft).then(|| inspect(&proposed)),
        })
    }
}

impl ActiveSelection {
    pub(crate) fn ability_inputs(
        &self,
        uid: i32,
        preview_token: Option<&str>,
    ) -> Result<(RcaPlayerInput, RcaPlayerInput, RcaPlayerInput), SessionError> {
        let proposed_fields: BTreeMap<_, _> = if let Some(token) = preview_token {
            let (pending_token, prepared) =
                self.preview.as_ref().ok_or(SessionError::StalePreview)?;
            if pending_token.to_string() != token {
                return Err(SessionError::StalePreview);
            }
            prepared
                .changes()
                .iter()
                .filter(|change| {
                    change.key.kind == DraftEntity::Player
                        && change.key.uid == uid
                        && ability_field(change.key.field)
                })
                .map(|change| (change.key, &change.after))
                .collect()
        } else {
            BTreeMap::new()
        };

        let record = self
            .base_record(DraftEntity::Player, uid)
            .ok_or(SessionError::InvalidQuery)?;
        let mut source = RcaPlayerInput::default();
        let mut draft = RcaPlayerInput::default();
        let mut proposed = RcaPlayerInput::default();
        // Iterate the shared registry (including aliases) once so the same physical
        // attribute cannot diverge between the draft and RCA projection.
        for field in registry(DraftEntity::Player)
            .keys()
            .filter(|field| ability_field(field))
        {
            let key = DraftKey::resolve(DraftEntity::Player, uid, field)
                .expect("Registered player field");
            let Some(original) = field_value(&record, key) else {
                continue;
            };
            let current = self.drafts.get(key).unwrap_or(&original);
            assign(&mut source, field, &original);
            assign(&mut draft, field, current);
            assign(
                &mut proposed,
                field,
                proposed_fields.get(&key).copied().unwrap_or(current),
            );
        }
        Ok((source, draft, proposed))
    }
}
