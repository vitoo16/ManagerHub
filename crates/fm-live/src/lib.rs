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

mod clubs;
#[cfg(windows)]
mod platform;
mod players;
pub mod writer;
pub use clubs::{ClubIndex, ClubPage, ObservedClub};
#[cfg(feature = "test-fixtures")]
pub use players::SyntheticPlayerFixture;
pub use players::{
    AbilitySummary, AttributeCategory, AttributeDefinition, CandidateKind, CandidatePlayer,
    ClubLink, ClubRelation, CompetitionPage, ContractObservation, EditorValues, FamilyCoverage,
    FamilyDiagnostics, GraphDiagnostics, HiddenAttributes, LinkedObject, NationPage, ObjectFamily,
    ObservedCompetition, ObservedContract, ObservedNation, ObservedStadium, ObservedStaff,
    ObservedTeam, PersonalityAttributes, PlayerFields, PlayerOrder, PlayerPage, PlayerSearch,
    PlayerSearchResult, PlayerSeasonStats, PlayerUidLookup, PlayerVitals, PositionDefinition,
    RosterObservation, ScanStop, SeasonStatLine, StadiumPage, StaffEditorValues, StaffFacet,
    StaffKind, StaffPage, TeamPage,
};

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
    mode: ObservationMode,
    // Full FILETIME ticks, not Unix seconds; an error means instance identity was unavailable.
    creation_ticks: Result<u64, LiveError>,
}

impl Candidate {
    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn mode(&self) -> ObservationMode {
        self.mode
    }

    pub fn error(&self) -> Option<LiveError> {
        self.creation_ticks.err()
    }
}

/// A point-in-time development observation is never valid indefinitely.
pub const MAX_OBSERVATION_AGE: Duration = Duration::from_secs(120);

#[cfg(any(windows, test))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ObjectAnchor {
    pub(crate) person: u32,
    pub(crate) base: u32,
    pub(crate) marker: u32,
    pub(crate) uid: u32,
    pub(crate) sid: u32,
    pub(crate) attr: u32,
    pub(crate) first_name: u32,
    pub(crate) last_name: u32,
}

#[cfg(any(windows, test))]
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct RootIncarnation {
    pub(crate) game_vtable: u32,
    pub(crate) database_ptr: u32,
    pub(crate) database_names_begin: u32,
    pub(crate) database_names_end: u32,
    pub(crate) database_summary_ptr: u32,
    pub(crate) comp_manager_ptr: u32,
    pub(crate) load_utility_ptr: u32,
    pub(crate) save_utility_ptr: u32,
}

// Exact-build 13.3.3f359652 global singleton RVAs and RTTI vtable RVAs.
#[cfg(any(windows, test))]
pub(crate) const GAME_SINGLETON_RVA: u32 = 0x0248_8E98;
#[cfg(any(windows, test))]
pub(crate) const GAME_VTABLE_RVA: u32 = 0x01FD_7794;
#[cfg(any(windows, test))]
pub(crate) const GAME_LOAD_UTILITY_RVA: u32 = 0x0248_8EF8;
#[cfg(any(windows, test))]
pub(crate) const LOAD_UTILITY_VTABLE_RVA: u32 = 0x020E_6D40;
#[cfg(any(windows, test))]
pub(crate) const GAME_SAVE_UTILITY_RVA: u32 = 0x0248_8EFC;
#[cfg(any(windows, test))]
pub(crate) const SAVE_UTILITY_VTABLE_RVA: u32 = 0x020E_6D30;
#[cfg(any(windows, test))]
pub(crate) const UTILITY_STATE_TAG_OFFSET: u32 = 0x30;
#[cfg(any(windows, test))]
pub(crate) const UTILITY_ACTIVE_OFFSET: u32 = 0x34;
#[cfg(any(windows, test))]
pub(crate) const UTILITY_STATE_NONE: u32 = 0x4E4F_4E45; // "NONE"
#[cfg(any(windows, test))]
pub(crate) const UTILITY_STATE_SAVE: u32 = 0x5341_5645; // "SAVE" (retained post-save while idle)
#[cfg(any(windows, test))]
pub(crate) const GAME_COMP_MANAGER_RVA: u32 = 0x0248_69A4;
#[cfg(any(windows, test))]
pub(crate) const COMP_MANAGER_VTABLE_RVA: u32 = 0x01FC_99C4;
#[cfg(any(windows, test))]
pub(crate) const DATABASE_PTR_RVA: u32 = 0x0269_0188;
#[cfg(any(windows, test))]
pub(crate) const DATABASE_VTABLE_RVA: u32 = 0x0207_4834;
#[cfg(any(windows, test))]
pub(crate) const DATABASE_SUMMARY_PTR_RVA: u32 = 0x0269_1E08;
#[cfg(any(windows, test))]
pub(crate) const DATABASE_SUMMARY_VTABLE_RVA: u32 = 0x01FC_85E8;
#[cfg(any(windows, test))]
pub(crate) const CURRENT_DATE_PTR_RVA: u32 = 0x0269_0D7C;
#[cfg(any(windows, test))]
pub(crate) const CURRENT_DATE_VTABLE_RVA: u32 = 0x01FC_6C38;
#[cfg(any(windows, test))]
pub(crate) const SI_DATE_VTABLE_RVA: u32 = 0x01FC_6BF8;
#[cfg(any(windows, test))]
pub(crate) const DATABASE_PERSON_NAMES_OFFSET: u32 = 0x010C;

/// Reads the authoritative live simulation date from `CURRENT_DATE` (`0x0269_0D7C`) ->
/// `+0x04` (`SI_DATE`) -> `+0x04` (`u16 doy, u16 year`). Unlike `GAME + 0x80` (which
/// retains the last-saved/loaded date until FM2013 saves), `CURRENT_DATE` advances on
/// every calendar rollover without requiring a save. Fails closed on null pointers,
/// wrong RTTI vtables, unreadable memory, mid-transition changes, or sentinel dates.
#[cfg(any(windows, test))]
pub(crate) fn read_live_simulation_date(
    image_base: usize,
    read_image_u32: &mut impl FnMut(u32) -> Result<u32, LiveError>,
    read_remote: &mut impl FnMut(u32, &mut [u8]) -> bool,
) -> Result<NaiveDate, LiveError> {
    let base_u32 = u32::try_from(image_base).map_err(|_| LiveError::NoStableCareer)?;
    let expected_cd_vt = base_u32
        .checked_add(CURRENT_DATE_VTABLE_RVA)
        .ok_or(LiveError::NoStableCareer)?;
    let expected_si_vt = base_u32
        .checked_add(SI_DATE_VTABLE_RVA)
        .ok_or(LiveError::NoStableCareer)?;
    let read_once = |read_img: &mut dyn FnMut(u32) -> Result<u32, LiveError>,
                     read_mem: &mut dyn FnMut(u32, &mut [u8]) -> bool|
     -> Result<(u32, u32, [u8; 4]), LiveError> {
        let cd_ptr =
            players::pointer(read_img(CURRENT_DATE_PTR_RVA)?).ok_or(LiveError::NoStableCareer)?;
        let cd_vt =
            players::word(&mut |a, b| read_mem(a, b), cd_ptr).ok_or(LiveError::NoStableCareer)?;
        if cd_vt != expected_cd_vt {
            return Err(LiveError::NoStableCareer);
        }
        let si_date_ptr = cd_ptr
            .checked_add(4)
            .and_then(|addr| players::word(&mut |a, b| read_mem(a, b), addr))
            .and_then(players::pointer)
            .ok_or(LiveError::NoStableCareer)?;
        let si_vt = players::word(&mut |a, b| read_mem(a, b), si_date_ptr)
            .ok_or(LiveError::NoStableCareer)?;
        if si_vt != expected_si_vt {
            return Err(LiveError::NoStableCareer);
        }
        let mut date_bytes = [0u8; 4];
        let date_addr = si_date_ptr
            .checked_add(4)
            .ok_or(LiveError::NoStableCareer)?;
        if !read_mem(date_addr, &mut date_bytes) {
            return Err(LiveError::MemoryUnavailable);
        }
        Ok((cd_ptr, si_date_ptr, date_bytes))
    };
    let (cd1, si1, first) = read_once(read_image_u32, read_remote)?;
    let (cd2, si2, second) = read_once(read_image_u32, read_remote)?;
    if cd1 != cd2 || si1 != si2 {
        return Err(LiveError::ChangingDate);
    }
    stable_date(first, second)
}

#[cfg(any(windows, test))]
pub(crate) fn validate_root_incarnation(
    base: usize,
    read_image_u32: &mut impl FnMut(u32) -> Result<u32, LiveError>,
    read_remote: &mut impl FnMut(u32, &mut [u8]) -> bool,
) -> Result<RootIncarnation, LiveError> {
    let rebased = |rva: u32| -> Result<u32, LiveError> {
        base.checked_add(rva as usize)
            .and_then(|addr| u32::try_from(addr).ok())
            .ok_or(LiveError::MemoryUnavailable)
    };
    let expected_game_vtable = rebased(GAME_VTABLE_RVA)?;
    let game_vtable = read_image_u32(GAME_SINGLETON_RVA)?;
    if game_vtable != expected_game_vtable {
        return Err(LiveError::MemoryUnavailable);
    }

    let require_typed_root = |slot_rva: u32,
                              expected_vt_rva: u32,
                              read_img: &mut dyn FnMut(u32) -> Result<u32, LiveError>,
                              read_mem: &mut dyn FnMut(u32, &mut [u8]) -> bool|
     -> Result<u32, LiveError> {
        let ptr = players::pointer(read_img(slot_rva)?).ok_or(LiveError::NoStableCareer)?;
        let expected_vt = rebased(expected_vt_rva)?;
        let observed_vt = players::word(&mut |addr, out| read_mem(addr, out), ptr)
            .ok_or(LiveError::NoStableCareer)?;
        if observed_vt != expected_vt {
            return Err(LiveError::NoStableCareer);
        }
        Ok(ptr)
    };

    let load_utility_ptr = require_typed_root(
        GAME_LOAD_UTILITY_RVA,
        LOAD_UTILITY_VTABLE_RVA,
        read_image_u32,
        read_remote,
    )?;
    let save_utility_ptr = require_typed_root(
        GAME_SAVE_UTILITY_RVA,
        SAVE_UTILITY_VTABLE_RVA,
        read_image_u32,
        read_remote,
    )?;
    let load_state = load_utility_ptr
        .checked_add(UTILITY_STATE_TAG_OFFSET)
        .and_then(|addr| players::word(read_remote, addr))
        .ok_or(LiveError::NoStableCareer)?;
    if load_state != UTILITY_STATE_NONE {
        return Err(LiveError::NoStableCareer);
    }
    let save_state = save_utility_ptr
        .checked_add(UTILITY_STATE_TAG_OFFSET)
        .and_then(|addr| players::word(read_remote, addr))
        .ok_or(LiveError::NoStableCareer)?;
    let save_active = save_utility_ptr
        .checked_add(UTILITY_ACTIVE_OFFSET)
        .and_then(|addr| players::word(read_remote, addr))
        .ok_or(LiveError::NoStableCareer)?;
    if (save_state != UTILITY_STATE_NONE && save_state != UTILITY_STATE_SAVE) || save_active != 0 {
        return Err(LiveError::NoStableCareer);
    }

    let database_ptr = require_typed_root(
        DATABASE_PTR_RVA,
        DATABASE_VTABLE_RVA,
        read_image_u32,
        read_remote,
    )?;
    let database_names_begin = database_ptr
        .checked_add(DATABASE_PERSON_NAMES_OFFSET)
        .and_then(|addr| players::word(read_remote, addr))
        .and_then(players::pointer)
        .ok_or(LiveError::NoStableCareer)?;
    let database_names_end = database_ptr
        .checked_add(DATABASE_PERSON_NAMES_OFFSET + 4)
        .and_then(|addr| players::word(read_remote, addr))
        .and_then(players::pointer)
        .ok_or(LiveError::NoStableCareer)?;
    let names_span = database_names_end
        .checked_sub(database_names_begin)
        .ok_or(LiveError::NoStableCareer)?;
    if names_span == 0 || !names_span.is_multiple_of(4) {
        return Err(LiveError::NoStableCareer);
    }

    let database_summary_ptr = require_typed_root(
        DATABASE_SUMMARY_PTR_RVA,
        DATABASE_SUMMARY_VTABLE_RVA,
        read_image_u32,
        read_remote,
    )?;
    let comp_manager_ptr = require_typed_root(
        GAME_COMP_MANAGER_RVA,
        COMP_MANAGER_VTABLE_RVA,
        read_image_u32,
        read_remote,
    )?;

    Ok(RootIncarnation {
        game_vtable,
        database_ptr,
        database_names_begin,
        database_names_end,
        database_summary_ptr,
        comp_manager_ptr,
        load_utility_ptr,
        save_utility_ptr,
    })
}

/// Private, bounded incarnation fingerprint of the observed game/database
/// singletons and a deterministic sample of native player objects.
/// Never exposed through the public API, Debug, or persisted storage.
#[cfg(any(windows, test))]
#[derive(Clone, PartialEq, Eq, Default)]
pub(crate) struct IncarnationSnapshot {
    pub(crate) roots: RootIncarnation,
    pub(crate) anchors: Vec<ObjectAnchor>,
}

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
}

impl std::fmt::Debug for ObservationTicket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ObservationTicket")
            .field("generation", &self.generation)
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

pub const MAX_PLAYER_PROJECTIONS: usize = 256;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PlayerBatchCoverage {
    pub requested: usize,
    pub processed: usize,
    pub rejected: usize,
}

impl PlayerBatchCoverage {
    pub fn unprocessed(self) -> usize {
        self.requested - self.processed - self.rejected
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerBatchFailure {
    pub error: LiveError,
    pub coverage: PlayerBatchCoverage,
}

// The transport limit applies per batch, never to the total requested cohort.
// The accumulator is returned only after every batch and final validation succeed.
fn fold_bounded_player_batches<T>(
    uids: &[u32],
    mut accumulator: T,
    cancel: &AtomicBool,
    mut consume: impl FnMut(&mut T, &[u32]) -> Result<(), LiveError>,
    validate_final: impl FnOnce() -> Result<(), LiveError>,
) -> Result<T, LiveError> {
    check_cancel(cancel)?;
    let mut previous = None;
    for batch in uids.chunks(MAX_PLAYER_PROJECTIONS) {
        check_cancel(cancel)?;
        for &uid in batch {
            if uid == 0 || previous.is_some_and(|last| last >= uid) {
                return Err(LiveError::MemoryUnavailable);
            }
            previous = Some(uid);
        }
        consume(&mut accumulator, batch)?;
        check_cancel(cancel)?;
    }
    validate_final()?;
    check_cancel(cancel)?;
    Ok(accumulator)
}

#[cfg(test)]
mod bounded_batch_tests {
    use super::*;

    #[test]
    fn complete_cohorts_are_not_truncated_at_the_transport_limit() {
        for size in [0u32, 255, 256, 257, 1_000, 10_000, 50_000, 150_000] {
            let uids: Vec<_> = (1..=size).collect();
            let cancel = AtomicBool::new(false);
            let result = fold_bounded_player_batches(
                &uids,
                (0usize, 0u64),
                &cancel,
                |(processed, sum), batch| {
                    assert!(batch.len() <= MAX_PLAYER_PROJECTIONS);
                    *processed += batch.len();
                    *sum += batch.iter().map(|&uid| u64::from(uid)).sum::<u64>();
                    Ok(())
                },
                || Ok(()),
            )
            .unwrap();
            let n = u64::from(size);
            assert_eq!(result, (size as usize, n * (n + 1) / 2));
        }
    }

    #[test]
    fn cancellation_and_source_failure_prevent_final_publication() {
        let uids: Vec<_> = (1..=1_000).collect();
        let cancel = AtomicBool::new(false);
        let mut batches = 0;
        let result = fold_bounded_player_batches(
            &uids,
            (),
            &cancel,
            |_, _| {
                batches += 1;
                cancel.store(true, Ordering::Release);
                Ok(())
            },
            || panic!("cancelled query must not reach final validation"),
        );
        assert_eq!(result, Err(LiveError::Cancelled));
        assert_eq!(batches, 1);
        cancel.store(false, Ordering::Release);
        assert_eq!(
            fold_bounded_player_batches(
                &uids,
                (),
                &cancel,
                |_, _| Ok(()),
                || { Err(LiveError::CareerChanged) }
            ),
            Err(LiveError::CareerChanged)
        );
    }

    #[test]
    fn duplicate_across_batch_boundary_is_rejected() {
        let mut uids: Vec<_> = (1..=257).collect();
        uids[256] = 256;
        let cancel = AtomicBool::new(false);
        assert_eq!(
            fold_bounded_player_batches(
                &uids,
                (),
                &cancel,
                |_, _| Ok(()),
                || { panic!("invalid cohort must not publish") }
            ),
            Err(LiveError::MemoryUnavailable)
        );
    }
}

/// A request bound to one observation. The native locators stay in the reader.
pub struct PlayerProjectionJob {
    ticket: ObservationTicket,
    fields: PlayerFields,
    #[cfg(windows)]
    targets: Vec<(ObjectAnchor, CandidatePlayer)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerProjection {
    ticket: ObservationTicket,
    fields: PlayerFields,
    rows: std::sync::Arc<[CandidatePlayer]>,
    sampled_at: Instant,
}

impl PlayerProjection {
    pub fn player(&self, uid: u32) -> Option<&CandidatePlayer> {
        self.rows
            .binary_search_by_key(&uid, CandidatePlayer::uid)
            .ok()
            .map(|index| &self.rows[index])
    }

    pub fn rows(&self) -> &[CandidatePlayer] {
        &self.rows
    }

    pub fn fields(&self) -> PlayerFields {
        self.fields
    }

    /// Counts requested field groups with a verified observation, including
    /// verified empty contract vectors and season containers with zero rows.
    pub fn field_coverage(&self) -> (usize, usize) {
        let mut present = 0;
        let mut expected = 0;
        for player in self.rows() {
            let editor = player.editor_values();
            for (field, known) in [
                (
                    PlayerFields::BIOGRAPHY,
                    editor
                        .is_some_and(|e| e.birth_date().is_some() || e.primary_nation().is_some()),
                ),
                (
                    PlayerFields::ABILITY,
                    editor.is_some_and(|e| e.ability().is_some() || e.vitals().is_some()),
                ),
                (PlayerFields::RATINGS, editor.is_some()),
                (
                    PlayerFields::PERSONALITY,
                    editor.is_some_and(|e| e.personality().is_some() || e.hidden().is_some()),
                ),
                (
                    PlayerFields::CONTRACTS,
                    editor.is_some_and(|e| {
                        !matches!(e.contracts(), ContractObservation::Unavailable)
                    }),
                ),
                (PlayerFields::SEASON, player.season_stats().is_some()),
                (PlayerFields::COMPETITIVE, player.season_stats().is_some()),
            ] {
                if self.fields.contains(field) {
                    expected += 1;
                    present += usize::from(known);
                }
            }
        }
        (present, expected)
    }

    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self
                .rows
                .iter()
                .map(CandidatePlayer::retained_bytes)
                .sum::<usize>()
    }
}

impl PlayerProjectionJob {
    pub fn read(self, cancel: &AtomicBool) -> Result<PlayerProjection, LiveError> {
        self.read_cached(None, cancel)
    }

    /// Two independently bound, uncached reads for one editor draft. Matching
    /// content is a necessary check, not a game-owned revision or write permit.
    pub fn read_for_review(self, cancel: &AtomicBool) -> Result<PlayerProjection, LiveError> {
        check_cancel(cancel)?;
        #[cfg(windows)]
        {
            if self.ticket.mode() != ObservationMode::EditorPreview
                || self.fields != PlayerFields::RATINGS.with(PlayerFields::ABILITY)
                || self.targets.len() != 1
            {
                return Err(LiveError::AccessDenied);
            }
            let first = platform::project_players(&self, false, cancel)?;
            let second = self.read(cancel)?;
            check_cancel(cancel)?;
            let ([before], [after]) = (first.as_ref(), second.rows()) else {
                return Err(LiveError::MemoryUnavailable);
            };
            if before.uid() != after.uid()
                || before.kind() != CandidateKind::Player
                || after.kind() != CandidateKind::Player
            {
                return Err(LiveError::CareerChanged);
            }
            let (Some(a), Some(b)) = (before.editor_values(), after.editor_values()) else {
                return Err(LiveError::MemoryUnavailable);
            };
            if !a.same_review_inputs(b) {
                return Err(LiveError::MemoryUnavailable);
            }
            Ok(second)
        }
        #[cfg(not(windows))]
        Err(LiveError::UnsupportedPlatform)
    }

    /// Cached rows can be reused only as a whole batch for a matching ticket.
    pub fn read_cached(
        self,
        cached: Option<PlayerProjection>,
        cancel: &AtomicBool,
    ) -> Result<PlayerProjection, LiveError> {
        check_cancel(cancel)?;
        #[cfg(windows)]
        {
            let cached = cached.filter(|cached| {
                cached.ticket == self.ticket
                    && cached.fields == self.fields
                    && cached.sampled_at.elapsed() < Duration::from_secs(5)
                    && cached
                        .rows
                        .iter()
                        .map(CandidatePlayer::uid)
                        .eq(self.targets.iter().map(|(anchor, _)| anchor.uid))
            });
            let sampled_at = Instant::now();
            let rows = platform::project_players(&self, cached.is_some(), cancel)?;
            Ok(cached.unwrap_or(PlayerProjection {
                ticket: self.ticket,
                fields: self.fields,
                rows,
                sampled_at,
            }))
        }
        #[cfg(not(windows))]
        {
            let _ = (self.ticket, self.fields, cached);
            Err(LiveError::UnsupportedPlatform)
        }
    }
}

impl Observation {
    pub fn pid(&self) -> u32 {
        self.ticket.pid()
    }

    pub fn ticket(&self) -> &ObservationTicket {
        &self.ticket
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
        let targets = {
            let mut uids = uids.to_vec();
            uids.sort_unstable();
            uids.dedup();
            uids.into_iter()
                .map(|uid| {
                    let index = self
                        .locations
                        .binary_search_by_key(&uid, |anchor| anchor.uid)
                        .ok()?;
                    Some((self.locations[index], self.roster.players()[index].clone()))
                })
                .collect::<Option<Vec<_>>>()?
        };
        Some(PlayerProjectionJob {
            ticket: self.ticket.clone(),
            fields: fields.for_mode(self.ticket.mode()),
            #[cfg(windows)]
            targets,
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

#[cfg(any(windows, test))]
fn stable_career_marker(
    active: u32,
    mirror: u32,
    repeat_active: u32,
    repeat_mirror: u32,
) -> Result<(NonZeroU32, NonZeroU32), LiveError> {
    if active != repeat_active || mirror != repeat_mirror {
        return Err(LiveError::NoStableCareer);
    }
    let a = NonZeroU32::new(active).ok_or(LiveError::NoStableCareer)?;
    let m = NonZeroU32::new(mirror).ok_or(LiveError::NoStableCareer)?;
    Ok((a, m))
}

#[cfg(any(windows, test))]
fn require_same_career(
    expected: (NonZeroU32, NonZeroU32),
    actual: (NonZeroU32, NonZeroU32),
) -> Result<(), LiveError> {
    if expected == actual {
        Ok(())
    } else {
        Err(LiveError::CareerChanged)
    }
}

#[cfg(any(windows, test))]
pub(crate) const MAX_OBJECT_ANCHORS: usize = 16;

#[cfg(any(windows, test))]
pub(crate) fn select_object_anchors(anchors: &[ObjectAnchor]) -> Vec<ObjectAnchor> {
    let total = anchors.len();
    if total <= MAX_OBJECT_ANCHORS {
        return anchors.to_vec();
    }
    let mut selected = Vec::with_capacity(MAX_OBJECT_ANCHORS);
    for i in 0..MAX_OBJECT_ANCHORS {
        let index = i * (total - 1) / (MAX_OBJECT_ANCHORS - 1);
        selected.push(anchors[index]);
    }
    selected
}

#[cfg(any(windows, test))]
pub(crate) fn verify_object_anchor(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    anchor: &ObjectAnchor,
) -> bool {
    let Some(marker) = players::word(read, anchor.person) else {
        return false;
    };
    let Some(uid) = anchor
        .person
        .checked_add(20)
        .and_then(|addr| players::word(read, addr))
    else {
        return false;
    };
    let Some(sid) = anchor
        .person
        .checked_add(24)
        .and_then(|addr| players::word(read, addr))
    else {
        return false;
    };
    let Some(uid2) = anchor
        .person
        .checked_add(28)
        .and_then(|addr| players::word(read, addr))
    else {
        return false;
    };
    let Some(first_name) = anchor
        .person
        .checked_add(92)
        .and_then(|addr| players::word(read, addr))
    else {
        return false;
    };
    let Some(last_name) = anchor
        .person
        .checked_add(96)
        .and_then(|addr| players::word(read, addr))
    else {
        return false;
    };
    let Some(attr) = anchor
        .base
        .checked_add(228)
        .and_then(|addr| players::word(read, addr))
    else {
        return false;
    };
    marker == anchor.marker
        && uid == anchor.uid
        && uid2 == anchor.uid
        && sid == anchor.sid
        && first_name == anchor.first_name
        && last_name == anchor.last_name
        && attr == anchor.attr
}

#[cfg(any(windows, test))]
fn require_refresh_continuity(
    prior: &IncarnationSnapshot,
    roots: &RootIncarnation,
    locations: &[ObjectAnchor],
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
) -> Result<(), LiveError> {
    // A retired object can remain readable. Require its exact identity in the
    // freshly indexed roster as well as at the original live location.
    for anchor in &prior.anchors {
        let index = locations
            .binary_search_by_key(&anchor.uid, |entry| entry.uid)
            .map_err(|_| LiveError::CareerChanged)?;
        if locations[index] != *anchor {
            return Err(LiveError::CareerChanged);
        }
    }
    require_same_incarnation(prior, roots, read)
}

#[cfg(any(windows, test))]
pub(crate) fn require_same_incarnation(
    expected: &IncarnationSnapshot,
    actual_roots: &RootIncarnation,
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
) -> Result<(), LiveError> {
    if expected.roots != *actual_roots {
        return Err(LiveError::CareerChanged);
    }
    if expected.anchors.is_empty()
        || !expected
            .anchors
            .iter()
            .all(|anchor| verify_object_anchor(read, anchor))
    {
        return Err(LiveError::CareerChanged);
    }
    Ok(())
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
    mut reader: impl Read,
    size: u64,
    expected: &str,
    cancel: &AtomicBool,
) -> Result<(), LiveError> {
    if size == 0 || size > MAX_EXECUTABLE {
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

#[cfg(any(windows, test))]
fn decode_date(bytes: [u8; 4]) -> Result<NaiveDate, LiveError> {
    let day = i16::from_le_bytes([bytes[0], bytes[1]]);
    let year = i16::from_le_bytes([bytes[2], bytes[3]]);
    if !(1001..3000).contains(&year) || day < 0 {
        return Err(LiveError::InvalidDate);
    }
    NaiveDate::from_yo_opt(i32::from(year), day as u32 + 1).ok_or(LiveError::InvalidDate)
}

#[cfg(any(windows, test))]
fn stable_date(first: [u8; 4], second: [u8; 4]) -> Result<NaiveDate, LiveError> {
    if first != second {
        return Err(LiveError::ChangingDate);
    }
    decode_date(first)
}

/// Explicit Load Game action. A single visible process can be observed automatically;
/// multiple instances must be chosen, even if one of them cannot be queried.
pub fn discover(cancel: &AtomicBool) -> Admission {
    discover_with_mode(ObservationMode::Public, cancel)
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
mod tests {
    use super::*;

    #[test]
    fn career_marker_requires_stable_nonzero_pair_and_rejects_a_changed_save() {
        let a = stable_career_marker(7, 7, 7, 7).unwrap();
        let post_save =
            stable_career_marker(0x0062_098D, 0xB089_722D, 0x0062_098D, 0xB089_722D).unwrap();
        let b = stable_career_marker(19, 19, 19, 19).unwrap();
        assert_eq!(require_same_career(a, a), Ok(()));
        assert_eq!(require_same_career(post_save, post_save), Ok(()));
        assert_eq!(require_same_career(a, b), Err(LiveError::CareerChanged));
        assert_eq!(
            require_same_career(a, post_save),
            Err(LiveError::CareerChanged)
        );
        for (active, mirror, ra, rm) in [
            (0, 0, 0, 0),
            (0, 7, 0, 7),
            (7, 0, 7, 0),
            (7, 19, 8, 19),
            (7, 19, 7, 20),
        ] {
            assert_eq!(
                stable_career_marker(active, mirror, ra, rm),
                Err(LiveError::NoStableCareer)
            );
        }
    }

    #[test]
    fn observation_tickets_expire_without_extension_and_dates_are_not_careers() {
        let now = Instant::now();
        let date = NaiveDate::from_ymd_opt(2013, 1, 1).unwrap();
        let ticket = ObservationTicket {
            generation: next_observation_generation().unwrap(),
            candidate: Candidate {
                pid: 1,
                mode: ObservationMode::Public,
                creation_ticks: Ok(42),
            },
            date,
            observed_at: now,
            image_path: PathBuf::from("synthetic"),
            image_base: 0x10000,
            career_marker: (NonZeroU32::MIN, NonZeroU32::MIN),
            incarnation: IncarnationSnapshot::default(),
        };
        assert!(!ticket.expired_at(now));
        assert!(ticket.expired_at(now + MAX_OBSERVATION_AGE));
        let future = now + Duration::from_secs(1);
        let mut moved_clock = ticket.clone();
        moved_clock.observed_at = future;
        assert!(moved_clock.expired_at(now));
        let mut different_generation = ticket.clone();
        different_generation.generation = next_observation_generation().unwrap();
        assert_ne!(ticket, different_generation);
        assert_eq!(
            classify_observation_date(date, date),
            ObservationCheck::Matched
        );
        let next = date.succ_opt().unwrap();
        assert_eq!(
            classify_observation_date(date, next),
            ObservationCheck::DateChanged(next)
        );
        assert_eq!(
            classify_observation_date(next, date),
            ObservationCheck::DateChanged(date)
        );
        let cancelled = AtomicBool::new(true);
        assert_eq!(
            check_observation(&ticket, &cancelled),
            ObservationCheck::Rejected(LiveError::Cancelled)
        );
        if let Some(past) = now.checked_sub(MAX_OBSERVATION_AGE) {
            let mut expired = ticket.clone();
            expired.observed_at = past;
            assert_eq!(
                check_observation(&expired, &AtomicBool::new(false)),
                ObservationCheck::Expired
            );
        }
        assert!(!format!("{ticket:?}").contains("synthetic"));
    }

    #[test]
    fn existing_exact_profile_is_consistent() {
        let value = profile().unwrap();
        assert_eq!(value.game_date.image_size, 45_297_664);
        assert_eq!(value.game_date.rva, 38_309_656);
    }

    #[test]
    fn image_hash_requires_exact_bounded_length_and_digest() {
        let image = b"synthetic executable";
        let digest = format!("{:x}", Sha256::digest(image));
        let cancel = AtomicBool::new(false);
        let size = image.len() as u64;
        assert_eq!(verify_image(&image[..], size, &digest, &cancel), Ok(()));
        assert_eq!(
            verify_image(&image[..], size, &"0".repeat(64), &cancel),
            Err(LiveError::UnsupportedBuild)
        );
        for length in [size - 1, size + 1] {
            assert_eq!(
                verify_image(&image[..], length, &digest, &cancel),
                Err(LiveError::ImageUnavailable)
            );
        }
        assert_eq!(
            verify_image(&image[..], MAX_EXECUTABLE + 1, &digest, &cancel),
            Err(LiveError::UnsupportedBuild)
        );
        cancel.store(true, Ordering::Release);
        assert_eq!(
            verify_image(&image[..], size, &digest, &cancel),
            Err(LiveError::Cancelled)
        );
    }

    #[test]
    fn repeated_native_date_rejects_changes_sentinels_and_overflow() {
        let bytes = |day: i16, year: i16| {
            let [a, b] = day.to_le_bytes();
            let [c, d] = year.to_le_bytes();
            [a, b, c, d]
        };
        let leap = bytes(365, 2012);
        assert_eq!(stable_date(leap, leap).unwrap().to_string(), "2012-12-31");
        assert_eq!(decode_date(bytes(365, 2013)), Err(LiveError::InvalidDate));
        assert_eq!(decode_date(bytes(-1, 2013)), Err(LiveError::InvalidDate));
        assert_eq!(decode_date(bytes(0, 0)), Err(LiveError::InvalidDate));
        assert_eq!(
            stable_date(leap, bytes(0, 2013)),
            Err(LiveError::ChangingDate)
        );
    }

    #[test]
    fn incarnation_check_rejects_replaced_roots_or_reallocated_sentinel_anchors() {
        use std::collections::BTreeMap;

        let mut memory = BTreeMap::new();
        let mut put_word = |addr: u32, val: u32| {
            for (i, byte) in val.to_le_bytes().iter().enumerate() {
                memory.insert(addr + i as u32, *byte);
            }
        };
        let anchor = ObjectAnchor {
            person: 0x20164,
            base: 0x20000,
            marker: 0x50000,
            uid: 1001,
            sid: 7,
            attr: 0x40000,
            first_name: 0x30000,
            last_name: 0x31000,
        };
        put_word(anchor.person, anchor.marker);
        put_word(anchor.person + 20, anchor.uid);
        put_word(anchor.person + 24, anchor.sid);
        put_word(anchor.person + 28, anchor.uid);
        put_word(anchor.person + 92, anchor.first_name);
        put_word(anchor.person + 96, anchor.last_name);
        put_word(anchor.base + 228, anchor.attr);

        let roots = RootIncarnation {
            game_vtable: 0x020B_7794,
            database_ptr: 0x063A_21A8,
            database_names_begin: 0x113D_5020,
            database_names_end: 0x1146_CAF8,
            database_summary_ptr: 0x0F90_FC60,
            comp_manager_ptr: 0x424C_6010,
            load_utility_ptr: 0x069C_2FF0,
            save_utility_ptr: 0x06A5_9920,
        };
        let snapshot = IncarnationSnapshot {
            roots,
            anchors: vec![anchor],
        };
        let mut read = |addr: u32, out: &mut [u8]| {
            for (i, byte) in out.iter_mut().enumerate() {
                let Some(value) = memory.get(&(addr + i as u32)) else {
                    return false;
                };
                *byte = *value;
            }
            true
        };
        assert_eq!(
            require_same_incarnation(&snapshot, &roots, &mut read),
            Ok(())
        );

        // Inserting a UID shifts the new sample without replacing the old player.
        let earlier = ObjectAnchor { uid: 999, ..anchor };
        assert_eq!(
            require_refresh_continuity(&snapshot, &roots, &[earlier, anchor], &mut read),
            Ok(())
        );
        // Old bytes still match, but the fresh index lost or replaced this UID.
        for locations in [
            vec![earlier],
            vec![ObjectAnchor {
                person: anchor.person + 4,
                ..anchor
            }],
        ] {
            assert_eq!(
                require_refresh_continuity(&snapshot, &roots, &locations, &mut read),
                Err(LiveError::CareerChanged)
            );
        }
        // The index was coherent during the scan but the final live read failed.
        assert_eq!(
            require_refresh_continuity(&snapshot, &roots, &[anchor], &mut |_, _| false),
            Err(LiveError::CareerChanged)
        );

        // Simulate same-career reload where DATABASE* or COMP_MANAGER* changes.
        let mut changed_roots = roots;
        changed_roots.comp_manager_ptr = 0x4300_0010;
        assert_eq!(
            require_same_incarnation(&snapshot, &changed_roots, &mut read),
            Err(LiveError::CareerChanged)
        );

        // Simulate same-career reload where roots somehow matched but a sentinel object's attr pointer moved.
        memory.insert(anchor.base + 228, 0xFF);
        let mut read_moved = |addr: u32, out: &mut [u8]| {
            for (i, byte) in out.iter_mut().enumerate() {
                let Some(value) = memory.get(&(addr + i as u32)) else {
                    return false;
                };
                *byte = *value;
            }
            true
        };
        assert_eq!(
            require_same_incarnation(&snapshot, &roots, &mut read_moved),
            Err(LiveError::CareerChanged)
        );

        // Anchor selection stays bounded at MAX_OBJECT_ANCHORS and spans first..last.
        let many: Vec<_> = (0..100u32)
            .map(|i| ObjectAnchor {
                uid: i + 1,
                ..anchor
            })
            .collect();
        let selected = select_object_anchors(&many);
        assert_eq!(selected.len(), MAX_OBJECT_ANCHORS);
        assert_eq!(selected.first().unwrap().uid, 1);
        assert_eq!(selected.last().unwrap().uid, 100);

        // Debug output must never leak native root or anchor coordinates.
        let ticket = ObservationTicket {
            generation: next_observation_generation().unwrap(),
            candidate: Candidate {
                pid: 1,
                mode: ObservationMode::Public,
                creation_ticks: Ok(42),
            },
            date: NaiveDate::from_ymd_opt(2012, 7, 17).unwrap(),
            observed_at: Instant::now(),
            image_path: PathBuf::from("synthetic"),
            image_base: 0x000E_0000,
            career_marker: (NonZeroU32::MIN, NonZeroU32::MIN),
            incarnation: snapshot,
        };
        let debug = format!("{ticket:?}");
        assert!(!debug.contains("063a21a8"));
        assert!(!debug.contains("20164"));
    }

    #[test]
    fn root_incarnation_rejects_null_unreadable_wrong_vtable_busy_or_invalid_vectors() {
        use std::collections::BTreeMap;

        let base: usize = 0x000E_0000;
        let base_u32 = base as u32;
        let make_env = || {
            let mut img = BTreeMap::<u32, u32>::new();
            let mut mem = BTreeMap::<u32, u8>::new();
            let mut put_w = |addr: u32, val: u32| {
                for (i, b) in val.to_le_bytes().iter().enumerate() {
                    mem.insert(addr + i as u32, *b);
                }
            };
            img.insert(GAME_SINGLETON_RVA, base_u32 + GAME_VTABLE_RVA);
            img.insert(GAME_LOAD_UTILITY_RVA, 0x069C_2FF0);
            img.insert(GAME_SAVE_UTILITY_RVA, 0x06A5_9920);
            img.insert(DATABASE_PTR_RVA, 0x063A_21A8);
            img.insert(DATABASE_SUMMARY_PTR_RVA, 0x0F90_FC60);
            img.insert(GAME_COMP_MANAGER_RVA, 0x424C_6010);

            put_w(0x069C_2FF0, base_u32 + LOAD_UTILITY_VTABLE_RVA);
            put_w(0x069C_2FF0 + UTILITY_STATE_TAG_OFFSET, UTILITY_STATE_NONE);
            put_w(0x06A5_9920, base_u32 + SAVE_UTILITY_VTABLE_RVA);
            put_w(0x06A5_9920 + UTILITY_STATE_TAG_OFFSET, UTILITY_STATE_NONE);
            put_w(0x06A5_9920 + UTILITY_ACTIVE_OFFSET, 0);
            put_w(0x063A_21A8, base_u32 + DATABASE_VTABLE_RVA);
            put_w(0x063A_21A8 + DATABASE_PERSON_NAMES_OFFSET, 0x113D_5020);
            put_w(0x063A_21A8 + DATABASE_PERSON_NAMES_OFFSET + 4, 0x1146_CAF8);
            put_w(0x0F90_FC60, base_u32 + DATABASE_SUMMARY_VTABLE_RVA);
            put_w(0x424C_6010, base_u32 + COMP_MANAGER_VTABLE_RVA);
            (img, mem)
        };
        let run = |img: &BTreeMap<u32, u32>, mem: &BTreeMap<u32, u8>| {
            validate_root_incarnation(
                base,
                &mut |rva| img.get(&rva).copied().ok_or(LiveError::MemoryUnavailable),
                &mut |addr, out| {
                    for (i, b) in out.iter_mut().enumerate() {
                        let Some(v) = mem.get(&(addr + i as u32)) else {
                            return false;
                        };
                        *b = *v;
                    }
                    true
                },
            )
        };

        // 1. Complete valid roots pass and bind save_utility_ptr.
        let (img, mem) = make_env();
        let valid = run(&img, &mem).ok().unwrap();
        assert_eq!(valid.save_utility_ptr, 0x06A5_9920);
        assert_eq!(valid.load_utility_ptr, 0x069C_2FF0);

        // 2. Null load_utility_ptr or save_utility_ptr fails closed (never skipped!).
        for slot in [
            GAME_LOAD_UTILITY_RVA,
            GAME_SAVE_UTILITY_RVA,
            DATABASE_PTR_RVA,
            DATABASE_SUMMARY_PTR_RVA,
            GAME_COMP_MANAGER_RVA,
        ] {
            let (mut img, mem) = make_env();
            img.insert(slot, 0);
            assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));
        }

        // 3. Post-save idle SAVE_UTILITY ("SAVE" with +0x34 == 0) passes;
        // active (+0x34 != 0), unreadable +0x34, or non-idle state tag fails closed.
        {
            let (img, mut mem) = make_env();
            for (i, b) in UTILITY_STATE_SAVE.to_le_bytes().iter().enumerate() {
                mem.insert(0x06A5_9920u32 + UTILITY_STATE_TAG_OFFSET + i as u32, *b);
            }
            assert!(run(&img, &mem).is_ok());

            for (i, b) in 1u32.to_le_bytes().iter().enumerate() {
                mem.insert(0x06A5_9920u32 + UTILITY_ACTIVE_OFFSET + i as u32, *b);
            }
            assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));

            mem.remove(&(0x06A5_9920u32 + UTILITY_ACTIVE_OFFSET));
            assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));
        }
        for util in [0x069C_2FF0u32, 0x06A5_9920u32] {
            let (img, mut mem) = make_env();
            for (i, b) in 0x4C4F_4144u32.to_le_bytes().iter().enumerate() {
                mem.insert(util + UTILITY_STATE_TAG_OFFSET + i as u32, *b);
            }
            assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));
        }

        // 4. Unreadable or invalid DATABASE person_names vector fails closed (no (0, 0) fallback!).
        let (img, mut mem) = make_env();
        mem.remove(&(0x063A_21A8 + DATABASE_PERSON_NAMES_OFFSET));
        assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));

        let (img, mut mem) = make_env();
        // Inverted vector (end < begin) must fail closed.
        for (i, b) in 0x113D_5000u32.to_le_bytes().iter().enumerate() {
            mem.insert(
                0x063A_21A8 + DATABASE_PERSON_NAMES_OFFSET + 4 + i as u32,
                *b,
            );
        }
        assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));

        // 5. Wrong vtable on DATABASE or LOAD_UTILITY fails closed.
        let (img, mut mem) = make_env();
        for (i, b) in 0xDEAD_BEEFu32.to_le_bytes().iter().enumerate() {
            mem.insert(0x063A_21A8 + i as u32, *b);
        }
        assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));
    }

    #[test]
    fn live_simulation_date_reads_current_date_singleton_and_fails_closed() {
        use std::collections::BTreeMap;

        let base: usize = 0x00F9_0000;
        let base_u32 = base as u32;
        let cd_ptr: u32 = 0x069A_2528;
        let si_ptr: u32 = 0x06A7_3648;
        let put_w = |mem: &mut BTreeMap<u32, u8>, addr: u32, val: u32| {
            for (i, b) in val.to_le_bytes().iter().enumerate() {
                mem.insert(addr + i as u32, *b);
            }
        };
        let make_env = |date_word: u32| {
            let mut img = BTreeMap::<u32, u32>::new();
            let mut mem = BTreeMap::<u32, u8>::new();
            img.insert(CURRENT_DATE_PTR_RVA, cd_ptr);
            put_w(&mut mem, cd_ptr, base_u32 + CURRENT_DATE_VTABLE_RVA);
            put_w(&mut mem, cd_ptr + 4, si_ptr);
            put_w(&mut mem, si_ptr, base_u32 + SI_DATE_VTABLE_RVA);
            put_w(&mut mem, si_ptr + 4, date_word);
            (img, mem)
        };
        let run = |img: &BTreeMap<u32, u32>, mem: &BTreeMap<u32, u8>| {
            read_live_simulation_date(
                base,
                &mut |rva| img.get(&rva).copied().ok_or(LiveError::MemoryUnavailable),
                &mut |addr, buf| {
                    for (i, slot) in buf.iter_mut().enumerate() {
                        let Some(&byte) = mem.get(&(addr + i as u32)) else {
                            return false;
                        };
                        *slot = byte;
                    }
                    true
                },
            )
        };

        // 1. Valid live simulation date (2012-11-15 -> doy=319, year=2012)
        let (img, mem) = make_env((2012u32 << 16) | 319u32);
        assert_eq!(
            run(&img, &mem),
            Ok(NaiveDate::from_ymd_opt(2012, 11, 15).unwrap())
        );

        // 2. Advances cleanly to 2012-11-16 without touching legacy GAME+0x80
        let (img2, mem2) = make_env((2012u32 << 16) | 320u32);
        assert_eq!(
            run(&img2, &mem2),
            Ok(NaiveDate::from_ymd_opt(2012, 11, 16).unwrap())
        );

        // 3. Null CURRENT_DATE or wrong vtable fails closed
        let (mut img_null, mem_null) = make_env((2012u32 << 16) | 319u32);
        img_null.insert(CURRENT_DATE_PTR_RVA, 0);
        assert_eq!(run(&img_null, &mem_null), Err(LiveError::NoStableCareer));

        let (img_badvt, mut mem_badvt) = make_env((2012u32 << 16) | 319u32);
        put_w(&mut mem_badvt, si_ptr, 0xDEAD_BEEF);
        assert_eq!(run(&img_badvt, &mem_badvt), Err(LiveError::NoStableCareer));

        // 4. Mid-transition date change between repeat reads returns ChangingDate
        let (img_chg, mem_chg) = make_env((2012u32 << 16) | 319u32);
        let mut date_reads = 0usize;
        let res = read_live_simulation_date(
            base,
            &mut |rva| {
                img_chg
                    .get(&rva)
                    .copied()
                    .ok_or(LiveError::MemoryUnavailable)
            },
            &mut |addr, buf| {
                if addr == si_ptr + 4 {
                    date_reads += 1;
                    let w = if date_reads == 1 {
                        (2012u32 << 16) | 319u32
                    } else {
                        (2012u32 << 16) | 320u32
                    };
                    buf.copy_from_slice(&w.to_le_bytes());
                    return true;
                }
                for (i, slot) in buf.iter_mut().enumerate() {
                    let Some(&byte) = mem_chg.get(&(addr + i as u32)) else {
                        return false;
                    };
                    *slot = byte;
                }
                true
            },
        );
        assert_eq!(res, Err(LiveError::ChangingDate));

        // 5. Sentinel 0/0 date returns InvalidDate
        let (img_zero, mem_zero) = make_env(0);
        assert_eq!(run(&img_zero, &mem_zero), Err(LiveError::InvalidDate));
    }

    #[cfg(not(windows))]
    #[test]
    fn non_windows_does_not_claim_attachment() {
        let cancel = AtomicBool::new(false);
        assert_eq!(
            discover(&cancel),
            Admission::Rejected(LiveError::UnsupportedPlatform)
        );
        cancel.store(true, Ordering::Release);
        assert_eq!(discover(&cancel), Admission::Rejected(LiveError::Cancelled));
    }
}
