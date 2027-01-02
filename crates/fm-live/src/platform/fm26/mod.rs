//! Exact-build FM2026 (`26.3.2+2329565`) process admission, heartbeat validation, and projections.

pub(crate) mod decode;
pub(crate) mod guard;
pub(crate) mod memory;
pub(crate) mod profile;
pub(crate) mod write;

use crate::{
    AcquisitionTiming, Candidate, CandidatePlayer, GameEdition, IncarnationSnapshot, LiveError,
    Observation, ObservationTicket, PlayerProjectionJob, check_cancel, next_observation_generation,
    platform::{
        canonical_image, creation_ticks, image_path, no_more_files, open, os_error,
        require_fixed_path, require_running, snapshot,
    },
    verify_image_bounded,
};
use chrono::NaiveDate;
use decode::{decode_player_editor, scan_fm26_tables};
use memory::{
    decode_fm26_date, decode_player_season_stats, query_region_64, read_db_table_ptrs,
    read_remote_64, read_si_string, read_u64_direct, valid_ptr64,
};
use profile::{Fm26Profile, fm26_profile};
use std::{
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    num::NonZeroU32,
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, atomic::AtomicBool},
    time::{Instant, SystemTime},
};
use windows_sys::Win32::{
    Storage::FileSystem::FILE_SHARE_READ,
    System::{
        Diagnostics::ToolHelp::{MODULEENTRY32W, Module32FirstW, Module32NextW, TH32CS_SNAPMODULE},
        Memory::MEM_IMAGE,
        Threading::IsWow64Process2,
    },
};

const MAX_GAME_PLUGIN: u64 = 1024 * 1024 * 1024;
const MAX_MODULES: usize = 4_096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fm26Incarnation {
    pub game_plugin_base: u64,
    pub person_table_ptr: u64,
    pub club_table_ptr: u64,
    pub gdr_ptr: u64,
    pub career_name: String,
}

impl Fm26Incarnation {
    pub(crate) fn same_career(&self, other: &Self) -> bool {
        self.game_plugin_base == other.game_plugin_base
            && self.person_table_ptr == other.person_table_ptr
            && self.club_table_ptr == other.club_table_ptr
            && self.gdr_ptr == other.gdr_ptr
    }
}

fn is_game_plugin_name(name: &OsStr) -> bool {
    name.to_str()
        .is_some_and(|n| n.eq_ignore_ascii_case("game_plugin.dll"))
}

fn wide_name(buffer: &[u16]) -> std::ffi::OsString {
    use std::os::windows::ffi::OsStringExt;
    let end = buffer.iter().position(|&v| v == 0).unwrap_or(buffer.len());
    std::ffi::OsString::from_wide(&buffer[..end])
}

#[allow(unsafe_code)]
pub(crate) fn is_native_x64(process: &OwnedHandle) -> Result<bool, LiveError> {
    let mut machine = 0u16;
    let mut native = 0u16;
    // SAFETY: two valid scalar output pointers and a live owned handle.
    if unsafe { IsWow64Process2(process.as_raw_handle(), &mut machine, &mut native) } == 0 {
        return Err(os_error());
    }
    // IMAGE_FILE_MACHINE_UNKNOWN (0) means the process is NOT running under WOW64 (native x64).
    Ok(machine == 0 && native == 0x8664 && usize::BITS == 64)
}

fn verified_cached_file(
    path: &Path,
    expected_sha256: &str,
    max_size: u64,
    cancel: &AtomicBool,
) -> Result<File, LiveError> {
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .map_err(|_| LiveError::ImageUnavailable)?;
    let meta = file.metadata().map_err(|_| LiveError::ImageUnavailable)?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > max_size {
        return Err(LiveError::UnsupportedBuild);
    }
    let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    let cache_key = (
        path.to_path_buf(),
        meta.len(),
        mtime,
        expected_sha256.to_owned(),
    );

    type VerifiedEntry = (PathBuf, u64, SystemTime, String);
    static VERIFIED: OnceLock<Mutex<Vec<VerifiedEntry>>> = OnceLock::new();
    let guard = VERIFIED.get_or_init(|| Mutex::new(Vec::new()));
    if guard
        .lock()
        .is_ok_and(|entries| entries.iter().any(|e| e == &cache_key))
    {
        return Ok(file);
    }

    verify_image_bounded(&file, meta.len(), max_size, expected_sha256, cancel)?;
    if let Ok(mut entries) = guard.lock() {
        if entries.len() >= 8 {
            entries.clear();
        }
        entries.push(cache_key);
    }
    Ok(file)
}

#[allow(unsafe_code)]
fn find_game_plugin_module(
    process: &OwnedHandle,
    pid: u32,
    profile: &Fm26Profile,
    cancel: &AtomicBool,
) -> Result<(u64, PathBuf), LiveError> {
    require_running(process)?;
    let modules = snapshot(TH32CS_SNAPMODULE, pid)?;
    let mut entry = MODULEENTRY32W {
        dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: live read-only module snapshot and correctly sized output struct.
    let mut more = unsafe { Module32FirstW(modules.as_raw_handle(), &mut entry) };
    let mut count = 0usize;
    let mut found = None;
    loop {
        if more == 0 {
            if !no_more_files() {
                return Err(os_error());
            }
            break;
        }
        check_cancel(cancel)?;
        count += 1;
        if count > MAX_MODULES {
            return Err(LiveError::ImageUnavailable);
        }
        if is_game_plugin_name(&wide_name(&entry.szModule)) {
            let raw_path = PathBuf::from(wide_name(&entry.szExePath));
            require_fixed_path(&raw_path)?;
            let canonical = fs::canonicalize(&raw_path).map_err(|_| LiveError::ImageUnavailable)?;
            require_fixed_path(&canonical)?;
            if entry.modBaseSize != profile.game_plugin_image_size {
                return Err(LiveError::UnsupportedBuild);
            }
            let base = entry.modBaseAddr as u64;
            if valid_ptr64(base).is_none() {
                return Err(LiveError::UnsupportedBuild);
            }
            found = Some((base, canonical));
            break;
        }
        // SAFETY: same live snapshot and output struct.
        more = unsafe { Module32NextW(modules.as_raw_handle(), &mut entry) };
    }
    require_running(process)?;
    found.ok_or(LiveError::UnsupportedBuild)
}

fn read_fm26_game_date_with<F>(
    game_plugin_base: u64,
    current_date_rva: u32,
    mut read_4: F,
) -> Result<NaiveDate, LiveError>
where
    F: FnMut(u64) -> Option<[u8; 4]>,
{
    let slot = game_plugin_base
        .checked_add(u64::from(current_date_rva))
        .ok_or(LiveError::NoStableCareer)?;
    let d1 = read_4(slot).ok_or(LiveError::MemoryUnavailable)?;
    let d2 = read_4(slot).ok_or(LiveError::MemoryUnavailable)?;
    if d1 != d2 {
        return Err(LiveError::ChangingDate);
    }
    decode_fm26_date(d1).ok_or(LiveError::NoStableCareer)
}

fn read_fm26_game_date(
    process: &OwnedHandle,
    game_plugin_base: u64,
    profile: &Fm26Profile,
) -> Result<NaiveDate, LiveError> {
    read_fm26_game_date_with(game_plugin_base, profile.roots.current_date_rva, |addr| {
        let mut raw = [0u8; 4];
        read_remote_64(process, addr, &mut raw).then_some(raw)
    })
}

fn read_fm26_incarnation(
    process: &OwnedHandle,
    game_plugin_base: u64,
    profile: &Fm26Profile,
) -> Result<(Fm26Incarnation, NaiveDate), LiveError> {
    let region = query_region_64(process, game_plugin_base).ok_or(LiveError::ProcessChanged)?;
    if region.Type != MEM_IMAGE || region.AllocationBase as u64 != game_plugin_base {
        return Err(LiveError::ProcessChanged);
    }
    let date = read_fm26_game_date(process, game_plugin_base, profile)?;
    let person_table_ptr = read_u64_direct(
        process,
        game_plugin_base.wrapping_add(u64::from(profile.roots.person_table_rva)),
    )
    .and_then(valid_ptr64)
    .ok_or(LiveError::NoStableCareer)?;
    let club_table_ptr = read_u64_direct(
        process,
        game_plugin_base.wrapping_add(u64::from(profile.roots.club_table_rva)),
    )
    .and_then(valid_ptr64)
    .ok_or(LiveError::NoStableCareer)?;
    let (_, gdr_ptrs) = read_db_table_ptrs(
        process,
        game_plugin_base,
        profile.roots.game_db_record_table_rva,
    )?;
    let gdr_ptr = gdr_ptrs
        .first()
        .copied()
        .and_then(valid_ptr64)
        .ok_or(LiveError::NoStableCareer)?;
    let name_ptr = read_u64_direct(process, gdr_ptr.wrapping_add(0x20)).unwrap_or(0);
    let career_name = read_si_string(&mut |a, b| read_remote_64(process, a, b), name_ptr, 160)
        .unwrap_or_else(|| "FM26 Career".to_owned());

    Ok((
        Fm26Incarnation {
            game_plugin_base,
            person_table_ptr,
            club_table_ptr,
            gdr_ptr,
            career_name,
        },
        date,
    ))
}

pub(crate) fn observe_bound(
    candidate: Candidate,
    prior: Option<&ObservationTicket>,
    cancel: &AtomicBool,
) -> Result<Observation, LiveError> {
    let started = Instant::now();
    check_cancel(cancel)?;
    let expected = candidate.creation_ticks?;
    let profile = fm26_profile()?;
    let process = open(candidate.pid, true)?;
    require_running(&process)?;
    if creation_ticks(&process)? != expected {
        return Err(LiveError::ProcessChanged);
    }
    if !is_native_x64(&process)? {
        return Err(LiveError::UnsupportedBuild);
    }
    let build_started = Instant::now();
    let host_path = canonical_image(&image_path(&process)?)?;
    let _host_file = verified_cached_file(
        &host_path,
        &profile.host_binary_sha256,
        64 * 1024 * 1024,
        cancel,
    )?;
    let (gp_base, gp_path) = find_game_plugin_module(&process, candidate.pid, profile, cancel)?;
    let _gp_file = verified_cached_file(
        &gp_path,
        &profile.game_plugin_sha256,
        MAX_GAME_PLUGIN,
        cancel,
    )?;
    let exact_build = build_started.elapsed();

    if prior.is_some_and(|ticket| {
        ticket.candidate != candidate
            || ticket.image_path != host_path
            || ticket.fm26_incarnation.as_ref().map(|i| i.game_plugin_base) != Some(gp_base)
    }) {
        return Err(LiveError::ProcessChanged);
    }

    let observed_at = Instant::now();
    let (inc_before, date_before) = read_fm26_incarnation(&process, gp_base, profile)?;
    if let Some(ticket) = prior
        && ticket
            .fm26_incarnation
            .as_ref()
            .is_none_or(|expected_inc| !expected_inc.same_career(&inc_before))
    {
        return Err(LiveError::CareerChanged);
    }

    let connected = Instant::now();
    let (roster, fm26_anchors, scan) =
        scan_fm26_tables(&process, gp_base, profile, candidate.mode, cancel)?;
    let indexed = Instant::now();

    let (inc_after, date_after) = read_fm26_incarnation(&process, gp_base, profile)?;
    if date_after != date_before {
        return Err(LiveError::ChangingDate);
    }
    if !inc_before.same_career(&inc_after) {
        return Err(LiveError::CareerChanged);
    }
    if creation_ticks(&process)? != expected {
        return Err(LiveError::ProcessChanged);
    }
    check_cancel(cancel)?;

    Ok(Observation {
        ticket: ObservationTicket {
            generation: next_observation_generation()?,
            candidate,
            date: date_before,
            observed_at,
            image_path: host_path,
            image_base: gp_base as usize,
            career_marker: (NonZeroU32::MIN, NonZeroU32::MIN),
            incarnation: IncarnationSnapshot::default(),
            fm26_incarnation: Some(inc_after),
        },
        build: profile.build.clone(),
        roster,
        timing: AcquisitionTiming {
            connection: connected.duration_since(started),
            exact_build,
            indexing: indexed.duration_since(connected),
            validation: indexed.elapsed(),
            scan,
        },
        locations: Vec::new(),
        entity_anchors: crate::entities::EntityAnchors::default(),
        fm26_anchors: Some(fm26_anchors),
    })
}

pub(crate) fn check_bound_observation(
    process: &OwnedHandle,
    ticket: &ObservationTicket,
    cancel: &AtomicBool,
) -> Result<NaiveDate, LiveError> {
    check_cancel(cancel)?;
    require_running(process)?;
    let expected = ticket.candidate.creation_ticks?;
    if creation_ticks(process)? != expected {
        return Err(LiveError::ProcessChanged);
    }
    if !is_native_x64(process)? {
        return Err(LiveError::UnsupportedBuild);
    }
    let profile = fm26_profile()?;
    let Some(expected_inc) = ticket.fm26_incarnation.as_ref() else {
        return Err(LiveError::UnsupportedBuild);
    };
    let (current_inc, date) =
        read_fm26_incarnation(process, expected_inc.game_plugin_base, profile)?;
    if !expected_inc.same_career(&current_inc) {
        return Err(LiveError::CareerChanged);
    }
    require_running(process)?;
    if creation_ticks(process)? != expected {
        return Err(LiveError::ProcessChanged);
    }
    Ok(date)
}

/// Fast (< 1 ms) read-only career preview for the Multi-Game Switcher UI.
/// Never skips full SHA-256 verification when the user actually selects/observes the process.
pub(crate) fn preview_running_career(
    candidate: Candidate,
    cancel: &AtomicBool,
) -> (Option<String>, Option<NaiveDate>, bool) {
    let Ok(expected) = candidate.creation_ticks else {
        return (None, None, false);
    };
    let Ok(profile) = fm26_profile() else {
        return (None, None, false);
    };
    let Ok(process) = open(candidate.pid, true) else {
        return (None, None, false);
    };
    if require_running(&process).is_err()
        || creation_ticks(&process).ok() != Some(expected)
        || !is_native_x64(&process).unwrap_or(false)
    {
        return (None, None, false);
    }
    let Ok((gp_base, _)) = find_game_plugin_module(&process, candidate.pid, profile, cancel) else {
        return (None, None, false);
    };
    match read_fm26_incarnation(&process, gp_base, profile) {
        Ok((inc, date)) => (Some(inc.career_name), Some(date), true),
        Err(_) => (None, None, false),
    }
}

pub(crate) fn project_players(
    job: &PlayerProjectionJob,
    cancel: &AtomicBool,
) -> Result<std::sync::Arc<[CandidatePlayer]>, LiveError> {
    let ticket = &job.ticket;
    if ticket.edition() != GameEdition::Fm2026 {
        return Err(LiveError::UnsupportedBuild);
    }
    let process = open(ticket.pid(), true)?;
    let verify = || {
        if ticket.expired() || check_bound_observation(&process, ticket, cancel)? != ticket.date() {
            return Err(LiveError::ChangingDate);
        }
        Ok(())
    };
    verify()?;
    let profile = fm26_profile()?;
    let gp_base = ticket
        .fm26_incarnation
        .as_ref()
        .map(|i| i.game_plugin_base)
        .ok_or(LiveError::UnsupportedBuild)?;

    let mut rows = Vec::with_capacity(job.fm26_targets.len());
    for (anchor, base_player) in &job.fm26_targets {
        check_cancel(cancel)?;
        let mut player = base_player.clone();
        if ticket.mode() == crate::ObservationMode::EditorPreview {
            let mut read = |addr, buf: &mut [u8]| read_remote_64(&process, addr, buf);
            let editor =
                decode_player_editor(&mut read, anchor, profile, gp_base, job.fields, None, None)
                    .ok_or(LiveError::MemoryUnavailable)?;
            player.editor = Some(Box::new(editor));
            if job.fields.contains(crate::PlayerFields::SEASON)
                || job.fields.contains(crate::PlayerFields::COMPETITIVE)
            {
                player.season_stats =
                    decode_player_season_stats(&mut read, anchor.base).map(Box::new);
            }
        }
        rows.push(player);
    }
    verify()?;
    Ok(rows.into())
}

#[cfg(test)]
mod tests {
    use super::{Fm26Incarnation, read_fm26_game_date_with};
    use crate::LiveError;
    use chrono::NaiveDate;

    #[test]
    fn fm26_incarnation_same_career_ignores_rolling_autosave_rename_but_rejects_pointer_change() {
        let base = Fm26Incarnation {
            game_plugin_base: 0x0000_7FFE_891B_0000,
            person_table_ptr: 0x0000_0210_0000_1000,
            club_table_ptr: 0x0000_0210_0000_2000,
            gdr_ptr: 0x0000_0210_0000_3000,
            career_name: "CUU MU".to_owned(),
        };
        let autosave_renamed = Fm26Incarnation {
            career_name: "CUU MU (v02)".to_owned(),
            ..base.clone()
        };
        let transient_fallback_name = Fm26Incarnation {
            career_name: "FM26 Career".to_owned(),
            ..base.clone()
        };
        assert!(base.same_career(&autosave_renamed));
        assert!(base.same_career(&transient_fallback_name));

        let changed_plugin = Fm26Incarnation {
            game_plugin_base: base.game_plugin_base + 0x1000,
            ..base.clone()
        };
        let changed_person = Fm26Incarnation {
            person_table_ptr: base.person_table_ptr + 0x10,
            ..base.clone()
        };
        let changed_club = Fm26Incarnation {
            club_table_ptr: base.club_table_ptr + 0x10,
            ..base.clone()
        };
        let changed_gdr = Fm26Incarnation {
            gdr_ptr: base.gdr_ptr + 0x10,
            ..base.clone()
        };
        assert!(!base.same_career(&changed_plugin));
        assert!(!base.same_career(&changed_person));
        assert!(!base.same_career(&changed_club));
        assert!(!base.same_career(&changed_gdr));
    }

    #[test]
    fn fm26_current_date_decodes_loaded_career_with_time_flags() {
        // Real FM26 26.3.2+2329565 static CURRENT_DATE bytes observed immediately after loading a
        // save (while MATCHDAY_MANAGER + 0xBC still holds the 1900-01-01 sentinel):
        // 0x07EA_1B6B -> year 2026, day_of_year = 0x1B6B & 0x01FF = 363 (2026-12-29).
        let base = 0x0000_7FFE_891B_0000_u64;
        let rva = 0x04DF_3C18_u32;
        let date = read_fm26_game_date_with(base, rva, |addr| {
            assert_eq!(addr, base + u64::from(rva));
            Some([0x6B, 0x1B, 0xEA, 0x07])
        })
        .expect("freshly loaded FM26 career date must decode");
        assert_eq!(date, NaiveDate::from_ymd_opt(2026, 12, 29).unwrap());
    }

    #[test]
    fn fm26_current_date_rejects_main_menu_sentinel() {
        // Static on-disk / Main Menu sentinel: 0x076C_0001 (1900-01-01).
        let err = read_fm26_game_date_with(0x0000_7FFE_891B_0000, 0x04DF_3C18, |_| {
            Some([0x01, 0x00, 0x6C, 0x07])
        })
        .unwrap_err();
        assert_eq!(err, LiveError::NoStableCareer);
    }

    #[test]
    fn fm26_current_date_rejects_mid_tick_change_and_unreadable_memory() {
        let mut calls = 0u8;
        let err = read_fm26_game_date_with(0x0000_7FFE_891B_0000, 0x04DF_3C18, |_| {
            calls += 1;
            Some(if calls == 1 {
                [0x6B, 0x1B, 0xEA, 0x07]
            } else {
                [0x6C, 0x03, 0xEA, 0x07]
            })
        })
        .unwrap_err();
        assert_eq!(err, LiveError::ChangingDate);

        let err_unreadable =
            read_fm26_game_date_with(0x0000_7FFE_891B_0000, 0x04DF_3C18, |_| None).unwrap_err();
        assert_eq!(err_unreadable, LiveError::MemoryUnavailable);
    }
}
