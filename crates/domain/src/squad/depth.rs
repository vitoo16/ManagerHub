//! Observed reserve options for a complete XI. Never estimates availability.
use super::{Assignment, Candidate, Plan, Slot, Solution, XI, candidate, slots};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub const DISPLAY_RESERVES: usize = 3;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReserveSlot {
    pub starter: Assignment,
    pub eligible: usize,
    pub scored: usize,
    pub candidates: Vec<Candidate>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReserveDepth {
    pub rows: Vec<ReserveSlot>,
    pub distinct_eligible: usize,
    pub distinct_scored: usize,
    pub covered_slots: usize,
    pub simultaneous_slots: usize,
}

/// Retain only the top XI distinct options per slot. For maximum cardinality
/// this is exact: a solution using a discarded edge can replace it with one
/// of the XI retained players, because no more than XI-1 other slots are filled.
/// The top DISPLAY_RESERVES options are exposed, not a registered match bench.
pub struct ReserveDepthBuilder<'a> {
    excluded: BTreeSet<&'a str>,
    rows: Vec<ReserveSlot>,
    distinct_eligible: usize,
    distinct_scored: usize,
}

impl<'a> ReserveDepthBuilder<'a> {
    pub fn new(plan: &'a Plan, baseline: &'a Solution) -> Option<Self> {
        if !baseline.complete || baseline.formation != plan.formation || baseline.lineup.len() != XI
        {
            return None;
        }
        let mut excluded: BTreeSet<_> = plan
            .excluded_player_ids
            .iter()
            .map(String::as_str)
            .collect();
        let mut rows = Vec::with_capacity(XI);
        for slot in slots(plan.formation) {
            let starter = baseline.lineup.iter().find(|row| row.slot.id == slot.id)?;
            if !excluded.insert(starter.player_id.as_str())
                || plan
                    .locked_slots
                    .get(&slot.id)
                    .is_some_and(|id| id != &starter.player_id)
            {
                return None;
            }
            rows.push(ReserveSlot {
                starter: starter.clone(),
                eligible: 0,
                scored: 0,
                candidates: Vec::with_capacity(XI),
            });
        }
        Some(Self {
            excluded,
            rows,
            distinct_eligible: 0,
            distinct_scored: 0,
        })
    }

    /// The authoritative roster provides each identity once (same contract as Optimizer::add).
    pub fn add(
        &mut self,
        id: &str,
        name: &str,
        positions: &BTreeSet<&str>,
        value: impl Fn(&str) -> Option<u8>,
    ) {
        if self.excluded.contains(id) {
            return;
        }
        let mut any_eligible = false;
        let mut any_scored = false;
        for row in &mut self.rows {
            let slot: &Slot = row.starter.slot;
            if !positions.contains(slot.position.as_str()) {
                continue;
            }
            row.eligible += 1;
            any_eligible = true;
            let Some(choice) = candidate(slot, id.to_owned(), name, positions, &value) else {
                continue;
            };
            row.scored += 1;
            any_scored = true;
            let at = row.candidates.partition_point(|r| {
                r.score > choice.score
                    || (r.score == choice.score
                        && (&r.name, &r.player_id) <= (&choice.name, &choice.player_id))
            });
            if at < XI {
                if row.candidates.len() == XI {
                    row.candidates.pop();
                }
                row.candidates.insert(at, choice);
            }
        }
        self.distinct_eligible += usize::from(any_eligible);
        self.distinct_scored += usize::from(any_scored);
    }

    pub fn finish(mut self) -> ReserveDepth {
        // Maximum bipartite matching on the bounded graph. Independent slot
        // options may overlap; only this count is a simultaneous cover claim.
        fn augment<'a>(
            slot: usize,
            rows: &'a [ReserveSlot],
            used: &mut BTreeSet<&'a str>,
            owners: &mut BTreeMap<&'a str, usize>,
        ) -> bool {
            for choice in &rows[slot].candidates {
                let id = choice.player_id.as_str();
                if !used.insert(id) {
                    continue;
                }
                if owners
                    .get(id)
                    .copied()
                    .is_none_or(|owner| augment(owner, rows, used, owners))
                {
                    owners.insert(id, slot);
                    return true;
                }
            }
            false
        }
        let mut owners = BTreeMap::new();
        for index in 0..self.rows.len() {
            augment(index, &self.rows, &mut BTreeSet::new(), &mut owners);
        }
        let simultaneous_slots = owners.len();
        let covered_slots = self.rows.iter().filter(|r| r.scored > 0).count();
        for row in &mut self.rows {
            row.candidates.truncate(DISPLAY_RESERVES);
        }
        ReserveDepth {
            rows: self.rows,
            distinct_eligible: self.distinct_eligible,
            distinct_scored: self.distinct_scored,
            covered_slots,
            simultaneous_slots,
        }
    }
}
