//! Live Club youth pipeline, Best XI optimizer, and set-piece specialist reducers.
use super::super::*;
use managerhub_domain::{
    set_piece,
    squad::{Formation, Optimizer, Plan, Solution},
};
use managerhub_fm_live::{
    ObservationMode, PlayerBatchCoverage, PlayerBatchFailure, PlayerFields, RosterObservation,
};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::ui::live) struct ClubYouthEntry {
    pub(in crate::ui::live) uid: u32,
    pub(in crate::ui::live) name: String,
    pub(in crate::ui::live) age: u32,
    pub(in crate::ui::live) ca: Option<u16>,
    pub(in crate::ui::live) pa: Option<u16>,
    pub(in crate::ui::live) remaining: Option<i32>,
    pub(in crate::ui::live) advisory_rca: Option<u16>,
}

#[derive(Default)]
pub(super) struct ClubYouthSummary {
    pub(super) age_unavailable: usize,
    pub(super) evidence_unavailable: usize,
    pub(super) eligible: usize,
    pub(super) leaders: Vec<ClubYouthEntry>,
}

impl ClubYouthSummary {
    pub(super) fn add(
        &mut self,
        roster: &RosterObservation,
        p: &CandidatePlayer,
        as_of: NaiveDate,
        build: &str,
    ) {
        let Some(age) = p
            .editor_values()
            .and_then(|editor| editor.calendar_age(as_of))
        else {
            self.age_unavailable += 1;
            return;
        };
        if age > 21 {
            return;
        }
        self.eligible += 1;
        let snap = analysis::inspect_live_ability(roster, p, build);
        let entry = ClubYouthEntry {
            uid: p.uid(),
            name: p.name().to_owned(),
            age,
            ca: snap.as_ref().and_then(|s| s.ca),
            pa: snap.as_ref().and_then(|s| s.pa),
            remaining: snap.as_ref().and_then(|s| s.remaining_potential),
            advisory_rca: snap.as_ref().and_then(|s| s.advisory_rca),
        };
        self.evidence_unavailable +=
            usize::from(entry.ca.is_none() || entry.pa.is_none() || entry.advisory_rca.is_none());
        self.leaders.push(entry);
        self.leaders.sort_by(|a, b| {
            b.pa.cmp(&a.pa)
                .then_with(|| b.ca.cmp(&a.ca))
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.uid.cmp(&b.uid))
        });
        self.leaders.truncate(10);
    }
}

#[cfg(test)]
pub(super) fn club_youth_cohort(
    roster: &RosterObservation,
    club: &ObservedClub,
    as_of: NaiveDate,
    build: &str,
) -> Option<Vec<ClubYouthEntry>> {
    if roster.mode() != ObservationMode::EditorPreview {
        return None;
    }
    let mut youth = ClubYouthSummary::default();
    for player in club
        .player_uids()
        .iter()
        .filter_map(|&uid| roster.player(uid))
    {
        youth.add(roster, player, as_of, build);
    }
    Some(youth.leaders)
}

pub(in crate::ui::live) struct ClubSquadSummary {
    pub(super) direct_team_links: usize,
    pub(super) contract_only_links: usize,
    pub(super) unavailable_players: usize,
    pub(super) solution: Solution,
    pub(super) youth: ClubYouthSummary,
    pub(super) set_pieces: Vec<SetPieceRoutineSummary>,
}

pub(super) struct ClubSquadInput<'a> {
    optimizer: Optimizer<'a>,
    pub(super) direct_team_links: usize,
    pub(super) contract_only_links: usize,
    unavailable_players: usize,
    pub(super) youth: ClubYouthSummary,
}

impl<'a> ClubSquadInput<'a> {
    pub(super) fn new(plan: &'a Plan) -> Self {
        Self {
            optimizer: Optimizer::new(plan),
            direct_team_links: 0,
            contract_only_links: 0,
            unavailable_players: 0,
            youth: ClubYouthSummary::default(),
        }
    }

    pub(super) fn add(&mut self, roster: &RosterObservation, p: &CandidatePlayer) {
        if let Some(link) = p.club() {
            match link.relation() {
                ClubRelation::PlayerTeam => self.direct_team_links += 1,
                ClubRelation::FirstContractTeam => self.contract_only_links += 1,
            }
        }
        let Some((ratings, familiarity)) = roster.ratings_for(p).zip(roster.familiarity_for(p))
        else {
            self.unavailable_players += 1;
            return;
        };
        let attrs: BTreeMap<&str, u8> = ratings
            .filter(|(_, value)| (1..=20).contains(value))
            .map(|(d, v)| (d.key(), v))
            .collect();
        let mut has_familiarity = false;
        let positions: BTreeSet<&str> = familiarity
            .inspect(|(_, value)| has_familiarity |= (1..=20).contains(value))
            .filter(|(_, v)| *v >= 15)
            .filter_map(|(d, _)| native_pos_to_exact_squad_slot(d.native_code()))
            .collect();
        if attrs.is_empty() || !has_familiarity {
            self.unavailable_players += 1;
        }
        self.optimizer
            .add(p.uid().to_string(), p.name(), &positions, |k| {
                attrs.get(k).copied()
            });
    }

    pub(super) fn finish(self) -> ClubSquadSummary {
        ClubSquadSummary {
            direct_team_links: self.direct_team_links,
            contract_only_links: self.contract_only_links,
            unavailable_players: self.unavailable_players,
            solution: self.optimizer.finish(),
            youth: self.youth,
            set_pieces: Vec::new(),
        }
    }
}

/// Exact FM2013 position code aliases matching `squad-formations.json` slot codes.
/// Adjacent positions (`WBL`/`WBR`/`SW`/`ML`/`MR`) are NOT silently assumed equivalent to
/// `LB`/`RB`/`CB`/`LW`/`RW` because FM2013 stores distinct familiarity ratings for them.
pub(in crate::ui::live) fn native_pos_to_exact_squad_slot(
    native_code: &str,
) -> Option<&'static str> {
    match native_code {
        "GK" => Some("GK"),
        "DL" => Some("LB"),
        "DC" => Some("CB"),
        "DR" => Some("RB"),
        "DM" => Some("DM"),
        "MC" => Some("CM"),
        "AML" => Some("LW"),
        "AMC" => Some("AM"),
        "AMR" => Some("RW"),
        "ST" => Some("ST"),
        _ => None,
    }
}

pub(super) fn plan_for(formation: Formation) -> Plan {
    Plan {
        formation,
        locked_slots: BTreeMap::new(),
        excluded_player_ids: Vec::new(),
    }
}

#[cfg(test)]
pub(super) fn club_best_xi(
    roster: &RosterObservation,
    club: &ObservedClub,
    formation: Formation,
) -> Option<ClubSquadSummary> {
    if roster.mode() != ObservationMode::EditorPreview {
        return None;
    }
    let plan = plan_for(formation);
    let mut input = ClubSquadInput::new(&plan);
    for &uid in club.player_uids() {
        if let Some(p) = roster.player(uid) {
            input.add(roster, p);
        }
    }
    Some(input.finish())
}

pub(in crate::ui::live) type SetPieceRoutineSummary = (&'static str, Vec<(String, String, u8)>);

#[cfg(test)]
pub(super) fn club_set_piece_summary(
    roster: &RosterObservation,
    solution: &Solution,
) -> Vec<SetPieceRoutineSummary> {
    set_pieces_for_xi(roster, solution, |uid| roster.player(uid))
}

pub(in crate::ui::live) fn set_pieces_for_xi<'a>(
    roster: &RosterObservation,
    solution: &Solution,
    player: impl Fn(u32) -> Option<&'a CandidatePlayer>,
) -> Vec<SetPieceRoutineSummary> {
    if roster.mode() != ObservationMode::EditorPreview || !solution.complete {
        return Vec::new();
    }
    let outfield: Vec<(String, String, BTreeMap<String, u8>)> = solution
        .lineup
        .iter()
        .filter(|a| a.slot.position != "GK")
        .filter_map(|a| {
            let uid = a.player_id.parse::<u32>().ok()?;
            let map: BTreeMap<String, u8> = roster
                .ratings_for(player(uid)?)?
                .map(|(d, v)| (d.key().to_owned(), v))
                .collect();
            Some((a.player_id.clone(), a.name.clone(), map))
        })
        .collect();
    if outfield.len() != 10 {
        return Vec::new();
    }
    let refs: Vec<(&str, &str, _)> = outfield
        .iter()
        .map(|(id, name, map)| {
            (id.as_str(), name.as_str(), move |k: &str| {
                // The specialist catalogue uses normalized keys for these FM2013 fields.
                let key = match k {
                    "freeKickTaking" => "freekicks",
                    "longThrows" => "longthrows",
                    "jumpingReach" => "jumping",
                    key => key,
                };
                map.get(key).copied()
            })
        })
        .collect();
    let prefs = BTreeMap::new();
    let mut out = Vec::new();
    for (routine_id, routine_label) in set_piece::routine_choices() {
        if let Some(report) = set_piece::plan(routine_id, &prefs, &refs)
            && report.complete
        {
            let picks = report
                .roles
                .iter()
                .filter_map(|rp| {
                    let chosen = rp.assignment_id.as_deref()?;
                    let cand = rp.candidates.iter().find(|c| c.player_id == chosen)?;
                    let title = set_piece::role_title(rp.role_id).unwrap_or(rp.role_id);
                    Some((title.to_owned(), cand.name.clone(), cand.score))
                })
                .collect();
            out.push((routine_label, picks));
        }
    }
    out
}

pub(super) fn read_club_squad(
    observation: &Observation,
    uids: &[u32],
    formation: Formation,
    cancel: &AtomicBool,
) -> Result<ClubSquadSummary, PlayerBatchFailure> {
    let plan = plan_for(formation);
    let roster = observation.roster();
    let fields = PlayerFields::RATINGS
        .with(PlayerFields::BIOGRAPHY)
        .with(PlayerFields::ABILITY);
    let input = observation.fold_player_projections(
        uids,
        fields,
        ClubSquadInput::new(&plan),
        cancel,
        |input, batch| {
            for player in batch.rows() {
                if cancel.load(std::sync::atomic::Ordering::Acquire) {
                    return Err(LiveError::Cancelled);
                }
                input.add(roster, player);
                input.youth.add(
                    roster,
                    player,
                    observation.candidate_game_date(),
                    observation.build(),
                );
            }
            Ok(())
        },
    )?;
    let failure = |error| PlayerBatchFailure {
        error,
        coverage: PlayerBatchCoverage {
            requested: uids.len(),
            processed: uids.len(),
            rejected: 0,
        },
    };
    if cancel.load(std::sync::atomic::Ordering::Acquire) {
        return Err(failure(LiveError::Cancelled));
    }
    let mut summary = input.finish();
    if summary.solution.complete && summary.unavailable_players == 0 {
        let ids: Vec<_> = summary
            .solution
            .lineup
            .iter()
            .filter(|a| a.slot.position != "GK")
            .filter_map(|a| a.player_id.parse::<u32>().ok())
            .collect();
        let batch = observation
            .prepare_players(&ids, PlayerFields::RATINGS)
            .ok_or_else(|| failure(LiveError::MemoryUnavailable))?
            .read(cancel)
            .map_err(failure)?;
        summary.set_pieces = set_pieces_for_xi(roster, &summary.solution, |uid| batch.player(uid));
    }
    observation
        .validate_current_source(cancel)
        .map_err(failure)?;
    Ok(summary)
}

pub(in crate::ui::live) fn apply_club_formation_change(
    expected_key: analysis::LiveAnalysisKey,
    current_key: analysis::LiveAnalysisKey,
    selected_club: Option<u32>,
    target_club: u32,
    formation_slot: &mut Formation,
    next: Formation,
) -> bool {
    if expected_key != current_key
        || current_key.2 != ObservationMode::EditorPreview
        || selected_club != Some(target_club)
    {
        return false;
    }
    *formation_slot = next;
    true
}
