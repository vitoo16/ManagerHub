//! Address-free provisional player projections; exact ratings are editor-preview only.
use crate::{ClubIndex, ObservationMode};
use chrono::{Datelike, NaiveDate};
use serde::Deserialize;
use std::sync::Arc;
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
    uid: u32,
    name: String,
    kind: CandidateKind,
    club: Option<ClubLink>,
    season_stats: Option<Box<PlayerSeasonStats>>,
    editor: Option<Box<EditorValues>>,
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
    club: LinkedObject,
    relation: ClubRelation,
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
    key: String,
    source_name: String,
    category: AttributeCategory,
    #[cfg(any(windows, test))]
    offset: u32,
}

impl AttributeDefinition {
    #[cfg(all(windows, any(test, all(debug_assertions, feature = "watford-qa"))))]
    pub(crate) fn qa_slot(&self) -> Option<usize> {
        let index = usize::try_from(self.offset.checked_sub(32)?).ok()?;
        (15..69).contains(&index).then_some(index)
    }

    #[cfg(all(windows, any(test, all(debug_assertions, feature = "watford-qa"))))]
    pub(crate) fn qa_passing_offset(&self) -> Option<u32> {
        (self.key == "passing" && self.offset == 54).then_some(self.offset)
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
    key: String,
    native_code: String,
    #[cfg(any(windows, test))]
    offset: u32,
}

impl PositionDefinition {
    #[cfg(all(windows, any(test, all(debug_assertions, feature = "watford-qa"))))]
    pub(crate) fn qa_slot(&self) -> Option<usize> {
        let index = usize::try_from(self.offset.checked_sub(32)?).ok()?;
        (index < 15).then_some(index)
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

#[derive(Clone, PartialEq, Eq)]
pub struct ObservedContract {
    club: Option<LinkedObject>,
    start_date: Option<NaiveDate>,
    expiry_date: Option<NaiveDate>,
    weekly_wage_gbp: Option<i32>,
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
}

/// Fields are provisional, not an inferred manager-visible scouting profile.
/// No raw bytes or native addresses are retained.
#[derive(Clone, PartialEq, Eq)]
pub struct EditorValues {
    #[cfg(any(test, all(windows, debug_assertions, feature = "watford-qa")))]
    pub(crate) qa_passing: Option<u8>,
    ratings_fingerprint: Option<[u8; 32]>,
    ratings: [u8; 49],
    positions: [u8; 15],
    ability: Option<AbilitySummary>,
    hidden: Option<HiddenAttributes>,
    personality: Option<PersonalityAttributes>,
    vitals: Option<PlayerVitals>,
    birth_date: Option<NaiveDate>,
    primary_nation: Option<LinkedObject>,
    contracts: ContractObservation,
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
        self.same_rating_inputs(other) && self.ability.is_some() && self.ability == other.ability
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
    birth_date: Option<NaiveDate>,
    primary_nation: Option<LinkedObject>,
    contracts: ContractObservation,
    personality: Option<PersonalityAttributes>,
}

impl std::fmt::Debug for StaffEditorValues {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StaffEditorValues (restricted)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedStaff {
    uid: u32,
    name: String,
    club: Option<ClubLink>,
    editor: Option<StaffEditorValues>,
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
    uid: u32,
    name: String,
}

impl ObservedStadium {
    pub fn uid(&self) -> u32 {
        self.uid
    }
    pub fn name(&self) -> &str {
        &self.name
    }
}

pub struct StadiumPage<'a> {
    pub rows: Vec<&'a ObservedStadium>,
    pub total: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedNation {
    uid: u32,
    name: String,
}

impl ObservedNation {
    pub fn uid(&self) -> u32 {
        self.uid
    }
    pub fn name(&self) -> &str {
        &self.name
    }
}

pub struct NationPage<'a> {
    pub rows: Vec<&'a ObservedNation>,
    pub total: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedCompetition {
    uid: u32,
    name: String,
    short_name: Option<String>,
    nation_uid: Option<u32>,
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
}

pub struct CompetitionPage<'a> {
    pub rows: Vec<&'a ObservedCompetition>,
    pub total: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObservedTeam {
    uid: u32,
    club_uid: u32,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FamilyDiagnostics {
    pub encountered: usize,
    pub accepted: usize,
    pub duplicates: usize,
    pub rejected: usize,
    pub limit_reached: bool,
    pub marker_unavailable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectFamily {
    Player,
    PlayerStaff,
    StandaloneStaff,
    Team,
    Stadium,
    Nation,
    Competition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FamilyCoverage {
    MarkerUnavailable,
    Partial,
    SelectedMappingsExhausted,
}

pub enum PlayerUidLookup<'a> {
    Observed(&'a CandidatePlayer),
    MissingFromPartialIndex,
    MissingFromSelectedMappings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GraphDiagnostics {
    pub player: FamilyDiagnostics,
    pub player_staff: FamilyDiagnostics,
    pub standalone_staff: FamilyDiagnostics,
    pub team: FamilyDiagnostics,
    pub stadium: FamilyDiagnostics,
    pub nation: FamilyDiagnostics,
    pub competition: FamilyDiagnostics,
    pub clubs_indexed: usize,
    pub clubs_conflicted: usize,
    pub player_links_unknown: usize,
    pub player_links_conflicted: usize,
    pub unresolved_player_clubs: usize,
    pub unresolved_staff_clubs: usize,
    pub unresolved_comp_nations: usize,
    pub comp_nation_targets_missing: usize,
    pub team_club_targets_missing: usize,
}

#[cfg(any(windows, test))]
pub(crate) fn insert_player_with_dedup<T>(
    records: &mut std::collections::BTreeMap<u32, (CandidatePlayer, T)>,
    duplicates: &mut std::collections::BTreeSet<u32>,
    diagnostics: &mut GraphDiagnostics,
    duplicate_total: &mut usize,
    record: CandidatePlayer,
    aux: T,
) {
    let uid = record.uid();
    let kind = record.kind();
    let bump = |diag: &mut GraphDiagnostics, k: CandidateKind| match k {
        CandidateKind::Player => diag.player.duplicates += 1,
        CandidateKind::PlayerStaff => diag.player_staff.duplicates += 1,
    };
    if duplicates.contains(&uid) {
        *duplicate_total += 1;
        bump(diagnostics, kind);
    } else if let Some((removed, _)) = records.remove(&uid) {
        // Attribute each colliding record to its own original family.
        duplicates.insert(uid);
        *duplicate_total += 2;
        bump(diagnostics, removed.kind());
        bump(diagnostics, kind);
    } else {
        records.insert(uid, (record, aux));
    }
}

impl GraphDiagnostics {
    /// Total unique person identities without double-counting dual PlayerStaff.
    pub fn unique_persons(&self) -> usize {
        self.player.accepted + self.player_staff.accepted + self.standalone_staff.accepted
    }

    pub fn any_limit_reached(&self) -> bool {
        self.player.limit_reached
            || self.player_staff.limit_reached
            || self.standalone_staff.limit_reached
            || self.team.limit_reached
            || self.stadium.limit_reached
            || self.nation.limit_reached
            || self.competition.limit_reached
    }
}

fn contains_ci(haystack: &str, needle_lower: &str, ascii_needle: bool) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if ascii_needle && haystack.is_ascii() {
        let nb = needle_lower.as_bytes();
        let hb = haystack.as_bytes();
        return hb.len() >= nb.len() && hb.windows(nb.len()).any(|w| w.eq_ignore_ascii_case(nb));
    }
    haystack.to_lowercase().contains(needle_lower)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterObservation {
    pub(crate) players: Arc<[CandidatePlayer]>,
    pub(crate) projection: Option<crate::PlayerProjection>,
    pub(crate) standalone_staff: Vec<ObservedStaff>,
    pub(crate) stadiums: Vec<ObservedStadium>,
    pub(crate) nations: Vec<ObservedNation>,
    pub(crate) competitions: Vec<ObservedCompetition>,
    pub(crate) teams: Vec<ObservedTeam>,
    pub(crate) clubs: ClubIndex,
    pub(crate) diagnostics: GraphDiagnostics,
    pub(crate) mode: ObservationMode,
    pub(crate) attributes: Vec<AttributeDefinition>,
    pub(crate) positions: Vec<PositionDefinition>,
    pub(crate) attempted_bytes: u64,
    pub(crate) matches: usize,
    pub(crate) rejected: usize,
    pub(crate) duplicate_records: usize,
    pub(crate) read_faults: usize,
    pub(crate) stop: ScanStop,
}

pub struct PlayerPage<'a> {
    pub rows: Vec<&'a CandidatePlayer>,
    pub total: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PlayerOrder {
    #[default]
    Uid,
    Name,
}

pub struct PlayerSearch {
    source: Arc<[CandidatePlayer]>,
    query: String,
    family: Option<CandidateKind>,
    order: PlayerOrder,
}

pub struct PlayerSearchResult {
    source: Arc<[CandidatePlayer]>,
    // An unfiltered UID-ordered result pages directly into the canonical index.
    matching: Option<Vec<u32>>,
}

impl PlayerSearch {
    pub fn run(
        self,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<PlayerSearchResult, crate::LiveError> {
        use crate::check_cancel;
        check_cancel(cancel)?;
        // Explicit UID queries use the sorted compact identity index directly. Bare
        // numeric queries retain their existing UID-or-name-substring semantics.
        if let Some(exact) = self.query.strip_prefix("uid:") {
            let matching = exact
                .trim()
                .parse::<u32>()
                .ok()
                .and_then(|uid| {
                    self.source
                        .binary_search_by_key(&uid, CandidatePlayer::uid)
                        .ok()
                })
                .filter(|&index| {
                    self.family
                        .is_none_or(|family| self.source[index].kind() == family)
                })
                .map_or_else(Vec::new, |index| vec![index as u32]);
            check_cancel(cancel)?;
            return Ok(PlayerSearchResult {
                source: self.source,
                matching: Some(matching),
            });
        }
        let mut matching = None;
        if !self.query.is_empty() || self.family.is_some() || self.order != PlayerOrder::Uid {
            let mut hits = Vec::new();
            let ascii = self.query.is_ascii();
            let uid = self.query.parse::<u32>().ok();
            for (index, records) in self.source.chunks(1024).enumerate() {
                check_cancel(cancel)?;
                hits.extend(records.iter().enumerate().filter_map(|(offset, player)| {
                    let matches = self.family.is_none_or(|family| player.kind() == family)
                        && (uid == Some(player.uid())
                            || contains_ci(player.name(), &self.query, ascii));
                    matches.then_some((index * 1024 + offset) as u32)
                }));
            }
            if self.order == PlayerOrder::Name {
                // Fold each hit once. The normalized sort keys live only for this query.
                let mut sortable = Vec::with_capacity(hits.len());
                for chunk in hits.chunks(1024) {
                    check_cancel(cancel)?;
                    sortable.extend(
                        chunk.iter().map(|&index| {
                            (self.source[index as usize].name().to_lowercase(), index)
                        }),
                    );
                }
                check_cancel(cancel)?;
                sortable.sort_unstable();
                check_cancel(cancel)?;
                hits = sortable.into_iter().map(|(_, index)| index).collect();
            }
            matching = Some(hits);
        }
        check_cancel(cancel)?;
        Ok(PlayerSearchResult {
            source: self.source,
            matching,
        })
    }
}

impl PlayerSearchResult {
    pub fn page<'a>(
        &self,
        roster: &'a RosterObservation,
        offset: usize,
        limit: usize,
    ) -> Option<PlayerPage<'a>> {
        if !Arc::ptr_eq(&self.source, &roster.players) || limit == 0 || limit > 100 {
            return None;
        }
        let total = self
            .matching
            .as_ref()
            .map_or(roster.players.len(), Vec::len);
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let end = offset.saturating_add(limit).min(total);
        let rows = match &self.matching {
            Some(matching) => matching[offset..end]
                .iter()
                .map(|&index| &roster.players[index as usize])
                .collect(),
            None => roster.players[offset..end].iter().collect(),
        };
        Some(PlayerPage {
            rows,
            total,
            offset,
        })
    }
}

#[derive(Clone, Copy)]
enum StaffSource<'a> {
    Dual(&'a CandidatePlayer),
    Standalone(&'a ObservedStaff),
}

/// Staff projection for either a standalone ACTUAL_NON_PLAYER or the staff
/// facet of a dual PlayerStaff person. No job, coaching, or staff CA/PA
/// inference is performed.
#[derive(Clone, Copy)]
pub struct StaffFacet<'a> {
    source: StaffSource<'a>,
    mode: ObservationMode,
}

impl<'a> StaffFacet<'a> {
    fn from_player(person: &'a CandidatePlayer, mode: ObservationMode) -> Option<Self> {
        (person.kind() == CandidateKind::PlayerStaff).then_some(Self {
            source: StaffSource::Dual(person),
            mode,
        })
    }

    fn from_standalone(staff: &'a ObservedStaff, mode: ObservationMode) -> Self {
        Self {
            source: StaffSource::Standalone(staff),
            mode,
        }
    }

    pub fn kind(self) -> StaffKind {
        match self.source {
            StaffSource::Dual(_) => StaffKind::PlayerStaff,
            StaffSource::Standalone(_) => StaffKind::Standalone,
        }
    }

    pub fn uid(self) -> u32 {
        match self.source {
            StaffSource::Dual(p) => p.uid(),
            StaffSource::Standalone(s) => s.uid(),
        }
    }

    pub fn name(self) -> &'a str {
        match self.source {
            StaffSource::Dual(p) => p.name(),
            StaffSource::Standalone(s) => s.name(),
        }
    }

    /// This link originates in the first contract vector slot; it has not been
    /// classified as a verified staff employer.
    pub fn club(self) -> Option<&'a ClubLink> {
        match self.source {
            StaffSource::Dual(p) => p.club(),
            StaffSource::Standalone(s) => s.club(),
        }
    }

    pub fn birth_date(self) -> Option<NaiveDate> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        match self.source {
            StaffSource::Dual(p) => p.editor_values()?.birth_date(),
            StaffSource::Standalone(s) => s.editor.as_ref()?.birth_date,
        }
    }

    pub fn calendar_age(self, as_of: NaiveDate) -> Option<u32> {
        let birth = self.birth_date()?;
        if as_of < birth {
            return None;
        }
        let before = (as_of.month(), as_of.day()) < (birth.month(), birth.day());
        u32::try_from(as_of.year() - birth.year() - if before { 1 } else { 0 }).ok()
    }

    pub fn primary_nation(self) -> Option<&'a LinkedObject> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        match self.source {
            StaffSource::Dual(p) => p.editor_values()?.primary_nation(),
            StaffSource::Standalone(s) => s.editor.as_ref()?.primary_nation.as_ref(),
        }
    }

    pub fn contracts(self) -> Option<&'a ContractObservation> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        match self.source {
            StaffSource::Dual(p) => Some(p.editor_values()?.contracts()),
            StaffSource::Standalone(s) => Some(&s.editor.as_ref()?.contracts),
        }
    }

    pub fn personality(self) -> Option<PersonalityAttributes> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        match self.source {
            StaffSource::Dual(p) => p.editor_values()?.personality(),
            StaffSource::Standalone(s) => s.editor.as_ref()?.personality,
        }
    }
}

pub struct StaffPage<'a> {
    pub rows: Vec<StaffFacet<'a>>,
    pub total: usize,
    pub offset: usize,
}

impl RosterObservation {
    pub fn mode(&self) -> ObservationMode {
        self.mode
    }

    pub fn diagnostics(&self) -> &GraphDiagnostics {
        &self.diagnostics
    }

    pub fn family_coverage(&self, family: ObjectFamily) -> FamilyCoverage {
        let diagnostics = match family {
            ObjectFamily::Player => &self.diagnostics.player,
            ObjectFamily::PlayerStaff => &self.diagnostics.player_staff,
            ObjectFamily::StandaloneStaff => &self.diagnostics.standalone_staff,
            ObjectFamily::Team => &self.diagnostics.team,
            ObjectFamily::Stadium => &self.diagnostics.stadium,
            ObjectFamily::Nation => &self.diagnostics.nation,
            ObjectFamily::Competition => &self.diagnostics.competition,
        };
        if diagnostics.marker_unavailable {
            FamilyCoverage::MarkerUnavailable
        } else if self.stop != ScanStop::SelectedMappingsExhausted
            || self.read_faults != 0
            || diagnostics.limit_reached
            || diagnostics.rejected != 0
            || diagnostics.duplicates != 0
        {
            FamilyCoverage::Partial
        } else {
            FamilyCoverage::SelectedMappingsExhausted
        }
    }

    pub fn lookup_player_uid(&self, uid: u32) -> PlayerUidLookup<'_> {
        if let Some(player) = self.player(uid) {
            PlayerUidLookup::Observed(player)
        } else if [ObjectFamily::Player, ObjectFamily::PlayerStaff]
            .into_iter()
            .all(|family| self.family_coverage(family) == FamilyCoverage::SelectedMappingsExhausted)
        {
            PlayerUidLookup::MissingFromSelectedMappings
        } else {
            PlayerUidLookup::MissingFromPartialIndex
        }
    }

    pub fn player(&self, uid: u32) -> Option<&CandidatePlayer> {
        if let Some(player) = self.projection.as_ref().and_then(|rows| rows.player(uid)) {
            return Some(player);
        }
        self.players
            .binary_search_by_key(&uid, CandidatePlayer::uid)
            .ok()
            .map(|i| &self.players[i])
    }

    pub fn prepare_player_search(
        &self,
        query: &str,
        family: Option<CandidateKind>,
        order: PlayerOrder,
    ) -> Option<PlayerSearch> {
        if query.len() > 512 {
            return None;
        }
        Some(PlayerSearch {
            source: Arc::clone(&self.players),
            query: query.trim().to_lowercase(),
            family,
            order,
        })
    }

    /// Snapshot-local convenience for one page. Reuse the query result to navigate.
    pub fn browse(&self, query: &str, offset: usize, limit: usize) -> Option<PlayerPage<'_>> {
        self.prepare_player_search(query, None, PlayerOrder::Uid)?
            .run(&std::sync::atomic::AtomicBool::new(false))
            .ok()?
            .page(self, offset, limit)
    }

    pub fn staff(&self, uid: u32) -> Option<StaffFacet<'_>> {
        if let Some(player) = self.player(uid)
            && let Some(facet) = StaffFacet::from_player(player, self.mode)
        {
            return Some(facet);
        }
        self.standalone_staff
            .binary_search_by_key(&uid, ObservedStaff::uid)
            .ok()
            .map(|i| StaffFacet::from_standalone(&self.standalone_staff[i], self.mode))
    }

    pub fn staff_count(&self) -> usize {
        self.standalone_staff.len()
            + self
                .players
                .iter()
                .filter(|player| player.kind() == CandidateKind::PlayerStaff)
                .count()
    }

    /// Paginate retained standalone Staff and dual PlayerStaff records in UID order
    /// via a sorted two-way merge without sorting on every call.
    pub fn browse_staff(&self, query: &str, offset: usize, limit: usize) -> Option<StaffPage<'_>> {
        if query.len() > 512 || limit == 0 || limit > 100 {
            return None;
        }
        let query = query.trim().to_lowercase();
        let ascii = query.is_ascii();
        let uid = query.parse::<u32>().ok();
        let matches = |staff: StaffFacet<'_>| {
            query.is_empty() || uid == Some(staff.uid()) || contains_ci(staff.name(), &query, ascii)
        };
        let mut total = 0usize;
        for player in self.players.iter() {
            if let Some(staff) = StaffFacet::from_player(player, self.mode)
                && matches(staff)
            {
                total += 1;
            }
        }
        for staff in &self.standalone_staff {
            if matches(StaffFacet::from_standalone(staff, self.mode)) {
                total += 1;
            }
        }
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let mut dual_iter = self
            .players
            .iter()
            .filter_map(|p| StaffFacet::from_player(p, self.mode))
            .filter(|&s| matches(s))
            .peekable();
        let mut stand_iter = self
            .standalone_staff
            .iter()
            .map(|s| StaffFacet::from_standalone(s, self.mode))
            .filter(|&s| matches(s))
            .peekable();
        let mut rows = Vec::with_capacity(limit.min(total.saturating_sub(offset)));
        let mut seen = 0usize;
        while rows.len() < limit {
            let next = match (dual_iter.peek(), stand_iter.peek()) {
                (Some(d), Some(s)) if d.uid() <= s.uid() => dual_iter.next(),
                (Some(_), Some(_)) => stand_iter.next(),
                (Some(_), None) => dual_iter.next(),
                (None, Some(_)) => stand_iter.next(),
                (None, None) => None,
            };
            let Some(item) = next else {
                break;
            };
            if seen >= offset {
                rows.push(item);
            }
            seen += 1;
        }
        Some(StaffPage {
            rows,
            total,
            offset,
        })
    }

    pub fn stadiums(&self) -> &[ObservedStadium] {
        &self.stadiums
    }

    pub fn stadium(&self, uid: u32) -> Option<&ObservedStadium> {
        self.stadiums
            .binary_search_by_key(&uid, ObservedStadium::uid)
            .ok()
            .map(|i| &self.stadiums[i])
    }

    pub fn browse_stadiums(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> Option<StadiumPage<'_>> {
        if query.len() > 512 || limit == 0 || limit > 100 {
            return None;
        }
        let query = query.trim().to_lowercase();
        let ascii = query.is_ascii();
        let uid = query.parse::<u32>().ok();
        let matches = |stadium: &&ObservedStadium| {
            query.is_empty()
                || uid == Some(stadium.uid())
                || contains_ci(stadium.name(), &query, ascii)
        };
        let total = self.stadiums.iter().filter(matches).count();
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let rows = self
            .stadiums
            .iter()
            .filter(matches)
            .skip(offset)
            .take(limit)
            .collect();
        Some(StadiumPage {
            rows,
            total,
            offset,
        })
    }

    pub fn nations(&self) -> &[ObservedNation] {
        &self.nations
    }

    pub fn nation(&self, uid: u32) -> Option<&ObservedNation> {
        self.nations
            .binary_search_by_key(&uid, ObservedNation::uid)
            .ok()
            .map(|i| &self.nations[i])
    }

    pub fn browse_nations(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> Option<NationPage<'_>> {
        if query.len() > 512 || limit == 0 || limit > 100 {
            return None;
        }
        let query = query.trim().to_lowercase();
        let ascii = query.is_ascii();
        let uid = query.parse::<u32>().ok();
        let matches = |nation: &&ObservedNation| {
            query.is_empty()
                || uid == Some(nation.uid())
                || contains_ci(nation.name(), &query, ascii)
        };
        let total = self.nations.iter().filter(matches).count();
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let rows = self
            .nations
            .iter()
            .filter(matches)
            .skip(offset)
            .take(limit)
            .collect();
        Some(NationPage {
            rows,
            total,
            offset,
        })
    }

    pub fn competitions(&self) -> &[ObservedCompetition] {
        &self.competitions
    }

    pub fn competition(&self, uid: u32) -> Option<&ObservedCompetition> {
        self.competitions
            .binary_search_by_key(&uid, ObservedCompetition::uid)
            .ok()
            .map(|i| &self.competitions[i])
    }

    pub fn browse_competitions(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> Option<CompetitionPage<'_>> {
        if query.len() > 512 || limit == 0 || limit > 100 {
            return None;
        }
        let query = query.trim().to_lowercase();
        let ascii = query.is_ascii();
        let uid = query.parse::<u32>().ok();
        let matches = |comp: &&ObservedCompetition| {
            query.is_empty()
                || uid == Some(comp.uid())
                || contains_ci(comp.name(), &query, ascii)
                || comp
                    .short_name()
                    .is_some_and(|s| contains_ci(s, &query, ascii))
        };
        let total = self.competitions.iter().filter(matches).count();
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let rows = self
            .competitions
            .iter()
            .filter(matches)
            .skip(offset)
            .take(limit)
            .collect();
        Some(CompetitionPage {
            rows,
            total,
            offset,
        })
    }

    pub fn teams(&self) -> &[ObservedTeam] {
        &self.teams
    }

    pub fn team(&self, uid: u32) -> Option<&ObservedTeam> {
        self.teams
            .binary_search_by_key(&uid, |team| team.uid())
            .ok()
            .map(|i| &self.teams[i])
    }

    pub fn club_teams(&self, club_uid: u32) -> Vec<ObservedTeam> {
        self.teams
            .iter()
            .copied()
            .filter(|team| team.club_uid() == club_uid)
            .collect()
    }

    pub fn browse_teams(&self, query: &str, offset: usize, limit: usize) -> Option<TeamPage<'_>> {
        if query.len() > 512 || limit == 0 || limit > 100 {
            return None;
        }
        let query = query.trim().to_lowercase();
        let ascii = query.is_ascii();
        let uid = query.parse::<u32>().ok();
        let matches = |team: &&ObservedTeam| {
            query.is_empty()
                || uid == Some(team.uid())
                || uid == Some(team.club_uid())
                || self
                    .clubs
                    .club(team.club_uid())
                    .is_some_and(|club| contains_ci(club.club().name(), &query, ascii))
        };
        let total = self.teams.iter().filter(matches).count();
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let rows = self
            .teams
            .iter()
            .filter(matches)
            .skip(offset)
            .take(limit)
            .collect();
        Some(TeamPage {
            rows,
            total,
            offset,
        })
    }

    pub fn ratings(&self, uid: u32) -> Option<impl Iterator<Item = (&AttributeDefinition, u8)>> {
        if self.mode != ObservationMode::EditorPreview
            || self
                .projection
                .as_ref()
                .is_some_and(|projection| !projection.fields().contains(PlayerFields::RATINGS))
        {
            return None;
        }
        self.ratings_for(self.player(uid)?)
    }

    pub fn familiarity(&self, uid: u32) -> Option<impl Iterator<Item = (&PositionDefinition, u8)>> {
        if self.mode != ObservationMode::EditorPreview
            || self
                .projection
                .as_ref()
                .is_some_and(|projection| !projection.fields().contains(PlayerFields::RATINGS))
        {
            return None;
        }
        self.familiarity_for(self.player(uid)?)
    }

    /// Label ratings on a row supplied by this roster or its bound projection batch.
    pub fn ratings_for<'a>(
        &'a self,
        player: &'a CandidatePlayer,
    ) -> Option<impl Iterator<Item = (&'a AttributeDefinition, u8)> + 'a> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        let values = player.editor_values()?;
        Some(self.attributes.iter().zip(values.ratings.iter().copied()))
    }

    /// Label position ratings without looking up an identity-only row.
    pub fn familiarity_for<'a>(
        &'a self,
        player: &'a CandidatePlayer,
    ) -> Option<impl Iterator<Item = (&'a PositionDefinition, u8)> + 'a> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        let values = player.editor_values()?;
        Some(self.positions.iter().zip(values.positions.iter().copied()))
    }

    pub fn clubs(&self) -> &ClubIndex {
        &self.clubs
    }

    /// Only links from the retained candidate cohort, never a full squad.
    pub fn club_players(&self, uid: u32, offset: usize, limit: usize) -> Option<PlayerPage<'_>> {
        if limit == 0 || limit > 100 {
            return None;
        }
        let club = self.clubs.club(uid)?;
        let total = club.player_uids().len();
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let rows = club
            .player_uids()
            .iter()
            .skip(offset)
            .take(limit)
            .map(|uid| self.player(*uid))
            .collect::<Option<Vec<_>>>()?;
        Some(PlayerPage {
            rows,
            total,
            offset,
        })
    }

    pub fn players(&self) -> &[CandidatePlayer] {
        &self.players
    }

    pub fn attempted_bytes(&self) -> u64 {
        self.attempted_bytes
    }

    pub fn matches(&self) -> usize {
        self.matches
    }

    pub fn rejected(&self) -> usize {
        self.rejected
    }

    pub fn duplicate_records(&self) -> usize {
        self.duplicate_records
    }

    pub fn read_faults(&self) -> usize {
        self.read_faults
    }

    pub fn stop(&self) -> ScanStop {
        self.stop
    }
}

#[cfg(feature = "test-fixtures")]
#[derive(Clone)]
pub struct SyntheticPlayerFixture {
    pub uid: u32,
    pub name: String,
    pub kind: CandidateKind,
    pub ratings: Vec<(&'static str, u8)>,
    pub positions: Vec<(&'static str, u8)>,
    pub ability: Option<AbilitySummary>,
    pub club: Option<(u32, String, ClubRelation)>,
    pub birth_date: Option<NaiveDate>,
    pub season_stats: Option<PlayerSeasonStats>,
    pub contracts: ContractObservation,
}

#[cfg(feature = "test-fixtures")]
impl Default for SyntheticPlayerFixture {
    fn default() -> Self {
        Self {
            uid: 1,
            name: "Synthetic Player".into(),
            kind: CandidateKind::Player,
            ratings: Vec::new(),
            positions: Vec::new(),
            ability: None,
            club: None,
            birth_date: None,
            season_stats: None,
            contracts: ContractObservation::Unavailable,
        }
    }
}

#[cfg(feature = "test-fixtures")]
impl ObservedContract {
    pub fn synthetic_for_tests(
        club: Option<(u32, &str)>,
        start_date: Option<NaiveDate>,
        expiry_date: Option<NaiveDate>,
        weekly_wage_gbp: Option<i32>,
    ) -> Self {
        Self {
            club: club.map(|(uid, name)| LinkedObject {
                uid,
                name: name.to_owned(),
            }),
            start_date,
            expiry_date,
            weekly_wage_gbp,
        }
    }
}

#[cfg(feature = "test-fixtures")]
impl RosterObservation {
    /// Synthetic test-only fixture backed by the canonical FM2013 live profile definitions.
    /// Respects `ObservationMode::Public` isolation identically to live decoding.
    pub fn synthetic_player_fixture(
        mode: ObservationMode,
        fixtures: Vec<SyntheticPlayerFixture>,
    ) -> Self {
        #[derive(serde::Deserialize)]
        struct ProfileDefs {
            attributes: Vec<AttributeDefinition>,
            positions: Vec<PositionDefinition>,
        }
        let defs: ProfileDefs = serde_json::from_str(include_str!(
            "../../../packages/domain/src/fm2013-live-profile.json"
        ))
        .expect("embedded FM2013 live profile JSON must parse");
        let mut players: Vec<CandidatePlayer> = fixtures
            .into_iter()
            .map(|f| {
                let editor = (mode == ObservationMode::EditorPreview).then(|| {
                    let ratings: [u8; 49] = defs
                        .attributes
                        .iter()
                        .map(|def| {
                            f.ratings
                                .iter()
                                .find(|(k, _)| *k == def.key)
                                .map(|(_, v)| *v)
                                .unwrap_or(0)
                        })
                        .collect::<Vec<_>>()
                        .try_into()
                        .expect("FM2013 live profile has exactly 49 attributes");
                    let positions: [u8; 15] = defs
                        .positions
                        .iter()
                        .map(|def| {
                            f.positions
                                .iter()
                                .find(|(k, _)| *k == def.native_code)
                                .map(|(_, v)| *v)
                                .unwrap_or(0)
                        })
                        .collect::<Vec<_>>()
                        .try_into()
                        .expect("FM2013 live profile has exactly 15 positions");
                    Box::new(EditorValues {
                        #[cfg(any(test, all(windows, debug_assertions, feature = "watford-qa")))]
                        qa_passing: None,
                        ratings_fingerprint: None,
                        ratings,
                        positions,
                        ability: f.ability,
                        hidden: None,
                        personality: None,
                        vitals: None,
                        birth_date: f.birth_date,
                        primary_nation: None,
                        contracts: f.contracts,
                    })
                });
                CandidatePlayer {
                    uid: f.uid,
                    name: f.name,
                    kind: f.kind,
                    club: f.club.map(|(uid, name, relation)| ClubLink {
                        club: LinkedObject { uid, name },
                        relation,
                    }),
                    season_stats: f.season_stats.map(Box::new),
                    editor,
                }
            })
            .collect();
        players.sort_by_key(CandidatePlayer::uid);
        let mut diagnostics = GraphDiagnostics::default();
        for p in &players {
            if p.kind == CandidateKind::PlayerStaff {
                diagnostics.player_staff.encountered += 1;
                diagnostics.player_staff.accepted += 1;
            } else {
                diagnostics.player.encountered += 1;
                diagnostics.player.accepted += 1;
            }
        }
        let matches = players.len();
        let clubs = ClubIndex::build(&players);
        diagnostics.clubs_indexed = clubs.rows().len();
        diagnostics.clubs_conflicted = clubs.conflicted_club_uids();
        diagnostics.player_links_unknown = clubs.unknown_player_links();
        diagnostics.player_links_conflicted = clubs.conflicted_player_links();
        Self {
            players: players.into(),
            projection: None,
            standalone_staff: Vec::new(),
            stadiums: Vec::new(),
            nations: Vec::new(),
            competitions: Vec::new(),
            teams: Vec::new(),
            clubs,
            diagnostics,
            mode,
            attributes: defs.attributes,
            positions: defs.positions,
            attempted_bytes: 0,
            matches,
            rejected: 0,
            duplicate_records: 0,
            read_faults: 0,
            stop: ScanStop::SelectedMappingsExhausted,
        }
    }
}

#[cfg(any(windows, test))]
mod decode {
    use super::*;
    use serde::Deserialize;

    // Exact-build coordinates corroborated by the prior file-derived RTTI discovery.
    pub(crate) const PLAYER_MARKER_RVA: u32 = 34_118_796;
    pub(crate) const DUAL_MARKER_RVA: u32 = 34_449_828;
    pub(crate) const STAFF_MARKER_RVA: u32 = 34_078_900;
    pub(crate) const STAFF_PERSON_OFFSET: u32 = 100;
    pub(crate) const STAFF_DECORATED_NAME: &str = ".?AVACTUAL_NON_PLAYER@@";
    pub(crate) const STADIUM_MARKER_RVA: u32 = 34_368_020;
    pub(crate) const STADIUM_DECORATED_NAME: &str = ".?AVSTADIUM@@";
    pub(crate) const NATION_MARKER_RVA: u32 = 34_123_580;
    pub(crate) const NATION_DECORATED_NAME: &str = ".?AVNATION@@";
    pub(crate) const COMP_MARKER_RVA: u32 = 33_348_804;
    pub(crate) const COMP_DECORATED_NAME: &str = ".?AVCOMP@@";
    pub(crate) const TEAM_MARKER_RVA: u32 = 34_116_580;
    pub(crate) const TEAM_DECORATED_NAME: &str = ".?AVTEAM@@";
    const PLAYER_STATS_INFO_VTABLE_RVA: u32 = 0x01FC_DBB8;
    const PLAYER_STATS_VTABLE_RVA: u32 = 0x01FC_DBA0;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub(crate) struct NativeKind {
        pub decorated_name: String,
        pub person_offset: u32,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub(crate) struct NativeKinds {
        pub player: NativeKind,
        pub player_staff: NativeKind,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub(crate) struct ScanLimits {
        pub max_bytes: u64,
        pub max_duration_ms: u64,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub(crate) struct BiographyLayout {
        birth_date_offset: u32,
        primary_nation_offset: u32,
        nation_id_offset: u32,
        nation_name_pointer_offset: u32,
    }

    impl BiographyLayout {
        pub(crate) fn valid(&self) -> bool {
            self.birth_date_offset == 80
                && self.primary_nation_offset == 108
                && self.nation_id_offset == 20
                && self.nation_name_pointer_offset == 32
        }
    }

    pub(crate) fn valid_layout(
        kinds: &NativeKinds,
        limits: &ScanLimits,
        attributes: &[AttributeDefinition],
        positions: &[PositionDefinition],
        image_size: u32,
    ) -> bool {
        let unique_offsets = |offsets: Vec<u32>, start: u32, end: u32, count: usize| {
            offsets.len() == count
                && offsets.iter().all(|offset| (start..=end).contains(offset))
                && offsets
                    .into_iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    == count
        };
        let unique_keys = |keys: Vec<&str>, count| {
            keys.len() == count
                && keys.iter().all(|k| !k.is_empty() && k.len() <= 64)
                && keys
                    .into_iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    == count
        };
        kinds.player.person_offset == 356
            && kinds.player.decorated_name == ".?AVACTUAL_PLAYER@@"
            && kinds.player_staff.person_offset == 452
            && kinds.player_staff.decorated_name == ".?AVACTUAL_PLAYER_AND_NON_PLAYER@@"
            && PLAYER_MARKER_RVA + 12 <= image_size
            && DUAL_MARKER_RVA + 12 <= image_size
            && (4..=1_073_741_824).contains(&limits.max_bytes)
            && (1..=20_000).contains(&limits.max_duration_ms)
            && unique_offsets(attributes.iter().map(|f| f.offset).collect(), 47, 100, 49)
            && unique_offsets(positions.iter().map(|f| f.offset).collect(), 32, 46, 15)
            && unique_keys(attributes.iter().map(|f| f.key.as_str()).collect(), 49)
            && unique_keys(positions.iter().map(|f| f.key.as_str()).collect(), 15)
            && attributes
                .iter()
                .all(|f| !f.source_name.is_empty() && f.source_name.len() <= 64)
            && positions
                .iter()
                .all(|f| !f.native_code.is_empty() && f.native_code.len() <= 4)
    }

    pub(crate) fn pointer(value: u32) -> Option<u32> {
        ((0x10000..=0xfffff000).contains(&value) && value.is_multiple_of(4)).then_some(value)
    }

    pub(crate) fn word(read: &mut impl FnMut(u32, &mut [u8]) -> bool, address: u32) -> Option<u32> {
        let mut buf = [0; 4];
        read(address, &mut buf).then(|| u32::from_le_bytes(buf))
    }

    fn name(read: &mut impl FnMut(u32, &mut [u8]) -> bool, slot: u32) -> Option<String> {
        let object = pointer(word(read, slot)?)?;
        let header = pointer(word(read, object.checked_add(40)?)?)?;
        let value = header_name(read, header, 64)?;
        if word(read, slot)? != object || word(read, object.checked_add(40)?)? != header {
            return None;
        }
        Some(value)
    }

    fn header_name(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        header: u32,
        maximum: u8,
    ) -> Option<String> {
        let header = pointer(header)?;
        let mut prefix = [0; 4];
        if !read(header, &mut prefix) || prefix[0] != 1 || !(1..=maximum).contains(&prefix[1]) {
            return None;
        }
        let mut bytes = [0; 256];
        let len = usize::from(prefix[1]) * 2;
        if !read(header.checked_add(4)?, &mut bytes[..len]) {
            return None;
        }
        let mut repeat = [0; 4];
        if !read(header, &mut repeat) || prefix != repeat {
            return None;
        }
        let units: Vec<_> = bytes[..len]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        let result = String::from_utf16(&units).ok()?;
        (!result.trim().is_empty() && !result.chars().any(char::is_control)).then_some(result)
    }

    #[derive(PartialEq, Eq)]
    struct Identity {
        uid: u32,
        sid: u32,
        first: String,
        last: String,
    }

    fn timed<T>(elapsed: Option<&mut std::time::Duration>, work: impl FnOnce() -> T) -> T {
        if let Some(elapsed) = elapsed {
            let start = std::time::Instant::now();
            let result = work();
            *elapsed += start.elapsed();
            result
        } else {
            work()
        }
    }

    fn identity(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        person: u32,
        names: Option<&mut std::time::Duration>,
    ) -> Option<Identity> {
        let uid = word(read, person.checked_add(20)?)?;
        let sid = word(read, person.checked_add(24)?)?;
        if uid == 0
            || uid > i32::MAX as u32
            || sid > i32::MAX as u32
            || word(read, person.checked_add(28)?)? != uid
        {
            return None;
        }
        let (first, last) = timed(names, || {
            Some((
                name(read, person.checked_add(92)?)?,
                name(read, person.checked_add(96)?)?,
            ))
        })?;
        Some(Identity {
            uid,
            sid,
            first,
            last,
        })
    }

    fn linked_object(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        object: u32,
        id_offset: u32,
        name_offset: u32,
    ) -> Option<LinkedObject> {
        let id_slot = object.checked_add(id_offset)?;
        let name_slot = object.checked_add(name_offset)?;
        let uid = word(read, id_slot)?;
        let header = pointer(word(read, name_slot)?)?;
        let name = header_name(read, header, 128)?;
        if uid == 0
            || uid > i32::MAX as u32
            || word(read, id_slot)? != uid
            || word(read, name_slot)? != header
            || header_name(read, header, 128)? != name
        {
            return None;
        }
        Some(LinkedObject { uid, name })
    }

    fn team_pointer(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        base: u32,
        person: u32,
        kind: CandidateKind,
    ) -> Option<u32> {
        match kind {
            CandidateKind::Player => pointer(word(read, base.checked_add(664)?)?),
            CandidateKind::PlayerStaff => {
                let slot = base.checked_add(608)?;
                let begin = pointer(word(read, slot)?)?;
                let end = pointer(word(read, slot.checked_add(4)?)?)?;
                if !matches!(end.checked_sub(begin)?, 4 | 8 | 12 | 16) {
                    return None;
                }
                let contract = pointer(word(read, begin)?)?;
                if word(read, contract.checked_add(4)?)? != person {
                    return None;
                }
                let team = pointer(word(read, contract.checked_add(8)?)?)?;
                if word(read, slot)? != begin
                    || word(read, slot.checked_add(4)?)? != end
                    || word(read, begin)? != contract
                    || word(read, contract.checked_add(4)?)? != person
                    || word(read, contract.checked_add(8)?)? != team
                {
                    return None;
                }
                Some(team)
            }
        }
    }

    fn club_from_team(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        team: u32,
    ) -> Option<LinkedObject> {
        let slot = team.checked_add(32)?;
        let club = pointer(word(read, slot)?)?;
        let value = linked_object(read, club, 20, 32)?;
        (word(read, slot)? == club).then_some(value)
    }

    fn club_link(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        base: u32,
        person: u32,
        kind: CandidateKind,
    ) -> Option<ClubLink> {
        let team = team_pointer(read, base, person, kind)?;
        let value = club_from_team(read, team)?;
        if team_pointer(read, base, person, kind)? != team {
            return None;
        }
        Some(ClubLink {
            club: value,
            relation: match kind {
                CandidateKind::Player => ClubRelation::PlayerTeam,
                CandidateKind::PlayerStaff => ClubRelation::FirstContractTeam,
            },
        })
    }

    // Bounded vector from the exact-build static layout (dual first slot
    // corroborated in the prior reference study). No guessed team UID,
    // salary units, employer type or active/expired/loan classification.
    #[derive(PartialEq, Eq)]
    struct ContractVector {
        begin: u32,
        end: u32,
        slots: Vec<u32>,
    }

    fn contract_vector_at(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        slot: u32,
    ) -> Option<ContractVector> {
        let begin = word(read, slot)?;
        let end = word(read, slot.checked_add(4)?)?;
        let count = if begin == 0 && end == 0 {
            0
        } else {
            pointer(begin)?;
            pointer(end)?;
            let bytes = end.checked_sub(begin)?;
            if bytes > 16 || !bytes.is_multiple_of(4) {
                return None;
            }
            bytes / 4
        };
        let mut slots = Vec::with_capacity(count as usize);
        for i in 0..count {
            let address = pointer(word(read, begin.checked_add(i * 4)?)?)?;
            if slots.contains(&address) {
                return None;
            }
            slots.push(address);
        }
        if word(read, slot)? != begin || word(read, slot.checked_add(4)?)? != end {
            return None;
        }
        Some(ContractVector { begin, end, slots })
    }

    #[derive(PartialEq, Eq)]
    struct ContractFields {
        person: u32,
        team: u32,
        weekly_wage_gbp: Option<i32>,
        start: Option<[u8; 4]>,
        expiry: Option<[u8; 4]>,
    }

    fn contract_fields(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        address: u32,
    ) -> Option<ContractFields> {
        let person = word(read, address.checked_add(4)?)?;
        let team = word(read, address.checked_add(8)?)?;
        let raw_wage = word(read, address.checked_add(16)?).map(|w| w as i32);
        let weekly_wage_gbp = raw_wage.filter(|w| (0..=5_000_000).contains(w));
        let mut date = |offset| {
            let mut bytes = [0; 4];
            read(address.checked_add(offset)?, &mut bytes).then_some(bytes)
        };
        Some(ContractFields {
            person,
            team,
            weekly_wage_gbp,
            start: date(32),
            expiry: date(40),
        })
    }

    fn observed_contracts_at(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        slot: u32,
        person: u32,
    ) -> Option<ContractObservation> {
        let vector = contract_vector_at(read, slot)?;
        let mut rows = Vec::with_capacity(vector.slots.len());
        for &address in &vector.slots {
            let before = contract_fields(read, address)?;
            if before.person != person {
                return None;
            }
            let club = pointer(before.team).and_then(|team| club_from_team(read, team));
            let after = contract_fields(read, address)?;
            if before != after {
                return None;
            }
            rows.push(ObservedContract {
                club,
                start_date: before
                    .start
                    .and_then(|bytes| crate::decode_date(bytes).ok()),
                expiry_date: before
                    .expiry
                    .and_then(|bytes| crate::decode_date(bytes).ok()),
                weekly_wage_gbp: before.weekly_wage_gbp,
            });
        }
        if vector != contract_vector_at(read, slot)? {
            return None;
        }
        Some(if rows.is_empty() {
            ContractObservation::EmptyVector
        } else {
            ContractObservation::Observed(rows)
        })
    }

    fn observed_contracts(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        base: u32,
        person: u32,
        kind: CandidateKind,
    ) -> Option<ContractObservation> {
        let offset = match kind {
            CandidateKind::Player => 512,
            CandidateKind::PlayerStaff => 608,
        };
        observed_contracts_at(read, base.checked_add(offset)?, person)
    }

    pub(crate) fn standalone_staff(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        person: u32,
        marker: u32,
        profile: &crate::Profile,
        mode: ObservationMode,
    ) -> Option<ObservedStaff> {
        let person = pointer(person)?;
        let _base = pointer(person.checked_sub(STAFF_PERSON_OFFSET)?)?;
        if word(read, person)? != marker {
            return None;
        }
        let before = identity(read, person, None)?;
        let contract_slot = person.checked_add(156)?;
        let club = contract_vector_at(read, contract_slot).and_then(|vector| {
            let first = *vector.slots.first()?;
            let fields = contract_fields(read, first)?;
            if fields.person != person {
                return None;
            }
            let team = pointer(fields.team)?;
            let club = club_from_team(read, team)?;
            (contract_fields(read, first)? == fields).then_some(ClubLink {
                club,
                relation: ClubRelation::FirstContractTeam,
            })
        });
        let editor = if mode == ObservationMode::EditorPreview {
            Some(StaffEditorValues {
                birth_date: birth_date(read, person, &profile.biography),
                primary_nation: nation(read, person, &profile.biography),
                contracts: observed_contracts_at(read, contract_slot, person)
                    .unwrap_or(ContractObservation::Unavailable),
                personality: personality(read, person),
            })
        } else {
            None
        };
        if before != identity(read, person, None)? || word(read, person)? != marker {
            return None;
        }
        Some(ObservedStaff {
            uid: before.uid,
            name: format!("{} {}", before.first, before.last),
            club,
            editor,
        })
    }

    pub(crate) fn stadium(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        object: u32,
        marker: u32,
    ) -> Option<ObservedStadium> {
        let object = pointer(object)?;
        if word(read, object)? != marker {
            return None;
        }
        let uid = word(read, object.checked_add(20)?)?;
        let uid2 = word(read, object.checked_add(28)?)?;
        if uid == 0 || uid > i32::MAX as u32 || uid != uid2 {
            return None;
        }
        let name_slot = object.checked_add(32)?;
        let header = pointer(word(read, name_slot)?)?;
        let name = header_name(read, header, 128)?;
        if word(read, object)? != marker
            || word(read, object.checked_add(20)?)? != uid
            || word(read, object.checked_add(28)?)? != uid
            || word(read, name_slot)? != header
            || header_name(read, header, 128)? != name
        {
            return None;
        }
        Some(ObservedStadium { uid, name })
    }

    pub(crate) fn nation_record(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        object: u32,
        marker: u32,
    ) -> Option<ObservedNation> {
        let object = pointer(object)?;
        if word(read, object)? != marker {
            return None;
        }
        let uid = word(read, object.checked_add(20)?)?;
        let uid2 = word(read, object.checked_add(28)?)?;
        if uid == 0 || uid > i32::MAX as u32 || uid != uid2 {
            return None;
        }
        let name_slot = object.checked_add(32)?;
        let header = pointer(word(read, name_slot)?)?;
        let name = header_name(read, header, 128)?;
        if word(read, object)? != marker
            || word(read, object.checked_add(20)?)? != uid
            || word(read, object.checked_add(28)?)? != uid
            || word(read, name_slot)? != header
            || header_name(read, header, 128)? != name
        {
            return None;
        }
        Some(ObservedNation { uid, name })
    }

    pub(crate) fn competition_record(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        object: u32,
        marker: u32,
        nation_marker: Option<u32>,
    ) -> Option<ObservedCompetition> {
        let object = pointer(object)?;
        if word(read, object)? != marker {
            return None;
        }
        let uid = word(read, object.checked_add(20)?)?;
        let uid2 = word(read, object.checked_add(28)?)?;
        if uid == 0 || uid > i32::MAX as u32 || uid != uid2 {
            return None;
        }
        let full_hdr = pointer(word(read, object.checked_add(88)?)?);
        let short_hdr = pointer(word(read, object.checked_add(96)?)?);
        let full_name = full_hdr.and_then(|hdr| header_name(read, hdr, 128));
        let short_name = short_hdr.and_then(|hdr| header_name(read, hdr, 128));
        let name = full_name.or_else(|| short_name.clone())?;
        let nation_uid = nation_marker.and_then(|nm| {
            let ptr = pointer(word(read, object.checked_add(112)?)?)?;
            if word(read, ptr)? != nm {
                return None;
            }
            let n_uid = word(read, ptr.checked_add(20)?)?;
            (n_uid > 0 && n_uid <= i32::MAX as u32 && word(read, ptr.checked_add(28)?)? == n_uid)
                .then_some(n_uid)
        });
        if word(read, object)? != marker
            || word(read, object.checked_add(20)?)? != uid
            || word(read, object.checked_add(28)?)? != uid
        {
            return None;
        }
        Some(ObservedCompetition {
            uid,
            name,
            short_name,
            nation_uid,
        })
    }

    pub(crate) fn team_record(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        object: u32,
        marker: u32,
    ) -> Option<ObservedTeam> {
        let object = pointer(object)?;
        let mut header = [0u8; 36];
        if !read(object, &mut header) {
            return None;
        }
        let observed_marker = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let uid = u32::from_le_bytes([header[20], header[21], header[22], header[23]]);
        let uid2 = u32::from_le_bytes([header[28], header[29], header[30], header[31]]);
        let club_ptr = pointer(u32::from_le_bytes([
            header[32], header[33], header[34], header[35],
        ]))?;
        if observed_marker != marker || uid == 0 || uid > i32::MAX as u32 || uid != uid2 {
            return None;
        }
        let club_uid = word(read, club_ptr.checked_add(20)?)?;
        let mut repeat = [0u8; 36];
        if club_uid == 0
            || club_uid > i32::MAX as u32
            || !read(object, &mut repeat)
            || repeat != header
        {
            return None;
        }
        Some(ObservedTeam { uid, club_uid })
    }

    const HIDDEN_OFFSETS: [u32; 5] = [88, 91, 94, 95, 96];

    fn decode_ca_mode3(raw: u16, eff_addr: u32) -> i16 {
        let shift = eff_addr & 15;
        let step1 = !raw.rotate_left(shift);
        let step2 = step1.rotate_right(12) ^ 47_114;
        step2.rotate_left(shift) as i16
    }

    fn decode_pa_mode3(raw: u16, eff_addr: u32) -> i16 {
        let shift = eff_addr & 15;
        let step1 = !(raw ^ 51_768);
        let step2 = step1.rotate_right(14) ^ 20_102;
        step2.rotate_left(shift) as i16
    }

    fn ability_and_vitals(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        base: u32,
        person: u32,
    ) -> (Option<AbilitySummary>, Option<PlayerVitals>) {
        let Some(block_addr) = base.checked_add(330) else {
            return (None, None);
        };
        let mut before = [0u8; 14];
        let mut after = [0u8; 14];
        if !read(block_addr, &mut before) || !read(block_addr, &mut after) || before != after {
            return (None, None);
        }
        let home_reputation = i16::from_le_bytes([before[0], before[1]]);
        let current_reputation = i16::from_le_bytes([before[2], before[3]]);
        let world_reputation = i16::from_le_bytes([before[4], before[5]]);
        let ca_raw = u16::from_le_bytes([before[6], before[7]]);
        let pa_raw = u16::from_le_bytes([before[8], before[9]]);
        let weight_kg = i16::from_le_bytes([before[10], before[11]]);
        let height_cm = i16::from_le_bytes([before[12], before[13]]);

        let ability =
            base.checked_add(336)
                .zip(base.checked_add(338))
                .and_then(|(ca_addr, pa_addr)| {
                    let ca = decode_ca_mode3(ca_raw, ca_addr);
                    let pa = decode_pa_mode3(pa_raw, pa_addr);
                    let ca_ok = (0..=200).contains(&ca);
                    let pa_ok = (0..=200).contains(&pa) || (-10..=-1).contains(&pa);
                    (ca_ok && pa_ok).then_some(AbilitySummary {
                        current_ability: ca,
                        potential_ability: pa,
                    })
                });

        let caps = person.checked_add(328).and_then(|caps_addr| {
            let mut c1 = [0u8; 4];
            let mut c2 = [0u8; 4];
            (read(caps_addr, &mut c1) && read(caps_addr, &mut c2) && c1 == c2).then_some(c1)
        });
        let vitals = caps.and_then(|c| {
            let reps_ok = (0..=10_000).contains(&home_reputation)
                && (0..=10_000).contains(&current_reputation)
                && (0..=10_000).contains(&world_reputation);
            let body_ok = (0..=250).contains(&height_cm) && (0..=200).contains(&weight_kg);
            (reps_ok && body_ok).then_some(PlayerVitals {
                height_cm,
                weight_kg,
                home_reputation,
                current_reputation,
                world_reputation,
                int_caps: c[0],
                u21_caps: c[1],
                int_goals: c[2],
                u21_goals: c[3],
            })
        });
        (ability, vitals)
    }

    fn hidden_attributes(first: &[u8; 69]) -> Option<HiddenAttributes> {
        let mut decoded = [0u8; 5];
        for (i, &offset) in HIDDEN_OFFSETS.iter().enumerate() {
            let raw = first[(offset - 32) as usize];
            if raw > 100 {
                return None;
            }
            decoded[i] = ((raw + 2) / 5).max(1);
        }
        Some(HiddenAttributes {
            dirtiness: decoded[0],
            consistency: decoded[1],
            important_matches: decoded[2],
            injury_proneness: decoded[3],
            versatility: decoded[4],
        })
    }

    fn personality(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        person: u32,
    ) -> Option<PersonalityAttributes> {
        let slot = person.checked_add(112)?;
        let ptr = pointer(word(read, slot)?)?;
        let start = ptr.checked_add(32)?;
        let mut before = [0u8; 8];
        let mut after = [0u8; 8];
        if !read(start, &mut before)
            || !read(start, &mut after)
            || before != after
            || word(read, slot)? != ptr
            || !before.iter().all(|&v| (1..=20).contains(&v))
        {
            return None;
        }
        Some(PersonalityAttributes {
            adaptability: before[0],
            ambition: before[1],
            loyalty: before[2],
            pressure: before[3],
            professionalism: before[4],
            sportsmanship: before[5],
            temperament: before[6],
            controversy: before[7],
        })
    }

    fn birth_date(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        person: u32,
        layout: &BiographyLayout,
    ) -> Option<NaiveDate> {
        let slot = person.checked_add(layout.birth_date_offset)?;
        let mut before = [0; 4];
        let mut after = [0; 4];
        if !read(slot, &mut before) || !read(slot, &mut after) {
            return None;
        }
        crate::stable_date(before, after).ok()
    }

    fn nation(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        person: u32,
        layout: &BiographyLayout,
    ) -> Option<LinkedObject> {
        let slot = person.checked_add(layout.primary_nation_offset)?;
        let object = pointer(word(read, slot)?)?;
        let value = linked_object(
            read,
            object,
            layout.nation_id_offset,
            layout.nation_name_pointer_offset,
        )?;
        (word(read, slot)? == object).then_some(value)
    }

    fn decode_season_stat_line(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        ptr: u32,
        stats_vtable: u32,
    ) -> Option<SeasonStatLine> {
        let ptr = pointer(ptr)?;
        let mut first = [0u8; 0x68];
        let mut second = [0u8; 0x68];
        if !read(ptr, &mut first) || !read(ptr, &mut second) || first != second {
            return None;
        }
        let vt = u32::from_le_bytes(first[0..4].try_into().ok()?);
        if vt != stats_vtable {
            return None;
        }
        let u16_at = |off: usize| u16::from_le_bytes([first[off], first[off + 1]]);
        let penalties_taken = u16_at(0x14);
        let penalties_scored = u16_at(0x16);
        if penalties_scored > penalties_taken {
            return None;
        }
        Some(SeasonStatLine {
            starts: u16_at(0x0C),
            subs: u16_at(0x0E),
            goals: u16_at(0x10),
            goals_conceded: u16_at(0x12),
            penalties_taken,
            penalties_scored,
            assists: u16_at(0x18),
            yellow_cards: u16_at(0x22),
            red_cards: u16_at(0x24),
            player_of_match: u16_at(0x26),
            minutes: u16_at(0x3E),
            rating_sum_x10: u16_at(0x40),
            clean_sheets: u16_at(0x42),
            rated_appearances: u16_at(0x54),
        })
    }

    fn decode_season_stats(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        base: u32,
        marker: u32,
        kind: CandidateKind,
        competitive_only: bool,
    ) -> Option<PlayerSeasonStats> {
        let marker_rva = match kind {
            CandidateKind::Player => PLAYER_MARKER_RVA,
            CandidateKind::PlayerStaff => DUAL_MARKER_RVA,
        };
        let image_base = marker.checked_sub(marker_rva)?;
        let info_vt = image_base.checked_add(PLAYER_STATS_INFO_VTABLE_RVA)?;
        let stats_vt = image_base.checked_add(PLAYER_STATS_VTABLE_RVA)?;
        let info_slot = base.checked_add(252)?;
        let info_ptr = pointer(word(read, info_slot)?)?;
        let mut first = [0u8; 0x4C];
        let mut second = [0u8; 0x4C];
        if !read(info_ptr, &mut first) || !read(info_ptr, &mut second) || first != second {
            return None;
        }
        let vt = u32::from_le_bytes(first[0..4].try_into().ok()?);
        if vt != info_vt {
            return None;
        }
        let scope = |read: &mut dyn FnMut(u32, &mut [u8]) -> bool,
                     off: usize|
         -> Option<Option<SeasonStatLine>> {
            let ptr = u32::from_le_bytes(first[off..off + 4].try_into().ok()?);
            if ptr == 0 {
                return Some(None);
            }
            decode_season_stat_line(&mut |a, b| read(a, b), ptr, stats_vt).map(Some)
        };
        let mut stats = PlayerSeasonStats {
            competitive: scope(read, 0x40)?,
            ..PlayerSeasonStats::default()
        };
        if !competitive_only {
            stats.friendlies = scope(read, 0x2C)?;
            stats.league = scope(read, 0x30)?;
            stats.cup = scope(read, 0x34)?;
            stats.continental = scope(read, 0x38)?;
            stats.international = scope(read, 0x3C)?;
        }
        // Revalidate both container slot and all scope pointers after decoding.
        let mut after = [0u8; 0x4C];
        (word(read, info_slot)? == info_ptr && read(info_ptr, &mut after) && after == first)
            .then_some(stats)
    }

    /// Identity and field stability checks precede projection. In public mode
    /// restricted exact ratings, biography and nation never enter the output.
    #[cfg(test)]
    pub(crate) fn candidate(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        person: u32,
        marker: u32,
        kind: CandidateKind,
        profile: &crate::Profile,
        mode: ObservationMode,
    ) -> Option<CandidatePlayer> {
        candidate_with_anchor(read, person, marker, kind, profile, mode, PlayerFields::ALL)
            .map(|(player, _)| player)
    }

    pub(crate) fn candidate_with_anchor(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        person: u32,
        marker: u32,
        kind: CandidateKind,
        profile: &crate::Profile,
        mode: ObservationMode,
        fields: PlayerFields,
    ) -> Option<(CandidatePlayer, crate::ObjectAnchor)> {
        candidate_profiled(read, person, marker, kind, profile, mode, (fields, None))
    }

    pub(crate) fn candidate_profiled(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        person: u32,
        marker: u32,
        kind: CandidateKind,
        profile: &crate::Profile,
        mode: ObservationMode,
        (fields, mut timing): (PlayerFields, Option<&mut crate::ScanTiming>),
    ) -> Option<(CandidatePlayer, crate::ObjectAnchor)> {
        let layout = match kind {
            CandidateKind::Player => &profile.native_kinds.player,
            CandidateKind::PlayerStaff => &profile.native_kinds.player_staff,
        };
        let person = pointer(person)?;
        let base = pointer(person.checked_sub(layout.person_offset)?)?;
        if word(read, person)? != marker {
            return None;
        }
        let first_name_ptr = pointer(word(read, person.checked_add(92)?)?)?;
        let last_name_ptr = pointer(word(read, person.checked_add(96)?)?)?;
        let before = identity(
            read,
            person,
            timing.as_deref_mut().map(|scan| &mut scan.player_names),
        )?;
        let attr_slot = base.checked_add(228)?;
        let attr = pointer(word(read, attr_slot)?)?;
        let mut first = [0u8; 69];
        let mut second = [0u8; 69];
        let start = attr.checked_add(32)?;
        if !read(start, &mut first) {
            return None;
        }
        let fields = fields.for_mode(mode);
        let club = timed(
            timing
                .as_deref_mut()
                .map(|scan| &mut scan.player_club_links),
            || club_link(read, base, person, kind),
        );
        let season = fields.contains(PlayerFields::SEASON);
        let season_stats = if season || fields.contains(PlayerFields::COMPETITIVE) {
            decode_season_stats(read, base, marker, kind, !season).map(Box::new)
        } else {
            None
        };
        let private_groups = fields.0 & !PlayerFields::PUBLIC_GROUPS.0;
        let editor = if private_groups != 0 {
            let mut ratings = [0; 49];
            let mut positions = [0; 15];
            if fields.contains(PlayerFields::RATINGS) {
                for (rating, f) in ratings.iter_mut().zip(&profile.attributes) {
                    let raw = first[(f.offset - 32) as usize];
                    // Candidate scale from the independent reference comparison.
                    if raw > 100 {
                        return None;
                    }
                    *rating = ((raw + 2) / 5).max(1);
                }
                for (position, f) in positions.iter_mut().zip(&profile.positions) {
                    *position = first[(f.offset - 32) as usize];
                }
            }
            let (ability, vitals) = if fields.contains(PlayerFields::ABILITY) {
                ability_and_vitals(read, base, person)
            } else {
                (None, None)
            };
            let biography = fields.contains(PlayerFields::BIOGRAPHY);
            let personality_requested = fields.contains(PlayerFields::PERSONALITY);
            let ratings_fingerprint = fields.contains(PlayerFields::RATINGS).then(|| {
                use sha2::{Digest, Sha256};
                let mut hash = Sha256::new();
                for field in &profile.attributes {
                    hash.update([first[(field.offset - 32) as usize]]);
                }
                hash.update(positions);
                hash.finalize().into()
            });
            Some(Box::new(EditorValues {
                #[cfg(any(test, all(windows, debug_assertions, feature = "watford-qa")))]
                qa_passing: fields
                    .contains(PlayerFields::RATINGS)
                    .then(|| {
                        profile
                            .attributes
                            .iter()
                            .find(|field| field.key() == "passing")
                            .map(|field| first[(field.offset - 32) as usize])
                    })
                    .flatten(),
                ratings_fingerprint,
                ratings,
                positions,
                ability,
                hidden: personality_requested
                    .then(|| hidden_attributes(&first))
                    .flatten(),
                personality: personality_requested
                    .then(|| personality(read, person))
                    .flatten(),
                vitals,
                birth_date: biography
                    .then(|| birth_date(read, person, &profile.biography))
                    .flatten(),
                primary_nation: biography
                    .then(|| nation(read, person, &profile.biography))
                    .flatten(),
                contracts: fields
                    .contains(PlayerFields::CONTRACTS)
                    .then(|| observed_contracts(read, base, person, kind))
                    .flatten()
                    .unwrap_or(ContractObservation::Unavailable),
            }))
        } else {
            None
        };
        if !read(start, &mut second)
            || !profile.attributes.iter().all(|f| {
                let index = (f.offset - 32) as usize;
                first[index] == second[index] && first[index] <= 100
            })
            || !profile.positions.iter().all(|f| {
                let index = (f.offset - 32) as usize;
                first[index] == second[index] && first[index] <= 20
            })
            || (mode == ObservationMode::EditorPreview
                && !HIDDEN_OFFSETS.iter().all(|&offset| {
                    let index = (offset - 32) as usize;
                    first[index] == second[index] && first[index] <= 100
                }))
            || before != identity(read, person, timing.map(|scan| &mut scan.player_names))?
            || word(read, person.checked_add(92)?)? != first_name_ptr
            || word(read, person.checked_add(96)?)? != last_name_ptr
            || word(read, attr_slot)? != attr
            || word(read, person)? != marker
        {
            return None;
        }
        let anchor = crate::ObjectAnchor {
            person,
            base,
            marker,
            uid: before.uid,
            sid: before.sid,
            attr,
            first_name: first_name_ptr,
            last_name: last_name_ptr,
        };
        Some((
            CandidatePlayer {
                uid: before.uid,
                name: format!("{} {}", before.first, before.last),
                kind,
                club,
                season_stats,
                editor,
            },
            anchor,
        ))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::collections::BTreeMap;

        fn put(memory: &mut BTreeMap<u32, u8>, address: u32, bytes: &[u8]) {
            for (i, byte) in bytes.iter().enumerate() {
                memory.insert(address + i as u32, *byte);
            }
        }

        fn put_word(memory: &mut BTreeMap<u32, u8>, address: u32, value: u32) {
            put(memory, address, &value.to_le_bytes());
        }

        #[test]
        fn both_kinds_require_stable_positive_identity_and_attributes() {
            let profile = crate::profile().unwrap();
            for (kind, layout) in [
                (CandidateKind::Player, &profile.native_kinds.player),
                (
                    CandidateKind::PlayerStaff,
                    &profile.native_kinds.player_staff,
                ),
            ] {
                let mut memory = BTreeMap::new();
                let base = 0x20000;
                let person = base + layout.person_offset;
                let marker = 0x50000;
                for (address, value) in [
                    (person, marker),
                    (person + 20, 42),
                    (person + 24, 0),
                    (person + 28, 42),
                    (person + 92, 0x30000),
                    (person + 96, 0x31000),
                    (0x30000 + 40, 0x32000),
                    (0x31000 + 40, 0x33000),
                    (base + 228, 0x40000),
                ] {
                    put_word(&mut memory, address, value);
                }
                put(&mut memory, 0x32000, &[1, 1, 0, 0, b'A', 0]);
                put(&mut memory, 0x33000, &[1, 1, 0, 0, b'B', 0]);
                put(&mut memory, 0x40000 + 32, &[0; 69]);
                put(&mut memory, 0x40000 + 54, &[78]);
                put(&mut memory, 0x40000 + 35, &[20]);
                put(&mut memory, person + 80, &[59, 0, 208, 7]); // 2000-02-29
                put_word(&mut memory, person + 108, 0x61000);
                put_word(&mut memory, 0x61000 + 20, 77);
                put_word(&mut memory, 0x61000 + 32, 0x62000);
                put(&mut memory, 0x62000, &[1, 1, 0, 0, b'N', 0]);
                put_word(&mut memory, 0x63000 + 32, 0x64000);
                put_word(&mut memory, 0x64000 + 20, 99);
                put_word(&mut memory, 0x64000 + 32, 0x65000);
                put(&mut memory, 0x65000, &[1, 1, 0, 0, b'C', 0]);
                let vector_offset = match kind {
                    CandidateKind::Player => {
                        put_word(&mut memory, base + 664, 0x63000);
                        512
                    }
                    CandidateKind::PlayerStaff => 608,
                };
                put_word(&mut memory, base + vector_offset, 0x66000);
                put_word(&mut memory, base + vector_offset + 4, 0x66008);
                for (slot, address) in [(0x66000, 0x67000), (0x66004, 0x68000)] {
                    put_word(&mut memory, slot, address);
                    put_word(&mut memory, address + 4, person);
                    put_word(&mut memory, address + 8, 0x63000);
                    put(&mut memory, address + 32, &[0, 0, 220, 7]); // 2012-01-01
                    put(&mut memory, address + 40, &[180, 0, 223, 7]); // 2015-06-30
                }
                put(&mut memory, 0x68000 + 40, &[255, 255, 223, 7]); // invalid
                let observe = |memory: &BTreeMap<u32, u8>,
                               change_attributes: bool,
                               mode: ObservationMode| {
                    let mut attr_reads = 0;
                    candidate(
                        &mut |address, out| {
                            if mode == ObservationMode::Public {
                                assert!(![0x67020, 0x67028, 0x68020, 0x68028].contains(&address));
                            }
                            assert!(
                                mode != ObservationMode::Public
                                    || !matches!(address, a if a == person + 80 || a == person + 108),
                                "Public mode must not read restricted biography slots"
                            );
                            for (i, byte) in out.iter_mut().enumerate() {
                                let Some(value) = memory.get(&(address + i as u32)) else {
                                    return false;
                                };
                                *byte = *value;
                            }
                            if address == 0x40000 + 32 {
                                attr_reads += 1;
                                if change_attributes && attr_reads == 2 {
                                    out[22] = 79;
                                }
                            }
                            true
                        },
                        person,
                        marker,
                        kind,
                        profile,
                        mode,
                    )
                };
                let result = observe(&memory, false, ObservationMode::Public).unwrap();
                assert_eq!(
                    (result.uid(), result.name(), result.kind()),
                    (42, "A B", kind)
                );
                assert!(result.editor_values().is_none());
                assert_eq!(result.club().unwrap().club().uid(), 99);
                assert_eq!(
                    result.club().unwrap().relation(),
                    match kind {
                        CandidateKind::Player => ClubRelation::PlayerTeam,
                        CandidateKind::PlayerStaff => ClubRelation::FirstContractTeam,
                    }
                );
                let editor = observe(&memory, false, ObservationMode::EditorPreview).unwrap();
                let values = editor.editor_values().unwrap();
                let passing = profile
                    .attributes
                    .iter()
                    .position(|f| f.key() == "passing")
                    .unwrap();
                let dc = profile
                    .positions
                    .iter()
                    .position(|f| f.native_code() == "DC")
                    .unwrap();
                assert_eq!(values.ratings[passing], 16);
                let mut changed = memory.clone();
                put(&mut changed, 0x40000 + 54, &[79]);
                let again = observe(&memory, false, ObservationMode::EditorPreview).unwrap();
                assert!(values.same_rating_inputs(again.editor_values().unwrap()));
                let newer = observe(&changed, false, ObservationMode::EditorPreview).unwrap();
                let newer = newer.editor_values().unwrap();
                assert_eq!(values.ratings, newer.ratings);
                assert!(!values.same_rating_inputs(newer));
                let mut base = values.clone();
                base.ability = Some(AbilitySummary {
                    current_ability: 100,
                    potential_ability: 150,
                });
                assert!(base.same_review_inputs(&base));
                let mut changed = base.clone();
                changed.ability.as_mut().unwrap().current_ability += 1;
                assert!(!base.same_review_inputs(&changed));
                changed.ability = None;
                assert!(!changed.same_review_inputs(&changed));
                changed.ability = base.ability;
                changed.ability.as_mut().unwrap().potential_ability += 1;
                assert!(!base.same_review_inputs(&changed));
                assert_eq!(values.positions[dc], 20);
                assert_eq!(values.positions[0], 0);
                assert_eq!(values.primary_nation().unwrap().uid(), 77);
                assert_eq!(values.birth_date().unwrap().to_string(), "2000-02-29");
                assert_eq!(
                    values.calendar_age(NaiveDate::from_ymd_opt(2013, 2, 28).unwrap()),
                    Some(12)
                );
                assert_eq!(
                    values.calendar_age(NaiveDate::from_ymd_opt(2013, 3, 1).unwrap()),
                    Some(13)
                );
                assert_eq!(
                    values.calendar_age(NaiveDate::from_ymd_opt(1999, 3, 1).unwrap()),
                    None
                );
                let ContractObservation::Observed(contracts) = values.contracts() else {
                    panic!("expected two slots")
                };
                assert_eq!(contracts.len(), 2);
                assert_eq!(contracts[0].club().unwrap().uid(), 99);
                assert_eq!(
                    contracts[0].start_date(),
                    NaiveDate::from_ymd_opt(2012, 1, 1)
                );
                assert_eq!(
                    contracts[0].expiry_date(),
                    NaiveDate::from_ymd_opt(2015, 6, 30)
                );
                assert!(contracts[1].expiry_date().is_none());
                // An unresolved optional link is unknown; identity remains valid.
                put_word(&mut memory, 0x63000 + 32, 0);
                let no_link = observe(&memory, false, ObservationMode::Public).unwrap();
                assert!(no_link.club().is_none());
                if kind == CandidateKind::PlayerStaff {
                    put_word(&mut memory, 0x63000 + 32, 0x64000);
                    put_word(&mut memory, 0x67000 + 4, person + 4);
                    assert!(
                        observe(&memory, false, ObservationMode::Public)
                            .unwrap()
                            .club()
                            .is_none()
                    );
                }
                put(&mut memory, person + 80, &[255, 255, 208, 7]);
                let bad_bio = observe(&memory, false, ObservationMode::EditorPreview).unwrap();
                assert!(bad_bio.editor_values().unwrap().birth_date().is_none());
                assert!(observe(&memory, true, ObservationMode::Public).is_none());
                put(&mut memory, 0x40000 + 54, &[127]);
                assert!(observe(&memory, false, ObservationMode::Public).is_none());
                put(&mut memory, 0x40000 + 54, &[100]);
                put(&mut memory, 0x40000 + 35, &[21]);
                assert!(observe(&memory, false, ObservationMode::EditorPreview).is_none());
                put(&mut memory, 0x40000 + 35, &[20]);
                put_word(&mut memory, person + 28, 43);
                assert!(observe(&memory, false, ObservationMode::Public).is_none());
            }
        }

        #[test]
        fn roster_search_is_bounded_and_does_not_publish_editor_values_in_public_mode() {
            let roster = RosterObservation {
                mode: ObservationMode::Public,
                projection: None,
                players: (1..=55)
                    .map(|uid| CandidatePlayer {
                        uid,
                        name: format!("Cầu thủ {uid}"),
                        kind: CandidateKind::Player,
                        club: None,
                        season_stats: None,
                        editor: None,
                    })
                    .collect(),
                clubs: ClubIndex::default(),
                diagnostics: GraphDiagnostics::default(),
                standalone_staff: Vec::new(),
                stadiums: Vec::new(),
                nations: Vec::new(),
                competitions: Vec::new(),
                teams: Vec::new(),
                attributes: Vec::new(),
                positions: Vec::new(),
                attempted_bytes: 0,
                matches: 55,
                rejected: 0,
                duplicate_records: 0,
                read_faults: 0,
                stop: ScanStop::SelectedMappingsExhausted,
            };
            let page = roster.browse("CẦU THỦ", 25, 25).unwrap();
            assert_eq!(page.total, 55);
            assert_eq!(page.rows.first().unwrap().uid(), 26);
            let page = roster.browse("", usize::MAX, 25).unwrap();
            assert_eq!(page.offset, 50);
            assert_eq!(page.rows.len(), 5);
            assert_eq!(roster.browse("42", 0, 25).unwrap().rows[0].uid(), 42);
            assert!(roster.browse("4", 0, 25).unwrap().total > 1);
            let exact = roster.browse("UID:4", 0, 25).unwrap();
            assert_eq!(exact.total, 1);
            assert_eq!(exact.rows[0].uid(), 4);
            assert_eq!(roster.browse("uid:56", 0, 25).unwrap().total, 0);
            assert_eq!(roster.browse("uid:invalid", 0, 25).unwrap().total, 0);
            assert!(roster.browse(&"x".repeat(513), 0, 25).is_none());
            assert!(roster.browse("", 0, 101).is_none());
            assert!(roster.player(56).is_none());
            assert!(roster.ratings(42).is_none());
            assert!(roster.familiarity(42).is_none());
        }

        #[test]
        fn contract_vectors_reject_invalid_members_and_unstable_fields() {
            let base = 0x20000;
            let person = base + 320;
            let mut memory = BTreeMap::new();
            let offset = base + 512;
            put_word(&mut memory, offset, 0);
            put_word(&mut memory, offset + 4, 0);
            let observe = |memory: &BTreeMap<u32, u8>| {
                observed_contracts(
                    &mut |address, out| {
                        for (i, byte) in out.iter_mut().enumerate() {
                            let Some(value) = memory.get(&(address + i as u32)) else {
                                return false;
                            };
                            *byte = *value;
                        }
                        true
                    },
                    base,
                    person,
                    CandidateKind::Player,
                )
            };
            assert!(matches!(
                observe(&memory),
                Some(ContractObservation::EmptyVector)
            ));
            put_word(&mut memory, offset, 0x66000);
            assert!(observe(&memory).is_none());
            put_word(&mut memory, offset + 4, 0x66014); // exceeds 4 slots
            assert!(observe(&memory).is_none());
            put_word(&mut memory, offset + 4, 0x66008);
            put_word(&mut memory, 0x66000, 0x67000);
            put_word(&mut memory, 0x66004, 0x67000);
            assert!(observe(&memory).is_none()); // duplicate pointer
            put_word(&mut memory, offset + 4, 0x66004);
            put_word(&mut memory, 0x67004, person + 4);
            put_word(&mut memory, 0x67008, 0);
            assert!(observe(&memory).is_none()); // wrong owner
            put_word(&mut memory, 0x67004, person);
            let Some(ContractObservation::Observed(rows)) = observe(&memory) else {
                panic!("valid slot")
            };
            assert!(rows[0].start_date().is_none());
            assert!(rows[0].expiry_date().is_none());
            assert!(rows[0].club().is_none());
            put(&mut memory, 0x67020, &[0, 0, 220, 7]);
            let mut reads = 0;
            let result = observed_contracts(
                &mut |address, out| {
                    for (i, byte) in out.iter_mut().enumerate() {
                        let Some(value) = memory.get(&(address + i as u32)) else {
                            return false;
                        };
                        *byte = *value;
                    }
                    if address == 0x67020 {
                        reads += 1;
                        if reads == 2 {
                            out[0] = 1;
                        }
                    }
                    true
                },
                base,
                person,
                CandidateKind::Player,
            );
            assert!(result.is_none());
        }

        #[test]
        fn club_index_excludes_conflicts_and_pages_linked_cohort() {
            let roster_players = [
                (1, Some((55, "Club A", ClubRelation::PlayerTeam))),
                (2, Some((99, "Club B", ClubRelation::PlayerTeam))),
                (3, Some((55, "Club A", ClubRelation::FirstContractTeam))),
                (4, Some((99, "Other", ClubRelation::FirstContractTeam))),
                (5, Some((99, "Club B", ClubRelation::PlayerTeam))),
                (6, None),
                (7, Some((77, "Club C", ClubRelation::PlayerTeam))),
            ]
            .into_iter()
            .map(|(uid, link)| CandidatePlayer {
                uid,
                name: format!("Player {uid}"),
                kind: CandidateKind::Player,
                club: link.map(|(uid, name, relation)| ClubLink {
                    club: LinkedObject {
                        uid,
                        name: name.to_owned(),
                    },
                    relation,
                }),
                season_stats: None,
                editor: None,
            })
            .collect::<Vec<_>>();
            let index = ClubIndex::build(&roster_players);
            assert_eq!(index.rows().len(), 2);
            assert_eq!(index.unknown_player_links(), 1);
            assert_eq!(index.conflicted_club_uids(), 1);
            assert_eq!(index.conflicted_player_links(), 3);
            assert!(index.club(99).is_none());
            let club = index.club(55).unwrap();
            assert_eq!(
                (
                    club.observed_links(),
                    club.direct_team_links(),
                    club.first_contract_links()
                ),
                (2, 1, 1)
            );
            assert_eq!(
                index.browse("CLUB A", 0, 25).unwrap().rows[0].club().uid(),
                55
            );
            assert_eq!(
                index.browse("", usize::MAX, 1).unwrap().rows[0]
                    .club()
                    .uid(),
                77
            );
            assert!(index.browse("", 0, 101).is_none());
            assert!(index.browse(&"a".repeat(513), 0, 1).is_none());
            let roster = RosterObservation {
                mode: ObservationMode::Public,
                projection: None,
                players: roster_players.into(),
                clubs: index,
                diagnostics: GraphDiagnostics::default(),
                standalone_staff: Vec::new(),
                stadiums: Vec::new(),
                nations: Vec::new(),
                competitions: Vec::new(),
                teams: Vec::new(),
                attributes: Vec::new(),
                positions: Vec::new(),
                attempted_bytes: 0,
                matches: 7,
                rejected: 0,
                duplicate_records: 0,
                read_faults: 0,
                stop: ScanStop::SelectedMappingsExhausted,
            };
            let page = roster.club_players(55, usize::MAX, 1).unwrap();
            assert_eq!((page.total, page.offset, page.rows[0].uid()), (2, 1, 3));
            assert!(roster.club_players(99, 0, 25).is_none());
        }

        #[test]
        fn staff_facet_is_dual_only_bounded_and_mode_gated() {
            let editor = EditorValues {
                #[cfg(any(test, all(windows, debug_assertions, feature = "watford-qa")))]
                qa_passing: None,
                ratings_fingerprint: None,
                ratings: [9; 49],
                positions: [10; 15],
                ability: None,
                hidden: None,
                personality: None,
                vitals: None,
                birth_date: NaiveDate::from_ymd_opt(1980, 1, 1),
                primary_nation: Some(LinkedObject {
                    uid: 123,
                    name: "Nation".into(),
                }),
                contracts: ContractObservation::EmptyVector,
            };
            let mut roster = RosterObservation {
                mode: ObservationMode::Public,
                projection: None,
                players: (1..=55)
                    .map(|uid| CandidatePlayer {
                        uid,
                        name: format!("Person {uid}"),
                        kind: if uid % 2 == 0 {
                            CandidateKind::Player
                        } else {
                            CandidateKind::PlayerStaff
                        },
                        club: None,
                        season_stats: None,
                        editor: Some(Box::new(editor.clone())),
                    })
                    .collect(),
                clubs: ClubIndex::default(),
                diagnostics: GraphDiagnostics::default(),
                standalone_staff: Vec::new(),
                stadiums: Vec::new(),
                nations: Vec::new(),
                competitions: Vec::new(),
                teams: Vec::new(),
                attributes: Vec::new(),
                positions: Vec::new(),
                attempted_bytes: 0,
                matches: 55,
                rejected: 0,
                duplicate_records: 0,
                read_faults: 0,
                stop: ScanStop::SelectedMappingsExhausted,
            };
            assert!(roster.staff(2).is_none());
            assert!(roster.staff(100).is_none());
            let page = roster.browse_staff("PERSON", usize::MAX, 25).unwrap();
            assert_eq!((page.total, page.offset, page.rows.len()), (28, 25, 3));
            assert_eq!(page.rows[0].uid(), 51);
            assert_eq!(roster.browse_staff("3", 0, 25).unwrap().rows[0].uid(), 3);
            assert!(
                roster
                    .browse_staff("2", 0, 25)
                    .unwrap()
                    .rows
                    .iter()
                    .all(|row| row.uid() % 2 == 1)
            );
            assert_eq!(roster.browse_staff("Person 20", 0, 25).unwrap().total, 0);
            assert!(roster.browse_staff("", 0, 0).is_none());
            assert!(roster.browse_staff("", 0, 101).is_none());
            assert!(roster.browse_staff(&"x".repeat(513), 0, 25).is_none());
            let public = roster.staff(1).unwrap();
            assert_eq!(public.name(), roster.player(1).unwrap().name());
            // Even an inconsistent internal projection cannot leak editor biography via the facet.
            assert!(public.birth_date().is_none());
            assert!(public.primary_nation().is_none());
            assert!(public.contracts().is_none());
            assert!(
                public
                    .calendar_age(NaiveDate::from_ymd_opt(2013, 1, 1).unwrap())
                    .is_none()
            );
            roster.mode = ObservationMode::EditorPreview;
            let staff = roster.staff(1).unwrap();
            assert_eq!(staff.birth_date(), editor.birth_date());
            assert_eq!(
                staff.calendar_age(NaiveDate::from_ymd_opt(2013, 1, 1).unwrap()),
                Some(33)
            );
            assert_eq!(staff.primary_nation().unwrap().uid(), 123);
            assert!(matches!(
                staff.contracts(),
                Some(ContractObservation::EmptyVector)
            ));
        }

        #[test]
        fn bad_pointers_are_rejected() {
            for address in [0, 0xffff, 0x10001, u32::MAX] {
                assert!(pointer(address).is_none());
            }
        }

        #[test]
        fn editor_preview_decodes_ca_pa_hidden_personality_and_vitals_with_public_isolation() {
            let profile = crate::profile().unwrap();
            let encode_ca_mode3 = |ca: i16, eff_addr: u32| -> u16 {
                let shift = eff_addr & 15;
                let step1 = (ca as u16).rotate_right(shift) ^ 47_114;
                let step2 = !step1.rotate_left(12);
                step2.rotate_right(shift)
            };
            let encode_pa_mode3 = |pa: i16, eff_addr: u32| -> u16 {
                let shift = eff_addr & 15;
                let step1 = (pa as u16).rotate_right(shift) ^ 20_102;
                let step2 = !step1.rotate_left(14);
                step2 ^ 51_768
            };
            let mut memory = BTreeMap::new();
            let base = 0x20000u32;
            let person = base + profile.native_kinds.player.person_offset;
            let marker = 0x50000u32;
            for (address, value) in [
                (person, marker),
                (person + 20, 777),
                (person + 24, 3),
                (person + 28, 777),
                (person + 92, 0x30000),
                (person + 96, 0x31000),
                (person + 112, 0x70000),
                (0x30000 + 40, 0x32000),
                (0x31000 + 40, 0x33000),
                (base + 228, 0x40000),
            ] {
                put_word(&mut memory, address, value);
            }
            put(&mut memory, 0x32000, &[1, 1, 0, 0, b'A', 0]);
            put(&mut memory, 0x33000, &[1, 1, 0, 0, b'B', 0]);
            put(&mut memory, 0x40000 + 32, &[0; 69]);
            put(&mut memory, 0x40000 + 88, &[45]); // dirtiness -> 9
            put(&mut memory, 0x40000 + 91, &[75]); // consistency -> 15
            put(&mut memory, 0x40000 + 94, &[85]); // important_matches -> 17
            put(&mut memory, 0x40000 + 95, &[30]); // injury_proneness -> 6
            put(&mut memory, 0x40000 + 96, &[65]); // versatility -> 13
            put(&mut memory, 0x70000 + 32, &[11, 16, 14, 15, 18, 12, 13, 5]);
            put(&mut memory, base + 330, &7200i16.to_le_bytes()); // home_rep
            put(&mut memory, base + 332, &7800i16.to_le_bytes()); // current_rep
            put(&mut memory, base + 334, &6900i16.to_le_bytes()); // world_rep
            put(
                &mut memory,
                base + 336,
                &encode_ca_mode3(162, base + 336).to_le_bytes(),
            );
            put(
                &mut memory,
                base + 338,
                &encode_pa_mode3(184, base + 338).to_le_bytes(),
            );
            put(&mut memory, base + 340, &74i16.to_le_bytes()); // weight_kg
            put(&mut memory, base + 342, &181i16.to_le_bytes()); // height_cm
            put(&mut memory, person + 328, &[42, 11, 14, 3]); // caps/goals

            let public = candidate(
                &mut |address, out| {
                    assert!(
                        address != base + 330 && address != person + 112 && address != person + 328,
                        "Public mode must not read restricted ability/personality/vitals slots"
                    );
                    for (i, byte) in out.iter_mut().enumerate() {
                        let Some(value) = memory.get(&(address + i as u32)) else {
                            return false;
                        };
                        *byte = *value;
                    }
                    true
                },
                person,
                marker,
                CandidateKind::Player,
                profile,
                ObservationMode::Public,
            )
            .unwrap();
            assert!(public.editor_values().is_none());

            let editor = candidate(
                &mut |address, out| {
                    for (i, byte) in out.iter_mut().enumerate() {
                        let Some(value) = memory.get(&(address + i as u32)) else {
                            return false;
                        };
                        *byte = *value;
                    }
                    true
                },
                person,
                marker,
                CandidateKind::Player,
                profile,
                ObservationMode::EditorPreview,
            )
            .unwrap();
            let values = editor.editor_values().unwrap();
            assert_eq!(
                values.ability(),
                Some(AbilitySummary {
                    current_ability: 162,
                    potential_ability: 184,
                })
            );
            assert_eq!(
                values.hidden(),
                Some(HiddenAttributes {
                    consistency: 15,
                    dirtiness: 9,
                    important_matches: 17,
                    injury_proneness: 6,
                    versatility: 13,
                })
            );
            assert_eq!(
                values.personality(),
                Some(PersonalityAttributes {
                    adaptability: 11,
                    ambition: 16,
                    loyalty: 14,
                    pressure: 15,
                    professionalism: 18,
                    sportsmanship: 12,
                    temperament: 13,
                    controversy: 5,
                })
            );
            assert_eq!(
                values.vitals(),
                Some(PlayerVitals {
                    height_cm: 181,
                    weight_kg: 74,
                    home_reputation: 7200,
                    current_reputation: 7800,
                    world_reputation: 6900,
                    int_caps: 42,
                    int_goals: 14,
                    u21_caps: 11,
                    u21_goals: 3,
                })
            );
        }

        #[test]
        fn standalone_staff_and_stadium_decode_with_mode_isolation() {
            let profile = crate::profile().unwrap();
            let mut memory = BTreeMap::new();
            let base = 0x20000u32;
            let person = base + STAFF_PERSON_OFFSET;
            let staff_marker = 0x51000u32;
            for (address, value) in [
                (person, staff_marker),
                (person + 20, 5001),
                (person + 24, 9),
                (person + 28, 5001),
                (person + 92, 0x30000),
                (person + 96, 0x31000),
                (person + 112, 0x70000),
                (person + 156, 0x66000),
                (person + 160, 0x66004),
                (0x30000 + 40, 0x32000),
                (0x31000 + 40, 0x33000),
                (0x66000, 0x67000),
                (0x67000 + 4, person),
                (0x67000 + 8, 0x63000),
                (0x63000 + 32, 0x64000),
                (0x64000 + 20, 99),
                (0x64000 + 32, 0x65000),
            ] {
                put_word(&mut memory, address, value);
            }
            put(&mut memory, 0x32000, &[1, 1, 0, 0, b'S', 0]);
            put(&mut memory, 0x33000, &[1, 1, 0, 0, b'T', 0]);
            put(&mut memory, 0x65000, &[1, 1, 0, 0, b'C', 0]);
            put(&mut memory, person + 80, &[0, 0, 200, 7]); // 1992-01-01
            put(&mut memory, 0x70000 + 32, &[10, 11, 12, 13, 14, 15, 16, 17]);

            let stadium_addr = 0x80000u32;
            let stadium_marker = 0x52000u32;
            put_word(&mut memory, stadium_addr, stadium_marker);
            put_word(&mut memory, stadium_addr + 20, 888);
            put_word(&mut memory, stadium_addr + 28, 888);
            put_word(&mut memory, stadium_addr + 32, 0x81000);
            put(&mut memory, 0x81000, &[1, 2, 0, 0, b'A', 0, b'R', 0]);

            let read_mem = |memory: &BTreeMap<u32, u8>, addr: u32, out: &mut [u8]| {
                for (i, byte) in out.iter_mut().enumerate() {
                    let Some(value) = memory.get(&(addr + i as u32)) else {
                        return false;
                    };
                    *byte = *value;
                }
                true
            };

            let public_staff = standalone_staff(
                &mut |addr, out| {
                    assert!(
                        addr != person + 80 && addr != person + 112,
                        "Public mode must not read restricted staff biography/personality"
                    );
                    read_mem(&memory, addr, out)
                },
                person,
                staff_marker,
                profile,
                ObservationMode::Public,
            )
            .unwrap();
            assert_eq!(public_staff.uid(), 5001);
            assert_eq!(public_staff.name(), "S T");
            assert_eq!(public_staff.club().unwrap().club().uid(), 99);
            assert!(public_staff.editor.is_none());

            let editor_staff = standalone_staff(
                &mut |addr, out| read_mem(&memory, addr, out),
                person,
                staff_marker,
                profile,
                ObservationMode::EditorPreview,
            )
            .unwrap();
            assert_eq!(
                editor_staff
                    .editor
                    .as_ref()
                    .unwrap()
                    .personality
                    .unwrap()
                    .professionalism,
                14
            );

            let stad = stadium(
                &mut |addr, out| read_mem(&memory, addr, out),
                stadium_addr,
                stadium_marker,
            )
            .unwrap();
            assert_eq!(stad.uid(), 888);
            assert_eq!(stad.name(), "AR");
        }

        #[test]
        fn cross_class_duplicate_attribution_and_remaining_potential_semantics() {
            use std::collections::{BTreeMap, BTreeSet};

            // 1. Cross-class Player / PlayerStaff duplicate attribution.
            let mut records = BTreeMap::new();
            let mut duplicates = BTreeSet::new();
            let mut diag = GraphDiagnostics::default();
            let mut dup_total = 0usize;
            let make = |uid: u32, kind: CandidateKind| CandidatePlayer {
                uid,
                name: format!("P{uid}"),
                kind,
                club: None,
                season_stats: None,
                editor: None,
            };
            insert_player_with_dedup(
                &mut records,
                &mut duplicates,
                &mut diag,
                &mut dup_total,
                make(10, CandidateKind::Player),
                (),
            );
            // Second record with same UID but PlayerStaff: 1 duplicate for Player, 1 for PlayerStaff.
            insert_player_with_dedup(
                &mut records,
                &mut duplicates,
                &mut diag,
                &mut dup_total,
                make(10, CandidateKind::PlayerStaff),
                (),
            );
            assert!(records.is_empty());
            assert_eq!(dup_total, 2);
            assert_eq!(diag.player.duplicates, 1);
            assert_eq!(diag.player_staff.duplicates, 1);
            // Third repeated collision as Player: +1 only to Player.
            insert_player_with_dedup(
                &mut records,
                &mut duplicates,
                &mut diag,
                &mut dup_total,
                make(10, CandidateKind::Player),
                (),
            );
            assert_eq!(dup_total, 3);
            assert_eq!(diag.player.duplicates, 2);
            assert_eq!(diag.player_staff.duplicates, 1);

            // 2. Remaining Potential semantics matching crates/domain/src/rca.rs.
            assert_eq!(
                AbilitySummary {
                    current_ability: 140,
                    potential_ability: 175
                }
                .remaining_potential(),
                Some(35)
            );
            assert_eq!(
                AbilitySummary {
                    current_ability: 150,
                    potential_ability: 150
                }
                .remaining_potential(),
                Some(0)
            );
            assert_eq!(
                AbilitySummary {
                    current_ability: 160,
                    potential_ability: 150
                }
                .remaining_potential(),
                Some(-10)
            );
            for invalid in [
                AbilitySummary {
                    current_ability: 120,
                    potential_ability: 0,
                },
                AbilitySummary {
                    current_ability: 120,
                    potential_ability: -9,
                },
                AbilitySummary {
                    current_ability: 0,
                    potential_ability: 150,
                },
                AbilitySummary {
                    current_ability: 201,
                    potential_ability: 200,
                },
                AbilitySummary {
                    current_ability: 150,
                    potential_ability: 201,
                },
            ] {
                assert_eq!(invalid.remaining_potential(), None);
            }
        }

        #[test]
        fn unicode_search_and_pagination_match_reference_semantics() {
            let roster = RosterObservation {
                mode: ObservationMode::Public,
                projection: None,
                players: vec![
                    CandidatePlayer {
                        uid: 1,
                        name: "Nguyễn Công Phượng".into(),
                        kind: CandidateKind::Player,
                        club: None,
                        season_stats: None,
                        editor: None,
                    },
                    CandidatePlayer {
                        uid: 2,
                        name: "Łukasz Piszczek".into(),
                        kind: CandidateKind::PlayerStaff,
                        club: None,
                        season_stats: None,
                        editor: None,
                    },
                ]
                .into(),
                standalone_staff: vec![ObservedStaff {
                    uid: 3,
                    name: "Đặng Văn Lâm".into(),
                    club: None,
                    editor: None,
                }],
                stadiums: vec![
                    ObservedStadium {
                        uid: 10,
                        name: "Allianz Arena München".into(),
                    },
                    ObservedStadium {
                        uid: 20,
                        name: "Estádio do Morumbi São Paulo".into(),
                    },
                ],
                nations: vec![ObservedNation {
                    uid: 100,
                    name: "Việt Nam".into(),
                }],
                competitions: vec![ObservedCompetition {
                    uid: 200,
                    name: "Campeonato Brasileiro".into(),
                    short_name: Some("Série A".into()),
                    nation_uid: Some(100),
                }],
                teams: vec![
                    ObservedTeam {
                        uid: 300,
                        club_uid: 55,
                    },
                    ObservedTeam {
                        uid: 301,
                        club_uid: 55,
                    },
                ],
                clubs: ClubIndex::default(),
                diagnostics: GraphDiagnostics::default(),
                attributes: Vec::new(),
                positions: Vec::new(),
                attempted_bytes: 0,
                matches: 2,
                rejected: 0,
                duplicate_records: 0,
                read_faults: 0,
                stop: ScanStop::SelectedMappingsExhausted,
            };

            // Unicode case-folding search
            assert_eq!(roster.browse("nguyễn", 0, 25).unwrap().total, 1);
            assert_eq!(roster.browse("łukasz", 0, 25).unwrap().total, 1);
            assert_eq!(roster.browse_staff("đặng", 0, 25).unwrap().total, 1);
            assert_eq!(roster.browse_staff("łukasz", 0, 25).unwrap().total, 1);
            // Merged staff order by UID: 2 (Dual) then 3 (Standalone)
            let staff_all = roster.browse_staff("", 0, 25).unwrap();
            assert_eq!(
                staff_all.rows.iter().map(|s| s.uid()).collect::<Vec<_>>(),
                vec![2, 3]
            );
            assert_eq!(roster.browse_stadiums("münchen", 0, 25).unwrap().total, 1);
            assert_eq!(roster.browse_stadiums("ARENA", 0, 25).unwrap().total, 1);
            assert_eq!(roster.browse_nations("việt", 0, 25).unwrap().total, 1);
            assert_eq!(roster.browse_competitions("série", 0, 25).unwrap().total, 1);
            assert_eq!(roster.browse_teams("301", 0, 25).unwrap().total, 1);

            // Pagination bounds and rejections
            assert!(roster.browse("", 0, 0).is_none());
            assert!(roster.browse("", 0, 101).is_none());
            assert!(roster.browse(&"x".repeat(513), 0, 10).is_none());
            let clamped = roster.browse("", usize::MAX, 1).unwrap();
            assert_eq!(
                (clamped.total, clamped.offset, clamped.rows[0].uid()),
                (2, 1, 2)
            );

            // Differential Unicode equivalence: Kelvin sign (U+212A -> 'k') and mixed-script.
            let cases = [
                ("\u{212A}elvin FC", "k"),
                ("\u{212A}elvin FC", "kelvin"),
                ("İstanbul Başakşehir", "istanbul"),
                ("Nguyễn Công Phượng", "nguyễn"),
                ("São Paulo FC", "são"),
                ("Allianz Arena", "ARENA"),
                ("Plain ASCII", "xyz"),
            ];
            for (haystack, raw_query) in cases {
                let needle_lower = raw_query.trim().to_lowercase();
                let expected = haystack.to_lowercase().contains(&needle_lower);
                assert_eq!(
                    contains_ci(haystack, &needle_lower, needle_lower.is_ascii()),
                    expected,
                    "contains_ci diverged for haystack={haystack:?} query={raw_query:?}"
                );
            }
        }
    }
}

#[cfg(any(windows, test))]
pub(crate) use decode::*;
