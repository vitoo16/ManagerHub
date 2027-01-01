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
        SUPPORTED_LIVE_WRITE_BUILD, WriteError,
        entity_writer::{
            EntityApplyReport, EntityCompensationReceipt, EntityField, EntityMemoryPort,
            EntityPatchBatch, EntityTarget, EntityWriteError, ResolvedEntityAnchor,
            execute_entity_batch, execute_entity_compensation,
        },
        execute_compensation, execute_confirmed_batch,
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
fn write_remote_raw_checked(
    process: &OwnedHandle,
    address: u32,
    bytes: &[u8],
) -> Result<usize, Option<usize>> {
    if bytes.is_empty() {
        return Ok(0);
    }
    let addr = address as usize;
    let info = query_region(process, addr).ok_or(None)?;
    let base = info.BaseAddress as usize;
    let end = base.saturating_add(info.RegionSize);
    let write_end = addr.saturating_add(bytes.len());
    let protect = info.Protect & 0xFF;
    if info.State != MEM_COMMIT
        || (protect & WRITABLE_PROTECT_MASK) == 0
        || addr < base
        || write_end > end
    {
        return Err(None);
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
        return Err(Some(written));
    }
    Ok(written)
}

fn write_remote_checked(
    process: &OwnedHandle,
    field: &LiveField,
    address: u32,
    bytes: &[u8],
) -> Result<usize, WriteError> {
    write_remote_raw_checked(process, address, bytes).map_err(|err| match err {
        None => WriteError::MemoryRegionInvalid(field.clone()),
        Some(written) => WriteError::WriteFailed {
            field: field.clone(),
            expected_bytes: bytes.len(),
            written_bytes: written,
        },
    })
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
    if observation.edition() == crate::GameEdition::Fm2026 {
        return super::fm26::write::apply_patches(observation, confirmed, cancel);
    }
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

pub(crate) fn enforce_matchday_guard(
    observation: &Observation,
    uids: &[u32],
    strict_uids: &[u32],
    cancel: &AtomicBool,
) -> Result<crate::MatchdayGuardReport, WriteError> {
    if observation.edition() == crate::GameEdition::Fm2026 {
        return super::fm26::guard::enforce_matchday_guard(observation, uids, strict_uids, cancel);
    }
    if uids.is_empty() {
        return Ok(crate::MatchdayGuardReport::default());
    }
    if observation.build() != SUPPORTED_LIVE_WRITE_BUILD {
        return Err(WriteError::UnsupportedBuild);
    }
    if observation.roster().mode() != ObservationMode::EditorPreview {
        return Err(WriteError::ReadOnlyMode);
    }
    if observation.ticket().expired() {
        return Err(WriteError::SessionInvalid(LiveError::ChangingDate));
    }
    let process =
        open_with_rights(observation.pid(), WRITE_RIGHTS).map_err(WriteError::SessionInvalid)?;
    let _live_date = check_bound_observation(&process, observation.ticket(), cancel).map_err(
        |err| match err {
            LiveError::Cancelled => WriteError::Cancelled,
            other => WriteError::SessionInvalid(other),
        },
    )?;

    let mut report = crate::MatchdayGuardReport::default();
    for &uid in uids {
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            return Err(WriteError::Cancelled);
        }
        let Some(anchor) = observation.player_anchor(uid) else {
            continue;
        };
        let mut read = |addr, buf: &mut [u8]| read_remote(&process, addr, buf);
        if !verify_object_anchor(&mut read, &anchor) {
            continue;
        }
        let (Some(cond_addr), Some(sharp_addr), Some(jade_addr), Some(morale_addr)) = (
            anchor.base.checked_add(324),
            anchor.base.checked_add(326),
            anchor.base.checked_add(328),
            anchor.base.checked_add(348),
        ) else {
            continue;
        };
        let mut c_buf = [0u8; 2];
        let mut s_buf = [0u8; 2];
        let mut j_buf = [0u8; 2];
        let mut m_buf = [0u8; 1];
        if !read_remote(&process, cond_addr, &mut c_buf)
            || !read_remote(&process, sharp_addr, &mut s_buf)
            || !read_remote(&process, jade_addr, &mut j_buf)
            || !read_remote(&process, morale_addr, &mut m_buf)
        {
            continue;
        }
        let cond = i16::from_le_bytes(c_buf);
        let sharp = i16::from_le_bytes(s_buf);
        let jade = i16::from_le_bytes(j_buf);
        let morale = m_buf[0];
        let strict = strict_uids.contains(&uid);
        if !(strict || cond < 9_500 || sharp < 9_500 || jade > 50 || morale < 18) {
            continue;
        }
        let mut changed = false;
        if cond != 10_000
            && write_remote_checked(
                &process,
                &LiveField::Condition,
                cond_addr,
                &10_000i16.to_le_bytes(),
            )
            .is_ok()
        {
            report.fields_restored += 1;
            changed = true;
        }
        if sharp != 10_000
            && write_remote_checked(
                &process,
                &LiveField::MatchSharpness,
                sharp_addr,
                &10_000i16.to_le_bytes(),
            )
            .is_ok()
        {
            report.fields_restored += 1;
            changed = true;
        }
        if jade != 0
            && write_remote_checked(
                &process,
                &LiveField::Jadedness,
                jade_addr,
                &0i16.to_le_bytes(),
            )
            .is_ok()
        {
            report.fields_restored += 1;
            changed = true;
        }
        if morale != 20
            && write_remote_checked(&process, &LiveField::Morale, morale_addr, &[20u8]).is_ok()
        {
            report.fields_restored += 1;
            changed = true;
        }
        if changed {
            report.players_restored += 1;
        }
    }
    Ok(report)
}

pub(crate) fn compensate_patches(
    observation: &Observation,
    receipt: &CompensationReceipt,
    cancel: &AtomicBool,
) -> Result<ApplyReport, WriteError> {
    if observation.edition() == crate::GameEdition::Fm2026 {
        return super::fm26::write::compensate_patches(observation, receipt, cancel);
    }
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

fn read_word(process: &OwnedHandle, addr: u32) -> Option<u32> {
    let mut b = [0u8; 4];
    read_remote(process, addr, &mut b).then(|| u32::from_le_bytes(b))
}

fn verify_entity_anchor(process: &OwnedHandle, anchor: ResolvedEntityAnchor) -> bool {
    match anchor {
        ResolvedEntityAnchor::Club(c) => {
            let uid_ok = c
                .club_ptr
                .checked_add(20)
                .and_then(|a| read_word(process, a))
                == Some(c.uid);
            let fin_ok = c.finance_ptr.is_none_or(|fp| {
                c.club_ptr
                    .checked_add(580)
                    .and_then(|a| read_word(process, a))
                    == Some(fp)
            });
            uid_ok && fin_ok
        }
        ResolvedEntityAnchor::Staff(s) => {
            read_word(process, s.person) == Some(s.marker)
                && s.person.checked_add(20).and_then(|a| read_word(process, a)) == Some(s.uid)
                && s.person.checked_add(28).and_then(|a| read_word(process, a)) == Some(s.uid)
        }
        ResolvedEntityAnchor::Stadium(st) => {
            read_word(process, st.object) == Some(st.marker)
                && st
                    .object
                    .checked_add(20)
                    .and_then(|a| read_word(process, a))
                    == Some(st.uid)
                && st
                    .object
                    .checked_add(28)
                    .and_then(|a| read_word(process, a))
                    == Some(st.uid)
        }
        ResolvedEntityAnchor::Nation(n) => {
            read_word(process, n.object) == Some(n.marker)
                && n.object.checked_add(20).and_then(|a| read_word(process, a)) == Some(n.uid)
                && n.object.checked_add(28).and_then(|a| read_word(process, a)) == Some(n.uid)
        }
        ResolvedEntityAnchor::Competition(c) => {
            read_word(process, c.object) == Some(c.marker)
                && c.object.checked_add(20).and_then(|a| read_word(process, a)) == Some(c.uid)
                && c.object.checked_add(28).and_then(|a| read_word(process, a)) == Some(c.uid)
        }
    }
}

struct WindowsEntityPort<'a> {
    process: OwnedHandle,
    ticket: &'a ObservationTicket,
    cancel: &'a AtomicBool,
}

impl EntityMemoryPort for WindowsEntityPort<'_> {
    fn verify_entity_live_state(
        &mut self,
        anchor: ResolvedEntityAnchor,
    ) -> Result<(), EntityWriteError> {
        if self.ticket.expired() {
            return Err(EntityWriteError::SessionInvalid(LiveError::ChangingDate));
        }
        let date =
            check_bound_observation(&self.process, self.ticket, self.cancel).map_err(|err| {
                match err {
                    LiveError::Cancelled => EntityWriteError::Cancelled,
                    other => EntityWriteError::SessionInvalid(other),
                }
            })?;
        if date != self.ticket.date() {
            return Err(EntityWriteError::SessionInvalid(LiveError::ChangingDate));
        }
        if !verify_entity_anchor(&self.process, anchor) {
            return Err(EntityWriteError::UnsupportedTarget);
        }
        Ok(())
    }

    fn read_bytes(&mut self, address: u32, buf: &mut [u8]) -> bool {
        read_remote(&self.process, address, buf)
    }

    fn write_bytes(
        &mut self,
        field: EntityField,
        address: u32,
        bytes: &[u8],
    ) -> Result<usize, EntityWriteError> {
        write_remote_raw_checked(&self.process, address, bytes).map_err(|err| match err {
            None => EntityWriteError::MemoryRegionInvalid(field),
            Some(written) => EntityWriteError::WriteFailed {
                field,
                expected_bytes: bytes.len(),
                written_bytes: written,
            },
        })
    }
}

fn validate_entity_observation(
    observation: &Observation,
    generation: u64,
    target: EntityTarget,
) -> Result<ResolvedEntityAnchor, EntityWriteError> {
    if observation.build() != SUPPORTED_LIVE_WRITE_BUILD {
        return Err(EntityWriteError::UnsupportedBuild);
    }
    if observation.roster().mode() != ObservationMode::EditorPreview {
        return Err(EntityWriteError::ReadOnlyMode);
    }
    if observation.ticket().generation() != generation || observation.ticket().expired() {
        return Err(EntityWriteError::SessionInvalid(LiveError::ChangingDate));
    }
    observation
        .entity_anchor(target)
        .ok_or(EntityWriteError::UnsupportedTarget)
}

pub(crate) fn apply_entity_patches(
    observation: &Observation,
    batch: &EntityPatchBatch,
    cancel: &AtomicBool,
) -> Result<EntityApplyReport, EntityWriteError> {
    if observation.edition() == crate::GameEdition::Fm2026 {
        return super::fm26::write::apply_entity_patches(observation, batch, cancel);
    }
    let anchor = validate_entity_observation(observation, batch.generation(), batch.target())?;
    let process = open_with_rights(observation.pid(), WRITE_RIGHTS)
        .map_err(EntityWriteError::SessionInvalid)?;
    let mut port = WindowsEntityPort {
        process,
        ticket: observation.ticket(),
        cancel,
    };
    execute_entity_batch(&mut port, anchor, batch)
}

pub(crate) fn compensate_entity_patches(
    observation: &Observation,
    receipt: &EntityCompensationReceipt,
    cancel: &AtomicBool,
) -> Result<EntityApplyReport, EntityWriteError> {
    if observation.edition() == crate::GameEdition::Fm2026 {
        return super::fm26::write::compensate_entity_patches(observation, receipt, cancel);
    }
    let anchor = validate_entity_observation(observation, receipt.generation(), receipt.target())?;
    let process = open_with_rights(observation.pid(), WRITE_RIGHTS)
        .map_err(EntityWriteError::SessionInvalid)?;
    let mut port = WindowsEntityPort {
        process,
        ticket: observation.ticket(),
        cancel,
    };
    execute_entity_compensation(&mut port, anchor, receipt)
}
