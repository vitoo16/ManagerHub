//! Narrow, reviewed Win32 `WriteProcessMemory` adapter implementing [`LiveMemoryPort`].
//!
//! Only this small module requests `PROCESS_VM_WRITE | PROCESS_VM_OPERATION`.
//! Every write is preceded by full process/image/incarnation/utility-idle validation,
//! target anchor verification, and `VirtualQueryEx` writability checks.

use super::{SYNCHRONIZE, check_bound_observation, open_with_rights, query_region, read_remote};
use crate::{
    LiveError, ObjectAnchor, Observation, ObservationMode, ObservationTicket, verify_object_anchor,
    writer::{
        ApplyReport, CompensationReceipt, ConfirmedPatchSet, LiveField, LiveMemoryPort,
        SUPPORTED_LIVE_WRITE_BUILD, WriteError, execute_compensation, execute_confirmed_batch,
    },
};
use std::{
    os::windows::io::{AsRawHandle, OwnedHandle},
    sync::atomic::AtomicBool,
};
use windows_sys::Win32::System::{
    Diagnostics::Debug::WriteProcessMemory,
    Memory::{
        MEM_COMMIT, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_READWRITE, PAGE_WRITECOPY,
    },
    Threading::{
        PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
    },
};

const WRITE_RIGHTS: u32 = SYNCHRONIZE
    | PROCESS_QUERY_INFORMATION
    | PROCESS_VM_READ
    | PROCESS_VM_WRITE
    | PROCESS_VM_OPERATION;

const WRITABLE_PROTECT_MASK: u32 =
    PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;

#[allow(unsafe_code)]
fn write_remote_checked(
    process: &OwnedHandle,
    field: &LiveField,
    address: u32,
    bytes: &[u8],
) -> Result<usize, WriteError> {
    if bytes.is_empty() {
        return Ok(0);
    }
    let addr = address as usize;
    let info = query_region(process, addr)
        .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone()))?;
    let base = info.BaseAddress as usize;
    let end = base.saturating_add(info.RegionSize);
    let write_end = addr.saturating_add(bytes.len());
    let protect = info.Protect & 0xFF;
    if info.State != MEM_COMMIT
        || (protect & WRITABLE_PROTECT_MASK) == 0
        || addr < base
        || write_end > end
    {
        return Err(WriteError::MemoryRegionInvalid(field.clone()));
    }

    let mut written = 0usize;
    // SAFETY: `process` is a live owned handle opened with `PROCESS_VM_WRITE | PROCESS_VM_OPERATION`;
    // `bytes` is a valid readable slice of length `bytes.len()`; `written` is a valid local output.
    // The remote range `[addr, write_end)` was verified committed and writable above.
    let ok = unsafe {
        WriteProcessMemory(
            process.as_raw_handle(),
            addr as *const core::ffi::c_void,
            bytes.as_ptr().cast(),
            bytes.len(),
            &mut written,
        )
    };
    if ok == 0 {
        return Err(WriteError::WriteFailed {
            field: field.clone(),
            expected_bytes: bytes.len(),
            written_bytes: written,
        });
    }
    Ok(written)
}

struct WindowsLivePort<'a> {
    process: OwnedHandle,
    ticket: &'a ObservationTicket,
    cancel: &'a AtomicBool,
}

impl LiveMemoryPort for WindowsLivePort<'_> {
    fn verify_live_state(&mut self, anchor: &ObjectAnchor) -> Result<(), WriteError> {
        if self.ticket.expired() {
            return Err(WriteError::SessionInvalid(LiveError::ChangingDate));
        }
        let date =
            check_bound_observation(&self.process, self.ticket, self.cancel).map_err(|err| {
                match err {
                    LiveError::Cancelled => WriteError::Cancelled,
                    other => WriteError::SessionInvalid(other),
                }
            })?;
        if date != self.ticket.date() {
            return Err(WriteError::SessionInvalid(LiveError::ChangingDate));
        }
        let mut read = |addr, buf: &mut [u8]| read_remote(&self.process, addr, buf);
        if !verify_object_anchor(&mut read, anchor) {
            return Err(WriteError::UnsupportedTarget);
        }
        Ok(())
    }

    fn read_bytes(&mut self, address: u32, buf: &mut [u8]) -> bool {
        read_remote(&self.process, address, buf)
    }

    fn write_bytes(
        &mut self,
        field: &LiveField,
        address: u32,
        bytes: &[u8],
    ) -> Result<usize, WriteError> {
        write_remote_checked(&self.process, field, address, bytes)
    }
}

fn validate_observation_for_write(
    observation: &Observation,
    generation: u64,
    uid: u32,
) -> Result<ObjectAnchor, WriteError> {
    if observation.build() != SUPPORTED_LIVE_WRITE_BUILD {
        return Err(WriteError::UnsupportedBuild);
    }
    if observation.roster().mode() != ObservationMode::EditorPreview {
        return Err(WriteError::ReadOnlyMode);
    }
    if observation.ticket().generation() != generation || observation.ticket().expired() {
        return Err(WriteError::SessionInvalid(LiveError::ChangingDate));
    }
    observation
        .player_anchor(uid)
        .ok_or(WriteError::UnsupportedTarget)
}

pub(crate) fn apply_patches(
    observation: &Observation,
    confirmed: &ConfirmedPatchSet,
    cancel: &AtomicBool,
) -> Result<ApplyReport, WriteError> {
    let anchor =
        validate_observation_for_write(observation, confirmed.generation(), confirmed.uid().get())?;
    let process =
        open_with_rights(observation.pid(), WRITE_RIGHTS).map_err(WriteError::SessionInvalid)?;
    let mut port = WindowsLivePort {
        process,
        ticket: observation.ticket(),
        cancel,
    };
    execute_confirmed_batch(
        &mut port,
        &anchor,
        observation.roster().attribute_definitions(),
        observation.roster().position_definitions(),
        confirmed,
    )
}

pub(crate) fn compensate_patches(
    observation: &Observation,
    receipt: &CompensationReceipt,
    cancel: &AtomicBool,
) -> Result<ApplyReport, WriteError> {
    let anchor =
        validate_observation_for_write(observation, receipt.generation(), receipt.uid().get())?;
    let process =
        open_with_rights(observation.pid(), WRITE_RIGHTS).map_err(WriteError::SessionInvalid)?;
    let mut port = WindowsLivePort {
        process,
        ticket: observation.ticket(),
        cancel,
    };
    execute_compensation(
        &mut port,
        &anchor,
        observation.roster().attribute_definitions(),
        observation.roster().position_definitions(),
        receipt,
    )
}
