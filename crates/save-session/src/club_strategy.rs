use super::{ActiveSelection, EntityKind, SessionError};
use managerhub_domain::{
    calendar::calendar_anniversary,
    club_planning::nonnegative,
    club_strategy::{
        ContinuityCriteria, Retention, RetentionIssue, YOUTH_PAGE_SIZE, YouthRole, best_youth_role,
        evaluate_retention,
    },
    squad::{
        Assignment, Comparison, Formation, Optimizer, Plan, Solution, compare, declared_positions,
    },
};
use managerhub_fm_save::PublicContract;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YouthRow {
    pub id: String,
    pub uid: i32,
    pub name: String,
    pub age: u16,
    pub position: String,
    pub best: Option<YouthRole>,
    pub incumbent: Option<String>,
    pub fit_gap: Option<i16>,
    pub starts_in_model: bool,
    pub contract_expiry: Option<String>,
    pub wage: Option<i32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YouthReport {
    pub rows: Vec<YouthRow>,
    pub total: usize,
    pub unknown_age: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuccessionRow {
    pub assignment: Assignment,
    pub age_at_horizon: Option<u16>,
    pub expiry: Option<String>,
    pub issues: Vec<RetentionIssue>,
    pub replacement: Option<Assignment>,
    pub replacement_age: Option<u16>,
}

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Wages {
    pub known: Option<i64>,
    pub missing: Option<usize>,
    pub total: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContinuityReport {
    pub horizon: String,
    pub rows: Vec<SuccessionRow>,
    pub future: Solution,
    pub current_wages: Wages,
    pub future_wages: Wages,
    pub roster_count: usize,
    pub retained_count: usize,
    pub at_risk: usize,
    pub released_pins: Vec<String>,
    pub fit_goal_met: Option<bool>,
    pub comparison: Comparison,
}

impl ActiveSelection {
    pub(super) fn club_player_uid(&self, club: i32, player_id: &str) -> Option<i32> {
        let uid = player_id.split_once(':')?.1.parse::<i32>().ok()?;
        (self.player_id(uid) == player_id
            && self.index.public_football(uid)?.identity.club_uid == Some(club))
        .then_some(uid)
    }

    pub(super) fn youth_pipeline(
        &self,
        club: i32,
        formation: Formation,
        max_age: u16,
        offset: usize,
    ) -> Result<YouthReport, SessionError> {
        if !(16..=23).contains(&max_age) || !offset.is_multiple_of(YOUTH_PAGE_SIZE) {
            return Err(SessionError::InvalidQuery);
        }
        let plan = Plan {
            formation,
            locked_slots: Default::default(),
            excluded_player_ids: Vec::new(),
        };
        let mut solver = Optimizer::new(&plan);
        let mut unknown_age = 0;
        let mut order = Vec::new();
        // A single managed-club scan for the unconstrained XI and compact prospect keys.
        // Construct full role/contract rows only for the requested ten prospects.
        for uid in self
            .index
            .edit_candidates(EntityKind::Player, String::new(), Some(club), None)
        {
            let football = self.football(uid).ok_or(SessionError::InvalidQuery)?;
            let id = self.player_id(uid);
            let name = football.source.identity.name.as_deref().unwrap_or_default();
            let positions = declared_positions(&football.position_summary());
            solver.add(
                id.clone(),
                if name.is_empty() { &id } else { name },
                &positions,
                |key| football.attribute(key),
            );
            match self.index.public_player_age(uid) {
                None => unknown_age += 1,
                Some(age) if age <= max_age => order.push((age, name.to_lowercase(), uid)),
                _ => {}
            }
        }
        let total = order.len();
        if offset >= total && (offset != 0 || total != 0) {
            return Err(SessionError::InvalidQuery);
        }
        order.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.encode_utf16().cmp(b.1.encode_utf16()))
                .then_with(|| a.2.cmp(&b.2))
        });
        let lineup = solver.finish();
        let rows = order
            .into_iter()
            .skip(offset)
            .take(YOUTH_PAGE_SIZE)
            .map(|(age, _, uid)| {
                let football = self.football(uid).ok_or(SessionError::InvalidQuery)?;
                let id = self.player_id(uid);
                let position = football.position_summary();
                let best = best_youth_role(formation, &declared_positions(&position), |key| {
                    football.attribute(key)
                });
                let incumbent = best
                    .as_ref()
                    .and_then(|role| lineup.lineup.iter().find(|row| row.slot.id == role.slot.id));
                let fit_gap = best
                    .as_ref()
                    .zip(incumbent)
                    .map(|(role, starter)| i16::from(role.score) - i16::from(starter.role_score));
                let starts_in_model = lineup.lineup.iter().any(|row| row.player_id == id);
                let contract = self
                    .planning_contract(uid)
                    .ok_or(SessionError::InvalidQuery)?;
                Ok(YouthRow {
                    id,
                    uid,
                    name: football.source.identity.name.clone().unwrap_or_default(),
                    age,
                    position,
                    best,
                    incumbent: incumbent.map(|row| row.name.clone()),
                    fit_gap,
                    starts_in_model,
                    contract_expiry: contract.expiry,
                    wage: contract.wage,
                })
            })
            .collect::<Result<Vec<_>, SessionError>>()?;
        Ok(YouthReport {
            rows,
            total,
            unknown_age,
        })
    }

    fn retention_facts(
        &self,
        uid: i32,
        horizon: &str,
        criteria: ContinuityCriteria,
        excluded: bool,
    ) -> Result<(PublicContract, Retention), SessionError> {
        let contract = self
            .planning_contract(uid)
            .ok_or(SessionError::InvalidQuery)?;
        let birth = self.index.public_player_birth_date(uid);
        let observed = evaluate_retention(
            birth.as_deref(),
            contract.expiry.as_deref(),
            contract.wage,
            contract.loaned,
            excluded,
            horizon,
            criteria,
        );
        Ok((contract, observed))
    }

    fn lineup_wages(&self, club: i32, solution: &Solution) -> Result<Wages, SessionError> {
        if !solution.complete {
            return Ok(Wages::default());
        }
        let mut known = 0;
        let mut missing = 0;
        for row in &solution.lineup {
            let uid = self
                .club_player_uid(club, &row.player_id)
                .ok_or(SessionError::InvalidQuery)?;
            let contract = self
                .planning_contract(uid)
                .ok_or(SessionError::InvalidQuery)?;
            match nonnegative(contract.wage) {
                Some(wage) => known += wage,
                None => missing += 1,
            }
        }
        Ok(Wages {
            known: Some(known),
            missing: Some(missing),
            total: (missing == 0).then_some(known),
        })
    }

    pub(super) fn continuity(
        &self,
        club: i32,
        plan: &Plan,
        criteria: ContinuityCriteria,
    ) -> Result<Option<ContinuityReport>, SessionError> {
        if !criteria.valid() || !super::squad::valid_plan_shape(plan) {
            return Err(SessionError::InvalidQuery);
        }
        let Some(horizon) = self
            .index
            .game_date()
            .and_then(|date| calendar_anniversary(date, criteria.years))
        else {
            return Ok(None);
        };
        let excluded: BTreeSet<_> = plan
            .excluded_player_ids
            .iter()
            .map(String::as_str)
            .collect();
        // Only surviving pins constrain the future XI. Current plan remains unchanged.
        let mut released_pins = Vec::new();
        let mut locks = BTreeMap::new();
        for (slot, id) in &plan.locked_slots {
            let uid = self
                .club_player_uid(club, id)
                .ok_or(SessionError::InvalidQuery)?;
            let (_, retention) =
                self.retention_facts(uid, &horizon, criteria, excluded.contains(id.as_str()))?;
            if retention.issues.is_empty() {
                locks.insert(slot.clone(), id.clone());
            } else {
                released_pins.push(slot.clone());
            }
        }
        // All exclusions must refer to the active club and exact source.
        if excluded.len() != plan.excluded_player_ids.len()
            || excluded
                .iter()
                .any(|id| self.club_player_uid(club, id).is_none())
        {
            return Err(SessionError::InvalidQuery);
        }
        let future_plan = Plan {
            formation: plan.formation,
            locked_slots: locks,
            excluded_player_ids: Vec::new(),
        };
        let mut baseline_solver = Optimizer::new(plan);
        let mut future_solver = Optimizer::new(&future_plan);
        for uid in self
            .index
            .edit_candidates(EntityKind::Player, String::new(), Some(club), None)
        {
            let football = self.football(uid).ok_or(SessionError::InvalidQuery)?;
            let id = self.player_id(uid);
            let name = football
                .source
                .identity
                .name
                .as_deref()
                .filter(|name| !name.is_empty())
                .unwrap_or(&id);
            let positions = declared_positions(&football.position_summary());
            let (_, retention) =
                self.retention_facts(uid, &horizon, criteria, excluded.contains(id.as_str()))?;
            baseline_solver.add(id.clone(), name, &positions, |key| football.attribute(key));
            if retention.issues.is_empty() {
                future_solver.add(id.clone(), name, &positions, |key| football.attribute(key));
            }
        }
        let roster_count = baseline_solver.total;
        let retained_count = future_solver.total;
        let baseline = baseline_solver.finish();
        if !baseline.complete {
            return Ok(None);
        }
        let future = future_solver.finish();
        let rows = baseline
            .lineup
            .iter()
            .map(|assignment| {
                let uid = self
                    .club_player_uid(club, &assignment.player_id)
                    .ok_or(SessionError::InvalidQuery)?;
                let (contract, retention) = self.retention_facts(uid, &horizon, criteria, false)?;
                let replacement = future
                    .lineup
                    .iter()
                    .find(|row| row.slot.id == assignment.slot.id)
                    .cloned();
                let replacement_age = if let Some(row) = &replacement {
                    let uid = self
                        .club_player_uid(club, &row.player_id)
                        .ok_or(SessionError::InvalidQuery)?;
                    self.retention_facts(uid, &horizon, criteria, false)?.1.age
                } else {
                    None
                };
                Ok(SuccessionRow {
                    assignment: assignment.clone(),
                    age_at_horizon: retention.age,
                    expiry: contract.expiry,
                    issues: retention.issues,
                    replacement,
                    replacement_age,
                })
            })
            .collect::<Result<Vec<_>, SessionError>>()?;
        let current_wages = self.lineup_wages(club, &baseline)?;
        let future_wages = self.lineup_wages(club, &future)?;
        let at_risk = rows.iter().filter(|row| !row.issues.is_empty()).count();
        let fit_goal_met = future
            .average_role_score
            .map(|score| score >= f64::from(criteria.minimum_average_fit));
        let comparison = compare(&baseline, &future);
        Ok(Some(ContinuityReport {
            horizon,
            rows,
            future,
            current_wages,
            future_wages,
            roster_count,
            retained_count,
            at_risk,
            released_pins,
            fit_goal_met,
            comparison,
        }))
    }
}
