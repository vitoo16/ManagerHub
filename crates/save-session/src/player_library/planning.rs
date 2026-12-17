//! Hypothetical planning on observed exports, not the decoded career.
use super::{
    LOCK, OpenRoster, Player, compare, lock_catalogue, matches_query, roster_query, text, valid_id,
};
use crate::{
    MAX_SHORTLIST, SessionError, SlotNeed,
    artifacts::CatalogueLock,
    recruitment::{SlotIdentity, evaluate_slot_candidate, rank_slot_candidates},
    squad::retain_top_candidate,
};
use managerhub_domain::{
    matchday::{Contingency, contingency_report, reserve_trial_plan},
    recruitment::{
        ClubScenario, Contribution, candidate_depth, club_scenario, contribution, slot_depth,
    },
    squad::{
        self, Candidate, Comparison, Formation, MAX_EXCLUSIONS, Optimizer, Plan, ReserveDepth,
        ReserveDepthBuilder, Solution, candidate, declared_positions, slots,
    },
};
use serde::Serialize;
use std::{collections::HashSet, path::Path};

#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "result", rename_all = "camelCase")]
pub enum RosterAnalysis {
    Contribution(Contribution),
    ClubTrial(ClubScenario),
}

fn solve<'a>(
    players: impl Iterator<Item = &'a Player>,
    formation: Formation,
    excluded: Option<&str>,
) -> Solution {
    let plan = Plan {
        formation,
        locked_slots: Default::default(),
        excluded_player_ids: excluded.into_iter().map(str::to_owned).collect(),
    };
    solve_plan(players, &plan)
}

fn solve_plan<'a>(players: impl Iterator<Item = &'a Player>, plan: &Plan) -> Solution {
    let mut optimizer = Optimizer::new(plan);
    for player in players {
        let positions = declared_positions(player.position.as_deref().unwrap_or_default());
        optimizer.add(player.id.clone(), &player.name, &positions, |key| {
            player.attributes.get(key).copied()
        });
    }
    optimizer.finish()
}

/// Both scenarios use the same observed export. No career or source-file writes.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedSquad {
    pub player_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub club: Option<String>,
    pub solutions: [Solution; 2],
    pub comparison: Comparison,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedReserves {
    pub club: Option<String>,
    pub active: crate::MatchdayPlanKey,
    pub formation: Formation,
    pub depth: Option<ReserveDepth>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedReserveTrial {
    pub club: Option<String>,
    pub active: crate::MatchdayPlanKey,
    pub formation: Formation,
    pub report: Option<Box<Contingency>>,
}

/// One requested trial bound to a single plan, scope and requested candidate.
pub struct ReserveTrialRequest<'a> {
    pub plan: &'a Plan,
    pub club: Option<&'a str>,
    pub active: crate::MatchdayPlanKey,
    pub slot_id: &'a str,
    pub reserve_id: &'a str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedSlotCandidate {
    #[serde(flatten)]
    pub candidate: Candidate,
    pub club: Option<String>,
    pub position: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedSquadCandidates {
    pub formation: Formation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub club: Option<String>,
    pub slot_id: String,
    pub query: String,
    pub total: usize,
    pub declared: usize,
    pub records: Vec<ImportedSlotCandidate>,
}

impl OpenRoster {
    fn scoped_players<'a>(
        &'a self,
        club: Option<&'a str>,
    ) -> impl Iterator<Item = &'a Player> + 'a {
        self.data
            .players
            .iter()
            .filter(move |p| club.is_none_or(|club| p.club.as_deref() == Some(club)))
    }
    fn validate_club_scope(&self, club: Option<&str>) -> Result<(), SessionError> {
        if let Some(club) = club
            && (!text(club, 4096) || self.scoped_players(Some(club)).next().is_none())
        {
            return Err(SessionError::InvalidQuery);
        }
        Ok(())
    }

    /// The same slot model as the optimizer. Include only players with enough
    /// observed role attributes; count declared-position matches separately.
    pub fn imported_squad_candidates(
        &self,
        root: &Path,
        expected: &str,
        formation: Formation,
        slot_id: &str,
        query: &str,
        club: Option<&str>,
    ) -> Result<ImportedSquadCandidates, SessionError> {
        let _catalogue = self.guard_planning(root, expected)?;
        self.validate_club_scope(club)?;
        let term = roster_query(query, 0)?;
        let slot = slots(formation)
            .iter()
            .find(|s| s.id == slot_id)
            .ok_or(SessionError::InvalidQuery)?;
        let mut result = ImportedSquadCandidates {
            formation,
            club: club.map(str::to_owned),
            slot_id: slot.id.clone(),
            query: query.to_owned(),
            total: 0,
            declared: 0,
            records: Vec::new(),
        };
        for p in self.scoped_players(club) {
            if !matches_query(p, &term)
                && !p
                    .position
                    .as_ref()
                    .is_some_and(|s| s.to_lowercase().contains(&term))
            {
                continue;
            }
            let positions = declared_positions(p.position.as_deref().unwrap_or_default());
            if !positions.contains(slot.position.as_str()) {
                continue;
            }
            result.declared += 1;
            let Some(c) = candidate(slot, p.id.clone(), &p.name, &positions, |key| {
                p.attributes.get(key).copied()
            }) else {
                continue;
            };
            result.total += 1;
            let choice = ImportedSlotCandidate {
                candidate: c,
                club: p.club.clone(),
                position: p.position.clone(),
            };
            retain_top_candidate(&mut result.records, choice, |r, choice| {
                let a = &r.candidate;
                let b = &choice.candidate;
                a.score > b.score
                    || (a.score == b.score && (&a.name, &a.player_id) <= (&b.name, &b.player_id))
            });
        }
        Ok(result)
    }

    pub fn imported_reserves(
        &self,
        root: &Path,
        expected: &str,
        plan: &Plan,
        club: Option<&str>,
        active: crate::MatchdayPlanKey,
    ) -> Result<ImportedReserves, SessionError> {
        let _catalogue = self.guard_planning(root, expected)?;
        self.validate_club_scope(club)?;
        self.validate_scoped_plans(std::slice::from_ref(plan), false, club)?;
        let baseline = solve_plan(self.scoped_players(club), plan);
        let depth = ReserveDepthBuilder::new(plan, &baseline).map(|mut depth| {
            for p in self.scoped_players(club) {
                let positions = declared_positions(p.position.as_deref().unwrap_or_default());
                depth.add(&p.id, &p.name, &positions, |key| {
                    p.attributes.get(key).copied()
                });
            }
            depth.finish()
        });
        Ok(ImportedReserves {
            club: club.map(str::to_owned),
            active,
            formation: plan.formation,
            depth,
        })
    }

    pub fn imported_reserve_trial(
        &self,
        root: &Path,
        expected: &str,
        request: ReserveTrialRequest<'_>,
    ) -> Result<ImportedReserveTrial, SessionError> {
        let _catalogue = self.guard_planning(root, expected)?;
        let ReserveTrialRequest {
            plan,
            club,
            active,
            slot_id,
            reserve_id,
        } = request;
        self.validate_club_scope(club)?;
        self.validate_scoped_plans(std::slice::from_ref(plan), false, club)?;
        if !valid_id(reserve_id) {
            return Err(SessionError::InvalidQuery);
        }
        let slot = slots(plan.formation)
            .iter()
            .find(|s| s.id == slot_id)
            .ok_or(SessionError::InvalidQuery)?;
        let reserve = self
            .scoped_players(club)
            .find(|p| p.id == reserve_id)
            .ok_or(SessionError::InvalidQuery)?;
        let baseline = solve_plan(self.scoped_players(club), plan);
        let report = if baseline.complete {
            let (alternate, starter) = reserve_trial_plan(plan, &baseline, slot_id, reserve_id)
                .ok_or(SessionError::InvalidQuery)?;
            let positions = declared_positions(reserve.position.as_deref().unwrap_or_default());
            if candidate(
                slot,
                reserve_id.to_owned(),
                &reserve.name,
                &positions,
                |key| reserve.attributes.get(key).copied(),
            )
            .is_none()
            {
                return Err(SessionError::InvalidQuery);
            }
            let solution = solve_plan(self.scoped_players(club), &alternate);
            Some(Box::new(contingency_report(
                plan,
                &baseline,
                &[starter],
                solution,
            )))
        } else {
            None
        };
        Ok(ImportedReserveTrial {
            club: club.map(str::to_owned),
            active,
            formation: plan.formation,
            report,
        })
    }

    pub fn evaluate_imported_squad(
        &self,
        roster_root: &Path,
        expected: &str,
        plans: &[Plan; 2],
        club: Option<&str>,
    ) -> Result<ImportedSquad, SessionError> {
        let _catalogue = self.guard_planning(roster_root, expected)?;
        self.solve_imported_squad(plans, club)
    }

    pub(super) fn solve_imported_squad(
        &self,
        plans: &[Plan; 2],
        club: Option<&str>,
    ) -> Result<ImportedSquad, SessionError> {
        self.validate_club_scope(club)?;
        let player_count = self.validate_scoped_plans(plans, false, club)?;
        let solutions = [
            solve_plan(self.scoped_players(club), &plans[0]),
            solve_plan(self.scoped_players(club), &plans[1]),
        ];
        let comparison = squad::compare(&solutions[0], &solutions[1]);
        Ok(ImportedSquad {
            player_count,
            club: club.map(str::to_owned),
            solutions,
            comparison,
        })
    }

    pub(super) fn guard_planning(
        &self,
        roster_root: &Path,
        expected: &str,
    ) -> Result<CatalogueLock, SessionError> {
        if expected != self.shortlist.token() {
            return Err(SessionError::StorageConflict);
        }
        let catalogue_lock = lock_catalogue(roster_root, LOCK)?;
        let catalogue = compare(roster_root, Some(expected))?;
        if !catalogue.pending.is_empty()
            || !catalogue
                .entries
                .iter()
                .any(|entry| entry.summary == self.summary)
        {
            return Err(SessionError::StaleSelection);
        }
        Ok(catalogue_lock)
    }

    pub(super) fn validate_imported_plans(
        &self,
        plans: &[Plan; 2],
        require_position: bool,
    ) -> Result<(), SessionError> {
        self.validate_scoped_plans(plans, require_position, None)
            .map(|_| ())
    }

    fn validate_scoped_plans(
        &self,
        plans: &[Plan],
        require_position: bool,
        club: Option<&str>,
    ) -> Result<usize, SessionError> {
        // Validate both scenarios before solving either. Only requested IDs
        // are indexed; never clone or maintain another decoded player store.
        let mut requested = HashSet::new();
        for plan in plans {
            let allowed = slots(plan.formation);
            if plan.locked_slots.len() > allowed.len()
                || plan.excluded_player_ids.len() > MAX_EXCLUSIONS
                || plan
                    .locked_slots
                    .keys()
                    .any(|id| !allowed.iter().any(|s| s.id == *id))
            {
                return Err(SessionError::InvalidQuery);
            }
            let mut used = HashSet::new();
            for id in plan.locked_slots.values().chain(&plan.excluded_player_ids) {
                if !valid_id(id) || !used.insert(id.as_str()) {
                    return Err(SessionError::InvalidQuery);
                }
                requested.insert(id.as_str());
            }
        }
        let mut player_count = 0;
        for player in self.scoped_players(club) {
            requested.remove(player.id.as_str());
            player_count += 1;
        }
        if !requested.is_empty() {
            return Err(SessionError::InvalidQuery);
        }
        if require_position {
            // Match the browser record codec: a pin must reference an observed
            // position, although insufficient attribute coverage is still saveable.
            for plan in plans {
                for (slot_id, id) in &plan.locked_slots {
                    let slot = slots(plan.formation)
                        .iter()
                        .find(|s| &s.id == slot_id)
                        .ok_or(SessionError::InvalidQuery)?;
                    let player = self
                        .scoped_players(club)
                        .find(|p| &p.id == id)
                        .ok_or(SessionError::InvalidQuery)?;
                    if !declared_positions(player.position.as_deref().unwrap_or_default())
                        .contains(slot.position.as_str())
                    {
                        return Err(SessionError::InvalidQuery);
                    }
                }
            }
        }
        Ok(player_count)
    }
}

impl OpenRoster {
    /// Explicit same-export sensitivity. Both solves reuse the existing roster by
    /// reference and run sequentially; there is no second decoded player store.
    /// Club membership is the exact observed string, never a native club UID.
    pub fn analyze_planning(
        &self,
        candidate: &str,
        formation: Formation,
        observed_club: Option<&str>,
    ) -> Result<RosterAnalysis, SessionError> {
        if !valid_id(candidate) || observed_club.is_some_and(|club| !text(club, 4096)) {
            return Err(SessionError::InvalidQuery);
        }
        let players = &self.data.players;
        let player = players.iter().find(|p| p.id == candidate);
        let Some(club) = observed_club else {
            let solutions = player.map(|_| {
                let baseline = solve(players.iter(), formation, None);
                let without = solve(players.iter(), formation, Some(candidate));
                (baseline, without)
            });
            return Ok(RosterAnalysis::Contribution(contribution(
                formation, candidate, solutions,
            )));
        };
        let club_players = || players.iter().filter(|p| p.club.as_deref() == Some(club));
        let count = club_players().count();
        let status = match player {
            None => "candidate-not-found",
            Some(_) if count == 0 => "club-not-found",
            Some(p) if p.club.is_none() => "candidate-club-unknown",
            Some(p) if p.club.as_deref() == Some(club) => "already-in-club",
            Some(p) => {
                let before = solve(club_players(), formation, None);
                let after = solve(club_players().chain(std::iter::once(p)), formation, None);
                return Ok(RosterAnalysis::ClubTrial(club_scenario(
                    count,
                    candidate,
                    "incomplete-xi",
                    Some((before, after)),
                )));
            }
        };
        Ok(RosterAnalysis::ClubTrial(club_scenario(
            count, candidate, status, None,
        )))
    }
}

impl OpenRoster {
    /// Source-scoped candidate and replacement sensitivity. The shortlist action
    /// owns the validated selection and catalogue guard; no career data is involved.
    pub(super) fn analyze_slot_need(
        &self,
        ids: &[String],
        club: &str,
        formation: Formation,
        slot_id: &str,
        trial_id: Option<&str>,
    ) -> Result<SlotNeed<Option<String>>, SessionError> {
        let slot = slots(formation)
            .iter()
            .find(|s| s.id == slot_id)
            .ok_or(SessionError::InvalidQuery)?;
        if !text(club, 4096)
            || ids.len() > MAX_SHORTLIST
            || trial_id.is_some_and(|id| !ids.iter().any(|candidate| candidate == id))
        {
            return Err(SessionError::InvalidQuery);
        }
        let players = &self.data.players;
        let club_players = || players.iter().filter(|p| p.club.as_deref() == Some(club));
        let count = club_players().count();
        let baseline = (count != 0).then(|| solve(club_players(), formation, None));
        let incumbent = baseline
            .as_ref()
            .filter(|s| s.complete)
            .and_then(|s| s.lineup.iter().find(|a| a.slot.id == slot.id))
            .cloned();
        let mut candidates = Vec::with_capacity(ids.len());
        for id in ids {
            let p = players
                .iter()
                .find(|p| &p.id == id)
                .ok_or(SessionError::InvalidQuery)?;
            let membership = if count == 0 {
                "club-not-found"
            } else if p.club.is_none() {
                "candidate-club-unknown"
            } else if p.club.as_deref() == Some(club) {
                "already-in-club"
            } else {
                "eligible"
            };
            candidates.push(evaluate_slot_candidate(
                SlotIdentity {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    club: p.club.clone(),
                    position: p.position.clone(),
                },
                membership,
                |position| position.as_deref().unwrap_or_default(),
                slot,
                incumbent.as_ref(),
                |key| p.attributes.get(key).copied(),
            ));
        }
        rank_slot_candidates(&mut candidates);
        let mut internal_depth = None;
        let mut candidate_depth_trial = None;
        if let Some((baseline, incumbent)) = baseline.as_ref().zip(incumbent.as_ref()) {
            let without = solve(club_players(), formation, Some(&incumbent.player_id));
            if let Some(id) = trial_id.filter(|id| {
                candidates
                    .iter()
                    .any(|c| c.candidate_id == *id && c.status == "eligible")
            }) {
                let candidate = players
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or(SessionError::InvalidQuery)?;
                let with = solve(
                    club_players().chain(std::iter::once(candidate)),
                    formation,
                    Some(&incumbent.player_id),
                );
                candidate_depth_trial = Some(candidate_depth(&without, with, id.to_owned()));
            }
            internal_depth = Some(slot_depth(baseline, without, slot_id));
        }
        Ok(SlotNeed {
            slot,
            club_player_count: count,
            baseline,
            incumbent,
            internal_depth,
            candidate_depth_trial,
            candidates,
        })
    }
}
