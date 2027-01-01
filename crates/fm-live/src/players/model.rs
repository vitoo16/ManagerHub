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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExtendedSeasonStats {
    pub has_extended: bool,
    pub xg_x100: u16,
    pub np_xg_x100: u16,
    pub xa_x100: u16,
    pub shots: u16,
    pub shots_on_target: u16,
    pub dribbles: u16,
    pub key_passes: u16,
    pub progressive_passes: u16,
    pub passes_attempted: u16,
    pub passes_completed: u16,
    pub crosses_attempted: u16,
    pub crosses_completed: u16,
    pub tackles_attempted: u16,
    pub tackles_won: u16,
    pub interceptions: u16,
    pub clearances: u16,
    pub headers_attempted: u16,
    pub headers_won: u16,
    pub fouls_made: u16,
    pub fouls_against: u16,
    pub distance_km_x10: u16,
    pub saves: u16,
    pub xg_prevented_x100: i16,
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
    pub extended: ExtendedSeasonStats,
}

impl SeasonStatLine {
    pub fn appearances(self) -> u16 {
        self.starts.saturating_add(self.subs)
    }

    pub fn average_rating(self) -> Option<f64> {
        (self.rated_appearances > 0 && self.rating_sum_x10 > 0)
            .then(|| f64::from(self.rating_sum_x10) / (f64::from(self.rated_appearances) * 10.0))
    }

    pub fn pass_pct(self) -> Option<f64> {
        pct(
            self.extended.passes_completed,
            self.extended.passes_attempted,
        )
    }

    pub fn cross_pct(self) -> Option<f64> {
        pct(
            self.extended.crosses_completed,
            self.extended.crosses_attempted,
        )
    }

    pub fn tackle_pct(self) -> Option<f64> {
        pct(self.extended.tackles_won, self.extended.tackles_attempted)
    }

    pub fn sot_pct(self) -> Option<f64> {
        pct(self.extended.shots_on_target, self.extended.shots)
    }

    pub fn save_pct(self) -> Option<f64> {
        let faced = self.extended.saves.saturating_add(self.goals_conceded);
        (self.extended.has_extended && faced > 0 && self.extended.saves > 0)
            .then(|| f64::from(self.extended.saves) * 100.0 / f64::from(faced))
    }
}

fn pct(part: u16, total: u16) -> Option<f64> {
    (total > 0).then(|| f64::from(part) * 100.0 / f64::from(total))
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

/// Real in-game club squad tier decoded from SI `TEAM.team_type` (and `max_age` on FM26).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SquadTier {
    /// Senior First Team (`team_type == 0`).
    FirstTeam,
    /// Development / Reserve / B / II / U23 / U21 / U20 squad.
    ReserveOrU23,
    /// Youth academy squad (`U19`, `U18`, `U17`, `U16`).
    YouthU18,
}

/// Verified in-game team assignment decoded from live FM2013/FM2026 `TEAM` memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerTeamMembership {
    pub team_uid: u32,
    pub team_type: u8,
    pub max_age: Option<u8>,
}

impl PlayerTeamMembership {
    /// Classifies an SI `TEAM` record into First Team, U23/U21/Reserves, or U18/U19 Youth.
    #[must_use]
    pub const fn tier(self) -> SquadTier {
        classify_team_tier(self.team_type, self.max_age)
    }

    /// Concise authentic team label derived strictly from decoded SI `team_type` / `max_age`.
    #[must_use]
    pub const fn short_label(self, vi: bool) -> &'static str {
        team_type_short_label(self.team_type, self.max_age, vi)
    }
}

/// Classifies SI `team_type` + optional `max_age` into one of three squad tiers.
#[must_use]
pub const fn classify_team_tier(team_type: u8, max_age: Option<u8>) -> SquadTier {
    match team_type {
        0 => SquadTier::FirstTeam,
        11..=14 => SquadTier::YouthU18,
        1 | 2 | 3 | 9 | 10 | 15 | 16 | 18 | 21 => SquadTier::ReserveOrU23,
        _ => match max_age {
            Some(age) if age <= 19 => SquadTier::YouthU18,
            Some(age) if age <= 23 => SquadTier::ReserveOrU23,
            _ => SquadTier::ReserveOrU23,
        },
    }
}

/// Human-readable short team label (`First Team`, `U23`, `U21`, `U20`, `U19`, `U18`, `B Team`, `Reserves`).
#[must_use]
pub const fn team_type_short_label(team_type: u8, max_age: Option<u8>, vi: bool) -> &'static str {
    match team_type {
        0 => {
            if vi {
                "Đội 1"
            } else {
                "First Team"
            }
        }
        9 => "U23",
        10 | 21 => "U21",
        18 => "U20",
        11 => "U19",
        12 => "U18",
        13 => "U17",
        14 => "U16",
        2 | 3 | 15 => {
            if vi {
                "Đội B / II"
            } else {
                "B / II"
            }
        }
        1 | 16 => {
            if vi {
                "Dự bị"
            } else {
                "Reserves"
            }
        }
        _ => match max_age {
            Some(23) => "U23",
            Some(21) => "U21",
            Some(20) => "U20",
            Some(19) => "U19",
            Some(18) => "U18",
            _ => {
                if vi {
                    "Dự bị"
                } else {
                    "Reserves"
                }
            }
        },
    }
}

/// Football world availability mask (`Men` = 1, `Women` = 2, `Both` = 3).
/// FM2013 records default to `Men`; FM2026 decodes from `PERSON + 0x19` (players)
/// and `STAFF_BASE + 0xEA` (staff).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FootballWorld {
    #[default]
    Men,
    Women,
    Both,
}

impl FootballWorld {
    pub const fn from_mask(mask: u8) -> Self {
        match mask & 0b11 {
            2 => Self::Women,
            3 => Self::Both,
            _ => Self::Men,
        }
    }

    pub const fn from_person_flag(flag: u8) -> Self {
        if (flag & 0x10) != 0 {
            Self::Women
        } else {
            Self::Men
        }
    }

    pub const fn available_in(self, target: Self) -> bool {
        matches!(
            (self, target),
            (Self::Both, _) | (_, Self::Both) | (Self::Men, Self::Men) | (Self::Women, Self::Women)
        )
    }

    pub const fn is_women_only(self) -> bool {
        matches!(self, Self::Women)
    }
}

/// Distinguishes hirable football/backroom staff from club board executives
/// (Chairmen, Owners, Directors) who cannot be hired via FM's in-game Staff Search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StaffBoardRole {
    #[default]
    FootballStaff,
    Chairman,
    Director,
}

impl StaffBoardRole {
    pub const fn is_board_executive(self) -> bool {
        !matches!(self, Self::FootballStaff)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidatePlayer {
    pub(crate) uid: u32,
    pub(crate) name: String,
    pub(crate) kind: CandidateKind,
    pub(crate) club: Option<ClubLink>,
    pub(crate) team: Option<PlayerTeamMembership>,
    pub(crate) world: FootballWorld,
    pub(crate) season_stats: Option<Box<PlayerSeasonStats>>,
    pub(crate) editor: Option<Box<EditorValues>>,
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
    pub(crate) club: LinkedObject,
    pub(crate) relation: ClubRelation,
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
    pub(crate) key: String,
    pub(crate) source_name: String,
    pub(crate) category: AttributeCategory,
    #[cfg(any(windows, test))]
    pub(crate) offset: u32,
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
    pub(crate) key: String,
    pub(crate) native_code: String,
    #[cfg(any(windows, test))]
    pub(crate) offset: u32,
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
    pub(crate) club: Option<LinkedObject>,
    pub(crate) start_date: Option<NaiveDate>,
    pub(crate) expiry_date: Option<NaiveDate>,
    pub(crate) weekly_wage_gbp: Option<i32>,
    pub(crate) squad_number: Option<u8>,
    pub(crate) job_type: Option<u8>,
    pub(crate) team_status: Option<u8>,
    pub(crate) happiness: Option<i8>,
    pub(crate) clauses: Vec<ContractClause>,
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
    pub(crate) ratings_fingerprint: Option<[u8; 32]>,
    pub(crate) ratings: [u8; 49],
    pub(crate) positions: [u8; 15],
    pub(crate) ability: Option<AbilitySummary>,
    pub(crate) hidden: Option<HiddenAttributes>,
    pub(crate) personality: Option<PersonalityAttributes>,
    pub(crate) vitals: Option<PlayerVitals>,
    pub(crate) dynamic: Option<crate::PlayerDynamic>,
    pub(crate) active_injuries: Vec<crate::ActiveInjury>,
    pub(crate) active_bans: Vec<crate::ActiveBan>,
    pub(crate) spoken_languages: Vec<crate::SpokenLanguage>,
    pub(crate) relations: Vec<crate::PersonRelation>,
    pub(crate) staff_data: Option<crate::StaffAbilityAndRatings>,
    pub(crate) staff_roles: Option<crate::StaffRoles>,
    pub(crate) birth_date: Option<NaiveDate>,
    pub(crate) primary_nation: Option<LinkedObject>,
    pub(crate) contracts: ContractObservation,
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

    pub fn team_membership(&self) -> Option<PlayerTeamMembership> {
        self.team
    }

    pub fn world(&self) -> FootballWorld {
        self.world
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
    pub(crate) birth_date: Option<NaiveDate>,
    pub(crate) primary_nation: Option<LinkedObject>,
    pub(crate) contracts: ContractObservation,
    pub(crate) personality: Option<PersonalityAttributes>,
    pub(crate) staff_data: Option<crate::StaffAbilityAndRatings>,
    pub(crate) staff_roles: Option<crate::StaffRoles>,
    pub(crate) spoken_languages: Vec<crate::SpokenLanguage>,
    pub(crate) relations: Vec<crate::PersonRelation>,
}

impl std::fmt::Debug for StaffEditorValues {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StaffEditorValues (restricted)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedStaff {
    pub(crate) uid: u32,
    pub(crate) name: String,
    pub(crate) club: Option<ClubLink>,
    pub(crate) team: Option<PlayerTeamMembership>,
    pub(crate) world: FootballWorld,
    pub(crate) board_role: StaffBoardRole,
    pub(crate) editor: Option<StaffEditorValues>,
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
    pub fn team_membership(&self) -> Option<PlayerTeamMembership> {
        self.team
    }
    pub fn world(&self) -> FootballWorld {
        self.world
    }
    pub fn board_role(&self) -> StaffBoardRole {
        self.board_role
    }
    pub fn is_board_executive(&self) -> bool {
        self.board_role.is_board_executive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedStadium {
    pub(crate) uid: u32,
    pub(crate) name: String,
    pub(crate) details: Option<crate::StadiumDetails>,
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
    pub(crate) uid: u32,
    pub(crate) name: String,
    pub(crate) details: Option<crate::NationDetails>,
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
    pub(crate) uid: u32,
    pub(crate) name: String,
    pub(crate) short_name: Option<String>,
    pub(crate) nation_uid: Option<u32>,
    pub(crate) details: Option<crate::CompetitionDetails>,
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
    pub(crate) uid: u32,
    pub(crate) club_uid: u32,
    pub(crate) team_type: Option<u8>,
    pub(crate) max_age: Option<u8>,
}

impl ObservedTeam {
    pub fn uid(self) -> u32 {
        self.uid
    }
    pub fn club_uid(self) -> u32 {
        self.club_uid
    }
    pub fn team_type(self) -> Option<u8> {
        self.team_type
    }
    pub fn max_age(self) -> Option<u8> {
        self.max_age
    }
    pub fn tier(self) -> Option<SquadTier> {
        self.team_type
            .map(|tt| classify_team_tier(tt, self.max_age))
    }
}

pub struct TeamPage<'a> {
    pub rows: Vec<&'a ObservedTeam>,
    pub total: usize,
    pub offset: usize,
}
