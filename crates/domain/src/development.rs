//! Read-only hypothetical attribute development. No game transaction capability.
pub mod pathway;
use crate::{
    rca::{RcaPlayerInput, RcaSummary, attribute_weight, evaluate_player_rca, summarize_report},
    roles::{RoleTarget, ScoredRole, resolve_duty},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_POINTS: u8 = 40;
pub const MODEL: &str = "manual-role-what-if-v1";

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scenario {
    pub target: RoleTarget,
    pub benchmark: u8,
    pub overrides: BTreeMap<String, u8>,
    pub locked: Vec<String>,
}

/// Persistence accepts the same concrete role/duty vocabulary as evaluation.
pub fn valid_saved_scenario(scenario: &Scenario, player: Option<&RcaPlayerInput>) -> bool {
    let Some(profile) = resolve_duty("FM2013", &scenario.target) else {
        return false;
    };
    let allowed = |key: &str| profile.demands.iter().any(|(k, _)| *k == key);
    let current = |key: &str| player.and_then(|p| rating(p.attributes.get(key), 1));
    (1..=20).contains(&scenario.benchmark)
        && scenario.overrides.len() <= 49
        && scenario.locked.len() <= 49
        && scenario.locked.iter().enumerate().all(|(i, key)| {
            allowed(key)
                && !scenario.locked[..i].contains(key)
                && (player.is_none() || current(key).is_some())
        })
        && scenario.overrides.iter().all(|(key, value)| {
            allowed(key)
                && !scenario.locked.contains(key)
                && (1..=20).contains(value)
                && (player.is_none() || current(key).is_some_and(|original| *value >= original))
        })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fit {
    pub score: Option<u8>,
    pub coverage: f64,
}
impl From<ScoredRole<'_>> for Fit {
    fn from(role: ScoredRole<'_>) -> Self {
        Self {
            score: role.score,
            coverage: role.coverage,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub key: &'static str,
    pub current: Option<u8>,
    pub proposed: Option<u8>,
    pub change: Option<u8>,
    pub weight: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rca_weight: Option<f64>,
    pub gap: Option<u8>,
    pub priority: Option<u16>,
    pub initial_priority: Option<u16>,
    pub locked: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Advisory {
    pub rca_before: RcaSummary,
    pub rca_after: RcaSummary,
    pub advisory_rca_before: Option<u16>,
    pub advisory_rca_after: Option<u16>,
    pub advisory_rca_delta: Option<i32>,
    pub advisory_exceeds_pa: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevelopmentResult {
    pub model: &'static str,
    pub before: Fit,
    pub after: Fit,
    pub rows: Vec<Row>,
    pub rejected: Vec<String>,
    pub familiarity: Option<u8>,
    pub feasibility: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub editor: Option<Advisory>,
    pub changes: usize,
}

fn rating(value: Option<&f64>, minimum: u8) -> Option<u8> {
    value
        .filter(|v| v.fract() == 0.0 && (f64::from(minimum)..=20.0).contains(v))
        .map(|v| *v as u8)
}

pub(crate) fn priority(value: u8, benchmark: u8, weight: u8) -> u16 {
    u16::from(benchmark.saturating_sub(value)) * u16::from(weight)
}

pub fn evaluate(
    player: &RcaPlayerInput,
    edition: Option<&str>,
    build: Option<&str>,
    scenario: &Scenario,
    editor: bool,
) -> Option<DevelopmentResult> {
    if edition.is_some_and(|edition| edition != "FM2013")
        || !(1..=20).contains(&scenario.benchmark)
        || scenario.overrides.len() > 49
        || scenario.locked.len() > 49
    {
        return None;
    }
    let profile = resolve_duty("FM2013", &scenario.target)?;
    let current = |key: &str| rating(player.attributes.get(key), 1);
    let allowed = |key: &str| profile.demands.iter().any(|(k, _)| *k == key);
    // Native request boundary requires canonical locks. A locked unknown stays unknown.
    if scenario
        .locked
        .iter()
        .enumerate()
        .any(|(i, key)| !allowed(key) || scenario.locked[..i].contains(key))
    {
        return None;
    }
    let mut projected = player.clone();
    let mut rejected = Vec::new();
    for (key, value) in &scenario.overrides {
        if !allowed(key)
            || scenario.locked.contains(key)
            || !(1..=20).contains(value)
            || current(key).is_none_or(|original| *value < original)
        {
            rejected.push(key.clone());
        } else {
            projected.attributes.insert(key.clone(), f64::from(*value));
        }
    }
    let proposed = |key: &str| rating(projected.attributes.get(key), 1);
    let before = profile.score(current).into();
    let after = profile.score(proposed).into();
    let mut rows: Vec<_> = profile
        .demands
        .iter()
        .map(|&(key, weight)| {
            let current = current(key);
            let proposed = proposed(key);
            Row {
                key,
                current,
                proposed,
                change: proposed.zip(current).map(|(a, b)| a - b),
                weight,
                rca_weight: if editor {
                    attribute_weight(&scenario.target.position, key, edition, build)
                } else {
                    None
                },
                gap: proposed.map(|v| scenario.benchmark.saturating_sub(v)),
                priority: proposed.map(|v| priority(v, scenario.benchmark, weight)),
                initial_priority: current.map(|v| priority(v, scenario.benchmark, weight)),
                locked: scenario.locked.iter().any(|lock| lock == key),
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.initial_priority
            .cmp(&a.initial_priority)
            .then_with(|| a.key.cmp(b.key))
    });
    let editor = editor.then(|| {
        let before = evaluate_player_rca(player, edition, build, Some(&scenario.target.position));
        let after =
            evaluate_player_rca(&projected, edition, build, Some(&scenario.target.position));
        let delta = after
            .advisory_rca
            .zip(before.advisory_rca)
            .map(|(a, b)| i32::from(a) - i32::from(b));
        Advisory {
            advisory_rca_before: before.advisory_rca,
            advisory_rca_after: after.advisory_rca,
            advisory_rca_delta: delta,
            advisory_exceeds_pa: after.exceeds_potential_ability,
            rca_before: summarize_report(before),
            rca_after: summarize_report(after),
        }
    });
    Some(DevelopmentResult {
        model: MODEL,
        before,
        after,
        changes: rows
            .iter()
            .filter(|row| row.change.is_some_and(|v| v > 0))
            .count(),
        rows,
        rejected,
        familiarity: rating(player.positions.get(&scenario.target.position), 0),
        feasibility: "not-evaluated",
        editor,
    })
}

#[derive(Debug, Serialize)]
pub struct AllocationChange {
    pub key: &'static str,
    pub before: u8,
    pub after: u8,
}
#[derive(Debug, Serialize)]
pub struct Allocation {
    pub scenario: Scenario,
    pub changes: Vec<AllocationChange>,
    pub used: u8,
    pub unused: u8,
}

pub fn allocate(
    player: &RcaPlayerInput,
    edition: Option<&str>,
    build: Option<&str>,
    scenario: &Scenario,
    points: u8,
) -> Option<Allocation> {
    if !(1..=MAX_POINTS).contains(&points) {
        return None;
    }
    let baseline = evaluate(player, edition, build, scenario, false)?;
    if !baseline.rejected.is_empty() {
        return None;
    }
    let mut rows: Vec<_> = baseline
        .rows
        .into_iter()
        .filter_map(|row| {
            if row.locked {
                return None;
            }
            let before = row.proposed?;
            Some((
                AllocationChange {
                    key: row.key,
                    before,
                    after: before,
                },
                row.weight,
            ))
        })
        .collect();
    let mut used = 0;
    while used < points {
        let next = rows
            .iter_mut()
            .filter(|(row, _)| row.after < scenario.benchmark)
            .max_by(|(a, aw), (b, bw)| {
                priority(a.after, scenario.benchmark, *aw)
                    .cmp(&priority(b.after, scenario.benchmark, *bw))
                    .then_with(|| b.key.cmp(a.key))
            });
        let Some((row, _)) = next else { break };
        row.after += 1;
        used += 1;
    }
    let changes: Vec<_> = rows
        .into_iter()
        .filter_map(|(row, _)| (row.before != row.after).then_some(row))
        .collect();
    let mut scenario = scenario.clone();
    for change in &changes {
        scenario
            .overrides
            .insert(change.key.to_owned(), change.after);
    }
    Some(Allocation {
        scenario,
        changes,
        used,
        unused: points - used,
    })
}
