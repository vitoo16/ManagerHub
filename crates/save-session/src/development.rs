use super::{ReadMode, SelectionSession, SessionError};
use managerhub_domain::{
    development::{Allocation, DevelopmentResult, Scenario, allocate, evaluate},
    rca::{AbilitySnapshot, RcaPlayerInput, inspect_ability},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevelopmentSource {
    pub id: String,
    pub uid: i32,
    pub mode: ReadMode,
    pub source_id: String,
    pub build: Option<String>,
    pub attributes: BTreeMap<String, f64>,
    pub positions: BTreeMap<String, f64>,
    pub left_foot: Option<f64>,
    pub right_foot: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ability: Option<AbilitySnapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft_ca: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft_pa: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AllocationRequest {
    pub scenario: Scenario,
    pub points: u8,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDevelopment {
    pub id: String,
    pub uid: i32,
    pub mode: ReadMode,
    pub results: [DevelopmentResult; 2],
    pub allocation: Option<Allocation>,
}

impl SelectionSession {
    // Build a bounded working input using Rust mode, not a flag from the renderer.
    pub(super) fn development_input(
        &self,
        id: &str,
        uid: i32,
    ) -> Result<(RcaPlayerInput, Option<(bool, bool)>), SessionError> {
        let active = self.active(id)?;
        if active.selection.context.mode == ReadMode::Editor {
            let (source, draft, _) = active.ability_inputs(uid, None)?;
            let changes = (
                source.actual_ca != draft.actual_ca,
                source.potential_ability != draft.potential_ability,
            );
            return Ok((draft, Some(changes)));
        }
        let detail = active
            .index
            .player_detail(uid, ReadMode::Realism)
            .ok_or(SessionError::InvalidQuery)?;
        Ok((
            RcaPlayerInput {
                attributes: detail
                    .attributes
                    .into_iter()
                    .map(|(key, value)| (key.to_owned(), f64::from(value)))
                    .collect(),
                positions: detail
                    .positions
                    .into_iter()
                    .map(|(key, value)| (key.to_owned(), f64::from(value)))
                    .collect(),
                left_foot: Some(f64::from(detail.left_foot)),
                right_foot: Some(f64::from(detail.right_foot)),
                ..Default::default()
            },
            None,
        ))
    }

    pub fn development_source(
        &self,
        id: &str,
        uid: i32,
    ) -> Result<DevelopmentSource, SessionError> {
        let active = self.active(id)?;
        let (player, drafts) = self.development_input(id, uid)?;
        let build = active
            .selection
            .source
            .summary
            .as_ref()
            .map(|summary| summary.game_version.trim())
            .filter(|value| !value.is_empty());
        let ability = drafts.map(|_| inspect_ability(&player, Some("FM2013"), build));
        Ok(DevelopmentSource {
            id: id.to_owned(),
            uid,
            mode: active.selection.context.mode,
            source_id: active.selection.source.sha256.clone(),
            build: build.map(str::to_owned),
            attributes: player.attributes,
            positions: player.positions,
            left_foot: player.left_foot,
            right_foot: player.right_foot,
            ability,
            draft_ca: drafts.map(|(ca, _)| ca),
            draft_pa: drafts.map(|(_, pa)| pa),
        })
    }

    pub fn development(
        &self,
        id: &str,
        uid: i32,
        scenarios: [Scenario; 2],
        request: Option<AllocationRequest>,
    ) -> Result<SessionDevelopment, SessionError> {
        let active = self.active(id)?;
        let (player, drafts) = self.development_input(id, uid)?;
        let build = active
            .selection
            .source
            .summary
            .as_ref()
            .map(|summary| summary.game_version.trim())
            .filter(|value| !value.is_empty());
        let compute = |scenario| {
            evaluate(&player, Some("FM2013"), build, scenario, drafts.is_some())
                .ok_or(SessionError::InvalidQuery)
        };
        let results = [compute(&scenarios[0])?, compute(&scenarios[1])?];
        let allocation = request
            .map(|request| {
                if !scenarios.contains(&request.scenario) {
                    return Err(SessionError::InvalidQuery);
                }
                allocate(
                    &player,
                    Some("FM2013"),
                    build,
                    &request.scenario,
                    request.points,
                )
                .ok_or(SessionError::InvalidQuery)
            })
            .transpose()?;
        Ok(SessionDevelopment {
            id: id.to_owned(),
            uid,
            mode: active.selection.context.mode,
            results,
            allocation,
        })
    }
}
