//! Manual pre-match contingency and observed leadership, never match forecasts.
use crate::squad::{Assignment, Comparison, MAX_EXCLUSIONS, Plan, Solution, compare, slots};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_ABSENCES: usize = 3;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Strategy {
    PreserveSlots,
    Reorganize,
}

/// A temporary plan never changes the actual instructions or original save.
pub fn contingency_plan(
    plan: &Plan,
    baseline: &Solution,
    absent_ids: &[String],
    strategy: Strategy,
) -> Option<Plan> {
    let absent: BTreeSet<_> = absent_ids.iter().map(String::as_str).collect();
    if !baseline.complete
        || baseline.formation != plan.formation
        || absent.is_empty()
        || absent.len() != absent_ids.len()
        || absent.len() > MAX_ABSENCES
        || absent
            .iter()
            .any(|id| !baseline.lineup.iter().any(|row| row.player_id == *id))
    {
        return None;
    }
    let excluded: BTreeSet<_> = plan
        .excluded_player_ids
        .iter()
        .chain(absent_ids)
        .cloned()
        .collect();
    let mut locked_slots = match strategy {
        Strategy::PreserveSlots => baseline
            .lineup
            .iter()
            .map(|row| (row.slot.id.clone(), row.player_id.clone()))
            .collect(),
        Strategy::Reorganize => plan.locked_slots.clone(),
    };
    locked_slots.retain(|_, id| !excluded.contains(id));
    Some(Plan {
        formation: plan.formation,
        locked_slots,
        excluded_player_ids: excluded.into_iter().collect(),
    })
}

/// Build a single direct-substitution trial, retaining the other ten starters.
/// The caller must verify candidate identity, position and score coverage
/// against the current source before evaluating this temporary plan.
pub fn reserve_trial_plan(
    plan: &Plan,
    baseline: &Solution,
    slot_id: &str,
    reserve_id: &str,
) -> Option<(Plan, String)> {
    if !baseline.complete
        || baseline.formation != plan.formation
        || baseline.lineup.len() != 11
        || baseline
            .lineup
            .iter()
            .map(|r| &r.player_id)
            .collect::<BTreeSet<_>>()
            .len()
            != 11
        || baseline
            .lineup
            .iter()
            .map(|r| &r.slot.id)
            .collect::<BTreeSet<_>>()
            .len()
            != 11
        || slots(plan.formation).iter().any(|slot| {
            !baseline.lineup.iter().any(|row| {
                row.slot.id == slot.id
                    && !plan.excluded_player_ids.contains(&row.player_id)
                    && plan
                        .locked_slots
                        .get(&slot.id)
                        .is_none_or(|id| id == &row.player_id)
            })
        })
        || reserve_id.is_empty()
        || baseline.lineup.iter().any(|r| r.player_id == reserve_id)
        || plan.excluded_player_ids.iter().any(|id| id == reserve_id)
        || plan.locked_slots.values().any(|id| id == reserve_id)
    {
        return None;
    }
    let starter = baseline
        .lineup
        .iter()
        .find(|r| r.slot.id == slot_id)?
        .player_id
        .clone();
    let mut alternate = contingency_plan(
        plan,
        baseline,
        std::slice::from_ref(&starter),
        Strategy::PreserveSlots,
    )?;
    if alternate.excluded_player_ids.len() > MAX_EXCLUSIONS {
        return None;
    }
    alternate
        .locked_slots
        .insert(slot_id.to_owned(), reserve_id.to_owned());
    Some((alternate, starter))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contingency {
    pub solution: Solution,
    pub comparison: Comparison,
    pub absent: Vec<Assignment>,
    pub incoming: Vec<Assignment>,
    pub released_pins: Vec<String>,
}

pub fn contingency_report(
    plan: &Plan,
    baseline: &Solution,
    absent_ids: &[String],
    solution: Solution,
) -> Contingency {
    let comparison = compare(baseline, &solution);
    let absent = baseline
        .lineup
        .iter()
        .filter(|row| absent_ids.contains(&row.player_id))
        .cloned()
        .collect();
    let incoming = solution
        .lineup
        .iter()
        .filter(|row| {
            !baseline
                .lineup
                .iter()
                .any(|old| old.player_id == row.player_id)
        })
        .cloned()
        .collect();
    let released_pins = plan
        .locked_slots
        .iter()
        .filter(|(_, id)| absent_ids.contains(id))
        .map(|(slot, _)| slot.clone())
        .collect();
    Contingency {
        solution,
        comparison,
        absent,
        incoming,
        released_pins,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeadershipRow {
    pub id: String,
    pub name: String,
    pub slot: String,
    pub age: Option<u16>,
    pub leadership: Option<u8>,
    pub teamwork: Option<u8>,
}

impl LeadershipRow {
    pub fn new(
        assignment: &Assignment,
        age: Option<u16>,
        leadership: Option<u8>,
        teamwork: Option<u8>,
    ) -> Self {
        let observed = |value: Option<u8>| value.filter(|n| (1..=20).contains(n));
        Self {
            id: assignment.player_id.clone(),
            name: assignment.name.clone(),
            slot: assignment.slot.label().to_owned(),
            age,
            leadership: observed(leadership),
            teamwork: observed(teamwork),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leadership {
    pub rows: Vec<LeadershipRow>,
    pub candidates: Vec<LeadershipRow>,
    pub missing: usize,
}

pub fn leadership_report(rows: Vec<LeadershipRow>) -> Leadership {
    let mut candidates: Vec<_> = rows
        .iter()
        .filter(|row| row.leadership.is_some() && row.teamwork.is_some())
        .cloned()
        .collect();
    candidates.sort_by(|a, b| {
        b.leadership
            .cmp(&a.leadership)
            .then_with(|| b.teamwork.cmp(&a.teamwork))
            .then_with(|| a.id.cmp(&b.id))
    });
    Leadership {
        missing: rows.len() - candidates.len(),
        rows,
        candidates,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_observed_leadership_pairs_are_ranked() {
        let row = |id: &str, leadership, teamwork| LeadershipRow {
            id: id.into(),
            name: id.into(),
            slot: "GK".into(),
            age: None,
            leadership,
            teamwork,
        };
        let report = leadership_report(vec![
            row("b", Some(18), Some(12)),
            row("a", Some(18), Some(12)),
            row("missing", Some(20), None),
            row("c", Some(18), Some(15)),
        ]);
        assert_eq!(report.missing, 1);
        assert_eq!(
            report
                .candidates
                .iter()
                .map(|row| row.id.as_str())
                .collect::<Vec<_>>(),
            ["c", "a", "b"]
        );
        assert_eq!(report.rows.len(), 4);
    }
}
