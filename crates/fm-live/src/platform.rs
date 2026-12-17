//! Isolated Win32 read-only boundary. No write, injection, suspension, elevation,
//! or raw address API is exposed. See the separate FFI review in ADR evidence.

use super::*;
mod roster;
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
            Debug::{ReadProcessMemory, WriteProcessMemory},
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
            PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ,
            PROCESS_VM_WRITE, QueryFullProcessImageNameW, WaitForSingleObject,
        },
    },
};

// Standard access right needed solely for nonblocking exit detection.
const SYNCHRONIZE: u32 = 0x0010_0000;
const MAX_PROCESSES: usize = 65_536;
const MAX_MODULES: usize = 4096;

fn os_error() -> LiveError {
    match io::Error::last_os_error()
        .raw_os_error()
        .map(|value| value as u32)
    {
        Some(ERROR_ACCESS_DENIED) => LiveError::AccessDenied,
        Some(ERROR_INVALID_PARAMETER) => LiveError::ProcessChanged,
        _ => LiveError::OsFailure,
    }
}

fn no_more_files() -> bool {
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
fn snapshot(flags: u32, pid: u32) -> Result<OwnedHandle, LiveError> {
    // SAFETY: scalar flags and PID; the newly returned handle is owned exactly once.
    owned(unsafe { CreateToolhelp32Snapshot(flags, pid) })
}

#[allow(unsafe_code)]
fn open(pid: u32, read: bool) -> Result<OwnedHandle, LiveError> {
    let rights = SYNCHRONIZE
        | if read {
            PROCESS_QUERY_INFORMATION | PROCESS_VM_READ
        } else {
            PROCESS_QUERY_LIMITED_INFORMATION
        };
    // SAFETY: scalar arguments, non-inheritable handle; no write or debug privileges.
    owned(unsafe { OpenProcess(rights, 0, pid) })
}

#[allow(unsafe_code)]
fn require_running(process: &OwnedHandle) -> Result<(), LiveError> {
    // SAFETY: the owned handle remains live through this zero-timeout query.
    match unsafe { WaitForSingleObject(process.as_raw_handle(), 0) } {
        WAIT_TIMEOUT => Ok(()),
        WAIT_OBJECT_0 => Err(LiveError::ProcessChanged),
        _ => Err(os_error()),
    }
}

#[allow(unsafe_code)]
fn creation_ticks(process: &OwnedHandle) -> Result<u64, LiveError> {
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
fn image_path(process: &OwnedHandle) -> Result<PathBuf, LiveError> {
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

fn observe_candidate(pid: u32) -> Result<u64, LiveError> {
    let process = open(pid, false)?;
    let path = image_path(&process)?;
    if !path.file_name().is_some_and(is_fm_name) {
        return Err(LiveError::ProcessChanged);
    }
    creation_ticks(&process)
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
            result.push(Candidate {
                pid,
                mode,
                creation_ticks: observe_candidate(pid),
            });
        }
        // SAFETY: same snapshot and struct, neither moved nor freed.
        more = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) };
    }
    check_cancel(cancel)?;
    result.sort_unstable_by_key(|candidate| candidate.pid);
    Ok(result)
}

/// Do not follow a remote executable/UNC path or hash network/removable drives
/// in the local-only game connection. Canonical form must also be on a fixed disk.
#[allow(unsafe_code)]
fn require_fixed_path(path: &Path) -> Result<(), LiveError> {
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

fn canonical_image(path: &Path) -> Result<PathBuf, LiveError> {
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
    check_cancel(cancel)?;
    let expected = candidate.creation_ticks?;
    let profile = profile()?;
    let process = open(candidate.pid, true)?;
    if creation_ticks(&process)? != expected {
        return Err(LiveError::ProcessChanged);
    }
    require_x86_on_x64(&process)?;
    let path = canonical_image(&image_path(&process)?)?;
    let _file = verified_file(&path, profile, cancel)?;
    let base = image_base(&process, candidate, &path, profile, cancel)?;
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
    let (roster, anchors, player_anchors) =
        roster::scan(&process, base, profile, candidate.mode, cancel)?;
    if read_simulation_date(&process, base)? != candidate_game_date {
        return Err(LiveError::ChangingDate);
    }
    require_same_career(career_marker, read_career_marker(&process, base, profile)?)?;
    let roots_after = read_root_incarnation(&process, base)?;
    if roots_before != roots_after {
        return Err(LiveError::CareerChanged);
    }
    let incarnation = IncarnationSnapshot {
        roots: roots_after,
        anchors,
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
        },
        build: profile.build.clone(),
        roster,
        player_anchors,
    })
}

#[allow(unsafe_code)]
fn open_write(pid: u32) -> Result<OwnedHandle, LiveError> {
    let rights = SYNCHRONIZE
        | PROCESS_QUERY_INFORMATION
        | PROCESS_VM_READ
        | PROCESS_VM_WRITE
        | PROCESS_VM_OPERATION;
    // SAFETY: scalar arguments, non-inheritable handle; used only for owner-authorized live edits
    // after PID, creation_ticks, image_base, career_marker, and ObjectAnchor re-verification.
    owned(unsafe { OpenProcess(rights, 0, pid) })
}

#[allow(unsafe_code)]
fn write_remote(process: &OwnedHandle, address: u32, bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let addr = address as usize;
    let Some(region) = query_region(process, addr) else {
        return false;
    };
    let start = region.BaseAddress as usize;
    let Some(end) = addr.checked_add(bytes.len()) else {
        return false;
    };
    let Some(limit) = start.checked_add(region.RegionSize) else {
        return false;
    };
    if region.State != MEM_COMMIT
        || addr < start
        || end > limit
        || !matches!(
            region.Protect,
            PAGE_READWRITE | PAGE_EXECUTE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_WRITECOPY
        )
    {
        return false;
    }
    let mut written = 0usize;
    // SAFETY: `process` is a live owned handle, `bytes` is a valid slice, and `written` is a
    // valid out-pointer; region writability was verified immediately above.
    let ok = unsafe {
        WriteProcessMemory(
            process.as_raw_handle(),
            addr as *mut _,
            bytes.as_ptr().cast(),
            bytes.len(),
            &mut written,
        )
    };
    ok != 0 && written == bytes.len()
}

/// Apply verified player edits directly to the running FM2013 process memory.
/// Every edit re-verifies PID, process creation time, career marker, and the player's
/// ObjectAnchor before writing, and performs post-write readback verification.
pub(super) fn apply_player_edits(
    observation: &Observation,
    edits: &[(u32, String, i32)],
) -> Result<LiveWriteReport, LiveError> {
    let ticket = &observation.ticket;
    let expected_ticks = ticket.candidate.creation_ticks?;
    let profile = profile()?;
    let process = open_write(ticket.candidate.pid)?;
    if creation_ticks(&process)? != expected_ticks {
        return Err(LiveError::ProcessChanged);
    }
    require_x86_on_x64(&process)?;
    let base = ticket.image_base;
    verify_mapped_image_base(&process, base)?;
    require_same_career(
        ticket.career_marker,
        read_career_marker(&process, base, profile)?,
    )?;

    let mut report = LiveWriteReport::default();
    let roster = &observation.roster;

    for (uid, key, val) in edits {
        let Some(anchor) = observation.player_anchors.get(uid) else {
            report.skipped_unmapped.push(format!("#{uid}:{key}"));
            continue;
        };
        let mut read = |addr, bytes: &mut [u8]| read_remote(&process, addr, bytes);
        if !verify_object_anchor(&mut read, anchor) {
            report
                .failed
                .push(format!("#{uid}:{key} (anchor mismatch)"));
            continue;
        }

        if key == "CA" {
            let target = (*val).clamp(0, 200) as i16;
            let Some(ca_addr) = anchor.base.checked_add(336) else {
                report.failed.push(format!("#{uid}:CA"));
                continue;
            };
            let encoded = players::decode::encode_ca_mode3(target, ca_addr);
            if !write_remote(&process, ca_addr, &encoded.to_le_bytes()) {
                report.failed.push(format!("#{uid}:CA (write failed)"));
                continue;
            }
            let mut rb = [0u8; 2];
            if read_remote(&process, ca_addr, &mut rb)
                && players::decode::decode_ca_mode3(u16::from_le_bytes(rb), ca_addr) == target
            {
                report.applied += 1;
            } else {
                report.failed.push(format!("#{uid}:CA (readback mismatch)"));
            }
        } else if key == "PA" {
            let target = (*val).clamp(0, 200) as i16;
            let Some(pa_addr) = anchor.base.checked_add(338) else {
                report.failed.push(format!("#{uid}:PA"));
                continue;
            };
            let encoded = players::decode::encode_pa_mode3(target, pa_addr);
            if !write_remote(&process, pa_addr, &encoded.to_le_bytes()) {
                report.failed.push(format!("#{uid}:PA (write failed)"));
                continue;
            }
            let mut rb = [0u8; 2];
            if read_remote(&process, pa_addr, &mut rb)
                && players::decode::decode_pa_mode3(u16::from_le_bytes(rb), pa_addr) == target
            {
                report.applied += 1;
            } else {
                report.failed.push(format!("#{uid}:PA (readback mismatch)"));
            }
        } else if let Some(pos_code) = key.strip_prefix("pos:") {
            let Some(pos_def) = roster
                .positions
                .iter()
                .find(|p| p.native_code() == pos_code)
            else {
                report.skipped_unmapped.push(format!("#{uid}:{key}"));
                continue;
            };
            let target = (*val).clamp(1, 20) as u8;
            let Some(pos_addr) = anchor.attr.checked_add(pos_def.offset) else {
                report.failed.push(format!("#{uid}:{key}"));
                continue;
            };
            if !write_remote(&process, pos_addr, &[target]) {
                report.failed.push(format!("#{uid}:{key} (write failed)"));
                continue;
            }
            let mut rb = [0u8; 1];
            if read_remote(&process, pos_addr, &mut rb) && rb[0] == target {
                report.applied += 1;
            } else {
                report
                    .failed
                    .push(format!("#{uid}:{key} (readback mismatch)"));
            }
        } else if let Some(attr_def) = roster.attributes.iter().find(|a| a.key() == key) {
            let target_display = (*val).clamp(1, 20) as u8;
            let raw = (target_display * 5).clamp(1, 100);
            let Some(attr_addr) = anchor.attr.checked_add(attr_def.offset) else {
                report.failed.push(format!("#{uid}:{key}"));
                continue;
            };
            if !write_remote(&process, attr_addr, &[raw]) {
                report.failed.push(format!("#{uid}:{key} (write failed)"));
                continue;
            }
            let mut rb = [0u8; 1];
            if read_remote(&process, attr_addr, &mut rb)
                && ((rb[0] + 2) / 5).max(1) == target_display
            {
                report.applied += 1;
            } else {
                report
                    .failed
                    .push(format!("#{uid}:{key} (readback mismatch)"));
            }
        } else {
            report.skipped_unmapped.push(format!("#{uid}:{key}"));
        }
    }

    Ok(report)
}

/// Check the originally selected process, fixed image fields, global database
/// roots and bounded sentinel object anchors. No module snapshot, file hash or
/// roster scan runs on a heartbeat.
pub(super) fn check_observation(
    ticket: &ObservationTicket,
    cancel: &AtomicBool,
) -> Result<NaiveDate, LiveError> {
    check_cancel(cancel)?;
    let candidate = ticket.candidate;
    let expected = candidate.creation_ticks?;
    let profile = profile()?;
    let process = open(candidate.pid, true)?;
    if creation_ticks(&process)? != expected {
        return Err(LiveError::ProcessChanged);
    }
    require_x86_on_x64(&process)?;
    let base = ticket.image_base;
    verify_mapped_image_base(&process, base)?;
    check_cancel(cancel)?;
    require_same_career(
        ticket.career_marker,
        read_career_marker(&process, base, profile)?,
    )?;
    let roots = read_root_incarnation(&process, base)?;
    {
        let mut read = |addr, bytes: &mut [u8]| read_remote(&process, addr, bytes);
        require_same_incarnation(&ticket.incarnation, &roots, &mut read)?;
    }
    let current_date = read_simulation_date(&process, base)?;
    require_same_career(
        ticket.career_marker,
        read_career_marker(&process, base, profile)?,
    )?;
    if read_root_incarnation(&process, base)? != roots {
        return Err(LiveError::CareerChanged);
    }
    if creation_ticks(&process)? != expected {
        return Err(LiveError::ProcessChanged);
    }
    check_cancel(cancel)?;
    Ok(current_date)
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
                mode: ObservationMode::EditorPreview,
                creation_ticks: Ok(0),
            },
            date: NaiveDate::from_ymd_opt(2013, 1, 1).unwrap(),
            observed_at: Instant::now(),
            image_path: PathBuf::from("synthetic"),
            image_base: 0x10000,
            career_marker: (NonZeroU32::MIN, NonZeroU32::MIN),
            incarnation: IncarnationSnapshot::default(),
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
            mode: ObservationMode::Public,
            creation_ticks: Ok(0),
        };
        assert_eq!(observe(candidate, &cancel), Err(LiveError::ProcessChanged));
    }
}
