//! Windows process discovery, exact-build admission, bounded reads, and certified writes.

use super::*;
pub(crate) mod fm26;
mod region_cache;
mod roster;
pub(crate) mod write;
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    io,
    os::windows::{
        ffi::OsStringExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Component, Path, PathBuf, Prefix},
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, ERROR_NO_MORE_FILES, FILETIME, HANDLE,
        INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
    },
    Storage::FileSystem::{FILE_SHARE_READ, GetDriveTypeW},
    System::{
        Diagnostics::{
            Debug::ReadProcessMemory,
            ToolHelp::{
                CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW,
                PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPMODULE,
                TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
            },
        },
        Memory::{
            MEM_COMMIT, MEM_IMAGE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ,
            PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_READONLY, PAGE_READWRITE,
            PAGE_WRITECOPY, VirtualQueryEx,
        },
        Threading::{
            GetProcessTimes, IsWow64Process2, OpenProcess, PROCESS_QUERY_INFORMATION,
            PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ, QueryFullProcessImageNameW,
            WaitForSingleObject,
        },
    },
};

// Standard access right needed solely for nonblocking exit detection.
pub(crate) const SYNCHRONIZE: u32 = 0x0010_0000;
const MAX_PROCESSES: usize = 65_536;
const MAX_MODULES: usize = 4096;

pub(crate) fn os_error() -> LiveError {
    match io::Error::last_os_error()
        .raw_os_error()
        .map(|value| value as u32)
    {
        Some(ERROR_ACCESS_DENIED) => LiveError::AccessDenied,
        Some(ERROR_INVALID_PARAMETER) => LiveError::ProcessChanged,
        _ => LiveError::OsFailure,
    }
}

pub(crate) fn no_more_files() -> bool {
    io::Error::last_os_error().raw_os_error() == Some(ERROR_NO_MORE_FILES as i32)
}

#[allow(unsafe_code)]
fn owned(raw: HANDLE) -> Result<OwnedHandle, LiveError> {
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(os_error());
    }
    // SAFETY: only called with newly returned owned OpenProcess or snapshot
    // handles. Null/invalid handles are rejected and ownership is transferred once.
    Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}

#[allow(unsafe_code)]
pub(crate) fn snapshot(flags: u32, pid: u32) -> Result<OwnedHandle, LiveError> {
    // SAFETY: scalar flags and PID; the newly returned handle is owned exactly once.
    owned(unsafe { CreateToolhelp32Snapshot(flags, pid) })
}

#[allow(unsafe_code)]
pub(super) fn open_with_rights(pid: u32, rights: u32) -> Result<OwnedHandle, LiveError> {
    // SAFETY: scalar arguments, non-inheritable handle; callers pass exact minimum access rights.
    owned(unsafe { OpenProcess(rights, 0, pid) })
}

pub(crate) fn open(pid: u32, read: bool) -> Result<OwnedHandle, LiveError> {
    let rights = SYNCHRONIZE
        | if read {
            PROCESS_QUERY_INFORMATION | PROCESS_VM_READ
        } else {
            PROCESS_QUERY_LIMITED_INFORMATION
        };
    open_with_rights(pid, rights)
}

#[allow(unsafe_code)]
pub(crate) fn require_running(process: &OwnedHandle) -> Result<(), LiveError> {
    // SAFETY: the owned handle remains live through this zero-timeout query.
    match unsafe { WaitForSingleObject(process.as_raw_handle(), 0) } {
        WAIT_TIMEOUT => Ok(()),
        WAIT_OBJECT_0 => Err(LiveError::ProcessChanged),
        _ => Err(os_error()),
    }
}

#[allow(unsafe_code)]
pub(crate) fn creation_ticks(process: &OwnedHandle) -> Result<u64, LiveError> {
    require_running(process)?;
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: each distinct output buffer is an initialized FILETIME and the
    // borrowed process handle remains valid until the call completes.
    if unsafe {
        GetProcessTimes(
            process.as_raw_handle(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    } == 0
    {
        return Err(os_error());
    }
    require_running(process)?;
    Ok((u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime))
}

#[allow(unsafe_code)]
pub(crate) fn image_path(process: &OwnedHandle) -> Result<PathBuf, LiveError> {
    let mut buffer = vec![0u16; 32_768];
    let mut length = buffer.len() as u32;
    // SAFETY: writable UTF-16 array of the exact capacity supplied to the API.
    if unsafe {
        QueryFullProcessImageNameW(process.as_raw_handle(), 0, buffer.as_mut_ptr(), &mut length)
    } == 0
    {
        return Err(os_error());
    }
    if length == 0 || length as usize >= buffer.len() {
        return Err(LiveError::ImageUnavailable);
    }
    Ok(PathBuf::from(OsString::from_wide(
        &buffer[..length as usize],
    )))
}

fn wide_name(buffer: &[u16]) -> OsString {
    let end = buffer.iter().position(|&v| v == 0).unwrap_or(buffer.len());
    OsString::from_wide(&buffer[..end])
}

fn is_fm_name(name: &OsStr) -> bool {
    name.to_str()
        .is_some_and(|name| name.eq_ignore_ascii_case("fm.exe"))
}

fn observe_candidate(pid: u32) -> (GameEdition, Result<u64, LiveError>) {
    let process = match open(pid, false) {
        Ok(p) => p,
        Err(e) => return (GameEdition::Fm2013, Err(e)),
    };
    let path = match image_path(&process) {
        Ok(p) => p,
        Err(e) => return (GameEdition::Fm2013, Err(e)),
    };
    if !path.file_name().is_some_and(is_fm_name) {
        return (GameEdition::Fm2013, Err(LiveError::ProcessChanged));
    }
    let edition = match fm26::is_native_x64(&process) {
        Ok(true) => GameEdition::Fm2026,
        _ => GameEdition::Fm2013,
    };
    (edition, creation_ticks(&process))
}

#[allow(unsafe_code)]
pub(super) fn candidates(
    mode: ObservationMode,
    cancel: &AtomicBool,
) -> Result<Vec<Candidate>, LiveError> {
    check_cancel(cancel)?;
    let snapshot = snapshot(TH32CS_SNAPPROCESS, 0)?;
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: live read-only snapshot and correctly sized output struct.
    let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) };
    let mut result = Vec::new();
    let mut count = 0;
    loop {
        if more == 0 {
            if !no_more_files() {
                return Err(os_error());
            }
            break;
        }
        check_cancel(cancel)?;
        count += 1;
        if count > MAX_PROCESSES {
            return Err(LiveError::TooManyProcesses);
        }
        if is_fm_name(&wide_name(&entry.szExeFile)) {
            if result.len() >= MAX_CANDIDATES {
                return Err(LiveError::TooManyProcesses);
            }
            let pid = entry.th32ProcessID;
            let (edition, creation_ticks) = observe_candidate(pid);
            result.push(Candidate {
                pid,
                edition,
                mode,
                creation_ticks,
            });
        }
        // SAFETY: same snapshot and struct, neither moved nor freed.
        more = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) };
    }
    check_cancel(cancel)?;
    result.sort_unstable_by_key(|candidate| candidate.pid);
    Ok(result)
}

fn preview_fm2013_career(
    candidate: Candidate,
    cancel: &AtomicBool,
) -> (Option<String>, Option<NaiveDate>, bool) {
    let Ok(expected) = candidate.creation_ticks else {
        return (None, None, false);
    };
    let Ok(profile) = profile() else {
        return (None, None, false);
    };
    let Ok(process) = open(candidate.pid, true) else {
        return (None, None, false);
    };
    if require_running(&process).is_err()
        || creation_ticks(&process).ok() != Some(expected)
        || fm26::is_native_x64(&process).unwrap_or(true)
    {
        return (None, None, false);
    }
    let Ok(host_path) = image_path(&process).and_then(|p| canonical_image(&p)) else {
        return (None, None, false);
    };
    let Ok(base) = image_base(&process, candidate, &host_path, profile, cancel) else {
        return (None, None, false);
    };
    if read_root_incarnation(&process, base).is_err() {
        return (None, None, false);
    }
    let has_career = read_career_marker(&process, base, profile).is_ok();
    let date = read_simulation_date(&process, base).ok();
    (None, date, has_career && date.is_some())
}

pub(super) fn list_running_games(
    mode: ObservationMode,
    cancel: &AtomicBool,
) -> Result<Vec<crate::RunningGamePreview>, LiveError> {
    let list = candidates(mode, cancel)?;
    let mut previews = Vec::with_capacity(list.len());
    for candidate in list {
        check_cancel(cancel)?;
        let (career_name, game_date, has_loaded_career) = if candidate.error().is_some() {
            (None, None, false)
        } else {
            match candidate.edition() {
                GameEdition::Fm2026 => fm26::preview_running_career(candidate, cancel),
                GameEdition::Fm2013 => preview_fm2013_career(candidate, cancel),
            }
        };
        previews.push(crate::RunningGamePreview {
            candidate,
            career_name,
            game_date,
            has_loaded_career,
        });
    }
    Ok(previews)
}

/// Do not follow a remote executable/UNC path or hash network/removable drives
/// in the local-only game connection. Canonical form must also be on a fixed disk.
#[allow(unsafe_code)]
pub(crate) fn require_fixed_path(path: &Path) -> Result<(), LiveError> {
    let drive = match path.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => letter,
            _ => return Err(LiveError::ImageUnavailable),
        },
        _ => return Err(LiveError::ImageUnavailable),
    };
    if !path.is_absolute() {
        return Err(LiveError::ImageUnavailable);
    }
    let root = [u16::from(drive), b':' as u16, b'\\' as u16, 0];
    // SAFETY: NUL-terminated local drive root. DRIVE_FIXED is 3 per Win32.
    if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 {
        return Err(LiveError::ImageUnavailable);
    }
    Ok(())
}

pub(crate) fn canonical_image(path: &Path) -> Result<PathBuf, LiveError> {
    require_fixed_path(path)?;
    let canonical = fs::canonicalize(path).map_err(|_| LiveError::ImageUnavailable)?;
    require_fixed_path(&canonical)?;
    if !canonical.file_name().is_some_and(is_fm_name) {
        return Err(LiveError::UnsupportedBuild);
    }
    Ok(canonical)
}

fn verified_file(path: &Path, profile: &Profile, cancel: &AtomicBool) -> Result<File, LiveError> {
    // Preserve a read-only file handle with sharing limited to readers while
    // observing the process. A file digest does not authenticate mapped bytes.
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .map_err(|_| LiveError::ImageUnavailable)?;
    let metadata = file.metadata().map_err(|_| LiveError::ImageUnavailable)?;
    if !metadata.is_file() {
        return Err(LiveError::ImageUnavailable);
    }
    verify_image(&file, metadata.len(), &profile.binary_sha256, cancel)?;
    Ok(file)
}

#[allow(unsafe_code)]
fn require_x86_on_x64(process: &OwnedHandle) -> Result<(), LiveError> {
    let mut machine = 0u16;
    let mut native = 0u16;
    // SAFETY: two distinct valid output buffers and a borrowed query handle.
    if unsafe { IsWow64Process2(process.as_raw_handle(), &mut machine, &mut native) } == 0 {
        return Err(os_error());
    }
    // IMAGE_FILE_MACHINE_I386 and IMAGE_FILE_MACHINE_AMD64.
    if machine != 0x014c || native != 0x8664 || usize::BITS != 64 {
        return Err(LiveError::UnsupportedBuild);
    }
    Ok(())
}

#[allow(unsafe_code)]
fn image_base(
    process: &OwnedHandle,
    candidate: Candidate,
    path: &Path,
    profile: &Profile,
    cancel: &AtomicBool,
) -> Result<usize, LiveError> {
    require_running(process)?;
    // The WoW64 module view alone can omit the executable.
    let modules = snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, candidate.pid)?;
    let mut entry = MODULEENTRY32W {
        dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: live snapshot and initialized output struct with exact size.
    let mut more = unsafe { Module32FirstW(modules.as_raw_handle(), &mut entry) };
    let mut result = None;
    let mut count = 0;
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
        if is_fm_name(&wide_name(&entry.szModule)) {
            let module_path = canonical_image(Path::new(&wide_name(&entry.szExePath)))?;
            if module_path != path || entry.modBaseSize != profile.game_date.image_size {
                return Err(LiveError::UnsupportedBuild);
            }
            let base = entry.modBaseAddr as usize;
            if base == 0
                || base
                    .checked_add(entry.modBaseSize as usize)
                    .is_none_or(|end| end > u32::MAX as usize)
                // Both views can report the same mapping.
                || result.is_some_and(|previous| previous != base)
            {
                return Err(LiveError::UnsupportedBuild);
            }
            result = Some(base);
        }
        // SAFETY: same owned snapshot and correctly sized output.
        more = unsafe { Module32NextW(modules.as_raw_handle(), &mut entry) };
    }
    // The PID-based module snapshot is only useful while the originally held
    // process remains alive. Never read through a newly opened PID here.
    require_running(process)?;
    result.ok_or(LiveError::ImageUnavailable)
}

// The only general remote reader is private to this OS boundary.
#[allow(unsafe_code)]
fn query_region(process: &OwnedHandle, address: usize) -> Option<MEMORY_BASIC_INFORMATION> {
    let mut region = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: numeric remote address; initialized local output struct.
    let size = unsafe {
        VirtualQueryEx(
            process.as_raw_handle(),
            address as *const _,
            &mut region,
            std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    (size == std::mem::size_of::<MEMORY_BASIC_INFORMATION>()).then_some(region)
}

#[allow(unsafe_code)]
fn read_in_region(
    process: &OwnedHandle,
    address: usize,
    bytes: &mut [u8],
    region: &MEMORY_BASIC_INFORMATION,
) -> bool {
    let start = region.BaseAddress as usize;
    if bytes.is_empty()
        || region.State != MEM_COMMIT
        || !matches!(
            region.Protect,
            PAGE_READONLY
                | PAGE_READWRITE
                | PAGE_WRITECOPY
                | PAGE_EXECUTE_READ
                | PAGE_EXECUTE_READWRITE
                | PAGE_EXECUTE_WRITECOPY
        )
        || address < start
        || address.checked_add(bytes.len()).is_none_or(|end| {
            end > u32::MAX as usize
                || start
                    .checked_add(region.RegionSize)
                    .is_none_or(|limit| end > limit)
        })
    {
        return false;
    }
    let mut read = 0usize;
    // SAFETY: validated remote range; local slice is writable for the exact
    // requested length. A changed mapping can still cause an OS read failure.
    let success = unsafe {
        ReadProcessMemory(
            process.as_raw_handle(),
            address as *const _,
            bytes.as_mut_ptr().cast(),
            bytes.len(),
            &mut read,
        )
    };
    success != 0 && read == bytes.len()
}

fn read_image_word(process: &OwnedHandle, base: usize, rva: u32) -> Result<[u8; 4], LiveError> {
    let address = base
        .checked_add(rva as usize)
        .ok_or(LiveError::MemoryUnavailable)?;
    let region = query_region(process, address)
        .filter(|region| region.Type == MEM_IMAGE && region.AllocationBase as usize == base)
        .ok_or(LiveError::MemoryUnavailable)?;
    let mut bytes = [0; 4];
    read_in_region(process, address, &mut bytes, &region)
        .then_some(bytes)
        .ok_or(LiveError::MemoryUnavailable)
}

fn read_remote(process: &OwnedHandle, address: u32, bytes: &mut [u8]) -> bool {
    query_region(process, address as usize)
        .is_some_and(|region| read_in_region(process, address as usize, bytes, &region))
}

fn read_root_incarnation(process: &OwnedHandle, base: usize) -> Result<RootIncarnation, LiveError> {
    validate_root_incarnation(
        base,
        &mut |rva| read_image_word(process, base, rva).map(u32::from_le_bytes),
        &mut |addr, bytes| read_remote(process, addr, bytes),
    )
}

fn verify_mapped_image_base(process: &OwnedHandle, base: usize) -> Result<(), LiveError> {
    let region = query_region(process, base).ok_or(LiveError::ProcessChanged)?;
    if region.Type != MEM_IMAGE || region.AllocationBase as usize != base {
        return Err(LiveError::ProcessChanged);
    }
    Ok(())
}

fn read_career_marker(
    process: &OwnedHandle,
    base: usize,
    profile: &Profile,
) -> Result<(NonZeroU32, NonZeroU32), LiveError> {
    let marker = &profile.career_marker;
    let active = read_image_word(process, base, marker.active_rva)?;
    let mirror = read_image_word(process, base, marker.mirror_rva)?;
    let repeat_active = read_image_word(process, base, marker.active_rva)?;
    let repeat_mirror = read_image_word(process, base, marker.mirror_rva)?;
    stable_career_marker(
        u32::from_le_bytes(active),
        u32::from_le_bytes(mirror),
        u32::from_le_bytes(repeat_active),
        u32::from_le_bytes(repeat_mirror),
    )
}

fn read_simulation_date(process: &OwnedHandle, base: usize) -> Result<NaiveDate, LiveError> {
    crate::read_live_simulation_date(
        base,
        &mut |rva| read_image_word(process, base, rva).map(u32::from_le_bytes),
        &mut |addr, buf| read_remote(process, addr, buf),
    )
}

pub(super) fn observe(candidate: Candidate, cancel: &AtomicBool) -> Result<Observation, LiveError> {
    observe_bound(candidate, None, cancel)
}

pub(super) fn observe_bound(
    candidate: Candidate,
    prior: Option<&ObservationTicket>,
    cancel: &AtomicBool,
) -> Result<Observation, LiveError> {
    if candidate.edition == GameEdition::Fm2026 {
        return fm26::observe_bound(candidate, prior, cancel);
    }
    let started = Instant::now();
    check_cancel(cancel)?;
    let expected = candidate.creation_ticks?;
    let profile = profile()?;
    let process = open(candidate.pid, true)?;
    if creation_ticks(&process)? != expected {
        return Err(LiveError::ProcessChanged);
    }
    require_x86_on_x64(&process)?;
    let build_started = Instant::now();
    let path = canonical_image(&image_path(&process)?)?;
    let _file = verified_file(&path, profile, cancel)?;
    let base = image_base(&process, candidate, &path, profile, cancel)?;
    let exact_build = build_started.elapsed();
    if prior.is_some_and(|ticket| {
        ticket.candidate != candidate || ticket.image_path != path || ticket.image_base != base
    }) {
        return Err(LiveError::ProcessChanged);
    }
    check_cancel(cancel)?;
    let observed_at = Instant::now();
    let career_marker = read_career_marker(&process, base, profile)?;
    let roots_before = read_root_incarnation(&process, base)?;
    if let Some(ticket) = prior {
        require_same_career(ticket.career_marker, career_marker)?;
        let mut read = |addr, bytes: &mut [u8]| read_remote(&process, addr, bytes);
        require_same_incarnation(&ticket.incarnation, &roots_before, &mut read)?;
    }
    let candidate_game_date = read_simulation_date(&process, base)?;
    let connected = Instant::now();
    let (roster, locations, entity_anchors, scan) =
        roster::scan(&process, base, profile, candidate.mode, cancel)?;
    let indexed = Instant::now();
    // Never admit an incomplete timed-out/faulted scan with zero player anchors,
    // which would open an empty UI and trigger a misleading CareerChanged kick.
    if roster.stop != ScanStop::SelectedMappingsExhausted && locations.is_empty() {
        return Err(LiveError::MemoryUnavailable);
    }
    if read_simulation_date(&process, base)? != candidate_game_date {
        return Err(LiveError::ChangingDate);
    }
    require_same_career(career_marker, read_career_marker(&process, base, profile)?)?;
    let roots_after = read_root_incarnation(&process, base)?;
    if roots_before != roots_after {
        return Err(LiveError::CareerChanged);
    }
    if let Some(ticket) = prior {
        check_cancel(cancel)?;
        let mut read = |addr, bytes: &mut [u8]| read_remote(&process, addr, bytes);
        require_refresh_continuity(&ticket.incarnation, &roots_after, &locations, &mut read)?;
    }
    let incarnation = IncarnationSnapshot {
        roots: roots_after,
        anchors: select_object_anchors(&locations),
    };
    if !incarnation.anchors.is_empty() {
        let mut read = |addr, bytes: &mut [u8]| read_remote(&process, addr, bytes);
        require_same_incarnation(&incarnation, &roots_after, &mut read)?;
    }
    if creation_ticks(&process)? != expected || canonical_image(&image_path(&process)?)? != path {
        return Err(LiveError::ProcessChanged);
    }
    check_cancel(cancel)?;
    Ok(Observation {
        ticket: ObservationTicket {
            generation: next_observation_generation()?,
            candidate,
            date: candidate_game_date,
            observed_at,
            image_path: path,
            image_base: base,
            career_marker,
            incarnation,
            fm26_incarnation: None,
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
        locations,
        entity_anchors,
        fm26_anchors: None,
    })
}

/// Check the originally selected process, fixed image fields, global database
/// roots and bounded sentinel object anchors. No module snapshot, file hash or
/// roster scan runs on a heartbeat.
pub(super) fn check_observation(
    ticket: &ObservationTicket,
    cancel: &AtomicBool,
) -> Result<NaiveDate, LiveError> {
    check_cancel(cancel)?;
    let process = open(ticket.candidate.pid, true)?;
    check_bound_observation(&process, ticket, cancel)
}

fn check_bound_observation(
    process: &OwnedHandle,
    ticket: &ObservationTicket,
    cancel: &AtomicBool,
) -> Result<NaiveDate, LiveError> {
    if ticket.edition() == GameEdition::Fm2026 {
        return fm26::check_bound_observation(process, ticket, cancel);
    }
    check_cancel(cancel)?;
    let candidate = ticket.candidate;
    let expected = candidate.creation_ticks?;
    let profile = profile()?;
    if creation_ticks(process)? != expected {
        return Err(LiveError::ProcessChanged);
    }
    require_x86_on_x64(process)?;
    let base = ticket.image_base;
    verify_mapped_image_base(process, base)?;
    check_cancel(cancel)?;
    require_same_career(
        ticket.career_marker,
        read_career_marker(process, base, profile)?,
    )?;
    let roots = read_root_incarnation(process, base)?;
    {
        let mut read = |addr, bytes: &mut [u8]| read_remote(process, addr, bytes);
        require_same_incarnation(&ticket.incarnation, &roots, &mut read)?;
    }
    let current_date = read_simulation_date(process, base)?;
    require_same_career(
        ticket.career_marker,
        read_career_marker(process, base, profile)?,
    )?;
    if read_root_incarnation(process, base)? != roots {
        return Err(LiveError::CareerChanged);
    }
    if creation_ticks(process)? != expected {
        return Err(LiveError::ProcessChanged);
    }
    check_cancel(cancel)?;
    Ok(current_date)
}

pub(super) fn project_players(
    job: &PlayerProjectionJob,
    cached: bool,
    cancel: &AtomicBool,
) -> Result<std::sync::Arc<[CandidatePlayer]>, LiveError> {
    if job.ticket.edition() == GameEdition::Fm2026 {
        return fm26::project_players(job, cancel);
    }
    let ticket = &job.ticket;
    let process = open(ticket.pid(), true)?;
    let verify_source = || {
        if ticket.expired() || check_bound_observation(&process, ticket, cancel)? != ticket.date() {
            return Err(LiveError::ChangingDate);
        }
        Ok(())
    };
    verify_source()?;
    let rows = roster::project(&process, job, profile()?, cached, cancel)?;
    verify_source()?;
    Ok(rows.into())
}

pub(super) fn read_staff_person_meta(
    observation: &Observation,
    uid: u32,
    cancel: &AtomicBool,
) -> Result<crate::PersonMeta, LiveError> {
    if observation.edition() == GameEdition::Fm2026 {
        return Ok(crate::PersonMeta::default());
    }
    let ticket = &observation.ticket;
    let process = open(ticket.pid(), true)?;
    let verify_source = || {
        if ticket.expired() || check_bound_observation(&process, ticket, cancel)? != ticket.date() {
            return Err(LiveError::ChangingDate);
        }
        Ok(())
    };
    verify_source()?;
    let (person, marker) = if let Some(anchor) = observation.entity_anchors.staff.get(&uid) {
        (anchor.person, anchor.marker)
    } else if let Ok(idx) = observation.locations.binary_search_by_key(&uid, |a| a.uid) {
        let a = &observation.locations[idx];
        (a.person, a.marker)
    } else {
        return Ok(crate::PersonMeta::default());
    };
    let mut read = |addr, bytes: &mut [u8]| read_remote(&process, addr, bytes);
    if players::word(&mut read, person) != Some(marker) {
        return Ok(crate::PersonMeta::default());
    }
    let spoken_languages = crate::person_meta::decode_spoken_languages(&mut read, person);
    let relations = crate::person_meta::decode_person_relations(&mut read, person);
    verify_source()?;
    Ok(crate::PersonMeta {
        spoken_languages,
        relations,
    })
}

/// Lazily reads deep Club metadata (debts, affiliations, chairman, season tickets) for one club UID.
pub(super) fn read_club_meta(
    observation: &Observation,
    uid: u32,
    cancel: &AtomicBool,
) -> Result<crate::ClubMeta, LiveError> {
    if observation.edition() == GameEdition::Fm2026 {
        return Ok(crate::ClubMeta::default());
    }
    let ticket = observation.ticket();
    let process = open(ticket.pid(), true)?;
    let verify_source = || {
        if ticket.expired() || check_bound_observation(&process, ticket, cancel)? != ticket.date() {
            return Err(LiveError::ChangingDate);
        }
        Ok(())
    };
    verify_source()?;
    let Some(anchor) = observation.entity_anchors.clubs.get(&uid).copied() else {
        return Ok(crate::ClubMeta::default());
    };
    let mut read = |addr, bytes: &mut [u8]| read_remote(&process, addr, bytes);
    if anchor
        .club_ptr
        .checked_add(20)
        .and_then(|a| players::word(&mut read, a))
        != Some(anchor.uid)
    {
        return Ok(crate::ClubMeta::default());
    }
    let meta = crate::club_meta::decode_club_meta(&mut read, anchor.club_ptr);
    verify_source()?;
    Ok(meta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_process_cannot_be_admitted_as_fm() {
        let pid = std::process::id();
        let cancel = AtomicBool::new(false);
        let process = open(pid, false).unwrap();
        let candidate = Candidate {
            pid,
            edition: GameEdition::Fm2013,
            mode: ObservationMode::Public,
            creation_ticks: creation_ticks(&process),
        };
        assert_eq!(
            observe(candidate, &cancel),
            Err(LiveError::UnsupportedBuild)
        );
    }

    #[test]
    fn stale_ticket_cannot_check_or_refresh_a_reused_pid() {
        let ticket = ObservationTicket {
            generation: next_observation_generation().unwrap(),
            candidate: Candidate {
                pid: std::process::id(),
                edition: GameEdition::Fm2013,
                mode: ObservationMode::EditorPreview,
                creation_ticks: Ok(0),
            },
            date: NaiveDate::from_ymd_opt(2013, 1, 1).unwrap(),
            observed_at: Instant::now(),
            image_path: PathBuf::from("synthetic"),
            image_base: 0x10000,
            career_marker: (NonZeroU32::MIN, NonZeroU32::MIN),
            incarnation: IncarnationSnapshot::default(),
            fm26_incarnation: None,
        };
        let cancel = AtomicBool::new(false);
        assert_eq!(
            check_observation(&ticket, &cancel),
            Err(LiveError::ProcessChanged)
        );
        assert_eq!(
            observe_bound(ticket.candidate, Some(&ticket), &cancel),
            Err(LiveError::ProcessChanged)
        );
        assert_eq!(
            crate::refresh_observation(&ticket, &cancel),
            Admission::Rejected(LiveError::ProcessChanged)
        );
    }

    #[test]
    fn stale_creation_time_rejects_before_profile_read() {
        let cancel = AtomicBool::new(false);
        let candidate = Candidate {
            pid: std::process::id(),
            edition: GameEdition::Fm2013,
            mode: ObservationMode::Public,
            creation_ticks: Ok(0),
        };
        assert_eq!(observe(candidate, &cancel), Err(LiveError::ProcessChanged));
    }
}
