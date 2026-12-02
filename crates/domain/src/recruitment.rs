//! Read-only role-fit sensitivity: not a transfer recommendation.
use crate::squad::{Assignment, Formation, Solution, compare};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contribution {
    status: &'static str,
    formation: Formation,
    baseline: Option<Solution>,
    without_player: Option<Solution>,
    assignment: Option<Assignment>,
    role_fit_delta: Option<f64>,
    changed_slots: Option<usize>,
}
pub fn contribution(
    formation: Formation,
    player: &str,
    solutions: Option<(Solution, Solution)>,
) -> Contribution {
    let mut result = Contribution {
        status: "player-not-found",
        formation,
        baseline: None,
        without_player: None,
        assignment: None,
        role_fit_delta: None,
        changed_slots: None,
    };
    if let Some((baseline, without)) = solutions {
        result.assignment = baseline
            .lineup
            .iter()
            .find(|row| row.player_id == player)
            .cloned();
        result.status = if !baseline.complete {
            "insufficient-data"
        } else if result.assignment.is_none() {
            "not-selected"
        } else if !without.complete {
            "required-for-complete-xi"
        } else {
            let comparison = compare(&without, &baseline);
            result.role_fit_delta = comparison.role_fit_delta;
            result.changed_slots = comparison.changed_slots;
            "comparison-ready"
        };
        result.baseline = Some(baseline);
        result.without_player = Some(without);
    }
    result
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClubScenario {
    status: &'static str,
    club_player_count: usize,
    before: Option<Solution>,
    after: Option<Solution>,
    candidate_assignment: Option<Assignment>,
    previous_assignment: Option<Assignment>,
    role_fit_delta: Option<f64>,
    changed_slots: Option<usize>,
}
pub fn club_scenario(
    count: usize,
    player: &str,
    status: &'static str,
    trial: Option<(Solution, Solution)>,
) -> ClubScenario {
    let mut result = ClubScenario {
        status,
        club_player_count: count,
        before: None,
        after: None,
        candidate_assignment: None,
        previous_assignment: None,
        role_fit_delta: None,
        changed_slots: None,
    };
    if let Some((before, after)) = trial {
        result.candidate_assignment = after
            .lineup
            .iter()
            .find(|row| row.player_id == player)
            .cloned();
        result.previous_assignment = result.candidate_assignment.as_ref().and_then(|row| {
            before
                .lineup
                .iter()
                .find(|earlier| earlier.slot.id == row.slot.id)
                .cloned()
        });
        let comparison = compare(&before, &after);
        result.role_fit_delta = comparison.role_fit_delta;
        result.changed_slots = comparison.changed_slots;
        result.status = if !after.complete {
            "incomplete-xi"
        } else if !before.complete {
            "fills-xi-gap"
        } else if result.candidate_assignment.is_none() {
            "not-selected"
        } else {
            "changes-xi"
        };
        result.before = Some(before);
        result.after = Some(after);
    }
    result
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotDepth {
    pub without_incumbent: Solution,
    replacement: Option<Assignment>,
    average_role_fit_delta: Option<f64>,
    changed_slots: Option<usize>,
}
pub fn slot_depth(baseline: &Solution, without_incumbent: Solution, slot: &str) -> SlotDepth {
    let comparison = compare(baseline, &without_incumbent);
    SlotDepth {
        replacement: without_incumbent
            .lineup
            .iter()
            .find(|row| row.slot.id == slot)
            .cloned(),
        average_role_fit_delta: comparison.role_fit_delta,
        changed_slots: comparison.changed_slots,
        without_incumbent,
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateDepth {
    candidate_id: String,
    with_candidate: Solution,
    candidate_assignment: Option<Assignment>,
    average_role_fit_delta: Option<f64>,
    changed_slots: Option<usize>,
}
pub fn candidate_depth(
    without: &Solution,
    with_candidate: Solution,
    candidate_id: String,
) -> CandidateDepth {
    let comparison = compare(without, &with_candidate);
    CandidateDepth {
        candidate_assignment: with_candidate
            .lineup
            .iter()
            .find(|row| row.player_id == candidate_id)
            .cloned(),
        candidate_id,
        with_candidate,
        average_role_fit_delta: comparison.role_fit_delta,
        changed_slots: comparison.changed_slots,
    }
}
