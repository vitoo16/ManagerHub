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
#[cfg(test)]
mod transaction;
pub use clubs::{ClubIndex, ClubPage, ObservedClub};
pub use players::{
    AbilitySummary, AttributeCategory, AttributeDefinition, CandidateKind, CandidatePlayer,
    ClubLink, ClubRelation, CompetitionPage, ContractObservation, EditorValues, HiddenAttributes,
    LinkedObject, NationPage, ObservedCompetition, ObservedContract, ObservedNation,
    ObservedStadium, ObservedStaff, ObservedTeam, PersonalityAttributes, PlayerPage, PlayerVitals,
    PositionDefinition, RosterObservation, ScanStop, StadiumPage, StaffEditorValues, StaffFacet,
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
    career_marker: NonZeroU32,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    ticket: ObservationTicket,
    build: String,
    roster: RosterObservation,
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
fn stable_career_marker(active: u32, mirror: u32, repeat: u32) -> Result<NonZeroU32, LiveError> {
    if active != mirror || active != repeat {
        return Err(LiveError::NoStableCareer);
    }
    NonZeroU32::new(active).ok_or(LiveError::NoStableCareer)
}

#[cfg(any(windows, test))]
fn require_same_career(expected: NonZeroU32, actual: NonZeroU32) -> Result<(), LiveError> {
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
    fn career_marker_requires_matching_nonzero_words_and_rejects_a_changed_save() {
        let a = stable_career_marker(7, 7, 7).unwrap();
        let b = stable_career_marker(19, 19, 19).unwrap();
        assert_eq!(require_same_career(a, a), Ok(()));
        assert_eq!(require_same_career(a, b), Err(LiveError::CareerChanged));
        for (active, mirror, repeat) in [(0, 0, 0), (0, 7, 0), (7, 19, 7), (7, 7, 19)] {
            assert_eq!(
                stable_career_marker(active, mirror, repeat),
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
            career_marker: NonZeroU32::MIN,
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
            career_marker: NonZeroU32::MIN,
            incarnation: snapshot,
        };
        let debug = format!("{ticket:?}");
        assert!(!debug.contains("063a21a8"));
        assert!(!debug.contains("20164"));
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
