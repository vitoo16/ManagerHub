//! Local, read-only process admission for the FM2013 live adapter.
//! A process observation is NOT an admitted career or an editable session.

use chrono::NaiveDate;
#[cfg(any(windows, test))]
use serde::Deserialize;
#[cfg(any(windows, test))]
use sha2::{Digest, Sha256};
#[cfg(any(windows, test))]
use std::{
    num::NonZeroU32,
    path::PathBuf,
    sync::{OnceLock, atomic::AtomicU64},
};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

mod club_meta;
mod clubs;
mod edition;
mod entities;
#[cfg(any(windows, test))]
mod incarnation;
mod person_meta;
#[cfg(windows)]
mod platform;
mod players;
mod projection;
mod staff_roles;
pub mod writer;
pub use club_meta::{AffiliationKind, ClubAffiliation, ClubDebt, ClubMeta, DebtSource};
pub use clubs::{ClubIndex, ClubPage, ObservedClub};
pub use edition::{EditionCapabilities, GameEdition};
pub use entities::{
    ActiveInjury, ClubDetails, ClubFacilities, ClubFinance, CompetitionDetails, NationDetails,
    PlayerDynamic, StadiumDetails, StaffAbilityAndRatings,
};
#[cfg(any(windows, test))]
pub(crate) use incarnation::*;
pub use person_meta::{
    ActiveBan, PersonMeta, PersonRelation, RelationKind, RelationObjectKind, SpokenLanguage,
};
#[cfg(feature = "test-fixtures")]
pub use players::SyntheticPlayerFixture;
pub use players::{
    AbilitySummary, AttributeCategory, AttributeDefinition, CandidateKind, CandidatePlayer,
    ClubLink, ClubRelation, CompetitionPage, ContractClause, ContractObservation, EditorValues,
    ExtendedSeasonStats, FamilyCoverage, FamilyDiagnostics, FootballWorld, GraphDiagnostics,
    HiddenAttributes, LinkedObject, NationPage, ObjectFamily, ObservedCompetition,
    ObservedContract, ObservedNation, ObservedStadium, ObservedStaff, ObservedTeam,
    PersonalityAttributes, PlayerFields, PlayerOrder, PlayerPage, PlayerSearch, PlayerSearchResult,
    PlayerSeasonStats, PlayerTeamMembership, PlayerUidLookup, PlayerVitals, PositionDefinition,
    RosterObservation, ScanStop, SeasonStatLine, SquadTier, StadiumPage, StaffBoardRole,
    StaffEditorValues, StaffFacet, StaffKind, StaffPage, TeamPage,
};
#[cfg(any(windows, test))]
pub(crate) use projection::fold_bounded_player_batches;
pub use projection::{
    MAX_PLAYER_PROJECTIONS, PlayerBatchCoverage, PlayerBatchFailure, PlayerProjection,
    PlayerProjectionJob,
};
pub use staff_roles::{StaffJobCategory, StaffJobType, StaffRoles};

#[cfg(any(windows, test))]
use std::io::Read;

#[cfg(any(windows, test))]
const MAX_EXECUTABLE: u64 = 64 * 1024 * 1024;
#[cfg(windows)]
const MAX_CANDIDATES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveError {
    Cancelled,
    UnsupportedPlatform,
    TooManyProcesses,
    AccessDenied,
    ProcessChanged,
    UnsupportedBuild,
    ImageUnavailable,
    MemoryUnavailable,
    NoStableCareer,
    CareerChanged,
    ChangingDate,
    InvalidDate,
    OsFailure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ObservationMode {
    #[default]
    Public,
    EditorPreview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pid: u32,
    edition: GameEdition,
    mode: ObservationMode,
    // Full FILETIME ticks, not Unix seconds; an error means instance identity was unavailable.
    creation_ticks: Result<u64, LiveError>,
}

impl Candidate {
    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn edition(&self) -> GameEdition {
        self.edition
    }

    pub fn mode(&self) -> ObservationMode {
        self.mode
    }

    pub fn error(&self) -> Option<LiveError> {
        self.creation_ticks.err()
    }
}

/// Maximum idle age before an observation ticket must be refreshed against FM2013.
/// Active sessions stay live across multi-hour gameplay while the 5-second heartbeat
/// continuously verifies process identity, career marker, incarnation, and in-game date.
pub const MAX_OBSERVATION_AGE: Duration = Duration::from_secs(6 * 3600);

/// Opaque, process-local ticket. It cannot admit a career, retarget a PID,
/// authorize a write or contain an exposed heap address. No native coordinates
/// or path are exposed through the public API or Debug.
#[derive(Clone, PartialEq, Eq)]
pub struct ObservationTicket {
    generation: u64,
    candidate: Candidate,
    date: NaiveDate,
    observed_at: Instant,
    #[cfg(any(windows, test))]
    image_path: PathBuf,
    #[cfg(any(windows, test))]
    image_base: usize,
    #[cfg(any(windows, test))]
    career_marker: (NonZeroU32, NonZeroU32),
    #[cfg(any(windows, test))]
    incarnation: IncarnationSnapshot,
    #[cfg(windows)]
    fm26_incarnation: Option<platform::fm26::Fm26Incarnation>,
}

impl std::fmt::Debug for ObservationTicket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ObservationTicket")
            .field("generation", &self.generation)
            .field("edition", &self.candidate.edition)
            .field("pid", &self.candidate.pid)
            .field("mode", &self.candidate.mode)
            .field("date", &self.date)
            .finish_non_exhaustive()
    }
}

impl ObservationTicket {
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn edition(&self) -> GameEdition {
        self.candidate.edition
    }

    pub fn capabilities(&self) -> EditionCapabilities {
        self.candidate.edition.capabilities()
    }

    pub fn pid(&self) -> u32 {
        self.candidate.pid
    }

    pub fn mode(&self) -> ObservationMode {
        self.candidate.mode
    }

    pub fn date(&self) -> NaiveDate {
        self.date
    }

    pub fn expired(&self) -> bool {
        self.expired_at(Instant::now())
    }

    fn expired_at(&self, now: Instant) -> bool {
        now.checked_duration_since(self.observed_at)
            .is_none_or(|age| age >= MAX_OBSERVATION_AGE)
    }
}

#[cfg(any(windows, test))]
fn next_observation_generation() -> Result<u64, LiveError> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |generation| {
        generation.checked_add(1)
    })
    .map_err(|_| LiveError::OsFailure)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObservationCheck {
    /// The process, image, date and sampled career marker matched.
    /// A match cannot prove a load generation or the freshness of player values.
    Matched,
    DateChanged(NaiveDate),
    Expired,
    Rejected(LiveError),
}

#[derive(Clone, PartialEq, Eq)]
pub struct Observation {
    ticket: ObservationTicket,
    build: String,
    roster: RosterObservation,
    timing: AcquisitionTiming,
    #[cfg(windows)]
    locations: Vec<ObjectAnchor>,
    #[cfg(windows)]
    entity_anchors: entities::EntityAnchors,
    #[cfg(windows)]
    fm26_anchors: Option<platform::fm26::memory::Fm26Anchors>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcquisitionTiming {
    pub connection: Duration,
    pub exact_build: Duration,
    pub indexing: Duration,
    pub validation: Duration,
    pub scan: ScanTiming,
}

/// Stage elapsed times for a single bounded acquisition. Names and player club
/// links are measured within player validation. Mapping reads count scan chunks.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ScanTiming {
    pub markers: Duration,
    pub region_discovery: Duration,
    pub mapping_reads: Duration,
    pub marker_search: Duration,
    pub player_validation: Duration,
    pub player_names: Duration,
    pub player_club_links: Duration,
    pub other_families: Duration,
    pub index_construction: Duration,
}

impl std::fmt::Debug for Observation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Observation")
            .field("ticket", &self.ticket)
            .field("build", &self.build)
            .field("players", &self.roster.players().len())
            .finish()
    }
}

impl Observation {
    pub fn pid(&self) -> u32 {
        self.ticket.pid()
    }

    pub fn edition(&self) -> GameEdition {
        self.ticket.edition()
    }

    pub fn capabilities(&self) -> EditionCapabilities {
        self.ticket.capabilities()
    }

    pub fn ticket(&self) -> &ObservationTicket {
        &self.ticket
    }

    pub fn career_name(&self) -> Option<&str> {
        #[cfg(windows)]
        {
            self.ticket
                .fm26_incarnation
                .as_ref()
                .map(|i| i.career_name.as_str())
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn build(&self) -> &str {
        &self.build
    }

    pub fn roster(&self) -> &RosterObservation {
        &self.roster
    }

    pub fn candidate_game_date(&self) -> NaiveDate {
        self.ticket.date()
    }

    pub fn acquisition_timing(&self) -> AcquisitionTiming {
        self.timing
    }

    /// Reduce a sorted, unique cohort through sequential bounded projections.
    /// The reducer must retain only the required summary, not detailed player rows.
    /// This is a sequence of source-validated observations, not an atomic game snapshot.
    /// A read or source failure rejects the entire result. Run on a cancellable worker.
    pub fn fold_player_projections<T>(
        &self,
        uids: &[u32],
        fields: PlayerFields,
        initial: T,
        cancel: &AtomicBool,
        mut reduce: impl FnMut(&mut T, &PlayerProjection) -> Result<(), LiveError>,
    ) -> Result<T, PlayerBatchFailure> {
        let mut coverage = PlayerBatchCoverage {
            requested: uids.len(),
            processed: 0,
            rejected: 0,
        };
        let result = fold_bounded_player_batches(
            uids,
            initial,
            cancel,
            |accumulator, batch| {
                let outcome = (|| {
                    check_cancel(cancel)?;
                    if self.ticket.expired() {
                        return Err(LiveError::ChangingDate);
                    }
                    let job = self
                        .prepare_players(batch, fields)
                        .ok_or(LiveError::MemoryUnavailable)?;
                    let projection = job.read(cancel)?;
                    if !projection
                        .rows()
                        .iter()
                        .map(CandidatePlayer::uid)
                        .eq(batch.iter().copied())
                    {
                        return Err(LiveError::MemoryUnavailable);
                    }
                    reduce(accumulator, &projection)
                })();
                match outcome {
                    Ok(()) => coverage.processed += batch.len(),
                    Err(LiveError::MemoryUnavailable | LiveError::OsFailure) => {
                        coverage.rejected += batch.len();
                    }
                    Err(_) => {}
                }
                outcome
            },
            || self.validate_current_source(cancel),
        );
        result.map_err(|error| PlayerBatchFailure { error, coverage })
    }

    pub fn validate_current_source(&self, cancel: &AtomicBool) -> Result<(), LiveError> {
        match check_observation(self.ticket(), cancel) {
            ObservationCheck::Matched => check_cancel(cancel),
            ObservationCheck::DateChanged(_) | ObservationCheck::Expired => {
                Err(LiveError::ChangingDate)
            }
            ObservationCheck::Rejected(error) => Err(error),
        }
    }

    pub fn prepare_players(
        &self,
        uids: &[u32],
        fields: PlayerFields,
    ) -> Option<PlayerProjectionJob> {
        if uids.is_empty() || uids.len() > MAX_PLAYER_PROJECTIONS || self.ticket.expired() {
            return None;
        }
        #[cfg(windows)]
        let (targets, fm26_targets) = {
            let mut uids = uids.to_vec();
            uids.sort_unstable();
            uids.dedup();
            if self.ticket.edition() == GameEdition::Fm2026 {
                let anchors = self.fm26_anchors.as_ref()?;
                let fm26 = uids
                    .into_iter()
                    .map(|uid| {
                        let index = anchors
                            .players
                            .binary_search_by_key(&uid, |anchor| anchor.uid)
                            .ok()?;
                        Some((anchors.players[index], self.roster.players()[index].clone()))
                    })
                    .collect::<Option<Vec<_>>>()?;
                (Vec::new(), fm26)
            } else {
                let fm13 = uids
                    .into_iter()
                    .map(|uid| {
                        let index = self
                            .locations
                            .binary_search_by_key(&uid, |anchor| anchor.uid)
                            .ok()?;
                        Some((self.locations[index], self.roster.players()[index].clone()))
                    })
                    .collect::<Option<Vec<_>>>()?;
                (fm13, Vec::new())
            }
        };
        Some(PlayerProjectionJob {
            ticket: self.ticket.clone(),
            fields: fields.for_mode(self.ticket.mode()),
            #[cfg(windows)]
            targets,
            #[cfg(windows)]
            fm26_targets,
        })
    }

    pub fn show_player_projection(&mut self, projection: Option<PlayerProjection>) -> bool {
        if projection
            .as_ref()
            .is_some_and(|details| details.ticket != self.ticket || self.ticket.expired())
        {
            return false;
        }
        self.roster.projection = projection;
        true
    }

    #[cfg(windows)]
    pub(crate) fn player_anchor(&self, uid: u32) -> Option<ObjectAnchor> {
        let index = self
            .locations
            .binary_search_by_key(&uid, |anchor| anchor.uid)
            .ok()?;
        Some(self.locations[index])
    }

    #[cfg(windows)]
    pub(crate) fn entity_anchor(
        &self,
        target: writer::entity_writer::EntityTarget,
    ) -> Option<writer::entity_writer::ResolvedEntityAnchor> {
        use writer::entity_writer::{EntityTarget, ResolvedEntityAnchor};
        match target {
            EntityTarget::Club(uid) => self
                .entity_anchors
                .clubs
                .get(&uid.get())
                .copied()
                .map(ResolvedEntityAnchor::Club),
            EntityTarget::Staff(uid) => self
                .entity_anchors
                .staff
                .get(&uid.get())
                .copied()
                .map(ResolvedEntityAnchor::Staff),
            EntityTarget::Stadium(uid) => self
                .entity_anchors
                .stadiums
                .get(&uid.get())
                .copied()
                .map(ResolvedEntityAnchor::Stadium),
            EntityTarget::Nation(uid) => self
                .entity_anchors
                .nations
                .get(&uid.get())
                .copied()
                .map(ResolvedEntityAnchor::Nation),
            EntityTarget::Competition(uid) => self
                .entity_anchors
                .competitions
                .get(&uid.get())
                .copied()
                .map(ResolvedEntityAnchor::Competition),
        }
    }

    /// Applies an explicitly reviewed and user-confirmed patch set to the live FM2013 process.
    ///
    /// Never modifies `.fm` files on disk; FM2013 persists via its own Save Game flow.
    pub fn apply_patches(
        &self,
        confirmed: &writer::ConfirmedPatchSet,
        cancel: &AtomicBool,
    ) -> Result<writer::ApplyReport, writer::WriteError> {
        #[cfg(windows)]
        {
            platform::write::apply_patches(self, confirmed, cancel)
        }
        #[cfg(not(windows))]
        {
            let _ = (confirmed, cancel);
            Err(writer::WriteError::UnsupportedPlatform)
        }
    }

    /// Vacation-safe Matchday Guard enforcement for vital player fields ONLY
    /// (`Condition`, `MatchSharpness`, `Jadedness`, `Morale`, and active injury days).
    ///
    /// Allows enforcement across in-game day advances (e.g. **Go on Vacation**) without
    /// requiring `date == ticket.date()` or a full roster reload, while still verifying
    /// process identity, career incarnation, per-player `vtable` + `UID`, and writable memory.
    pub fn enforce_matchday_guard(
        &self,
        uids: &[u32],
        strict_uids: &[u32],
        cancel: &AtomicBool,
    ) -> Result<MatchdayGuardReport, writer::WriteError> {
        #[cfg(windows)]
        {
            platform::write::enforce_matchday_guard(self, uids, strict_uids, cancel)
        }
        #[cfg(not(windows))]
        {
            let _ = (uids, strict_uids, cancel);
            Err(writer::WriteError::UnsupportedPlatform)
        }
    }

    /// Executes a fresh, conflict-checked compensating undo restoring exact pre-write bytes.
    pub fn compensate_patches(
        &self,
        receipt: &writer::CompensationReceipt,
        cancel: &AtomicBool,
    ) -> Result<writer::ApplyReport, writer::WriteError> {
        #[cfg(windows)]
        {
            platform::write::compensate_patches(self, receipt, cancel)
        }
        #[cfg(not(windows))]
        {
            let _ = (receipt, cancel);
            Err(writer::WriteError::UnsupportedPlatform)
        }
    }

    /// Applies an explicitly confirmed patch batch to a live Club, Staff, or Stadium.
    pub fn apply_entity_patches(
        &self,
        batch: &writer::entity_writer::EntityPatchBatch,
        cancel: &AtomicBool,
    ) -> Result<writer::entity_writer::EntityApplyReport, writer::entity_writer::EntityWriteError>
    {
        #[cfg(windows)]
        {
            platform::write::apply_entity_patches(self, batch, cancel)
        }
        #[cfg(not(windows))]
        {
            let _ = (batch, cancel);
            Err(writer::entity_writer::EntityWriteError::UnsupportedBuild)
        }
    }

    /// Restores exact pre-write bytes recorded in an [`writer::entity_writer::EntityCompensationReceipt`].
    /// Lazily reads spoken languages and human-meaningful relations for one Staff or Human Manager
    /// UID in Editor mode (0 overhead during initial Load Game).
    pub fn read_staff_person_meta(
        &self,
        uid: u32,
        cancel: &AtomicBool,
    ) -> Result<PersonMeta, LiveError> {
        if self.roster.mode() != ObservationMode::EditorPreview {
            return Ok(PersonMeta::default());
        }
        #[cfg(windows)]
        {
            platform::read_staff_person_meta(self, uid, cancel)
        }
        #[cfg(not(windows))]
        {
            let _ = (uid, cancel);
            Err(LiveError::UnsupportedPlatform)
        }
    }

    /// Lazily reads deep Club metadata (active debts/loans, parent/feeder affiliations, chairman,
    /// and season ticket holders) for one Club UID (0 overhead during initial Load Game).
    pub fn read_club_meta(&self, uid: u32, cancel: &AtomicBool) -> Result<ClubMeta, LiveError> {
        if self.roster.mode() != ObservationMode::EditorPreview {
            return Ok(ClubMeta::default());
        }
        #[cfg(windows)]
        {
            platform::read_club_meta(self, uid, cancel)
        }
        #[cfg(not(windows))]
        {
            let _ = (uid, cancel);
            Err(LiveError::UnsupportedPlatform)
        }
    }

    pub fn compensate_entity_patches(
        &self,
        receipt: &writer::entity_writer::EntityCompensationReceipt,
        cancel: &AtomicBool,
    ) -> Result<writer::entity_writer::EntityApplyReport, writer::entity_writer::EntityWriteError>
    {
        #[cfg(windows)]
        {
            platform::write::compensate_entity_patches(self, receipt, cancel)
        }
        #[cfg(not(windows))]
        {
            let _ = (receipt, cancel);
            Err(writer::entity_writer::EntityWriteError::UnsupportedBuild)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admission {
    NoProcess,
    Choose(Vec<Candidate>),
    Observed(Box<Observation>),
    Rejected(LiveError),
}

#[cfg(any(windows, test))]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    build: String,
    binary_sha256: String,
    game_date: DateLocation,
    career_marker: CareerMarkerLocation,
    native_kinds: players::NativeKinds,
    limits: players::ScanLimits,
    attributes: Vec<AttributeDefinition>,
    positions: Vec<PositionDefinition>,
    biography: players::BiographyLayout,
}

#[cfg(any(windows, test))]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DateLocation {
    rva: u32,
    image_size: u32,
}

#[cfg(any(windows, test))]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CareerMarkerLocation {
    active_rva: u32,
    mirror_rva: u32,
}

#[cfg(any(windows, test))]
fn profile() -> Result<&'static Profile, LiveError> {
    static CACHED: OnceLock<Result<Profile, LiveError>> = OnceLock::new();
    CACHED
        .get_or_init(load_profile)
        .as_ref()
        .map_err(|error| *error)
}

#[cfg(any(windows, test))]
fn load_profile() -> Result<Profile, LiveError> {
    let value: Profile = serde_json::from_str(include_str!(
        "../../../packages/domain/src/fm2013-live-profile.json"
    ))
    .map_err(|_| LiveError::UnsupportedBuild)?;
    let image_words = [
        value.game_date.rva,
        value.career_marker.active_rva,
        value.career_marker.mirror_rva,
    ];
    if !value.biography.valid()
        || !players::valid_layout(
            &value.native_kinds,
            &value.limits,
            &value.attributes,
            &value.positions,
            value.game_date.image_size,
        )
        || value.build != "13.3.3f359652"
        || value.binary_sha256.len() != 64
        || !value
            .binary_sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
        || image_words.iter().enumerate().any(|(index, rva)| {
            *rva == 0
                || !rva.is_multiple_of(4)
                || rva
                    .checked_add(4)
                    .is_none_or(|end| end > value.game_date.image_size)
                || image_words[..index].contains(rva)
        })
    {
        return Err(LiveError::UnsupportedBuild);
    }
    Ok(value)
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), LiveError> {
    if cancel.load(Ordering::Acquire) {
        Err(LiveError::Cancelled)
    } else {
        Ok(())
    }
}

#[cfg(any(windows, test))]
fn verify_image(
    reader: impl Read,
    size: u64,
    expected: &str,
    cancel: &AtomicBool,
) -> Result<(), LiveError> {
    verify_image_bounded(reader, size, MAX_EXECUTABLE, expected, cancel)
}

#[cfg(any(windows, test))]
pub(crate) fn verify_image_bounded(
    mut reader: impl Read,
    size: u64,
    max_size: u64,
    expected: &str,
    cancel: &AtomicBool,
) -> Result<(), LiveError> {
    if size == 0 || size > max_size {
        return Err(LiveError::UnsupportedBuild);
    }
    let mut hash = Sha256::new();
    let mut remaining = size;
    let mut buffer = [0; 32 * 1024];
    while remaining > 0 {
        check_cancel(cancel)?;
        let length = remaining.min(buffer.len() as u64) as usize;
        let read = reader
            .read(&mut buffer[..length])
            .map_err(|_| LiveError::ImageUnavailable)?;
        if read == 0 {
            return Err(LiveError::ImageUnavailable);
        }
        hash.update(&buffer[..read]);
        remaining -= read as u64;
    }
    if reader
        .read(&mut buffer[..1])
        .map_err(|_| LiveError::ImageUnavailable)?
        != 0
    {
        return Err(LiveError::ImageUnavailable);
    }
    check_cancel(cancel)?;
    if format!("{:x}", hash.finalize()) != expected {
        return Err(LiveError::UnsupportedBuild);
    }
    Ok(())
}

/// Result of a vacation-safe Matchday Guard enforcement pass.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MatchdayGuardReport {
    pub players_restored: usize,
    pub fields_restored: usize,
}

/// Lightweight read-only preview of a currently running Football Manager process,
/// used by the Multi-Edition Game Switcher UI to distinguish simultaneous FM2013 / FM2026 saves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningGamePreview {
    pub candidate: Candidate,
    pub career_name: Option<String>,
    pub game_date: Option<NaiveDate>,
    pub has_loaded_career: bool,
}

/// Explicit Load Game action. A single visible process can be observed automatically;
/// multiple instances must be chosen, even if one of them cannot be queried.
pub fn discover(cancel: &AtomicBool) -> Admission {
    discover_with_mode(ObservationMode::Public, cancel)
}

/// Enumerates all running FM2013 and FM2026 processes with fast save-name / in-game date previews
/// without disturbing any currently active [`Observation`].
pub fn list_running_games(
    mode: ObservationMode,
    cancel: &AtomicBool,
) -> Result<Vec<RunningGamePreview>, LiveError> {
    #[cfg(windows)]
    {
        platform::list_running_games(mode, cancel)
    }
    #[cfg(not(windows))]
    {
        let _ = mode;
        Err(check_cancel(cancel)
            .err()
            .unwrap_or(LiveError::UnsupportedPlatform))
    }
}

pub fn discover_with_mode(mode: ObservationMode, cancel: &AtomicBool) -> Admission {
    #[cfg(windows)]
    {
        match platform::candidates(mode, cancel) {
            Ok(candidates) if candidates.is_empty() => Admission::NoProcess,
            Ok(candidates) if candidates.len() == 1 => observe(candidates[0], cancel),
            Ok(candidates) => Admission::Choose(candidates),
            Err(error) => Admission::Rejected(error),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = mode;
        Admission::Rejected(
            check_cancel(cancel)
                .err()
                .unwrap_or(LiveError::UnsupportedPlatform),
        )
    }
}

/// Revalidate the selected process instance before any remote read. No public
/// API accepts an address, arbitrary PID-only identity or writable handle.
pub fn observe(candidate: Candidate, cancel: &AtomicBool) -> Admission {
    #[cfg(windows)]
    {
        match platform::observe(candidate, cancel) {
            Ok(observation) => Admission::Observed(Box::new(observation)),
            Err(error) => Admission::Rejected(error),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = candidate;
        Admission::Rejected(
            check_cancel(cancel)
                .err()
                .unwrap_or(LiveError::UnsupportedPlatform),
        )
    }
}

/// A bounded check, not a new scan. Expiration is never renewed by a heartbeat.
pub fn check_observation(ticket: &ObservationTicket, cancel: &AtomicBool) -> ObservationCheck {
    if let Err(error) = check_cancel(cancel) {
        return ObservationCheck::Rejected(error);
    }
    if ticket.expired() {
        return ObservationCheck::Expired;
    }
    #[cfg(windows)]
    {
        match platform::check_observation(ticket, cancel) {
            Ok(_) if ticket.expired() => ObservationCheck::Expired,
            Ok(date) => classify_observation_date(ticket.date, date),
            Err(error) => ObservationCheck::Rejected(error),
        }
    }
    #[cfg(not(windows))]
    {
        ObservationCheck::Rejected(LiveError::UnsupportedPlatform)
    }
}

#[cfg(any(windows, test))]
fn classify_observation_date(previous: NaiveDate, observed: NaiveDate) -> ObservationCheck {
    if previous == observed {
        ObservationCheck::Matched
    } else {
        ObservationCheck::DateChanged(observed)
    }
}

/// Explicit refresh of the selected process and mode. No discovery or retargeting,
/// including after expiry. The full image/reader guards run for the new observation.
pub fn refresh_observation(ticket: &ObservationTicket, cancel: &AtomicBool) -> Admission {
    #[cfg(windows)]
    {
        match platform::observe_bound(ticket.candidate, Some(ticket), cancel) {
            Ok(observation) => Admission::Observed(Box::new(observation)),
            Err(error) => Admission::Rejected(error),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = ticket;
        Admission::Rejected(
            check_cancel(cancel)
                .err()
                .unwrap_or(LiveError::UnsupportedPlatform),
        )
    }
}

#[cfg(test)]
mod tests;
