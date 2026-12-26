//! Source-bound Live Club workflows (MH-07/10/11/13/14/18/22) scoped strictly to an
//! explicitly selected `ObservedClub`'s observed player-linked cohort.
//! Never fabricates managed-club identity, full squad membership, match events, or club balances.
use super::super::*;
use super::squad::{ClubSquadSummary, read_club_squad};
use chrono::{Months, NaiveDate};
use managerhub_domain::squad::Formation;
#[cfg(test)]
use managerhub_fm_live::RosterObservation;
use managerhub_fm_live::{
    ContractObservation, ObservationMode, ObservedContract, PlayerBatchCoverage,
    PlayerBatchFailure, PlayerFields,
};
use std::cmp::Ordering;

#[derive(Clone, Default)]
pub(in crate::ui::live) struct ClubSeasonLeaders {
    pub(in crate::ui::live) observed_players: usize,
    pub(in crate::ui::live) with_stats_container: usize,
    pub(in crate::ui::live) zero_appearance_players: usize,
    pub(in crate::ui::live) unavailable_stats_players: usize,
    pub(in crate::ui::live) top_scorers: Vec<(u32, String, u16, u16)>,
    pub(in crate::ui::live) top_assisters: Vec<(u32, String, u16, u16)>,
    pub(in crate::ui::live) top_rated: Vec<(u32, String, f64, u16)>,
}

pub(super) fn retain_leader<'a, T>(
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

pub(super) fn own_leaders<T>(leaders: Vec<(u32, &str, T, u16)>) -> Vec<(u32, String, T, u16)> {
    leaders
        .into_iter()
        .map(|(uid, name, value, apps)| (uid, name.to_owned(), value, apps))
        .collect()
}

/// Aggregates current-season competitive statistics across players currently linked
/// to the selected club. Does NOT claim club-only historical attribution (players
/// transferred mid-season may carry competitive totals from prior clubs).
#[cfg(test)]
pub(super) fn linked_players_season_leaders(
    roster: &RosterObservation,
    club: &ObservedClub,
) -> ClubSeasonLeaders {
    season_leaders_rows(
        club.player_uids()
            .iter()
            .map(|&uid| (uid, roster.player(uid))),
    )
}

pub(super) fn season_leaders_rows<'a>(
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
pub(in crate::ui::live) enum ContractClassification {
    Current,
    Expired,
    Future,
    UnverifiedValidity,
    InvalidDates,
    Missing,
    AmbiguousOrLoan,
}

pub(super) fn classify_club_contract(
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
pub(in crate::ui::live) struct ClubContractSummary {
    pub(in crate::ui::live) observed_players: usize,
    pub(in crate::ui::live) current_contracts: usize,
    pub(in crate::ui::live) expired_contracts: usize,
    pub(in crate::ui::live) future_contracts: usize,
    pub(in crate::ui::live) unverified_validity_contracts: usize,
    pub(in crate::ui::live) invalid_date_contracts: usize,
    pub(in crate::ui::live) missing_contracts: usize,
    pub(in crate::ui::live) unavailable_contracts: usize,
    pub(in crate::ui::live) ambiguous_or_loan_contracts: usize,
    pub(in crate::ui::live) with_positive_wage: usize,
    pub(in crate::ui::live) unverified_zero_wage: usize,
    pub(in crate::ui::live) wage_unknown: usize,
    /// `None` when no date-current matched record has an observed positive wage.
    pub(in crate::ui::live) provisional_weekly_wage_gbp: Option<i64>,
    pub(in crate::ui::live) expiring_12m: usize,
    pub(in crate::ui::live) expiring_24m: usize,
    pub(in crate::ui::live) longer_term: usize,
    pub(in crate::ui::live) expiry_unavailable: usize,
    pub(in crate::ui::live) soonest_expiring: Vec<(u32, String, NaiveDate, Option<i32>)>,
}

/// Aggregates positive observations on single-club records with matching dates
/// (`start <= as_of <= expiry`) and club UID. The dates do not certify contract
/// type or wage responsibility. Expiry horizons use exact calendar months.
#[cfg(test)]
pub(super) fn club_contract_summary(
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

pub(super) fn contract_summary_rows<'a>(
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
    pub(super) fn merge(&mut self, batch: Self) {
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
    pub(super) fn merge(&mut self, batch: Self) {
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

pub(in crate::ui::live) enum ClubAnalyticalResult {
    Season(ClubSeasonLeaders),
    Contracts(ClubContractSummary),
    Squad(Box<ClubSquadSummary>),
}

impl ClubAnalyticalResult {
    pub(in crate::ui::live) fn coverage(&self) -> (usize, usize) {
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
pub(in crate::ui::live) enum ClubAnalysis {
    Season,
    Contracts,
    Squad(Formation),
}

pub(in crate::ui::live) fn read_club_summary(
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
