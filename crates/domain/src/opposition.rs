//! Hypothetical opposing-XI lane comparisons of observed public attributes.
//! No marking assignments, match events, outcome scores or inferred tactics.
use crate::squad::{Assignment, Formation, Solution, slots};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lane {
    OwnLeftAttack,
    OwnRightAttack,
    OwnCentralAttack,
    Midfield,
    OpponentLeftAttack,
    OpponentRightAttack,
    OpponentCentralAttack,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttributeComparison {
    pub key: &'static str,
    pub own: Vec<Option<u8>>,
    pub opponent: Vec<Option<u8>>,
    pub own_mean: Option<f64>,
    pub opponent_mean: Option<f64>,
    /// Own mean minus opponent mean, only with complete evidence on both sides.
    pub difference: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaneMatchup {
    pub lane: Lane,
    /// Values in every attribute vector correspond to these slot IDs.
    pub own_slots: Vec<&'static str>,
    pub opponent_slots: Vec<&'static str>,
    pub attributes: Vec<AttributeComparison>,
}

const FLANK: &[&str] = &[
    "acceleration",
    "pace",
    "dribbling",
    "tackling",
    "anticipation",
];
const CENTRAL: &[&str] = &[
    "heading",
    "jumpingReach",
    "strength",
    "positioning",
    "anticipation",
];
const MIDDLE: &[&str] = &[
    "passing",
    "firstTouch",
    "technique",
    "decisions",
    "workRate",
];

const fn midfield(formation: Formation) -> &'static [&'static str] {
    match formation {
        Formation::FourThreeThree => &["lcm", "cm", "rcm"],
        Formation::FourTwoThreeOne => &["ldm", "rdm", "am"],
    }
}

fn complete(solution: &Solution) -> bool {
    solution.complete
        && solution.lineup.len() == 11
        && solution
            .lineup
            .iter()
            .map(|a| &a.player_id)
            .collect::<BTreeSet<_>>()
            .len()
            == 11
        && solution.lineup.iter().all(|a| !a.player_id.is_empty())
        && slots(solution.formation)
            .iter()
            .all(|s| solution.lineup.iter().any(|row| std::ptr::eq(row.slot, s)))
}

fn observed_mean(values: &[Option<u8>]) -> Option<f64> {
    let total = values
        .iter()
        .try_fold(0_u16, |sum, value| Some(sum + u16::from((*value)?)))?;
    (!values.is_empty()).then(|| f64::from(total) / values.len() as f64)
}

fn compare_lane(
    lane: Lane,
    solutions: (&Solution, &Solution),
    slot_groups: (&[&'static str], &[&'static str]),
    keys: &[&'static str],
    mut observe_own: impl FnMut(&Assignment, &str) -> Option<u8>,
    mut observe_opponent: impl FnMut(&Assignment, &str) -> Option<u8>,
) -> Option<LaneMatchup> {
    let (own, opponent) = solutions;
    let (own_slots, opponent_slots) = slot_groups;
    let players = |solution: &Solution, ids: &[&str]| -> Option<Vec<usize>> {
        ids.iter()
            .map(|id| solution.lineup.iter().position(|a| a.slot.id == *id))
            .collect()
    };
    let own_indices = players(own, own_slots)?;
    let opponent_indices = players(opponent, opponent_slots)?;
    let attributes = keys
        .iter()
        .map(|&key| {
            let ours: Vec<_> = own_indices
                .iter()
                .map(|&i| observe_own(&own.lineup[i], key).filter(|v| (1..=20).contains(v)))
                .collect();
            let theirs: Vec<_> = opponent_indices
                .iter()
                .map(|&i| {
                    observe_opponent(&opponent.lineup[i], key).filter(|v| (1..=20).contains(v))
                })
                .collect();
            let own_mean = observed_mean(&ours);
            let opponent_mean = observed_mean(&theirs);
            AttributeComparison {
                key,
                own: ours,
                opponent: theirs,
                own_mean,
                opponent_mean,
                difference: own_mean.zip(opponent_mean).map(|(a, b)| a - b),
            }
        })
        .collect();
    Some(LaneMatchup {
        lane,
        own_slots: own_slots.to_vec(),
        opponent_slots: opponent_slots.to_vec(),
        attributes,
    })
}

/// Seven fixed, explicit spatial hypotheses for the two supported formations.
/// Each individual attribute stays on its original 1–20 scale; there is no
/// composite "matchup score". Comparing means requires every value in the
/// relevant group. Different formation roles are not treated as comparable.
pub fn compare_lineups(
    own: &Solution,
    opponent: &Solution,
    mut observe_own: impl FnMut(&Assignment, &str) -> Option<u8>,
    mut observe_opponent: impl FnMut(&Assignment, &str) -> Option<u8>,
) -> Option<Vec<LaneMatchup>> {
    if !complete(own)
        || !complete(opponent)
        || own
            .lineup
            .iter()
            .any(|a| opponent.lineup.iter().any(|b| a.player_id == b.player_id))
    {
        return None;
    }
    type Hypothesis = (
        Lane,
        &'static [&'static str],
        &'static [&'static str],
        &'static [&'static str],
    );
    let hypotheses: [Hypothesis; 7] = [
        (Lane::OwnLeftAttack, &["lw"], &["rb"], FLANK),
        (Lane::OwnRightAttack, &["rw"], &["lb"], FLANK),
        (Lane::OwnCentralAttack, &["st"], &["lcb", "rcb"], CENTRAL),
        (
            Lane::Midfield,
            midfield(own.formation),
            midfield(opponent.formation),
            MIDDLE,
        ),
        (Lane::OpponentLeftAttack, &["rb"], &["lw"], FLANK),
        (Lane::OpponentRightAttack, &["lb"], &["rw"], FLANK),
        (
            Lane::OpponentCentralAttack,
            &["lcb", "rcb"],
            &["st"],
            CENTRAL,
        ),
    ];
    hypotheses
        .into_iter()
        .map(|(lane, a, b, keys)| {
            compare_lane(
                lane,
                (own, opponent),
                (a, b),
                keys,
                &mut observe_own,
                &mut observe_opponent,
            )
        })
        .collect()
}
