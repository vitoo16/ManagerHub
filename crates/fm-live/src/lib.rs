//! Local, read-only process admission for the FM2013 live adapter.
//! A process observation is NOT an admitted career or an editable session.

use chrono::NaiveDate;
#[cfg(any(windows, test))]
use serde::Deserialize;
#[cfg(any(windows, test))]
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(windows)]
mod platform;
mod players;
pub use players::{
    AttributeCategory, AttributeDefinition, CandidateKind, CandidatePlayer, ClubLink,
    ClubRelation, EditorValues, LinkedObject, PlayerPage, PositionDefinition,
    RosterObservation, ScanStop,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pid: u32,
    build: String,
    // Candidate only. A valid date cannot establish a loaded career.
    candidate_game_date: NaiveDate,
    roster: RosterObservation,
}

impl Observation {
    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn build(&self) -> &str {
        &self.build
    }

    pub fn roster(&self) -> &RosterObservation {
        &self.roster
    }

    pub fn candidate_game_date(&self) -> NaiveDate {
        self.candidate_game_date
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admission {
    NoProcess,
    Choose(Vec<Candidate>),
    Observed(Observation),
    Rejected(LiveError),
}

#[cfg(any(windows, test))]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    build: String,
    binary_sha256: String,
    game_date: DateLocation,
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
fn profile() -> Result<Profile, LiveError> {
    let value: Profile = serde_json::from_str(include_str!(
        "../../../packages/domain/src/fm2013-live-profile.json"
    ))
    .map_err(|_| LiveError::UnsupportedBuild)?;
    if !value.biography.valid() || !players::valid_layout(
        &value.native_kinds,
        &value.limits,
        &value.attributes,
        &value.positions,
        value.game_date.image_size,
    ) || value.build != "13.3.3f359652"
        || value.binary_sha256.len() != 64
        || !value
            .binary_sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
        || value
            .game_date
            .rva
            .checked_add(4)
            .is_none_or(|end| end > value.game_date.image_size)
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
        Admission::Rejected(check_cancel(cancel).err().unwrap_or(LiveError::UnsupportedPlatform))
    }
}

/// Revalidate the selected process instance before any remote read. No public
/// API accepts an address, arbitrary PID-only identity or writable handle.
pub fn observe(candidate: Candidate, cancel: &AtomicBool) -> Admission {
    #[cfg(windows)]
    {
        match platform::observe(candidate, cancel) {
            Ok(observation) => Admission::Observed(observation),
            Err(error) => Admission::Rejected(error),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = candidate;
        Admission::Rejected(check_cancel(cancel).err().unwrap_or(LiveError::UnsupportedPlatform))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
