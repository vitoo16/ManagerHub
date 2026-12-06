use super::{ActiveSelection, EntityKind, ReadMode, SelectionSession, SessionError};
use managerhub_domain::squad::{
    Candidate, Comparison, Formation, MAX_EXCLUSIONS, Optimizer, Plan, Solution, candidate,
    compare, declared_positions, slots,
};
use managerhub_fm_save::{PublicFootball, position_summary};
use serde::Serialize;
use std::collections::BTreeSet;

/// Same bounded instruction shape for every native optimizer consumer.
pub(super) fn valid_plan_shape(plan: &Plan) -> bool {
    let valid_id = |id: &str| id.len() <= 32;
    plan.locked_slots.len() <= 11
        && plan.excluded_player_ids.len() <= MAX_EXCLUSIONS
        && plan
            .locked_slots
            .iter()
            .all(|(slot, id)| slot.len() <= 16 && valid_id(id))
        && plan.excluded_player_ids.iter().all(|id| valid_id(id))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSquad {
    id: String,
    club_uid: Option<i32>,
    mode: ReadMode,
    total: usize,
    unknown_positions: usize,
    solutions: [Solution; 2],
    comparison: Comparison,
}

impl SessionSquad {
    /// Bounded native presentation access; does not expose the underlying repository.
    pub fn solutions(&self) -> &[Solution; 2] {
        &self.solutions
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn comparison(&self) -> &Comparison {
        &self.comparison
    }
    pub fn roster_counts(&self) -> (usize, usize) {
        (self.total, self.unknown_positions)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterChoice {
    pub player_id: String,
    pub name: String,
    pub position: String,
    pub score: Option<u8>,
    pub coverage: Option<f64>,
}

/// Keep only the first 60 ordered candidates, without materializing the roster.
pub(super) fn retain_top_candidate<T>(
    records: &mut Vec<T>,
    choice: T,
    precedes: impl Fn(&T, &T) -> bool,
) {
    let at = records.partition_point(|r| precedes(r, &choice));
    if at < 60 {
        records.insert(at, choice);
        if records.len() > 60 {
            records.pop();
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSquadCandidates {
    id: String,
    club_uid: Option<i32>,
    mode: ReadMode,
    formation: Formation,
    slot_id: Option<String>,
    search: String,
    records: Vec<RosterChoice>,
    total: usize,
}

impl SessionSquadCandidates {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn formation(&self) -> Formation {
        self.formation
    }
    pub fn slot_id(&self) -> Option<&str> {
        self.slot_id.as_deref()
    }
    pub fn search(&self) -> &str {
        &self.search
    }
    pub fn records(&self) -> &[RosterChoice] {
        &self.records
    }
    pub fn total(&self) -> usize {
        self.total
    }
}

type LineupPlayer<'a> = (
    &'static managerhub_domain::squad::Slot,
    &'a str,
    WorkingFootball<'a>,
);

pub(super) struct WorkingFootball<'a> {
    pub(super) source: PublicFootball<'a>,
    draft: Option<&'a ActiveSelection>,
}

impl WorkingFootball<'_> {
    fn rating(&self, group: &str, key: &str, original: u8) -> u8 {
        self.draft.map_or(original, |active| {
            active.working_rating(self.source.identity.uid, group, key, original)
        })
    }

    pub(super) fn attribute(&self, key: &str) -> Option<u8> {
        self.source
            .attribute(key)
            .map(|value| self.rating("attributes", key, value))
    }

    pub(super) fn position(&self, key: &str) -> Option<u8> {
        self.source
            .position(key)
            .map(|value| self.rating("positions", key, value))
    }

    pub(super) fn position_summary(&self) -> String {
        position_summary(|key| self.position(key).expect("registered position"))
    }
}

impl ActiveSelection {
    pub(super) fn football(&self, uid: i32) -> Option<WorkingFootball<'_>> {
        Some(WorkingFootball {
            source: self.index.public_football(uid)?,
            draft: self.has_player_draft(uid).then_some(self),
        })
    }

    fn squad_club(&self) -> Option<i32> {
        self.selection
            .context
            .managed_club
            .as_ref()
            .map(|club| club.uid)
    }

    pub(super) fn player_id(&self, uid: i32) -> String {
        format!("{}:{uid}", &self.selection.source.sha256[..12])
    }
    pub(super) fn validate_club_plan(&self, club: i32, plan: &Plan) -> Result<(), SessionError> {
        if !valid_plan_shape(plan) {
            return Err(SessionError::InvalidQuery);
        }
        let mut ids = BTreeSet::new();
        for (slot, id) in &plan.locked_slots {
            if !slots(plan.formation).iter().any(|entry| &entry.id == slot)
                || !ids.insert(id)
                || self.club_player_uid(club, id).is_none()
            {
                return Err(SessionError::InvalidQuery);
            }
        }
        for id in &plan.excluded_player_ids {
            if !ids.insert(id) || self.club_player_uid(club, id).is_none() {
                return Err(SessionError::InvalidQuery);
            }
        }
        Ok(())
    }

    /// Evaluate bounded plans in one shared player scan, with optional outside candidates.
    pub(super) fn evaluate_plans(
        &self,
        club_uid: Option<i32>,
        plans: &[Plan],
        additions: &[Option<i32>],
    ) -> Result<(usize, usize, Vec<Solution>), SessionError> {
        self.evaluate_plans_projected(club_uid, plans, additions, false)
    }

    pub(super) fn evaluate_plans_projected(
        &self,
        club_uid: Option<i32>,
        plans: &[Plan],
        additions: &[Option<i32>],
        source_only: bool,
    ) -> Result<(usize, usize, Vec<Solution>), SessionError> {
        self.evaluate_plans_observed(club_uid, plans, additions, source_only, |_, _, _| Ok(()))
    }

    pub(super) fn evaluate_plans_observed(
        &self,
        club_uid: Option<i32>,
        plans: &[Plan],
        additions: &[Option<i32>],
        source_only: bool,
        observe: impl FnMut(
            i32,
            &WorkingFootball<'_>,
            &BTreeSet<&'static str>,
        ) -> Result<(), SessionError>,
    ) -> Result<(usize, usize, Vec<Solution>), SessionError> {
        self.evaluate_optimizers(
            club_uid,
            plans.iter().map(Optimizer::new).collect(),
            additions,
            source_only,
            observe,
        )
    }

    /// All solver variants consume the same indexed football projection.
    pub(super) fn evaluate_optimizers(
        &self,
        club_uid: Option<i32>,
        mut solvers: Vec<Optimizer<'_>>,
        additions: &[Option<i32>],
        source_only: bool,
        mut observe: impl FnMut(
            i32,
            &WorkingFootball<'_>,
            &BTreeSet<&'static str>,
        ) -> Result<(), SessionError>,
    ) -> Result<(usize, usize, Vec<Solution>), SessionError> {
        let project = |uid| {
            if source_only {
                self.index
                    .public_football(uid)
                    .map(|source| WorkingFootball {
                        source,
                        draft: None,
                    })
            } else {
                self.football(uid)
            }
        };
        for uid in self
            .index
            .edit_candidates(EntityKind::Player, String::new(), club_uid, None)
        {
            let football = project(uid).ok_or(SessionError::InvalidQuery)?;
            let player_id = self.player_id(uid);
            let name = football
                .source
                .identity
                .name
                .as_deref()
                .filter(|name| !name.is_empty())
                .unwrap_or(&player_id);
            let positions = declared_positions(&football.position_summary());
            observe(uid, &football, &positions)?;
            for solver in &mut solvers {
                solver.add(player_id.clone(), name, &positions, |key| {
                    football.attribute(key)
                });
            }
        }
        let total = solvers.first().map_or(0, |s| s.total);
        let unknown = solvers.first().map_or(0, |s| s.unknown_positions);
        for (solver, extra) in solvers.iter_mut().zip(additions) {
            if let Some(uid) = extra {
                let football = project(*uid).ok_or(SessionError::InvalidQuery)?;
                if club_uid.is_none() || football.source.identity.club_uid == club_uid {
                    return Err(SessionError::InvalidQuery);
                }
                let player_id = self.player_id(*uid);
                let name = football
                    .source
                    .identity
                    .name
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .unwrap_or(&player_id);
                solver.add(
                    player_id.clone(),
                    name,
                    &declared_positions(&football.position_summary()),
                    |key| football.attribute(key),
                );
            }
        }
        Ok((
            total,
            unknown,
            solvers.into_iter().map(Optimizer::finish).collect(),
        ))
    }

    /// Validate the same revision/club/slot facts for every XI consumer.
    fn validated_lineup<'a>(
        &'a self,
        formation: Formation,
        lineup: &'a std::collections::BTreeMap<String, String>,
    ) -> Result<Vec<LineupPlayer<'a>>, SessionError> {
        if !lineup.is_empty() && lineup.len() != 11 {
            return Err(SessionError::InvalidQuery);
        }
        let club_uid = self.squad_club();
        let mut seen = std::collections::BTreeSet::new();
        let mut players = Vec::with_capacity(lineup.len());
        for (slot_id, player_id) in lineup {
            let slot = slots(formation)
                .iter()
                .find(|slot| &slot.id == slot_id)
                .ok_or(SessionError::InvalidQuery)?;
            let uid = player_id
                .split_once(':')
                .and_then(|(_, uid)| uid.parse::<i32>().ok())
                .filter(|uid| self.player_id(*uid) == *player_id && seen.insert(*uid))
                .ok_or(SessionError::InvalidQuery)?;
            let football = self
                .football(uid)
                .filter(|p| club_uid.is_none() || p.source.identity.club_uid == club_uid)
                .ok_or(SessionError::InvalidQuery)?;
            if candidate(
                slot,
                player_id.clone(),
                "",
                &declared_positions(&football.position_summary()),
                |key| football.attribute(key),
            )
            .is_none_or(|c| c.coverage < 0.65)
            {
                return Err(SessionError::InvalidQuery);
            }
            players.push((slot, player_id.as_str(), football));
        }
        Ok(players)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidatedSquadPlans {
    id: String,
    club_uid: Option<i32>,
    mode: ReadMode,
    plans: [Plan; 2],
}

impl SelectionSession {
    /// Validate persisted constraints without solving or materializing the roster.
    /// Infeasible but well-formed plans remain saveable; corrupt references do not.
    pub fn validate_squad_plans(
        &self,
        id: &str,
        plans: [Plan; 2],
    ) -> Result<ValidatedSquadPlans, SessionError> {
        let active = self.active(id)?;
        let club_uid = active.squad_club();
        // The persisted v1 record is limited to 12,000 characters including metadata.
        // Validate input bounds before serialization or lookup.
        if plans.iter().any(|plan| {
            plan.locked_slots.len() > 11
                || plan.excluded_player_ids.len() > 1_000
                || plan
                    .locked_slots
                    .iter()
                    .any(|(slot, id)| slot.len() > 16 || id.len() > 24)
                || plan.excluded_player_ids.iter().any(|id| id.len() > 24)
        }) || serde_json::to_vec(&plans)
            .map_err(|_| SessionError::InvalidQuery)?
            .len()
            > 12_000
        {
            return Err(SessionError::InvalidQuery);
        }
        for plan in &plans {
            let mut seen = std::collections::BTreeSet::new();
            let member = |player_id: &str| {
                player_id
                    .split_once(':')
                    .and_then(|(_, uid)| uid.parse::<i32>().ok())
                    .filter(|uid| active.player_id(*uid) == player_id)
                    .and_then(|uid| active.football(uid))
                    .filter(|player| {
                        club_uid.is_none() || player.source.identity.club_uid == club_uid
                    })
                    .ok_or(SessionError::InvalidQuery)
            };
            for (slot_id, player_id) in &plan.locked_slots {
                let slot = slots(plan.formation)
                    .iter()
                    .find(|slot| &slot.id == slot_id)
                    .ok_or(SessionError::InvalidQuery)?;
                let player = member(player_id)?;
                if !seen.insert(player_id)
                    || !declared_positions(&player.position_summary())
                        .contains(slot.position.as_str())
                {
                    return Err(SessionError::InvalidQuery);
                }
            }
            for player_id in &plan.excluded_player_ids {
                member(player_id)?;
                if !seen.insert(player_id) {
                    return Err(SessionError::InvalidQuery);
                }
            }
        }
        Ok(ValidatedSquadPlans {
            id: id.to_owned(),
            club_uid,
            mode: active.selection.context.mode,
            plans,
        })
    }

    pub fn squad(&self, id: &str, plans: [Plan; 2]) -> Result<SessionSquad, SessionError> {
        let active = self.active(id)?;
        // Limit serialized instructions independently of the size of the career.
        if plans.iter().any(|p| !valid_plan_shape(p)) {
            return Err(SessionError::InvalidQuery);
        }
        let club_uid = active.squad_club();
        let plan_slice = if plans[0] == plans[1] {
            &plans[..1]
        } else {
            &plans[..]
        };
        let (total, unknown_positions, mut solutions) =
            active.evaluate_plans(club_uid, plan_slice, &[])?;
        let first = solutions.remove(0);
        let second = solutions.pop().unwrap_or_else(|| first.clone());
        Ok(SessionSquad {
            id: id.to_owned(),
            club_uid,
            mode: active.selection.context.mode,
            total,
            unknown_positions,
            comparison: compare(&first, &second),
            solutions: [first, second],
        })
    }

    /// A single slot or roster search; at most 60 records returned. No hidden field data
    /// or unbounded list crosses IPC. Candidates use the same projection and role engine.
    pub fn squad_candidates(
        &self,
        id: &str,
        formation: Formation,
        slot_id: Option<String>,
        search: String,
    ) -> Result<SessionSquadCandidates, SessionError> {
        let active = self.active(id)?;
        if search.len() > 256 {
            return Err(SessionError::InvalidQuery);
        }
        let slot = slot_id
            .as_deref()
            .map(|id| {
                slots(formation)
                    .iter()
                    .find(|slot| slot.id == id)
                    .ok_or(SessionError::InvalidQuery)
            })
            .transpose()?;
        let club_uid = active.squad_club();
        let term = search.trim().to_lowercase();
        let mut records = Vec::<RosterChoice>::new();
        let mut total = 0;
        for uid in active
            .index
            .edit_candidates(EntityKind::Player, String::new(), club_uid, None)
        {
            let football = active.football(uid).ok_or(SessionError::InvalidQuery)?;
            let player_id = active.player_id(uid);
            let name = football
                .source
                .identity
                .name
                .as_deref()
                .filter(|name| !name.is_empty())
                .unwrap_or(&player_id);
            let position = football.position_summary();
            if !term.is_empty()
                && ![
                    name,
                    football.source.club_name.unwrap_or(""),
                    &position,
                    &player_id,
                ]
                .iter()
                .any(|text| text.to_lowercase().contains(&term))
            {
                continue;
            }
            let scored: Option<Candidate> = if let Some(slot) = slot {
                let Some(result) = candidate(
                    slot,
                    player_id.clone(),
                    name,
                    &declared_positions(&position),
                    |key| football.attribute(key),
                ) else {
                    continue;
                };
                Some(result)
            } else {
                None
            };
            total += 1;
            let choice = RosterChoice {
                name: name.to_owned(),
                player_id,
                position,
                score: scored.as_ref().map(|r| r.score),
                coverage: scored.map(|r| r.coverage),
            };
            // Stable bounded sorted list. Never retain the full search result.
            retain_top_candidate(&mut records, choice, |r, choice| {
                r.score > choice.score
                    || (r.score == choice.score
                        && (r.name.as_str(), r.player_id.as_str())
                            <= (choice.name.as_str(), choice.player_id.as_str()))
            });
        }
        Ok(SessionSquadCandidates {
            id: id.to_owned(),
            club_uid,
            mode: active.selection.context.mode,
            formation,
            slot_id,
            search,
            records,
            total,
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionTactical {
    id: String,
    club_uid: Option<i32>,
    mode: ReadMode,
    report: managerhub_domain::tactical::Report,
}

impl SessionTactical {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn report(&self) -> &managerhub_domain::tactical::Report {
        &self.report
    }
}
impl SelectionSession {
    /// Only source-bound, unique, eligible player IDs for the selected revision can
    /// enable collective diagnostics. Empty lineup represents an infeasible XI.
    pub fn tactical(
        &self,
        id: &str,
        scenario: managerhub_domain::tactical::Scenario,
        lineup: std::collections::BTreeMap<String, String>,
    ) -> Result<SessionTactical, SessionError> {
        let active = self.active(id)?;
        let club_uid = active.squad_club();
        if !scenario.valid() {
            return Err(SessionError::InvalidQuery);
        }
        active.validated_lineup(scenario.formation, &lineup)?;
        Ok(SessionTactical {
            id: id.to_owned(),
            club_uid,
            mode: active.selection.context.mode,
            report: managerhub_domain::tactical::analyze(&scenario, !lineup.is_empty())
                .ok_or(SessionError::InvalidQuery)?,
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSetPiece {
    id: String,
    club_uid: Option<i32>,
    mode: ReadMode,
    formation: Formation,
    routine: String,
    preferences: std::collections::BTreeMap<String, String>,
    plan: Option<managerhub_domain::set_piece::Report>,
}

impl SessionSetPiece {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn formation(&self) -> Formation {
        self.formation
    }
    pub fn routine(&self) -> &str {
        &self.routine
    }
    pub fn preferences(&self) -> &std::collections::BTreeMap<String, String> {
        &self.preferences
    }
    pub fn report(&self) -> Option<&managerhub_domain::set_piece::Report> {
        self.plan.as_ref()
    }
}
impl SelectionSession {
    pub fn set_piece(
        &self,
        id: &str,
        formation: Formation,
        lineup: std::collections::BTreeMap<String, String>,
        routine: String,
        preferences: std::collections::BTreeMap<String, String>,
    ) -> Result<SessionSetPiece, SessionError> {
        let active = self.active(id)?;
        let ids =
            managerhub_domain::set_piece::role_ids(&routine).ok_or(SessionError::InvalidQuery)?;
        if preferences.len() > ids.len() || preferences.keys().any(|id| !ids.contains(id)) {
            return Err(SessionError::InvalidQuery);
        }
        let players = active.validated_lineup(formation, &lineup)?;
        let plan = if players.is_empty() {
            if !preferences.is_empty() {
                return Err(SessionError::InvalidQuery);
            }
            None
        } else {
            let outfield: Vec<_> = players
                .iter()
                .filter(|(slot, _, _)| slot.position != "GK")
                .map(|(_, id, football)| {
                    let name = football
                        .source
                        .identity
                        .name
                        .as_deref()
                        .filter(|name| !name.is_empty())
                        .unwrap_or(id);
                    (*id, name, |key: &str| football.attribute(key))
                })
                .collect();
            Some(
                managerhub_domain::set_piece::plan(&routine, &preferences, &outfield)
                    .ok_or(SessionError::InvalidQuery)?,
            )
        };
        Ok(SessionSetPiece {
            id: id.to_owned(),
            club_uid: active.squad_club(),
            mode: active.selection.context.mode,
            formation,
            routine,
            preferences,
            plan,
        })
    }
}
