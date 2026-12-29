//! Address-free provisional player projections; exact ratings are editor-preview only.
use crate::ObservationMode;
use chrono::{Datelike, NaiveDate};
use serde::Deserialize;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateKind {
    Player,
    PlayerStaff,
}

/// Groups of verified fields to request for an indexed player.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlayerFields(u8);

impl PlayerFields {
    pub const IDENTITY: Self = Self(0);
    pub const BIOGRAPHY: Self = Self(1);
    pub const ABILITY: Self = Self(2);
    pub const RATINGS: Self = Self(4);
    pub const PERSONALITY: Self = Self(8);
    pub const CONTRACTS: Self = Self(16);
    pub const SEASON: Self = Self(32);
    pub const COMPETITIVE: Self = Self(64);
    const PUBLIC_GROUPS: Self = Self::SEASON.with(Self::COMPETITIVE);
    pub const ALL: Self = Self(127);

    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, group: Self) -> bool {
        self.0 & group.0 == group.0
    }

    pub(crate) const fn for_mode(self, mode: ObservationMode) -> Self {
        match mode {
            ObservationMode::EditorPreview => self,
            ObservationMode::Public => Self(self.0 & Self::PUBLIC_GROUPS.0),
        }
    }

    pub(super) const fn has_private_groups(self) -> bool {
        (self.0 & !Self::PUBLIC_GROUPS.0) != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SeasonStatLine {
    pub starts: u16,
    pub subs: u16,
    pub goals: u16,
    pub assists: u16,
    pub goals_conceded: u16,
    pub clean_sheets: u16,
    pub penalties_taken: u16,
    pub penalties_scored: u16,
    pub yellow_cards: u16,
    pub red_cards: u16,
    pub player_of_match: u16,
    pub minutes: u16,
    pub rating_sum_x10: u16,
    pub rated_appearances: u16,
}

impl SeasonStatLine {
    pub fn appearances(self) -> u16 {
        self.starts.saturating_add(self.subs)
    }

    pub fn average_rating(self) -> Option<f64> {
        (self.rated_appearances > 0 && self.rating_sum_x10 > 0)
            .then(|| f64::from(self.rating_sum_x10) / (f64::from(self.rated_appearances) * 10.0))
    }
}

/// Public current-season statistics from native `PLAYER_STATS_INFO` (not career totals).
/// Distinct from `None` (unavailable/unreadable): `Some(all None scopes)` indicates
/// a verified stats container with zero recorded matches in the current season.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayerSeasonStats {
    pub competitive: Option<SeasonStatLine>,
    pub league: Option<SeasonStatLine>,
    pub cup: Option<SeasonStatLine>,
    pub continental: Option<SeasonStatLine>,
    pub international: Option<SeasonStatLine>,
    pub friendlies: Option<SeasonStatLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidatePlayer {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) kind: CandidateKind,
    pub(super) club: Option<ClubLink>,
    pub(super) season_stats: Option<Box<PlayerSeasonStats>>,
    pub(super) editor: Option<Box<EditorValues>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClubRelation {
    PlayerTeam,
    FirstContractTeam,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedObject {
    pub(crate) uid: u32,
    pub(crate) name: String,
}

impl LinkedObject {
    pub fn uid(&self) -> u32 {
        self.uid
    }
    pub fn name(&self) -> &str {
        &self.name
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubLink {
    pub(super) club: LinkedObject,
    pub(super) relation: ClubRelation,
}

impl ClubLink {
    pub fn club(&self) -> &LinkedObject {
        &self.club
    }
    pub fn relation(&self) -> ClubRelation {
        self.relation
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttributeCategory {
    Technical,
    Mental,
    Physical,
    Goalkeeping,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttributeDefinition {
    pub(super) key: String,
    pub(super) source_name: String,
    pub(super) category: AttributeCategory,
    #[cfg(any(windows, test))]
    pub(super) offset: u32,
}

impl AttributeDefinition {
    #[cfg(any(windows, test))]
    pub(crate) const fn offset(&self) -> u32 {
        self.offset
    }

    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn source_name(&self) -> &str {
        &self.source_name
    }
    pub fn category(&self) -> AttributeCategory {
        self.category
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionDefinition {
    pub(super) key: String,
    pub(super) native_code: String,
    #[cfg(any(windows, test))]
    pub(super) offset: u32,
}

impl PositionDefinition {
    #[cfg(any(windows, test))]
    pub(crate) const fn offset(&self) -> u32 {
        self.offset
    }

    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn native_code(&self) -> &str {
        &self.native_code
    }
}

/// Contract slots are observations of a bounded native vector, not classified
/// employment/loan records. EmptyVector does not prove a free agent.
#[derive(Clone, PartialEq, Eq)]
pub enum ContractObservation {
    Unavailable,
    EmptyVector,
    Observed(Vec<ObservedContract>),
}

/// One verified inline 12-byte contract clause entry from `*(contract + 84)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContractClause {
    /// FM2013 `ClausuleType` (`0 = MinimumFeeRelease`, `1 = RelegationRelease`,
    /// `2 = NonPromotionRelease`, `3 = YearlyWageRisePct`, `4 = PromotionWageRisePct`,
    /// `5 = RelegationWageDropPct`, `8 = SellOnFeePct`, `9 = SellOnProfitPct`,
    /// `16 = MinFeeForeignClubs`, `17 = MinFeeHigherDivision`, `38 = WillLeaveAtEnd`).
    pub clause_type: u8,
    /// Clause monetary amount (GBP) or percentage (`entry + 4`, `i32` LE).
    pub value: i32,
    /// Optional goals/games threshold (`entry + 9`, `u8`).
    pub extra: u8,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ObservedContract {
    pub(super) club: Option<LinkedObject>,
    pub(super) start_date: Option<NaiveDate>,
    pub(super) expiry_date: Option<NaiveDate>,
    pub(super) weekly_wage_gbp: Option<i32>,
    pub(super) squad_number: Option<u8>,
    pub(super) job_type: Option<u8>,
    pub(super) team_status: Option<u8>,
    pub(super) happiness: Option<i8>,
    pub(super) clauses: Vec<ContractClause>,
}

impl ObservedContract {
    pub fn club(&self) -> Option<&LinkedObject> {
        self.club.as_ref()
    }
    pub fn start_date(&self) -> Option<NaiveDate> {
        self.start_date
    }
    pub fn expiry_date(&self) -> Option<NaiveDate> {
        self.expiry_date
    }
    /// Native integer weekly wage in FM2013's internal GBP/week unit (`K+16`).
    pub fn weekly_wage_gbp(&self) -> Option<i32> {
        self.weekly_wage_gbp
    }
    pub fn squad_number(&self) -> Option<u8> {
        self.squad_number
    }
    pub fn job_type(&self) -> Option<u8> {
        self.job_type
    }
    pub fn team_status(&self) -> Option<u8> {
        self.team_status
    }
    pub fn happiness(&self) -> Option<i8> {
        self.happiness
    }
    pub fn clauses(&self) -> &[ContractClause] {
        &self.clauses
    }
    /// Primary `MinimumFeeRelease` clause value in GBP (`clause_type == 0`), if present.
    pub fn minimum_fee_release_gbp(&self) -> Option<i32> {
        self.clauses
            .iter()
            .find(|c| c.clause_type == 0)
            .map(|c| c.value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbilitySummary {
    pub current_ability: i16,
    pub potential_ability: i16,
}

impl AbilitySummary {
    /// Canonical remaining potential matching `managerhub_domain::rca::remaining_potential`:
    /// requires both CA and PA in `1..=200`. Zero PA, negative dynamic PA templates
    /// (`-1..-10`), zero CA, or out-of-range values return `None`.
    /// When `CA > PA` (both in `1..=200`), returns the exact negative delta `PA - CA`.
    pub fn remaining_potential(self) -> Option<i16> {
        ((1..=200).contains(&self.current_ability) && (1..=200).contains(&self.potential_ability))
            .then(|| self.potential_ability - self.current_ability)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HiddenAttributes {
    pub consistency: u8,
    pub dirtiness: u8,
    pub important_matches: u8,
    pub injury_proneness: u8,
    pub versatility: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersonalityAttributes {
    pub adaptability: u8,
    pub ambition: u8,
    pub loyalty: u8,
    pub pressure: u8,
    pub professionalism: u8,
    pub sportsmanship: u8,
    pub temperament: u8,
    pub controversy: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerVitals {
    pub height_cm: i16,
    pub weight_kg: i16,
    pub home_reputation: i16,
    pub current_reputation: i16,
    pub world_reputation: i16,
    pub int_caps: u8,
    pub int_goals: u8,
    pub u21_caps: u8,
    pub u21_goals: u8,
    /// Exact FM2013 64-bit Preferred Moves (PPM) bitmask at `person + 276`.
    pub preferred_moves: u64,
}

impl PlayerVitals {
    /// Low 32 bits (`bits 0..=31`) encoded as signed `i32` for `LiveField::PreferredMovesLow`.
    pub const fn preferred_moves_low(self) -> i32 {
        (self.preferred_moves as u32) as i32
    }

    /// High 32 bits (`bits 32..=63`) encoded as signed `i32` for `LiveField::PreferredMovesHigh`.
    pub const fn preferred_moves_high(self) -> i32 {
        ((self.preferred_moves >> 32) as u32) as i32
    }

    /// Reconstruct full 64-bit PPM bitmask from low/high `i32` halves.
    pub const fn combine_preferred_moves(low: i32, high: i32) -> u64 {
        ((low as u32) as u64) | (((high as u32) as u64) << 32)
    }
}

/// Fields are provisional, not an inferred manager-visible scouting profile.
/// No raw bytes or native addresses are retained.
#[derive(Clone, PartialEq, Eq)]
pub struct EditorValues {
    pub(super) ratings_fingerprint: Option<[u8; 32]>,
    pub(super) ratings: [u8; 49],
    pub(super) positions: [u8; 15],
    pub(super) ability: Option<AbilitySummary>,
    pub(super) hidden: Option<HiddenAttributes>,
    pub(super) personality: Option<PersonalityAttributes>,
    pub(super) vitals: Option<PlayerVitals>,
    pub(super) dynamic: Option<crate::PlayerDynamic>,
    pub(super) active_injuries: Vec<crate::ActiveInjury>,
    pub(super) active_bans: Vec<crate::ActiveBan>,
    pub(super) spoken_languages: Vec<crate::SpokenLanguage>,
    pub(super) relations: Vec<crate::PersonRelation>,
    pub(super) staff_data: Option<crate::StaffAbilityAndRatings>,
    pub(super) staff_roles: Option<crate::StaffRoles>,
    pub(super) birth_date: Option<NaiveDate>,
    pub(super) primary_nation: Option<LinkedObject>,
    pub(super) contracts: ContractObservation,
}

impl std::fmt::Debug for EditorValues {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EditorValues (restricted)")
    }
}

impl EditorValues {
    /// Compare unrounded ratings and positions without exposing native values.
    /// A missing projection can never establish equality.
    pub fn same_rating_inputs(&self, other: &Self) -> bool {
        self.ratings_fingerprint.is_some() && self.ratings_fingerprint == other.ratings_fingerprint
    }

    #[cfg(any(windows, test))]
    pub(crate) fn same_review_inputs(&self, other: &Self) -> bool {
        self.same_rating_inputs(other)
            && self.ability.is_some()
            && self.ability == other.ability
            && self.hidden == other.hidden
            && self.personality == other.personality
            && self.vitals == other.vitals
            && self.dynamic == other.dynamic
            && self.active_injuries == other.active_injuries
    }

    pub fn ability(&self) -> Option<AbilitySummary> {
        self.ability
    }
    pub fn hidden(&self) -> Option<HiddenAttributes> {
        self.hidden
    }
    pub fn personality(&self) -> Option<PersonalityAttributes> {
        self.personality
    }
    pub fn vitals(&self) -> Option<PlayerVitals> {
        self.vitals
    }
    pub fn dynamic(&self) -> Option<crate::PlayerDynamic> {
        self.dynamic
    }
    pub fn active_injuries(&self) -> &[crate::ActiveInjury] {
        &self.active_injuries
    }
    pub fn active_bans(&self) -> &[crate::ActiveBan] {
        &self.active_bans
    }
    pub fn spoken_languages(&self) -> &[crate::SpokenLanguage] {
        &self.spoken_languages
    }
    pub fn relations(&self) -> &[crate::PersonRelation] {
        &self.relations
    }
    pub fn staff_data(&self) -> Option<crate::StaffAbilityAndRatings> {
        self.staff_data
    }
    pub fn staff_roles(&self) -> Option<crate::StaffRoles> {
        self.staff_roles
    }
    pub fn birth_date(&self) -> Option<NaiveDate> {
        self.birth_date
    }
    pub fn primary_nation(&self) -> Option<&LinkedObject> {
        self.primary_nation.as_ref()
    }
    pub fn contracts(&self) -> &ContractObservation {
        &self.contracts
    }
    /// Completed calendar years at the observed game date, not a game-engine age field.
    pub fn calendar_age(&self, as_of: NaiveDate) -> Option<u32> {
        let birth = self.birth_date?;
        if as_of < birth {
            return None;
        }
        let before = (as_of.month(), as_of.day()) < (birth.month(), birth.day());
        u32::try_from(as_of.year() - birth.year() - if before { 1 } else { 0 }).ok()
    }
}

impl CandidatePlayer {
    pub fn uid(&self) -> u32 {
        self.uid
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn kind(&self) -> CandidateKind {
        self.kind
    }

    pub fn club(&self) -> Option<&ClubLink> {
        self.club.as_ref()
    }

    pub fn season_stats(&self) -> Option<&PlayerSeasonStats> {
        self.season_stats.as_deref()
    }

    pub fn editor_values(&self) -> Option<&EditorValues> {
        self.editor.as_deref()
    }

    pub(crate) fn retained_bytes(&self) -> usize {
        use std::mem::size_of;
        let club_bytes = |club: &ClubLink| club.club.name.capacity();
        size_of::<Self>()
            + self.name.capacity()
            + self.club.as_ref().map_or(0, club_bytes)
            + self
                .season_stats
                .as_ref()
                .map_or(0, |_| size_of::<PlayerSeasonStats>())
            + self.editor.as_ref().map_or(0, |editor| {
                let contracts = match &editor.contracts {
                    ContractObservation::Observed(rows) => {
                        rows.capacity() * size_of::<ObservedContract>()
                            + rows
                                .iter()
                                .filter_map(|row| row.club.as_ref())
                                .map(|club| club.name.capacity())
                                .sum::<usize>()
                    }
                    _ => 0,
                };
                size_of::<EditorValues>()
                    + contracts
                    + editor
                        .primary_nation
                        .as_ref()
                        .map_or(0, |nation| nation.name.capacity())
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanStop {
    SelectedMappingsExhausted,
    ByteLimit,
    TimeLimit,
    RecordLimit,
    MatchLimit,
    QueryFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffKind {
    Standalone,
    PlayerStaff,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StaffEditorValues {
    pub(super) birth_date: Option<NaiveDate>,
    pub(super) primary_nation: Option<LinkedObject>,
    pub(super) contracts: ContractObservation,
    pub(super) personality: Option<PersonalityAttributes>,
    pub(super) staff_data: Option<crate::StaffAbilityAndRatings>,
    pub(super) staff_roles: Option<crate::StaffRoles>,
    pub(super) spoken_languages: Vec<crate::SpokenLanguage>,
    pub(super) relations: Vec<crate::PersonRelation>,
}

impl std::fmt::Debug for StaffEditorValues {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StaffEditorValues (restricted)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedStaff {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) club: Option<ClubLink>,
    pub(super) editor: Option<StaffEditorValues>,
}

impl ObservedStaff {
    pub fn uid(&self) -> u32 {
        self.uid
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn club(&self) -> Option<&ClubLink> {
        self.club.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedStadium {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) details: Option<crate::StadiumDetails>,
}

impl ObservedStadium {
    pub fn uid(&self) -> u32 {
        self.uid
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn details(&self) -> Option<crate::StadiumDetails> {
        self.details
    }
}

pub struct StadiumPage<'a> {
    pub rows: Vec<&'a ObservedStadium>,
    pub total: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedNation {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) details: Option<crate::NationDetails>,
}

impl ObservedNation {
    pub fn uid(&self) -> u32 {
        self.uid
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn details(&self) -> Option<crate::NationDetails> {
        self.details
    }
}

pub struct NationPage<'a> {
    pub rows: Vec<&'a ObservedNation>,
    pub total: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedCompetition {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) short_name: Option<String>,
    pub(super) nation_uid: Option<u32>,
    pub(super) details: Option<crate::CompetitionDetails>,
}

impl ObservedCompetition {
    pub fn uid(&self) -> u32 {
        self.uid
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn short_name(&self) -> Option<&str> {
        self.short_name.as_deref()
    }
    pub fn nation_uid(&self) -> Option<u32> {
        self.nation_uid
    }
    pub fn details(&self) -> Option<crate::CompetitionDetails> {
        self.details
    }
}

pub struct CompetitionPage<'a> {
    pub rows: Vec<&'a ObservedCompetition>,
    pub total: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObservedTeam {
    pub(super) uid: u32,
    pub(super) club_uid: u32,
}

impl ObservedTeam {
    pub fn uid(self) -> u32 {
        self.uid
    }
    pub fn club_uid(self) -> u32 {
        self.club_uid
    }
}

pub struct TeamPage<'a> {
    pub rows: Vec<&'a ObservedTeam>,
    pub total: usize,
    pub offset: usize,
}
