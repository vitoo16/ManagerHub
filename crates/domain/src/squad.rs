//! Whole-XI constrained assignment using the same edition-specific role catalogue.
use crate::{
    opposition::{PRIORITY_BONUS_MAX, Priority, ValidatedPriority, validate_priority},
    roles::{RoleFit, baseline_role_fit},
};
mod depth;
pub use depth::{ReserveDepth, ReserveDepthBuilder};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Formation {
    #[serde(rename = "4-3-3")]
    FourThreeThree,
    #[serde(rename = "4-2-3-1")]
    FourTwoThreeOne,
}

const XI: usize = 11;
pub const MAX_EXCLUSIONS: usize = 20_000;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    pub id: String,
    label: String,
    pub position: String,
    pub role_id: String,
    pub(crate) row: i8,
    pub(crate) column: u8,
}

impl Slot {
    pub fn label(&self) -> &str {
        &self.label
    }
}

pub fn slots(formation: Formation) -> &'static [Slot; XI] {
    static FORMATIONS: OnceLock<BTreeMap<Formation, [Slot; XI]>> = OnceLock::new();
    &FORMATIONS.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../packages/domain/src/squad-formations.json"
        ))
        .expect("Embedded formation catalogue must be valid")
    })[&formation]
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Plan {
    pub formation: Formation,
    pub locked_slots: BTreeMap<String, String>,
    pub excluded_player_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    pub slot: &'static Slot,
    pub player_id: String,
    pub name: String,
    pub role_score: u8,
    pub coverage: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    slot: &'static Slot,
    eligible_candidates: usize,
    scored_candidates: usize,
}

impl Coverage {
    pub fn slot(&self) -> &Slot {
        self.slot
    }
    pub fn eligible_candidates(&self) -> usize {
        self.eligible_candidates
    }
    pub fn scored_candidates(&self) -> usize {
        self.scored_candidates
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Solution {
    pub formation: Formation,
    pub complete: bool,
    pub lineup: Vec<Assignment>,
    pub diagnostics: Vec<Coverage>,
    pub average_role_score: Option<f64>,
    pub reason: Option<String>,
    model: &'static str,
}

/// Complete XI from the canonical formation, with no duplicate identity or slot.
pub(crate) fn complete_unique_xi(solution: &Solution) -> bool {
    solution.complete
        && solution.lineup.len() == XI
        && solution
            .lineup
            .iter()
            .map(|a| &a.player_id)
            .collect::<BTreeSet<_>>()
            .len()
            == XI
        && solution.lineup.iter().all(|a| !a.player_id.is_empty())
        && slots(solution.formation).iter().all(|slot| {
            solution
                .lineup
                .iter()
                .any(|row| std::ptr::eq(row.slot, slot))
        })
}

/// Validated explicit rest scenario. Existing target pins are never removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationBlocked {
    IncompleteSource,
    InvalidSelection,
    ConflictingPins,
    ExclusionLimit,
}

/// Only the newly selected exclusions; target formation and constraints stay
/// unchanged. A rest choice is an instruction, not measured player readiness.
pub fn rotation_selected_exclusions<'a>(
    source: &'a Solution,
    target: &Plan,
    selected_ids: &[String],
) -> Result<Vec<&'a Assignment>, RotationBlocked> {
    if !complete_unique_xi(source) {
        return Err(RotationBlocked::IncompleteSource);
    }
    if selected_ids.is_empty() || selected_ids.len() > XI {
        return Err(RotationBlocked::InvalidSelection);
    }
    let selected: BTreeSet<_> = selected_ids.iter().map(String::as_str).collect();
    if selected.len() != selected_ids.len()
        || selected
            .iter()
            .any(|id| !source.lineup.iter().any(|row| row.player_id == *id))
    {
        return Err(RotationBlocked::InvalidSelection);
    }
    let mut added = Vec::with_capacity(selected.len());
    for a in source
        .lineup
        .iter()
        .filter(|a| selected.contains(a.player_id.as_str()))
    {
        if target.locked_slots.values().any(|id| id == &a.player_id) {
            return Err(RotationBlocked::ConflictingPins);
        }
        if !target.excluded_player_ids.contains(&a.player_id) {
            added.push(a);
        }
    }
    if target.excluded_player_ids.len().saturating_add(added.len()) > MAX_EXCLUSIONS {
        return Err(RotationBlocked::ExclusionLimit);
    }
    Ok(added)
}

/// Full-XI rest remains a convenience action using the same selected-rest rule.
pub fn rotation_exclusions<'a>(
    source: &'a Solution,
    target: &Plan,
) -> Result<Vec<&'a Assignment>, RotationBlocked> {
    let ids: Vec<_> = source
        .lineup
        .iter()
        .take(XI)
        .map(|row| row.player_id.clone())
        .collect();
    rotation_selected_exclusions(source, target, &ids)
}

#[derive(Debug)]
pub struct RotationUsage<'a> {
    pub two_starts: Vec<&'a Assignment>,
    pub only_a: usize,
    pub only_b: usize,
    pub distinct: usize,
}

/// Identity overlap of two hypothetical XIs, even with different formations.
/// These are planned starts, not actual appearances, minutes or fitness.
pub fn rotation_usage<'a>(a: &'a Solution, b: &Solution) -> Option<RotationUsage<'a>> {
    if !complete_unique_xi(a) || !complete_unique_xi(b) {
        return None;
    }
    let two_starts: Vec<_> = a
        .lineup
        .iter()
        .filter(|row| {
            b.lineup
                .iter()
                .any(|other| other.player_id == row.player_id)
        })
        .collect();
    let only_a = XI - two_starts.len();
    Some(RotationUsage {
        two_starts,
        only_a,
        only_b: only_a,
        distinct: XI + only_a,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub player_id: String,
    pub name: String,
    pub score: u8,
    pub coverage: f64,
}

/// Parse exactly the visible notation accepted by the browser optimizer.
pub fn declared_positions(raw: &str) -> BTreeSet<&'static str> {
    const DIRECT: [&str; 10] = ["GK", "LB", "RB", "CB", "CM", "DM", "AM", "LW", "RW", "ST"];
    let text = raw.to_uppercase();
    let mut positions = BTreeSet::new();
    for token in text.split([',', ';']).map(str::trim) {
        let group = token
            .split_once('(')
            .and_then(|(group, sides)| {
                let sides = sides.strip_suffix(')')?;
                (!sides.is_empty() && sides.bytes().all(|b| matches!(b, b'L' | b'C' | b'R')))
                    .then_some((group.trim_end(), sides))
            })
            .or_else(|| {
                matches!(token, "GK" | "ST" | "DM" | "AM" | "M" | "D" | "WB").then_some((token, ""))
            });
        if let Some((group, sides)) = group {
            if matches!(group, "GK" | "ST" | "DM") {
                positions.extend(DIRECT.iter().copied().filter(|s| *s == group));
            }
            for (g, side, pos) in [
                ("AM", 'C', "AM"),
                ("AM", 'L', "LW"),
                ("AM", 'R', "RW"),
                ("M", 'C', "CM"),
                ("M", 'L', "LW"),
                ("M", 'R', "RW"),
                ("D", 'L', "LB"),
                ("D", 'R', "RB"),
                ("D", 'C', "CB"),
                ("WB", 'L', "LB"),
                ("WB", 'R', "RB"),
            ] {
                if group == g && sides.contains(side) {
                    positions.insert(pos);
                }
            }
        } else {
            for symbol in token.split('/').map(str::trim) {
                positions.extend(DIRECT.iter().copied().filter(|s| *s == symbol));
            }
        }
    }
    positions
}

pub fn candidate(
    slot: &Slot,
    id: String,
    name: &str,
    positions: &BTreeSet<&str>,
    value: impl Fn(&str) -> Option<u8>,
) -> Option<Candidate> {
    if !positions.contains(slot.position.as_str()) {
        return None;
    }
    let fit = baseline_role_fit("FM2013", &slot.role_id, value)?;
    Some(Candidate {
        player_id: id,
        name: name.to_owned(),
        score: fit.score?,
        coverage: fit.coverage,
    })
}

struct Row {
    id: String,
    name: String,
    scores: [u8; XI],
    coverage: [f64; XI],
    priority_value: Option<u8>,
}

const UNKNOWN: u8 = u8::MAX;

/// Only transient role-score rows are retained, never player attributes or a second roster.
/// Retain all scored columns to preserve the existing rectangular Hungarian tie behavior.
pub struct Optimizer<'a> {
    plan: &'a Plan,
    priority: Option<ValidatedPriority>,
    excluded: BTreeSet<&'a str>,
    rows: Vec<Row>,
    pins_present: BTreeMap<String, String>,
    diagnostics: Vec<Coverage>,
    pub total: usize,
    pub unknown_positions: usize,
}

impl<'a> Optimizer<'a> {
    pub fn new(plan: &'a Plan) -> Self {
        Self {
            plan,
            priority: None,
            excluded: plan
                .excluded_player_ids
                .iter()
                .map(String::as_str)
                .collect(),
            rows: Vec::new(),
            pins_present: BTreeMap::new(),
            diagnostics: slots(plan.formation)
                .iter()
                .map(|slot| Coverage {
                    slot,
                    eligible_candidates: 0,
                    scored_candidates: 0,
                })
                .collect(),
            total: 0,
            unknown_positions: 0,
        }
    }

    /// Opt-in lane objective: sum ordinary role fit plus up to 20 bonus points
    /// per targeted slot, proportional to the selected known 1–20 attribute.
    /// The published role score remains unmodified. Missing priority evidence
    /// makes that edge unavailable, not a zero bonus.
    pub fn with_priority(plan: &'a Plan, priority: &Priority) -> Option<Self> {
        let mut optimizer = Self::new(plan);
        optimizer.priority = Some(validate_priority(plan.formation, priority)?);
        Some(optimizer)
    }

    /// The authoritative index supplies each unique source identity exactly once.
    pub fn add(
        &mut self,
        id: String,
        name: &str,
        positions: &BTreeSet<&str>,
        value: impl Fn(&str) -> Option<u8>,
    ) {
        self.total += 1;
        self.unknown_positions += usize::from(positions.is_empty());
        if self.excluded.contains(id.as_str()) {
            return;
        }
        if self.plan.locked_slots.values().any(|p| p == &id) {
            self.pins_present.insert(id.clone(), name.to_owned());
        }
        let formation = slots(self.plan.formation);
        let priority_value = self
            .priority
            .and_then(|p| value(p.key))
            .filter(|v| (1..=20).contains(v));
        let mut fits: [Option<RoleFit>; XI] = [None; XI];
        for (i, slot) in formation.iter().enumerate() {
            if !positions.contains(slot.position.as_str()) {
                continue;
            }
            self.diagnostics[i].eligible_candidates += 1;
            if self
                .priority
                .is_some_and(|p| p.slots.contains(&slot.id.as_str()))
                && priority_value.is_none()
            {
                continue;
            }
            let prior = (0..i).find_map(|j| {
                (formation[j].role_id == slot.role_id)
                    .then_some(fits[j])
                    .flatten()
            });
            let Some(fit) = prior.or_else(|| baseline_role_fit("FM2013", &slot.role_id, &value))
            else {
                continue;
            };
            self.diagnostics[i].scored_candidates += usize::from(fit.score.is_some());
            fits[i] = Some(fit);
        }
        if fits.iter().flatten().any(|fit| fit.score.is_some()) {
            self.rows.push(Row {
                id,
                name: name.to_owned(),
                scores: fits.map(|fit| fit.and_then(|f| f.score).unwrap_or(UNKNOWN)),
                coverage: fits.map(|fit| fit.map_or(0.0, |f| f.coverage)),
                priority_value,
            });
        }
    }

    pub fn finish(mut self) -> Solution {
        self.rows.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        let formation = self.plan.formation;
        let slots = slots(formation);
        let base = Solution {
            formation,
            complete: false,
            lineup: vec![],
            diagnostics: self.diagnostics,
            average_role_score: None,
            reason: None,
            model: "role-fit-heuristic-v1",
        };
        let failed = |base: Solution, reason| Solution {
            reason: Some(reason),
            ..base
        };
        let mut pinned = BTreeMap::<&str, &str>::new();
        // Validate instructions before matching; never silently clear a pin.
        for (slot, id) in &self.plan.locked_slots {
            let Some(index) = slots.iter().position(|s| s.id == *slot) else {
                return failed(
                    base,
                    format!(
                        "Pinned slot {slot} does not exist in the selected formation. Remove the stale pin."
                    ),
                );
            };
            if id.is_empty() {
                return failed(
                    base,
                    format!(
                        "An empty locked player ID was supplied for {slot}. Clear the pin instead."
                    ),
                );
            }
            if self.excluded.contains(id.as_str()) {
                return failed(
                    base,
                    format!(
                        "Player {id} is both excluded and pinned to {slot}. Resolve the conflict."
                    ),
                );
            }
            if let Some(earlier) = pinned.insert(id, slot) {
                return failed(
                    base,
                    format!(
                        "Player {id} was pinned twice ({earlier} and {slot}). A player can occupy only one slot."
                    ),
                );
            }
            let Some(name) = self.pins_present.get(id) else {
                return failed(
                    base,
                    format!(
                        "Pinned player {id} is not present in the current export. Re-select a player."
                    ),
                );
            };
            if self
                .rows
                .binary_search_by(|r| r.id.cmp(id))
                .ok()
                .is_none_or(|j| self.rows[j].scores[index] == UNKNOWN)
            {
                if self
                    .priority
                    .is_some_and(|p| p.slots.contains(&slot.as_str()))
                {
                    return failed(
                        base,
                        format!(
                            "Pinned player {name} lacks position, role or selected priority attribute evidence for {slot}."
                        ),
                    );
                }
                return failed(
                    base,
                    format!(
                        "Pinned player {name} is not eligible for {slot} or lacks at least 65% of its required role attributes."
                    ),
                );
            }
        }
        const UNMATCHED: &str = "No complete 11-player assignment exists using declared positions and at least 65% of role attributes. Inspect slot coverage; missing/unknown values are not imputed.";
        if self.rows.len() < XI || base.diagnostics.iter().any(|d| d.scored_candidates == 0) {
            return failed(base, UNMATCHED.to_owned());
        }
        let cost = |i: usize, j: usize| {
            let row = &self.rows[j];
            let slot = &slots[i];
            if self
                .plan
                .locked_slots
                .get(&slot.id)
                .is_some_and(|p| p != &row.id)
                || pinned.get(row.id.as_str()).is_some_and(|p| *p != slot.id)
            {
                return BLOCKED;
            }
            if row.scores[i] == UNKNOWN {
                BLOCKED
            } else if let Some(priority) = self.priority {
                // Exact integer scale (19) preserves the baseline role sum.
                // Bonus max 20 on target slots only, never part of role_score.
                let bonus_max = i32::from(PRIORITY_BONUS_MAX);
                let bonus = if priority.slots.contains(&slot.id.as_str()) {
                    let Some(value) = row.priority_value else {
                        return BLOCKED;
                    };
                    bonus_max * (i32::from(value) - 1)
                } else {
                    0
                };
                (100 + bonus_max) * 19 - 19 * i32::from(row.scores[i]) - bonus
            } else {
                100 - i32::from(row.scores[i])
            }
        };
        let Some(matches) = match_slots(self.rows.len(), cost) else {
            return failed(
                base,
                if pinned.is_empty() {
                    UNMATCHED.to_owned()
                } else {
                    "No complete XI satisfies every pinned player, exclusion, position and data requirement. Change your pins or exclusions.".to_owned()
                },
            );
        };
        let lineup: Vec<_> = matches
            .into_iter()
            .enumerate()
            .map(|(i, j)| {
                let row = &self.rows[j];
                Assignment {
                    slot: &slots[i],
                    player_id: row.id.clone(),
                    name: row.name.clone(),
                    role_score: row.scores[i],
                    coverage: row.coverage[i],
                }
            })
            .collect();
        let average = (lineup.iter().map(|a| f64::from(a.role_score)).sum::<f64>() / XI as f64
            * 10.0)
            .round()
            / 10.0;
        Solution {
            complete: true,
            average_role_score: Some(average),
            lineup,
            ..base
        }
    }
}

const BLOCKED: i32 = 1_000_000;

/// Rectangular Hungarian minimum-cost assignment; stable lexical candidate order,
/// integer costs and O(columns) work arrays. Ineligible edges are never returned.
fn match_slots(m: usize, cost: impl Fn(usize, usize) -> i32) -> Option<[usize; XI]> {
    if m < XI {
        return None;
    }
    let mut u = [0; XI + 1];
    let mut v = vec![0; m + 1];
    let mut p = vec![0; m + 1];
    let mut way = vec![0; m + 1];
    let mut minv = vec![0; m + 1];
    let mut used = vec![false; m + 1];
    for i in 1..=XI {
        p[0] = i;
        let mut j0 = 0;
        minv.fill(i32::MAX);
        used.fill(false);
        loop {
            used[j0] = true;
            let i0 = p[j0];
            let mut delta = i32::MAX;
            let mut j1 = 0;
            for j in 1..=m {
                if used[j] {
                    continue;
                }
                let current = cost(i0 - 1, j - 1) - u[i0] - v[j];
                if current < minv[j] {
                    minv[j] = current;
                    way[j] = j0;
                }
                if minv[j] < delta {
                    delta = minv[j];
                    j1 = j;
                }
            }
            if j1 == 0 {
                return None;
            }
            for j in 0..=m {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    minv[j] -= delta;
                }
            }
            j0 = j1;
            if p[j0] == 0 {
                break;
            }
        }
        loop {
            let j1 = way[j0];
            p[j0] = p[j1];
            j0 = j1;
            if j0 == 0 {
                break;
            }
        }
    }
    let mut selected = [usize::MAX; XI];
    for (j, &row) in p.iter().enumerate().skip(1) {
        if row > 0 {
            selected[row - 1] = j - 1;
        }
    }
    selected
        .iter()
        .enumerate()
        .all(|(i, &j)| j < m && cost(i, j) < BLOCKED)
        .then_some(selected)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    comparable: bool,
    pub changed_slots: Option<usize>,
    pub changed_players: Option<usize>,
    pub role_fit_delta: Option<f64>,
    explanation: &'static str,
}

/// Compare like-for-like role demands only; different formations are not equivalent.
pub fn compare(a: &Solution, b: &Solution) -> Comparison {
    let unavailable = |explanation| Comparison {
        comparable: false,
        changed_slots: None,
        changed_players: None,
        role_fit_delta: None,
        explanation,
    };
    if !a.complete || !b.complete {
        return unavailable(
            "A complete eleven is required in both scenarios before comparing their effectiveness.",
        );
    }
    if a.formation != b.formation {
        return unavailable(
            "These formations have different tactical roles. Compare their player selections and coverage separately; role-fit averages are not like-for-like.",
        );
    }
    let changed_slots = b
        .lineup
        .iter()
        .filter(|item| {
            !a.lineup
                .iter()
                .any(|left| left.slot.id == item.slot.id && left.player_id == item.player_id)
        })
        .count();
    let changed_players = b
        .lineup
        .iter()
        .filter(|item| !a.lineup.iter().any(|left| left.player_id == item.player_id))
        .count();
    let delta = (b.average_role_score.unwrap_or_default()
        - a.average_role_score.unwrap_or_default())
        * 10.0;
    Comparison {
        comparable: true,
        changed_slots: Some(changed_slots),
        changed_players: Some(changed_players),
        role_fit_delta: Some(delta.round() / 10.0),
        explanation: "Same formation, identical heuristic and source export. Changes reflect attribute-fit only, not expected match performance.",
    }
}
