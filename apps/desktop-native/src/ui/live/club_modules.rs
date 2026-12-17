//! Source-bound Live Club workflows (MH-07/10/11/13/14/18/22) scoped strictly to an
//! explicitly selected `ObservedClub`'s observed player-linked cohort.
//! Never fabricates managed-club identity, full squad membership, match events, or club balances.
use super::*;
use chrono::{Months, NaiveDate};
use managerhub_domain::{
    set_piece,
    squad::{Formation, Optimizer, Plan, Solution},
};
use managerhub_fm_live::{
    ClubRelation, ContractObservation, ObservationMode, ObservedClub, ObservedContract,
    PlayerBatchCoverage, PlayerBatchFailure, PlayerFields, RosterObservation,
};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
};

#[derive(Clone, Default)]
pub(super) struct ClubSeasonLeaders {
    pub(super) observed_players: usize,
    pub(super) with_stats_container: usize,
    pub(super) zero_appearance_players: usize,
    pub(super) unavailable_stats_players: usize,
    pub(super) top_scorers: Vec<(u32, String, u16, u16)>,
    pub(super) top_assisters: Vec<(u32, String, u16, u16)>,
    pub(super) top_rated: Vec<(u32, String, f64, u16)>,
}

fn retain_leader<'a, T>(
    leaders: &mut Vec<(u32, &'a str, T, u16)>,
    candidate: (u32, &'a str, T, u16),
    order: impl Fn(&(u32, &'a str, T, u16), &(u32, &'a str, T, u16)) -> Ordering,
) {
    const COUNT: usize = 5;
    let index = leaders.partition_point(|row| order(row, &candidate) != Ordering::Greater);
    if index < COUNT {
        if leaders.len() == COUNT {
            leaders.pop();
        }
        leaders.insert(index, candidate);
    }
}

fn own_leaders<T>(leaders: Vec<(u32, &str, T, u16)>) -> Vec<(u32, String, T, u16)> {
    leaders
        .into_iter()
        .map(|(uid, name, value, apps)| (uid, name.to_owned(), value, apps))
        .collect()
}

/// Aggregates current-season competitive statistics across players currently linked
/// to the selected club. Does NOT claim club-only historical attribution (players
/// transferred mid-season may carry competitive totals from prior clubs).
#[cfg(test)]
fn linked_players_season_leaders(
    roster: &RosterObservation,
    club: &ObservedClub,
) -> ClubSeasonLeaders {
    season_leaders_rows(
        club.player_uids()
            .iter()
            .map(|&uid| (uid, roster.player(uid))),
    )
}

fn season_leaders_rows<'a>(
    rows: impl IntoIterator<Item = (u32, Option<&'a CandidatePlayer>)>,
) -> ClubSeasonLeaders {
    let mut observed_players = 0usize;
    let mut with_stats_container = 0usize;
    let mut zero_appearance_players = 0usize;
    let mut unavailable_stats_players = 0usize;
    let mut scorers = Vec::new();
    let mut assisters = Vec::new();
    let mut rated = Vec::new();
    let count_order = |a: &(u32, &str, u16, u16), b: &(u32, &str, u16, u16)| {
        b.2.cmp(&a.2)
            .then_with(|| a.3.cmp(&b.3))
            .then_with(|| a.1.cmp(b.1))
    };
    for (uid, player) in rows {
        observed_players += 1;
        let Some(p) = player else {
            unavailable_stats_players += 1;
            continue;
        };
        let Some(stats) = p.season_stats() else {
            unavailable_stats_players += 1;
            continue;
        };
        with_stats_container += 1;
        let Some(comp) = stats.competitive else {
            zero_appearance_players += 1;
            continue;
        };
        let apps = comp.appearances();
        if apps == 0 {
            zero_appearance_players += 1;
        }
        if comp.goals > 0 {
            retain_leader(&mut scorers, (uid, p.name(), comp.goals, apps), count_order);
        }
        if comp.assists > 0 {
            retain_leader(
                &mut assisters,
                (uid, p.name(), comp.assists, apps),
                count_order,
            );
        }
        if comp.rated_appearances >= 3
            && let Some(avg) = comp.average_rating()
        {
            retain_leader(
                &mut rated,
                (uid, p.name(), avg, comp.rated_appearances),
                |a, b| {
                    b.2.total_cmp(&a.2)
                        .then_with(|| b.3.cmp(&a.3))
                        .then_with(|| a.1.cmp(b.1))
                },
            );
        }
    }
    ClubSeasonLeaders {
        observed_players,
        with_stats_container,
        zero_appearance_players,
        unavailable_stats_players,
        top_scorers: own_leaders(scorers),
        top_assisters: own_leaders(assisters),
        top_rated: own_leaders(rated),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ContractClassification {
    Current,
    Expired,
    Future,
    UnverifiedValidity,
    InvalidDates,
    Missing,
    AmbiguousOrLoan,
}

fn classify_club_contract(
    obs: &ContractObservation,
    club_uid: u32,
    as_of: NaiveDate,
) -> (ContractClassification, Option<&ObservedContract>) {
    let ContractObservation::Observed(rows) = obs else {
        return (ContractClassification::Missing, None);
    };
    if rows.is_empty() {
        return (ContractClassification::Missing, None);
    }
    // Never fall back to `rows.first()`. Only match rows explicitly bound to `club_uid`.
    let matching: Vec<&ObservedContract> = rows
        .iter()
        .filter(|c| c.club().is_some_and(|cl| cl.uid() == club_uid))
        .collect();
    if matching.is_empty() {
        return (ContractClassification::Missing, None);
    }
    // Multiple matching rows, another club's row (loan/dual), OR any unresolved additional
    // contract row (`club == None`) makes financial liability ambiguous.
    let other_or_unresolved = rows
        .iter()
        .any(|c| c.club().is_none_or(|cl| cl.uid() != club_uid));
    if matching.len() > 1 || other_or_unresolved {
        return (ContractClassification::AmbiguousOrLoan, None);
    }
    let c = matching[0];
    let (start, expiry) = (c.start_date(), c.expiry_date());
    if start.is_some_and(contract_date_is_unset) || expiry.is_some_and(contract_date_is_unset) {
        return (ContractClassification::InvalidDates, None);
    }
    match (start, expiry) {
        (Some(start), Some(exp)) => {
            if exp < start {
                (ContractClassification::InvalidDates, None)
            } else if exp < as_of {
                (ContractClassification::Expired, Some(c))
            } else if start > as_of {
                (ContractClassification::Future, Some(c))
            } else {
                (ContractClassification::Current, Some(c))
            }
        }
        (None, Some(exp)) if exp < as_of => (ContractClassification::Expired, Some(c)),
        (Some(start), None) if start > as_of => (ContractClassification::Future, Some(c)),
        _ => (ContractClassification::UnverifiedValidity, None),
    }
}

#[derive(Clone, Default)]
pub(super) struct ClubContractSummary {
    pub(super) observed_players: usize,
    pub(super) current_contracts: usize,
    pub(super) expired_contracts: usize,
    pub(super) future_contracts: usize,
    pub(super) unverified_validity_contracts: usize,
    pub(super) invalid_date_contracts: usize,
    pub(super) missing_contracts: usize,
    pub(super) unavailable_contracts: usize,
    pub(super) ambiguous_or_loan_contracts: usize,
    pub(super) with_positive_wage: usize,
    pub(super) unverified_zero_wage: usize,
    pub(super) wage_unknown: usize,
    /// `None` when no date-current matched record has an observed positive wage.
    pub(super) provisional_weekly_wage_gbp: Option<i64>,
    pub(super) expiring_12m: usize,
    pub(super) expiring_24m: usize,
    pub(super) longer_term: usize,
    pub(super) expiry_unavailable: usize,
    pub(super) soonest_expiring: Vec<(u32, String, NaiveDate, Option<i32>)>,
}

/// Aggregates positive observations on single-club records with matching dates
/// (`start <= as_of <= expiry`) and club UID. The dates do not certify contract
/// type or wage responsibility. Expiry horizons use exact calendar months.
#[cfg(test)]
fn club_contract_summary(
    roster: &RosterObservation,
    club: &ObservedClub,
    as_of: NaiveDate,
) -> Option<ClubContractSummary> {
    if roster.mode() != ObservationMode::EditorPreview {
        return None;
    }
    Some(contract_summary_rows(
        club.player_uids()
            .iter()
            .map(|&uid| (uid, roster.player(uid))),
        club.club().uid(),
        as_of,
    ))
}

fn contract_summary_rows<'a>(
    rows: impl IntoIterator<Item = (u32, Option<&'a CandidatePlayer>)>,
    club_uid: u32,
    as_of: NaiveDate,
) -> ClubContractSummary {
    let mut observed_players = 0usize;
    let horizon_12m = as_of.checked_add_months(Months::new(12));
    let horizon_24m = as_of.checked_add_months(Months::new(24));

    let mut current_contracts = 0usize;
    let mut expired_contracts = 0usize;
    let mut future_contracts = 0usize;
    let mut unverified_validity_contracts = 0usize;
    let mut invalid_date_contracts = 0usize;
    let mut missing_contracts = 0usize;
    let mut unavailable_contracts = 0usize;
    let mut ambiguous_or_loan_contracts = 0usize;
    let mut with_positive_wage = 0usize;
    let mut unverified_zero_wage = 0usize;
    let mut wage_unknown = 0usize;
    let mut wage_sum = 0i64;
    let mut expiring_12m = 0usize;
    let mut expiring_24m = 0usize;
    let mut longer_term = 0usize;
    let mut expiry_unavailable = 0usize;
    let mut soonest = Vec::new();

    for (uid, player) in rows {
        observed_players += 1;
        let Some(p) = player else {
            unavailable_contracts += 1;
            continue;
        };
        let Some(editor) = p.editor_values() else {
            unavailable_contracts += 1;
            continue;
        };
        if matches!(editor.contracts(), ContractObservation::Unavailable) {
            unavailable_contracts += 1;
            continue;
        }
        let (class, contract) = classify_club_contract(editor.contracts(), club_uid, as_of);
        match class {
            ContractClassification::Current => {
                current_contracts += 1;
                if let Some(c) = contract {
                    match c.weekly_wage_gbp() {
                        Some(w) if w > 0 => {
                            with_positive_wage += 1;
                            wage_sum += i64::from(w);
                        }
                        Some(0) => {
                            // Trial slots can contain zero even when FM shows no wage.
                            unverified_zero_wage += 1;
                        }
                        _ => {
                            wage_unknown += 1;
                        }
                    }
                    match (c.expiry_date(), horizon_12m, horizon_24m) {
                        (Some(exp), Some(h12), Some(h24)) => {
                            if exp <= h12 {
                                expiring_12m += 1;
                            } else if exp <= h24 {
                                expiring_24m += 1;
                            } else {
                                longer_term += 1;
                            }
                            soonest.push((uid, p.name().to_owned(), exp, c.weekly_wage_gbp()));
                        }
                        _ => expiry_unavailable += 1,
                    }
                }
            }
            ContractClassification::Expired => expired_contracts += 1,
            ContractClassification::Future => future_contracts += 1,
            ContractClassification::UnverifiedValidity => unverified_validity_contracts += 1,
            ContractClassification::InvalidDates => invalid_date_contracts += 1,
            ContractClassification::Missing => missing_contracts += 1,
            ContractClassification::AmbiguousOrLoan => ambiguous_or_loan_contracts += 1,
        }
    }
    soonest.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.1.cmp(&b.1)));
    let provisional_weekly_wage_gbp = (with_positive_wage > 0).then_some(wage_sum);
    ClubContractSummary {
        observed_players,
        current_contracts,
        expired_contracts,
        future_contracts,
        unverified_validity_contracts,
        invalid_date_contracts,
        missing_contracts,
        unavailable_contracts,
        ambiguous_or_loan_contracts,
        with_positive_wage,
        unverified_zero_wage,
        wage_unknown,
        provisional_weekly_wage_gbp,
        expiring_12m,
        expiring_24m,
        longer_term,
        expiry_unavailable,
        soonest_expiring: soonest.into_iter().take(8).collect(),
    }
}

impl ClubSeasonLeaders {
    fn merge(&mut self, batch: Self) {
        self.observed_players += batch.observed_players;
        self.with_stats_container += batch.with_stats_container;
        self.zero_appearance_players += batch.zero_appearance_players;
        self.unavailable_stats_players += batch.unavailable_stats_players;
        for (retained, incoming) in [
            (&mut self.top_scorers, batch.top_scorers),
            (&mut self.top_assisters, batch.top_assisters),
        ] {
            retained.extend(incoming);
            retained.sort_by(|a, b| {
                b.2.cmp(&a.2)
                    .then_with(|| a.3.cmp(&b.3))
                    .then_with(|| a.1.cmp(&b.1))
            });
            retained.truncate(5);
        }
        self.top_rated.extend(batch.top_rated);
        self.top_rated.sort_by(|a, b| {
            b.2.total_cmp(&a.2)
                .then_with(|| b.3.cmp(&a.3))
                .then_with(|| a.1.cmp(&b.1))
        });
        self.top_rated.truncate(5);
    }
}

impl ClubContractSummary {
    fn merge(&mut self, batch: Self) {
        self.observed_players += batch.observed_players;
        self.current_contracts += batch.current_contracts;
        self.expired_contracts += batch.expired_contracts;
        self.future_contracts += batch.future_contracts;
        self.unverified_validity_contracts += batch.unverified_validity_contracts;
        self.invalid_date_contracts += batch.invalid_date_contracts;
        self.missing_contracts += batch.missing_contracts;
        self.unavailable_contracts += batch.unavailable_contracts;
        self.ambiguous_or_loan_contracts += batch.ambiguous_or_loan_contracts;
        self.with_positive_wage += batch.with_positive_wage;
        self.unverified_zero_wage += batch.unverified_zero_wage;
        self.wage_unknown += batch.wage_unknown;
        self.expiring_12m += batch.expiring_12m;
        self.expiring_24m += batch.expiring_24m;
        self.longer_term += batch.longer_term;
        self.expiry_unavailable += batch.expiry_unavailable;
        if let Some(amount) = batch.provisional_weekly_wage_gbp {
            self.provisional_weekly_wage_gbp =
                Some(self.provisional_weekly_wage_gbp.unwrap_or(0) + amount);
        }
        self.soonest_expiring.extend(batch.soonest_expiring);
        self.soonest_expiring
            .sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.1.cmp(&b.1)));
        self.soonest_expiring.truncate(8);
    }
}

pub(super) enum ClubAnalyticalResult {
    Season(ClubSeasonLeaders),
    Contracts(ClubContractSummary),
    Squad(Box<ClubSquadSummary>),
}

impl ClubAnalyticalResult {
    pub(super) fn coverage(&self) -> (usize, usize) {
        match self {
            Self::Season(sum) => (sum.with_stats_container, sum.observed_players),
            Self::Contracts(sum) => (
                sum.observed_players - sum.unavailable_contracts,
                sum.observed_players,
            ),
            Self::Squad(sum) => {
                let processed = sum.direct_team_links + sum.contract_only_links;
                let checks = 2 * processed + sum.youth.eligible;
                let unavailable = sum.unavailable_players
                    + sum.youth.age_unavailable
                    + sum.youth.evidence_unavailable;
                (checks.saturating_sub(unavailable), checks)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ClubAnalysis {
    Season,
    Contracts,
    Squad(Formation),
}

pub(super) fn read_club_summary(
    observation: &Observation,
    club_uid: u32,
    kind: ClubAnalysis,
    cancel: &AtomicBool,
) -> Result<ClubAnalyticalResult, PlayerBatchFailure> {
    let roster = observation.roster();
    let unsupported = || PlayerBatchFailure {
        error: LiveError::MemoryUnavailable,
        coverage: PlayerBatchCoverage {
            requested: 0,
            processed: 0,
            rejected: 0,
        },
    };
    let club = roster.clubs().club(club_uid).ok_or_else(unsupported)?;
    let uids = club.player_uids();
    if kind != ClubAnalysis::Season && roster.mode() != ObservationMode::EditorPreview {
        return Err(unsupported());
    }
    match kind {
        ClubAnalysis::Season => observation
            .fold_player_projections(
                uids,
                PlayerFields::COMPETITIVE,
                ClubSeasonLeaders::default(),
                cancel,
                |acc, batch| {
                    acc.merge(season_leaders_rows(
                        batch.rows().iter().map(|p| (p.uid(), Some(p))),
                    ));
                    Ok(())
                },
            )
            .map(ClubAnalyticalResult::Season),
        ClubAnalysis::Contracts => observation
            .fold_player_projections(
                uids,
                PlayerFields::CONTRACTS,
                ClubContractSummary::default(),
                cancel,
                |acc, batch| {
                    acc.merge(contract_summary_rows(
                        batch.rows().iter().map(|p| (p.uid(), Some(p))),
                        club_uid,
                        observation.candidate_game_date(),
                    ));
                    Ok(())
                },
            )
            .map(ClubAnalyticalResult::Contracts),
        ClubAnalysis::Squad(formation) => read_club_squad(observation, uids, formation, cancel)
            .map(|squad| ClubAnalyticalResult::Squad(Box::new(squad))),
    }
}

pub(super) struct ClubYouthEntry {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) age: u32,
    pub(super) ca: Option<u16>,
    pub(super) pa: Option<u16>,
    pub(super) remaining: Option<i32>,
    pub(super) advisory_rca: Option<u16>,
}

#[derive(Default)]
struct ClubYouthSummary {
    age_unavailable: usize,
    evidence_unavailable: usize,
    eligible: usize,
    leaders: Vec<ClubYouthEntry>,
}

impl ClubYouthSummary {
    fn add(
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
fn club_youth_cohort(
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

pub(super) struct ClubSquadSummary {
    direct_team_links: usize,
    contract_only_links: usize,
    unavailable_players: usize,
    solution: Solution,
    youth: ClubYouthSummary,
    set_pieces: Vec<SetPieceRoutineSummary>,
}

struct ClubSquadInput<'a> {
    optimizer: Optimizer<'a>,
    direct_team_links: usize,
    contract_only_links: usize,
    unavailable_players: usize,
    youth: ClubYouthSummary,
}

impl<'a> ClubSquadInput<'a> {
    fn new(plan: &'a Plan) -> Self {
        Self {
            optimizer: Optimizer::new(plan),
            direct_team_links: 0,
            contract_only_links: 0,
            unavailable_players: 0,
            youth: ClubYouthSummary::default(),
        }
    }

    fn add(&mut self, roster: &RosterObservation, p: &CandidatePlayer) {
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

    fn finish(self) -> ClubSquadSummary {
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
pub(super) fn native_pos_to_exact_squad_slot(native_code: &str) -> Option<&'static str> {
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

fn plan_for(formation: Formation) -> Plan {
    Plan {
        formation,
        locked_slots: BTreeMap::new(),
        excluded_player_ids: Vec::new(),
    }
}

#[cfg(test)]
fn club_best_xi(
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

pub(super) type SetPieceRoutineSummary = (&'static str, Vec<(String, String, u8)>);

#[cfg(test)]
fn club_set_piece_summary(
    roster: &RosterObservation,
    solution: &Solution,
) -> Vec<SetPieceRoutineSummary> {
    set_pieces_for_xi(roster, solution, |uid| roster.player(uid))
}

fn set_pieces_for_xi<'a>(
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

fn read_club_squad(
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

pub(super) fn apply_club_formation_change(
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

impl AppView {
    pub(super) fn live_analysis_coverage(
        &self,
        indexed: usize,
        coverage: PlayerBatchCoverage,
        unavailable: Option<usize>,
        cx: &App,
    ) -> impl IntoElement {
        property(
            self.t(
                "Indexed / Requested / Processed / Rejected / Unavailable / Unprocessed",
                "Chỉ mục / Yêu cầu / Đã xử lý / Từ chối / Không khả dụng / Chưa xử lý",
            )
            .into(),
            format!(
                "{} / {} / {} / {} / {} / {}",
                indexed,
                coverage.requested,
                coverage.processed,
                coverage.rejected,
                unavailable.map_or("—".into(), |value| value.to_string()),
                coverage.unprocessed()
            ),
            cx,
        )
    }

    pub(super) fn live_club_season_summary(
        &self,
        roster: &RosterObservation,
        club: &ObservedClub,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(ClubAnalyticalResult::Season(leaders)) = self.live.queries.club_summary.as_ref()
        else {
            return div().child(self.t(
                "Season analysis not loaded.",
                "Chưa nạp phân tích mùa giải.",
            ));
        };
        let leaders = leaders.clone();
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Linked Players — Season Leaders (Public)",
                "Cầu thủ liên kết — Thống kê dẫn đầu mùa (Công khai)",
            )))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Current-season competitive totals of players currently linked to this club. May include stats earned at previous clubs before a mid-season transfer; not verified club-only attribution or match-event data.",
                    "Tổng thống kê thi đấu chính thức mùa hiện tại của các cầu thủ đang liên kết với CLB. Có thể gồm số liệu từ CLB cũ trước khi chuyển nhượng giữa mùa; không phải dữ liệu từng trận.",
                ),
            ))
            .child(self.live_analysis_coverage(roster.players().len(), PlayerBatchCoverage {
                requested: club.player_uids().len(), processed: leaders.observed_players, rejected: 0,
            }, Some(leaders.unavailable_stats_players), cx))
            .child(div().text_xs().child(self.t(
                "Sequential source-validated reads; not an atomic game snapshot. Rankings cover available observations only.",
                "Đọc tuần tự có xác minh nguồn; không phải snapshot nguyên tử. Xếp hạng chỉ gồm các quan sát khả dụng.",
            )))
            .when(leaders.unavailable_stats_players > 0, |panel| panel.child(div().text_sm().child(self.t(
                "Partial ranking: some requested statistics are unavailable.",
                "Xếp hạng một phần: một số thống kê yêu cầu không khả dụng.",
            ))))
            .child(property(
                self.t(
                    "Stats container / 0-app / Unavailable",
                    "Có bảng thống kê / 0 trận / Không rõ",
                )
                .into(),
                format!(
                    "{} / {} / {} (total {})",
                    leaders.with_stats_container,
                    leaders.zero_appearance_players,
                    leaders.unavailable_stats_players,
                    leaders.observed_players
                ),
                cx,
            ));
        if !leaders.top_scorers.is_empty() {
            panel = panel
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Top Scorers", "Ghi bàn hàng đầu")),
                )
                .children(leaders.top_scorers.into_iter().map(|(uid, name, g, apps)| {
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(
                            Button::new(("club-leader-goal", uid as usize))
                                .xsmall()
                                .ghost()
                                .label(name)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_player(uid);
                                    cx.notify();
                                })),
                        )
                        .child(div().text_sm().child(format!("{g} goals ({apps} apps)")))
                }));
        }
        if !leaders.top_assisters.is_empty() {
            panel = panel
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Top Assisters", "Kiến tạo hàng đầu")),
                )
                .children(
                    leaders
                        .top_assisters
                        .into_iter()
                        .map(|(uid, name, a, apps)| {
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .child(
                                    Button::new(("club-leader-ast", uid as usize))
                                        .xsmall()
                                        .ghost()
                                        .label(name)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.open_player(uid);
                                            cx.notify();
                                        })),
                                )
                                .child(div().text_sm().child(format!("{a} assists ({apps} apps)")))
                        }),
                );
        }
        if !leaders.top_rated.is_empty() {
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Highest Average Rating (≥ 3 rated apps)",
                    "Điểm trung bình cao nhất (≥ 3 trận có điểm)",
                )))
                .children(leaders.top_rated.into_iter().map(|(uid, name, avg, rcnt)| {
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(
                            Button::new(("club-leader-rat", uid as usize))
                                .xsmall()
                                .ghost()
                                .label(name)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_player(uid);
                                    cx.notify();
                                })),
                        )
                        .child(div().text_sm().child(format!("{avg:.2} ({rcnt} rated)")))
                }));
        }
        panel
    }

    pub(super) fn live_club_contracts_and_finance(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        finance_focus: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap_2();
        if observation.roster().mode() != ObservationMode::EditorPreview {
            return panel.child(self.t(
                "Provisional contract & wage summaries require Editor Preview mode (withheld in Public Realism mode).",
                "Tổng hợp hợp đồng & lương tạm thời cần chế độ Xem trước Editor (ẩn trong chế độ Realism công khai).",
            ));
        }
        let Some(ClubAnalyticalResult::Contracts(sum)) = self.live.queries.club_summary.as_ref()
        else {
            return panel.child(self.t(
                "Contract analysis not loaded.",
                "Chưa nạp phân tích hợp đồng.",
            ));
        };
        let sum = sum.clone();
        panel = panel.child(self.live_analysis_coverage(observation.roster().players().len(), PlayerBatchCoverage {
            requested: club.player_uids().len(), processed: sum.observed_players, rejected: 0,
        }, Some(sum.unavailable_contracts), cx)).child(div().text_xs().child(self.t(
            "Sequential source-validated reads; not an atomic game snapshot or a complete payroll liability.",
            "Đọc tuần tự có xác minh nguồn; không phải snapshot nguyên tử hay toàn bộ nghĩa vụ lương.",
        )));
        let wage_text = match sum.provisional_weekly_wage_gbp {
            Some(total)
                if sum.unavailable_contracts > 0
                    || sum.wage_unknown > 0
                    || sum.unverified_zero_wage > 0 =>
            {
                format!(
                    "£{total} / wk — {}",
                    self.t(
                        "partial (unverified contracts or wages)",
                        "một phần (HĐ hoặc lương chưa xác minh)"
                    )
                )
            }
            Some(total) => format!("£{total} / wk"),
            None => self
                .t(
                    "Unavailable (no positive wage observed in eligible rows)",
                    "Không khả dụng (chưa ghi nhận lương dương trong các bản ghi đủ điều kiện)",
                )
                .into(),
        };
        panel = panel
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "The total covers positive wages from single-club records with dates that include the observed day. Contract type and wage responsibility remain unverified.",
                    "Tổng chỉ gồm lương dương từ bản ghi khớp một CLB có khoảng ngày chứa ngày quan sát. Loại hợp đồng và trách nhiệm trả lương chưa được xác minh.",
                ),
            ))
            .child(property(
                self.t(
                    "Provisional weekly wage sum (eligible linked records)",
                    "Tổng lương tuần tạm thời (bản ghi liên kết đủ điều kiện)",
                )
                .into(),
                wage_text,
                cx,
            ))
            .child(property(
                self.t(
                    "Date-current wages (positive / unverified zero / unavailable)",
                    "Lương trong bản ghi còn hạn (dương / số 0 chưa xác minh / không khả dụng)",
                )
                .into(),
                format!(
                    "{} / {} / {}",
                    sum.with_positive_wage, sum.unverified_zero_wage, sum.wage_unknown
                ),
                cx,
            ))
            .child(property(
                self.t(
                    "Current by date / Expired / Future / Unverified / Invalid / Missing / Unavailable / Ambiguous-Loan",
                    "Còn hạn theo ngày / Hết hạn / Tương lai / Chưa rõ hạn / Ngày lỗi / Thiếu / Không khả dụng / Mơ hồ-Mượn",
                )
                .into(),
                format!(
                    "{} / {} / {} / {} / {} / {} / {} / {} (total {})",
                    sum.current_contracts,
                    sum.expired_contracts,
                    sum.future_contracts,
                    sum.unverified_validity_contracts,
                    sum.invalid_date_contracts,
                    sum.missing_contracts,
                    sum.unavailable_contracts,
                    sum.ambiguous_or_loan_contracts,
                    sum.observed_players
                ),
                cx,
            ))
            .child(property(
                self.t(
                    "Calendar expiry ≤ 12m / 12–24m / > 24m / Unavailable",
                    "Hết hạn theo lịch ≤ 12th / 12–24th / > 24th / Không rõ",
                )
                .into(),
                format!(
                    "{} / {} / {} / {}",
                    sum.expiring_12m, sum.expiring_24m, sum.longer_term, sum.expiry_unavailable
                ),
                cx,
            ));
        if !finance_focus && !sum.soonest_expiring.is_empty() {
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Earliest expiry dates in matching current rows",
                    "Ngày hết hạn gần nhất trong các bản ghi khớp còn hạn",
                )))
                .children(
                    sum.soonest_expiring
                        .into_iter()
                        .map(|(uid, name, exp, wage)| {
                            let w = self.live_contract_wage_text(wage);
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .child(
                                    Button::new(("club-exp-player", uid as usize))
                                        .xsmall()
                                        .ghost()
                                        .label(name)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.open_player(uid);
                                            cx.notify();
                                        })),
                                )
                                .child(div().text_sm().child(format!("{exp} · {w}")))
                        }),
                );
        }
        panel
    }

    pub(super) fn live_club_squad_tab(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let expected_key = analysis::analysis_key(observation);
        let club_uid = club.club().uid();
        let mut panel = div().flex().flex_col().gap_3();
        if roster.mode() != ObservationMode::EditorPreview {
            return panel.child(self.t(
                "Squad XI, Set-Piece, and Youth projections require Editor Preview mode (withheld in Public Realism mode).",
                "Phân tích Đội hình tối ưu, Cố định và Cầu thủ trẻ cần chế độ Xem trước Editor (ẩn trong Realism công khai).",
            ));
        }
        let form = self.live.club_formation;
        panel = panel
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Uses canonical FM2013 squad optimizer & set-piece engine on observed linked players only. Does NOT verify first-team membership or match eligibility. Read-only.",
                    "Dùng engine tối ưu đội hình & bóng cố định chuẩn FM2013 trên nhóm cầu thủ liên kết. KHÔNG xác minh biên chế đội 1 hay tư cách thi đấu. Chỉ đọc.",
                ),
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .children(
                        [
                            (Formation::FourThreeThree, "4-3-3"),
                            (Formation::FourTwoThreeOne, "4-2-3-1"),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (f, label))| {
                            let btn = Button::new(("live-club-form", i))
                                .small()
                                .label(label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(Admission::Observed(obs)) = &this.live_admission
                                        && apply_club_formation_change(
                                            expected_key,
                                            analysis::analysis_key(obs),
                                            this.live.club_selected,
                                            club_uid,
                                            &mut this.live.club_formation,
                                            f,
                                        )
                                    {
                                        cx.notify();
                                    }
                                }));
                            if form == f { btn.primary() } else { btn.ghost() }
                        }),
                    ),
            );
        if let Some(ClubAnalyticalResult::Squad(summary)) = &self.live.queries.club_summary
            && summary.solution.formation == form
        {
            let sol = &summary.solution;
            panel = panel.child(self.live_analysis_coverage(
                roster.players().len(),
                PlayerBatchCoverage {
                    requested: club.player_uids().len(),
                    processed: club.player_uids().len(),
                    rejected: 0,
                },
                Some(summary.unavailable_players),
                cx,
            ));
            panel = panel
                .child(property(
                    self.t(
                        "Cohort provenance (Direct team / Contract-only)",
                        "Nguồn liên kết (Đội trực tiếp / Chỉ hợp đồng)",
                    )
                    .into(),
                    format!(
                        "{} direct · {} contract-only",
                        summary.direct_team_links, summary.contract_only_links
                    ),
                    cx,
                ))
                .child(property(
                    self.t(
                        "Best XI Status / Avg Role Score",
                        "Trạng thái XI tối ưu / Điểm TB",
                    )
                    .into(),
                    format!(
                        "{} · {}",
                        if summary.unavailable_players > 0 {
                            self.t(
                                "XI withheld: missing squad inputs",
                                "Chưa hiện XI: thiếu dữ liệu đội hình",
                            )
                        } else if sol.complete {
                            self.t("Complete 11/11", "Đủ 11/11")
                        } else {
                            self.t("Incomplete linked cohort", "Chưa đủ 11 vị trí")
                        },
                        sol.average_role_score
                            .filter(|_| summary.unavailable_players == 0)
                            .map_or("—".into(), |v| format!("{v:.1}/100"))
                    ),
                    cx,
                ));
            if summary.unavailable_players == 0 && !sol.lineup.is_empty() {
                panel = panel.children(sol.lineup.iter().enumerate().map(|(idx, a)| {
                    let uid = a.player_id.parse::<u32>().ok();
                    let label = format!("{} ({})", a.slot.label(), a.slot.position);
                    let score = format!(
                        "{} · {}/100 · {:.0}%",
                        a.name,
                        a.role_score,
                        a.coverage * 100.
                    );
                    if let Some(puid) = uid {
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(div().text_sm().child(label))
                            .child(
                                Button::new(("club-xi-player", idx))
                                    .xsmall()
                                    .ghost()
                                    .label(score)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.open_player(puid);
                                        cx.notify();
                                    })),
                            )
                            .into_any_element()
                    } else {
                        property(label, score, cx).into_any_element()
                    }
                }));
            }
            // Slot depth coverage summary
            let depth_summary = sol
                .diagnostics
                .iter()
                .map(|c| format!("{}:{}", c.slot().position, c.scored_candidates()))
                .collect::<Vec<_>>()
                .join(" · ");
            panel = panel.child(property(
                self.t(
                    "Slot depth (scored candidates)",
                    "Chiều sâu vị trí (ứng viên)",
                )
                .into(),
                depth_summary,
                cx,
            ));

            if sol.complete && summary.unavailable_players == 0 {
                panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Set-Piece Specialists (MH-10, Best XI Outfield)",
                    "Chuyên gia bóng cố định (MH-10, 10 cầu thủ XI)",
                )));
                if summary.set_pieces.len() < set_piece::routine_choices().count() {
                    panel = panel.child(div().text_sm().child(self.t(
                        "Some routines lack complete verified assignments.",
                        "Một số bài cố định thiếu dữ liệu để xếp đủ vai trò.",
                    )));
                }
                for (routine_label, picks) in &summary.set_pieces {
                    let summary_str = picks
                        .iter()
                        .map(|(role, name, score)| format!("{role}: {name} ({score})"))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    panel = panel.child(property((*routine_label).into(), summary_str, cx));
                }
            }
            let youth = &summary.youth;
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Youth Cohort (Age ≤ 21, MH-14)",
                    "Nhóm cầu thủ trẻ (Tuổi ≤ 21, MH-14)",
                )))
                .child(property(
                    self.t(
                        "Age eligible / Age unavailable / Incomplete ratings",
                        "Đủ tuổi / Không có tuổi / Thiếu chỉ số",
                    )
                    .into(),
                    format!(
                        "{} / {} / {}",
                        youth.eligible, youth.age_unavailable, youth.evidence_unavailable
                    ),
                    cx,
                ));
            if youth.leaders.is_empty() && youth.age_unavailable == 0 {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "No observed linked players aged ≤ 21.",
                            "Không có cầu thủ liên kết nào ≤ 21 tuổi.",
                        )),
                );
            } else {
                panel = panel.children(youth.leaders.iter().map(|y| {
                    let uid = y.uid;
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(
                            Button::new(("club-youth-player", uid as usize))
                                .xsmall()
                                .ghost()
                                .label(format!("{} (Age {})", y.name, y.age))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_player(uid);
                                    cx.notify();
                                })),
                        )
                        .child(div().text_sm().child(format!(
                            "CA {} · PA {} · Rem {} · RCA {}",
                            y.ca.map_or("—".into(), |v| v.to_string()),
                            y.pa.map_or("—".into(), |v| v.to_string()),
                            y.remaining.map_or("—".into(), |v| format!("{v:+}")),
                            y.advisory_rca.map_or("—".into(), |v| v.to_string()),
                        )))
                }));
            }
        }
        panel
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ClubContractSummary, ClubSeasonLeaders, ClubSquadInput, ContractClassification,
        apply_club_formation_change, classify_club_contract, club_best_xi, club_contract_summary,
        club_set_piece_summary, club_youth_cohort, contract_date_text, contract_summary_rows,
        linked_players_season_leaders, plan_for, season_leaders_rows, season_stat_text,
    };
    use chrono::NaiveDate;
    use managerhub_domain::squad::Formation;
    use managerhub_fm_live::{
        AbilitySummary, CandidateKind, ClubRelation, ContractObservation, ObservationMode,
        ObservedClub, ObservedContract, PlayerSeasonStats, RosterObservation, SeasonStatLine,
        SyntheticPlayerFixture,
    };
    use std::collections::BTreeSet;

    const BUILD: &str = "13.3.3f359652";

    fn full_ratings(base: u8) -> Vec<(&'static str, u8)> {
        vec![
            ("aerialAbility", base),
            ("commandOfArea", base),
            ("communication", base),
            ("eccentricity", base),
            ("handling", base),
            ("kicking", base),
            ("oneOnOnes", base),
            ("reflexes", base),
            ("rushingOut", base),
            ("tendencyToPunch", base),
            ("throwing", base),
            ("corners", base),
            ("crossing", base),
            ("dribbling", base),
            ("finishing", base),
            ("firstTouch", base),
            ("freekicks", base),
            ("heading", base),
            ("longShots", base),
            ("longthrows", base),
            ("marking", base),
            ("passing", base),
            ("penaltyTaking", base),
            ("tackling", base),
            ("technique", base),
            ("aggression", base),
            ("anticipation", base),
            ("bravery", base),
            ("composure", base),
            ("concentration", base),
            ("creativity", base),
            ("decisions", base),
            ("determination", base),
            ("flair", base),
            ("influence", base),
            ("offTheBall", base),
            ("positioning", base),
            ("teamwork", base),
            ("workrate", base),
            ("acceleration", base),
            ("agility", base),
            ("balance", base),
            ("jumping", base),
            ("naturalFitness", base),
            ("pace", base),
            ("stamina", base),
            ("strength", base),
            ("leftFoot", 12),
            ("rightFoot", 20),
        ]
    }

    fn full_11_fixtures(club_uid: u32) -> Vec<SyntheticPlayerFixture> {
        let slots: [(&str, &str, ClubRelation); 11] = [
            ("GK1", "GK", ClubRelation::PlayerTeam),
            ("DL1", "DL", ClubRelation::PlayerTeam),
            ("DC1", "DC", ClubRelation::PlayerTeam),
            ("DC2", "DC", ClubRelation::FirstContractTeam),
            ("DR1", "DR", ClubRelation::PlayerTeam),
            ("MC3", "MC", ClubRelation::PlayerTeam),
            ("MC1", "MC", ClubRelation::PlayerTeam),
            ("MC2", "MC", ClubRelation::FirstContractTeam),
            ("AML1", "AML", ClubRelation::PlayerTeam),
            ("AMR1", "AMR", ClubRelation::PlayerTeam),
            ("ST1", "ST", ClubRelation::PlayerTeam),
        ];
        slots
            .into_iter()
            .enumerate()
            .map(|(i, (name, pos, rel))| SyntheticPlayerFixture {
                uid: (i + 1) as u32,
                name: name.into(),
                kind: CandidateKind::Player,
                ratings: full_ratings(14),
                positions: vec![(pos, 20)],
                ability: Some(AbilitySummary {
                    current_ability: 140,
                    potential_ability: 165,
                }),
                club: Some((club_uid, "Club A".into(), rel)),
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn club_squad_and_set_pieces_verify_complete_incomplete_unique_gk_threshold_and_links() {
        let club_uid = 100;
        let fixtures = full_11_fixtures(club_uid);
        let uids: Vec<u32> = (1..=11).collect();
        let club = ObservedClub::synthetic_for_tests(club_uid, "Club A", uids);

        // 1. Complete 4-3-3 XI with mixed direct/contract-only cohort + Set-Piece specialists
        let roster =
            RosterObservation::synthetic_player_fixture(ObservationMode::EditorPreview, fixtures);
        let summary = club_best_xi(&roster, &club, Formation::FourThreeThree).expect("XI summary");
        assert_eq!(summary.direct_team_links, 9);
        assert_eq!(summary.contract_only_links, 2);
        assert!(summary.solution.complete);
        assert_eq!(summary.solution.lineup.len(), 11);
        let unique_ids: BTreeSet<&str> = summary
            .solution
            .lineup
            .iter()
            .map(|a| a.player_id.as_str())
            .collect();
        assert_eq!(unique_ids.len(), 11);
        // GK assigned strictly to GK slot
        assert!(
            summary
                .solution
                .lineup
                .iter()
                .any(|a| a.slot.position == "GK" && a.player_id == "1")
        );

        let sp = club_set_piece_summary(&roster, &summary.solution);
        assert!(!sp.is_empty());

        // 2. Incomplete XI when familiarity is below 15 threshold (e.g. GK has familiarity 14)
        let mut low_fam = full_11_fixtures(club_uid);
        low_fam[0].positions = vec![("GK", 14)];
        let low_roster =
            RosterObservation::synthetic_player_fixture(ObservationMode::EditorPreview, low_fam);
        let low_sum =
            club_best_xi(&low_roster, &club, Formation::FourThreeThree).expect("low fam summary");
        assert!(!low_sum.solution.complete);
        assert!(club_set_piece_summary(&low_roster, &low_sum.solution).is_empty());

        // 2b. Adjacent positions (WBL/WBR/SW/ML/MR) are NOT silently equated with exact LB/RB/CB/LW/RW
        let mut adapted = full_11_fixtures(club_uid);
        adapted[1].positions = vec![("WBL", 20)]; // WBL only, no DL familiarity
        let adapted_roster =
            RosterObservation::synthetic_player_fixture(ObservationMode::EditorPreview, adapted);
        let adapted_sum = club_best_xi(&adapted_roster, &club, Formation::FourThreeThree)
            .expect("adapted summary");
        assert!(!adapted_sum.solution.complete);

        // 3. Public Realism mode denies Squad & Set-Piece projections
        let pub_roster = RosterObservation::synthetic_player_fixture(
            ObservationMode::Public,
            full_11_fixtures(club_uid),
        );
        assert!(club_best_xi(&pub_roster, &club, Formation::FourThreeThree).is_none());
    }

    #[test]
    fn club_contracts_enforce_strict_matching_calendar_horizons_zero_vs_unknown_and_loan_ambiguity()
    {
        let as_of = NaiveDate::from_ymd_opt(2012, 11, 14).unwrap();
        let club_uid = 100;
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day);

        let fixtures = vec![
            // 1. Current unambiguous contract, positive wage, expiring within 12 calendar months
            SyntheticPlayerFixture {
                uid: 1,
                name: "Current Positive".into(),
                contracts: ContractObservation::Observed(vec![
                    ObservedContract::synthetic_for_tests(
                        Some((club_uid, "Club A")),
                        d(2011, 7, 1),
                        d(2013, 6, 30),
                        Some(10_000),
                    ),
                ]),
                ..Default::default()
            },
            // 2. Current unambiguous contract, observed zero wage, expiring 12-24m
            SyntheticPlayerFixture {
                uid: 2,
                name: "Current Zero Wage".into(),
                contracts: ContractObservation::Observed(vec![
                    ObservedContract::synthetic_for_tests(
                        Some((club_uid, "Club A")),
                        d(2011, 7, 1),
                        d(2014, 6, 30),
                        Some(0),
                    ),
                ]),
                ..Default::default()
            },
            // 3. Current unambiguous contract, unknown wage, > 24m
            SyntheticPlayerFixture {
                uid: 3,
                name: "Current Unknown Wage".into(),
                contracts: ContractObservation::Observed(vec![
                    ObservedContract::synthetic_for_tests(
                        Some((club_uid, "Club A")),
                        d(2012, 7, 1),
                        d(2016, 6, 30),
                        None,
                    ),
                ]),
                ..Default::default()
            },
            // 4. Expired contract
            SyntheticPlayerFixture {
                uid: 4,
                name: "Expired".into(),
                contracts: ContractObservation::Observed(vec![
                    ObservedContract::synthetic_for_tests(
                        Some((club_uid, "Club A")),
                        d(2010, 7, 1),
                        d(2012, 6, 30),
                        Some(5_000),
                    ),
                ]),
                ..Default::default()
            },
            // 5. Future contract
            SyntheticPlayerFixture {
                uid: 5,
                name: "Future".into(),
                contracts: ContractObservation::Observed(vec![
                    ObservedContract::synthetic_for_tests(
                        Some((club_uid, "Club A")),
                        d(2013, 1, 1),
                        d(2016, 6, 30),
                        Some(15_000),
                    ),
                ]),
                ..Default::default()
            },
            // 6. Ambiguous loan / multi-club contract (must NOT add wage to selected club!)
            SyntheticPlayerFixture {
                uid: 6,
                name: "Loaned Dual Club".into(),
                contracts: ContractObservation::Observed(vec![
                    ObservedContract::synthetic_for_tests(
                        Some((club_uid, "Club A")),
                        d(2012, 8, 1),
                        d(2013, 6, 30),
                        Some(50_000),
                    ),
                    ObservedContract::synthetic_for_tests(
                        Some((200, "Parent Club B")),
                        d(2010, 7, 1),
                        d(2015, 6, 30),
                        Some(50_000),
                    ),
                ]),
                ..Default::default()
            },
            // 7. Cross-club contract only (must NOT fall back to rows.first()!)
            SyntheticPlayerFixture {
                uid: 7,
                name: "Other Club Only".into(),
                contracts: ContractObservation::Observed(vec![
                    ObservedContract::synthetic_for_tests(
                        Some((999, "Other FC")),
                        d(2011, 7, 1),
                        d(2014, 6, 30),
                        Some(99_000),
                    ),
                ]),
                ..Default::default()
            },
            // 8. Contradictory dates (expiry < start) -> InvalidDates, excluded from wage sum
            SyntheticPlayerFixture {
                uid: 8,
                name: "Contradictory Dates".into(),
                contracts: ContractObservation::Observed(vec![
                    ObservedContract::synthetic_for_tests(
                        Some((club_uid, "Club A")),
                        d(2015, 7, 1),
                        d(2013, 6, 30),
                        Some(40_000),
                    ),
                ]),
                ..Default::default()
            },
            // 9. Unknown start/expiry validity -> UnverifiedValidity, excluded from wage sum
            SyntheticPlayerFixture {
                uid: 9,
                name: "Missing Expiry".into(),
                contracts: ContractObservation::Observed(vec![
                    ObservedContract::synthetic_for_tests(
                        Some((club_uid, "Club A")),
                        d(2011, 7, 1),
                        None,
                        Some(30_000),
                    ),
                ]),
                ..Default::default()
            },
            // 10. Unresolved additional contract row (club == None alongside matching row) -> AmbiguousOrLoan
            SyntheticPlayerFixture {
                uid: 10,
                name: "Unresolved Extra Row".into(),
                contracts: ContractObservation::Observed(vec![
                    ObservedContract::synthetic_for_tests(
                        Some((club_uid, "Club A")),
                        d(2011, 7, 1),
                        d(2014, 6, 30),
                        Some(25_000),
                    ),
                    ObservedContract::synthetic_for_tests(
                        None,
                        d(2012, 8, 1),
                        d(2013, 6, 30),
                        Some(25_000),
                    ),
                ]),
                ..Default::default()
            },
        ];
        let club = ObservedClub::synthetic_for_tests(club_uid, "Club A", (1..=10).collect());
        let roster =
            RosterObservation::synthetic_player_fixture(ObservationMode::EditorPreview, fixtures);
        let sum = club_contract_summary(&roster, &club, as_of).expect("contract summary");
        assert_eq!(sum.current_contracts, 3);
        assert_eq!(sum.expired_contracts, 1);
        assert_eq!(sum.future_contracts, 1);
        assert_eq!(sum.unverified_validity_contracts, 1);
        assert_eq!(sum.invalid_date_contracts, 1);
        assert_eq!(sum.missing_contracts, 1);
        assert_eq!(sum.unavailable_contracts, 0);
        assert_eq!(sum.ambiguous_or_loan_contracts, 2);
        assert_eq!(sum.with_positive_wage, 1);
        assert_eq!(sum.unverified_zero_wage, 1);
        assert_eq!(sum.wage_unknown, 1);
        assert_eq!(sum.provisional_weekly_wage_gbp, Some(10_000));
        assert_eq!(sum.expiring_12m, 1);
        assert_eq!(sum.expiring_24m, 1);
        assert_eq!(sum.longer_term, 1);

        // When NO wages are observed on current contracts, provisional_weekly_wage_gbp MUST be None (never Some(0))
        let no_wage_club = ObservedClub::synthetic_for_tests(club_uid, "Club A", vec![3]);
        let no_wage_sum =
            club_contract_summary(&roster, &no_wage_club, as_of).expect("no wage sum");
        assert_eq!(no_wage_sum.provisional_weekly_wage_gbp, None);
        assert_eq!(no_wage_sum.wage_unknown, 1);

        // A date-current trial slot can report raw zero while FM shows no wage.
        let zero_wage_club = ObservedClub::synthetic_for_tests(club_uid, "Club A", vec![2]);
        let zero_wage_sum =
            club_contract_summary(&roster, &zero_wage_club, as_of).expect("zero wage sum");
        assert_eq!(zero_wage_sum.provisional_weekly_wage_gbp, None);
        assert_eq!(zero_wage_sum.unverified_zero_wage, 1);
        assert_eq!(zero_wage_sum.wage_unknown, 0);
    }

    #[test]
    fn empty_stat_line_preserves_zero_appearances_without_inventing_match_metrics() {
        let penalties_label = "Penalties (scored/taken)";
        assert_eq!(
            season_stat_text(SeasonStatLine::default(), penalties_label),
            "Apps 0"
        );
        let substitute = SeasonStatLine {
            subs: 1,
            minutes: 10,
            ..SeasonStatLine::default()
        };
        assert!(
            season_stat_text(substitute, penalties_label)
                .starts_with("Apps 0 (1) · G 0 · A 0 · Min 10 · Avg —")
        );
        assert!(
            season_stat_text(substitute, penalties_label).ends_with("Penalties (scored/taken) 0/0")
        );
        let bench_booking = SeasonStatLine {
            yellow_cards: 1,
            ..SeasonStatLine::default()
        };
        assert!(season_stat_text(bench_booking, penalties_label).contains("YC 1"));
    }

    #[test]
    fn season_stat_line_prints_penalties_scored_before_attempts() {
        let line = SeasonStatLine {
            starts: 1,
            penalties_scored: 1,
            penalties_taken: 2,
            ..SeasonStatLine::default()
        };
        assert!(
            season_stat_text(line, "Phạt đền (ghi bàn/lượt sút)")
                .ends_with("Phạt đền (ghi bàn/lượt sút) 1/2")
        );
    }

    #[test]
    fn unset_contract_dates_are_unavailable_and_excluded_from_payroll() {
        let unset = NaiveDate::from_ymd_opt(1900, 1, 2);
        let start = NaiveDate::from_ymd_opt(2012, 7, 1);
        let expiry = NaiveDate::from_ymd_opt(2013, 1, 2);
        let as_of = NaiveDate::from_ymd_opt(2012, 7, 17).unwrap();
        assert_eq!(contract_date_text(unset, "Unavailable"), "Unavailable");
        assert_eq!(contract_date_text(None, "Unavailable"), "Unavailable");
        assert_eq!(contract_date_text(expiry, "Unavailable"), "2013-01-02");

        let club_uid = 732;
        for (start, expiry) in [(start, unset), (None, unset), (unset, expiry)] {
            let contracts =
                ContractObservation::Observed(vec![ObservedContract::synthetic_for_tests(
                    Some((club_uid, "Watford")),
                    start,
                    expiry,
                    Some(55),
                )]);
            let (classification, eligible) = classify_club_contract(&contracts, club_uid, as_of);
            assert_eq!(classification, ContractClassification::InvalidDates);
            assert!(eligible.is_none());
        }
    }

    #[test]
    fn streaming_club_reducers_include_last_batch_and_preserve_unavailable_contracts() {
        let as_of = NaiveDate::from_ymd_opt(2012, 11, 14).unwrap();
        let club_uid = 100;
        for count in [255u32, 256, 257, 1_000] {
            let fixtures = (1..=count)
                .map(|uid| SyntheticPlayerFixture {
                    uid,
                    name: format!("Player {uid}"),
                    contracts: if uid == 1 {
                        ContractObservation::Unavailable
                    } else {
                        ContractObservation::Observed(vec![ObservedContract::synthetic_for_tests(
                            Some((club_uid, "Club A")),
                            NaiveDate::from_ymd_opt(2012, 7, 1),
                            NaiveDate::from_ymd_opt(2013, 6, 30),
                            Some(100),
                        )])
                    },
                    season_stats: Some(PlayerSeasonStats {
                        competitive: Some(SeasonStatLine {
                            goals: uid as u16,
                            starts: 10,
                            ..Default::default()
                        }),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .collect();
            let roster = RosterObservation::synthetic_player_fixture(
                ObservationMode::EditorPreview,
                fixtures,
            );
            let mut contracts = ClubContractSummary::default();
            let mut leaders = ClubSeasonLeaders::default();
            for batch in roster
                .players()
                .chunks(managerhub_fm_live::MAX_PLAYER_PROJECTIONS)
            {
                contracts.merge(contract_summary_rows(
                    batch.iter().map(|p| (p.uid(), Some(p))),
                    club_uid,
                    as_of,
                ));
                leaders.merge(season_leaders_rows(
                    batch.iter().map(|p| (p.uid(), Some(p))),
                ));
            }
            assert_eq!(contracts.observed_players, count as usize);
            assert_eq!(contracts.unavailable_contracts, 1);
            assert_eq!(contracts.missing_contracts, 0);
            assert_eq!(
                contracts.provisional_weekly_wage_gbp,
                Some(i64::from(count - 1) * 100)
            );
            assert_eq!(contracts.soonest_expiring.len(), 8);
            assert_eq!(leaders.observed_players, count as usize);
            assert_eq!(leaders.top_scorers.len(), 5);
            assert_eq!(leaders.top_scorers[0].0, count);
        }
    }

    #[test]
    fn squad_youth_and_selected_xi_set_pieces_span_multiple_batches() {
        let club_uid = 100;
        let as_of = NaiveDate::from_ymd_opt(2012, 11, 14).unwrap();
        for size in [255, 256, 257, 1_000] {
            let mut fixtures = full_11_fixtures(club_uid);
            let mut keeper = fixtures.remove(0);
            keeper.uid = size;
            keeper.birth_date = NaiveDate::from_ymd_opt(1993, 1, 1);
            keeper.ability = Some(AbilitySummary {
                current_ability: 140,
                potential_ability: 199,
            });
            fixtures.extend((12..size).map(|uid| SyntheticPlayerFixture {
                uid,
                name: format!("Reserve {uid}"),
                birth_date: NaiveDate::from_ymd_opt(1988, 1, 1),
                positions: vec![("ST", 14)],
                ratings: full_ratings(8),
                ..Default::default()
            }));
            fixtures.push(keeper);
            let roster = RosterObservation::synthetic_player_fixture(
                ObservationMode::EditorPreview,
                fixtures,
            );
            let plan = plan_for(Formation::FourThreeThree);
            let mut input = ClubSquadInput::new(&plan);
            let start = std::time::Instant::now();
            for batch in roster
                .players()
                .chunks(managerhub_fm_live::MAX_PLAYER_PROJECTIONS)
            {
                for player in batch {
                    input.add(&roster, player);
                    input.youth.add(&roster, player, as_of, BUILD);
                }
            }
            let summary = input.finish();
            eprintln!("squad and youth: {size} identities, {:?}", start.elapsed());
            assert_eq!(summary.unavailable_players, 0);
            assert!(summary.solution.complete);
            assert!(
                summary
                    .solution
                    .lineup
                    .iter()
                    .any(|row| row.slot.position == "GK" && row.player_id == size.to_string())
            );
            assert_eq!(summary.youth.leaders[0].uid, size);
            assert!(!club_set_piece_summary(&roster, &summary.solution).is_empty());
        }
    }

    #[test]
    fn club_youth_season_leaders_and_stale_callbacks_enforce_boundaries() {
        let as_of = NaiveDate::from_ymd_opt(2012, 11, 14).unwrap();
        let club_uid = 100;
        let fixtures = vec![
            // Age 21 exactly (included), fixed PA, nonzero season stats
            SyntheticPlayerFixture {
                uid: 1,
                name: "Youth 21".into(),
                ratings: full_ratings(14),
                positions: vec![("ST", 20)],
                ability: Some(AbilitySummary {
                    current_ability: 130,
                    potential_ability: 170,
                }),
                birth_date: NaiveDate::from_ymd_opt(1991, 11, 14),
                season_stats: Some(PlayerSeasonStats {
                    competitive: Some(SeasonStatLine {
                        starts: 10,
                        subs: 2,
                        goals: 9,
                        assists: 4,
                        rating_sum_x10: 760,
                        rated_appearances: 10,
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            },
            // Age 19, dynamic PA (-9 -> None fixed PA), verified 0 appearances
            SyntheticPlayerFixture {
                uid: 2,
                name: "Youth 19 Dyn".into(),
                ratings: full_ratings(12),
                positions: vec![("MC", 20)],
                ability: Some(AbilitySummary {
                    current_ability: 105,
                    potential_ability: -9,
                }),
                birth_date: NaiveDate::from_ymd_opt(1993, 5, 1),
                season_stats: Some(PlayerSeasonStats::default()),
                ..Default::default()
            },
            // Age 22 (excluded from youth), unavailable stats (None)
            SyntheticPlayerFixture {
                uid: 3,
                name: "Senior 22".into(),
                birth_date: NaiveDate::from_ymd_opt(1990, 11, 14),
                season_stats: None,
                ..Default::default()
            },
            // Missing birth date (excluded from youth)
            SyntheticPlayerFixture {
                uid: 4,
                name: "No DOB".into(),
                birth_date: None,
                season_stats: None,
                ..Default::default()
            },
        ];
        let club = ObservedClub::synthetic_for_tests(club_uid, "Club A", vec![1, 2, 3, 4]);
        let editor_roster = RosterObservation::synthetic_player_fixture(
            ObservationMode::EditorPreview,
            fixtures.clone(),
        );
        let pub_roster =
            RosterObservation::synthetic_player_fixture(ObservationMode::Public, fixtures);

        // Youth cohort boundaries & dynamic PA
        let youth = club_youth_cohort(&editor_roster, &club, as_of, BUILD).expect("youth");
        assert_eq!(youth.len(), 2);
        assert_eq!(youth[0].uid, 1);
        assert_eq!(youth[0].pa, Some(170));
        assert_eq!(youth[0].remaining, Some(40));
        assert_eq!(youth[1].uid, 2);
        assert_eq!(youth[1].pa, None);
        assert_eq!(youth[1].remaining, None);
        assert!(club_youth_cohort(&pub_roster, &club, as_of, BUILD).is_none());

        // Public Season Leaders works in Public mode, distinguishes 0-app vs unavailable
        let leaders = linked_players_season_leaders(&pub_roster, &club);
        assert_eq!(leaders.with_stats_container, 2);
        assert_eq!(leaders.zero_appearance_players, 1);
        assert_eq!(leaders.unavailable_stats_players, 2);
        assert_eq!(leaders.top_scorers[0].0, 1);
        assert_eq!(leaders.top_scorers[0].2, 9);
        assert_eq!(leaders.top_assisters[0].2, 4);
        assert!((leaders.top_rated[0].2 - 7.6).abs() < 0.01);

        // Stale formation callback rejection (wrong revision, wrong club, Public mode)
        let mut form = Formation::FourThreeThree;
        let rev1 = (1, 1000, ObservationMode::EditorPreview);
        let rev2 = (2, 1000, ObservationMode::EditorPreview);
        let rev1_pub = (1, 1000, ObservationMode::Public);
        assert!(!apply_club_formation_change(
            rev1,
            rev2,
            Some(club_uid),
            club_uid,
            &mut form,
            Formation::FourTwoThreeOne
        ));
        assert!(!apply_club_formation_change(
            rev1,
            rev1,
            Some(200),
            club_uid,
            &mut form,
            Formation::FourTwoThreeOne
        ));
        assert!(!apply_club_formation_change(
            rev1_pub,
            rev1_pub,
            Some(club_uid),
            club_uid,
            &mut form,
            Formation::FourTwoThreeOne
        ));
        assert!(apply_club_formation_change(
            rev1,
            rev1,
            Some(club_uid),
            club_uid,
            &mut form,
            Formation::FourTwoThreeOne
        ));
        assert_eq!(form, Formation::FourTwoThreeOne);
    }
}
