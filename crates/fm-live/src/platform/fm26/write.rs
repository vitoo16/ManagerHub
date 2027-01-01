//! Fail-closed, CAS-verified 64-bit live memory writer for Football Manager 26 (`26.3.2+2329565`).
//!
//! Mirrors the exact safety invariants of the FM2013 writer:
//! 1. Exact build, EditorPreview mode, non-expired ticket, live incarnation + date check.
//! 2. Target vtable + UID verification immediately before reading or writing.
//! 3. Pre-write Compare-and-Swap (`expected_old == current_live`) for every patch before any write.
//! 4. Committed + writable region check (`VirtualQueryEx`) + exact byte-count + immediate readback.
//! 5. Bit-exact `CompensationReceipt` / `EntityCompensationReceipt` for `Ctrl+Z` Undo.

use super::{
    check_bound_observation,
    memory::{
        CLUB_REP_OFF, CONTRACT_EXPIRY_DATE_OFF, CONTRACT_WAGE_OFF, FIN_ANNUAL_WAGE_OFF,
        FIN_BALANCE_OFF, FIN_REMAINING_TRANSFER_OFF, FIN_SEASON_TRANSFER_OFF, FIN_TRAINING_FAC_OFF,
        FIN_TRANSFER_REV_PCT_OFF, FIN_YOUTH_FAC_OFF, FIN_YOUTH_RECRUIT_OFF, FM26_HIDDEN_OFFSETS,
        Fm26ClubAnchor, Fm26PlayerAnchor, Fm26StadiumAnchor, Fm26StaffAnchor,
        INJURY_DAYS_EXTRA_OFF, INJURY_DAYS_MIN_OFF, PERSON_CONTRACT_OFF, PERSON_DOB_OFF,
        PERSON_INT_CAPS_OFF, PERSON_INT_GOALS_OFF, PERSON_PERSONALITY_OFF, PERSON_PPM_OFF,
        PLAYER_ASKING_PRICE_OFF, PLAYER_CA_OFF, PLAYER_CONDITION_OFF, PLAYER_CURR_REP_OFF,
        PLAYER_HEIGHT_OFF, PLAYER_HOME_REP_OFF, PLAYER_INJURY_BOX_OFF, PLAYER_JADEDNESS_OFF,
        PLAYER_MARKET_VALUE_OFF, PLAYER_MORALE_OFF, PLAYER_PA_OFF, PLAYER_SHARPNESS_OFF,
        PLAYER_WORLD_REP_OFF, STAD_CAPACITY_OFF, STAD_CONDITION_OFF, STAD_EXPANSION_OFF,
        STAD_SEATING_OFF, STAFF_CA_OFF, STAFF_CURR_REP_OFF, STAFF_HOME_REP_OFF, STAFF_PA_OFF,
        STAFF_WORLD_REP_OFF, date_to_yyyymmdd, decode_fm26_date, encode_fm26_date, query_region_64,
        read_remote_64, read_u64_direct, scale5_display, valid_ptr64,
    },
    profile::{SUPPORTED_FM26_BUILD, fm26_profile},
};
use crate::{
    AttributeDefinition, LiveError, Observation, ObservationMode, PositionDefinition,
    platform::{SYNCHRONIZE, open_with_rights},
    writer::{
        AppliedField, ApplyReport, CompensationReceipt, ConfirmedPatchSet, LiveField,
        RawFieldBytes, ReputationField, WriteError,
        entity_writer::{
            AppliedEntityField, ClubField, EntityApplyReport, EntityCompensationReceipt,
            EntityField, EntityPatchBatch, EntityTarget, EntityWriteError, StadiumField,
            StaffField,
        },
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

pub(super) const WRITE_RIGHTS: u32 = SYNCHRONIZE
    | PROCESS_QUERY_INFORMATION
    | PROCESS_VM_READ
    | PROCESS_VM_WRITE
    | PROCESS_VM_OPERATION;

const WRITABLE_MASK: u32 =
    PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;

#[allow(unsafe_code)]
pub(super) fn write_remote_64_checked(
    process: &OwnedHandle,
    address: u64,
    bytes: &[u8],
) -> Result<usize, Option<usize>> {
    if bytes.is_empty() || valid_ptr64(address).is_none() {
        return Err(None);
    }
    let info = query_region_64(process, address).ok_or(None)?;
    let base = info.BaseAddress as u64;
    let end = base.saturating_add(info.RegionSize as u64);
    let write_end = address.checked_add(bytes.len() as u64).ok_or(None)?;
    let protect = info.Protect & 0xFF;
    if info.State != MEM_COMMIT
        || (protect & WRITABLE_MASK) == 0
        || address < base
        || write_end > end
    {
        return Err(None);
    }
    let mut written = 0usize;
    // SAFETY: validated committed writable remote range and owned handle with VM_WRITE.
    let ok = unsafe {
        WriteProcessMemory(
            process.as_raw_handle(),
            address as usize as *const core::ffi::c_void,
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

pub(super) fn verify_player_anchor_64(process: &OwnedHandle, anchor: &Fm26PlayerAnchor) -> bool {
    let mut hdr = [0u8; 16];
    read_remote_64(process, anchor.person, &mut hdr)
        && u64::from_le_bytes([
            hdr[0], hdr[1], hdr[2], hdr[3], hdr[4], hdr[5], hdr[6], hdr[7],
        ]) == anchor.person_vt
        && u32::from_le_bytes([hdr[12], hdr[13], hdr[14], hdr[15]]) == anchor.uid
}

pub(super) fn resolve_player_field_64(
    process: &OwnedHandle,
    anchor: &Fm26PlayerAnchor,
    gp_base: u64,
    attributes: &[AttributeDefinition],
    positions: &[PositionDefinition],
    field: &LiveField,
) -> Result<u64, WriteError> {
    let prof = fm26_profile().map_err(|_| WriteError::UnsupportedBuild)?;
    let contract_ptr = || -> Result<u64, WriteError> {
        let cp = read_u64_direct(process, anchor.person + PERSON_CONTRACT_OFF)
            .and_then(valid_ptr64)
            .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone()))?;
        let vt = read_u64_direct(process, cp)
            .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone()))?;
        if vt != gp_base.wrapping_add(u64::from(prof.vtables.full_contract_rva)) {
            return Err(WriteError::MemoryRegionInvalid(field.clone()));
        }
        Ok(cp)
    };
    match field {
        LiveField::Attribute(key) => attributes
            .iter()
            .find(|a| a.key() == key)
            .map(|a| anchor.base + u64::from(a.offset()))
            .ok_or_else(|| WriteError::UnsupportedField(key.clone())),
        LiveField::Position(code) => positions
            .iter()
            .find(|p| p.native_code() == code)
            .map(|p| anchor.base + u64::from(p.offset()))
            .ok_or_else(|| WriteError::UnsupportedField(code.clone())),
        LiveField::CurrentAbility => Ok(anchor.base + PLAYER_CA_OFF),
        LiveField::PotentialAbility => Ok(anchor.base + PLAYER_PA_OFF),
        LiveField::Hidden(h) => Ok(anchor.base + FM26_HIDDEN_OFFSETS[h.offset_index()]),
        LiveField::Personality(p) => {
            Ok(anchor.person + PERSON_PERSONALITY_OFF + u64::from(p.block_index()))
        }
        LiveField::Reputation(ReputationField::Home) => Ok(anchor.base + PLAYER_HOME_REP_OFF),
        LiveField::Reputation(ReputationField::Current) => Ok(anchor.base + PLAYER_CURR_REP_OFF),
        LiveField::Reputation(ReputationField::World) => Ok(anchor.base + PLAYER_WORLD_REP_OFF),
        LiveField::HeightCm => Ok(anchor.base + PLAYER_HEIGHT_OFF),
        LiveField::IntCaps => Ok(anchor.person + PERSON_INT_CAPS_OFF),
        LiveField::IntGoals => Ok(anchor.person + PERSON_INT_GOALS_OFF),
        LiveField::Condition => Ok(anchor.base + PLAYER_CONDITION_OFF),
        LiveField::MatchSharpness => Ok(anchor.base + PLAYER_SHARPNESS_OFF),
        LiveField::Jadedness => Ok(anchor.base + PLAYER_JADEDNESS_OFF),
        LiveField::Morale => Ok(anchor.base + PLAYER_MORALE_OFF),
        LiveField::MarketValue => Ok(anchor.base + PLAYER_MARKET_VALUE_OFF),
        LiveField::AskingPrice => Ok(anchor.base + PLAYER_ASKING_PRICE_OFF),
        LiveField::WeeklyWage => Ok(contract_ptr()? + CONTRACT_WAGE_OFF),
        LiveField::ContractExpiryDate => Ok(contract_ptr()? + CONTRACT_EXPIRY_DATE_OFF),
        LiveField::PreferredMovesLow => Ok(anchor.person + PERSON_PPM_OFF),
        LiveField::PreferredMovesHigh => Ok(anchor.person + PERSON_PPM_OFF + 4),
        LiveField::BirthDate => Ok(anchor.person + PERSON_DOB_OFF),
        LiveField::PrimaryInjuryMinDays | LiveField::PrimaryInjuryExtraDays => {
            let inj_box = read_u64_direct(process, anchor.base + PLAYER_INJURY_BOX_OFF)
                .and_then(valid_ptr64)
                .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone()))?;
            let mut bounds = [0u8; 16];
            if !read_remote_64(process, inj_box, &mut bounds) {
                return Err(WriteError::MemoryRegionInvalid(field.clone()));
            }
            let beg = valid_ptr64(u64::from_le_bytes(
                bounds[0..8].try_into().unwrap_or([0; 8]),
            ))
            .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone()))?;
            let end = valid_ptr64(u64::from_le_bytes(
                bounds[8..16].try_into().unwrap_or([0; 8]),
            ))
            .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone()))?;
            if end <= beg || !(end - beg).is_multiple_of(8) || (end - beg) > 64 {
                return Err(WriteError::MemoryRegionInvalid(field.clone()));
            }
            let inj_ptr = read_u64_direct(process, beg)
                .and_then(valid_ptr64)
                .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone()))?;
            Ok(inj_ptr
                + if matches!(field, LiveField::PrimaryInjuryMinDays) {
                    INJURY_DAYS_MIN_OFF
                } else {
                    INJURY_DAYS_EXTRA_OFF
                })
        }
        other => Err(WriteError::UnsupportedField(other.to_string())),
    }
}

pub(super) fn read_decoded_player_field_64(
    process: &OwnedHandle,
    field: &LiveField,
    addr: u64,
) -> Option<(i32, RawFieldBytes)> {
    match field {
        LiveField::Attribute(_) | LiveField::Hidden(_) => {
            let mut b = [0u8; 1];
            read_remote_64(process, addr, &mut b).then_some(())?;
            Some((i32::from(scale5_display(b[0])?), RawFieldBytes::U8(b[0])))
        }
        LiveField::Position(_) | LiveField::Personality(_) | LiveField::Morale => {
            let mut b = [0u8; 1];
            read_remote_64(process, addr, &mut b).then_some(())?;
            Some((i32::from(b[0]), RawFieldBytes::U8(b[0])))
        }
        LiveField::IntCaps | LiveField::IntGoals => {
            let mut b = [0u8; 2];
            read_remote_64(process, addr, &mut b).then_some(())?;
            Some((
                i32::from(u16::from_le_bytes(b).min(255)),
                RawFieldBytes::U16(b),
            ))
        }
        LiveField::CurrentAbility
        | LiveField::PotentialAbility
        | LiveField::Reputation(_)
        | LiveField::HeightCm
        | LiveField::Condition
        | LiveField::MatchSharpness
        | LiveField::Jadedness
        | LiveField::PrimaryInjuryMinDays
        | LiveField::PrimaryInjuryExtraDays => {
            let mut b = [0u8; 2];
            read_remote_64(process, addr, &mut b).then_some(())?;
            Some((i32::from(i16::from_le_bytes(b)), RawFieldBytes::U16(b)))
        }
        LiveField::MarketValue
        | LiveField::AskingPrice
        | LiveField::WeeklyWage
        | LiveField::PreferredMovesLow
        | LiveField::PreferredMovesHigh => {
            let mut b = [0u8; 4];
            read_remote_64(process, addr, &mut b).then_some(())?;
            Some((i32::from_le_bytes(b), RawFieldBytes::U32(b)))
        }
        LiveField::ContractExpiryDate | LiveField::BirthDate => {
            let mut b = [0u8; 4];
            read_remote_64(process, addr, &mut b).then_some(())?;
            let date = decode_fm26_date(b)?;
            Some((date_to_yyyymmdd(date), RawFieldBytes::U32(b)))
        }
        _ => None,
    }
}

pub(super) fn encode_player_field_64(
    field: &LiveField,
    val: i32,
) -> Result<RawFieldBytes, WriteError> {
    let invalid = || WriteError::OutOfRange {
        field: field.clone(),
        value: val,
    };
    match field {
        LiveField::Attribute(_) | LiveField::Hidden(_) => {
            let raw =
                u8::try_from(val.checked_mul(5).ok_or_else(invalid)?).map_err(|_| invalid())?;
            Ok(RawFieldBytes::U8(raw))
        }
        LiveField::Position(_) | LiveField::Personality(_) | LiveField::Morale => {
            let raw = u8::try_from(val).map_err(|_| invalid())?;
            Ok(RawFieldBytes::U8(raw))
        }
        LiveField::IntCaps | LiveField::IntGoals => {
            let raw = u16::try_from(val).map_err(|_| invalid())?;
            Ok(RawFieldBytes::U16(raw.to_le_bytes()))
        }
        LiveField::CurrentAbility
        | LiveField::PotentialAbility
        | LiveField::Reputation(_)
        | LiveField::HeightCm
        | LiveField::Condition
        | LiveField::MatchSharpness
        | LiveField::Jadedness
        | LiveField::PrimaryInjuryMinDays
        | LiveField::PrimaryInjuryExtraDays => {
            let raw = i16::try_from(val).map_err(|_| invalid())?;
            Ok(RawFieldBytes::U16(raw.to_le_bytes()))
        }
        LiveField::MarketValue
        | LiveField::AskingPrice
        | LiveField::WeeklyWage
        | LiveField::PreferredMovesLow
        | LiveField::PreferredMovesHigh => Ok(RawFieldBytes::U32(val.to_le_bytes())),
        LiveField::ContractExpiryDate | LiveField::BirthDate => {
            let enc = encode_fm26_date(val).ok_or_else(invalid)?;
            Ok(RawFieldBytes::U32(enc))
        }
        _ => Err(WriteError::UnsupportedField(field.to_string())),
    }
}

pub(crate) fn apply_patches(
    observation: &Observation,
    confirmed: &ConfirmedPatchSet,
    cancel: &AtomicBool,
) -> Result<ApplyReport, WriteError> {
    if observation.build() != SUPPORTED_FM26_BUILD {
        return Err(WriteError::UnsupportedBuild);
    }
    if observation.roster().mode() != ObservationMode::EditorPreview {
        return Err(WriteError::ReadOnlyMode);
    }
    if observation.ticket().generation() != confirmed.generation() || observation.ticket().expired()
    {
        return Err(WriteError::SessionInvalid(LiveError::ChangingDate));
    }
    let anchors = observation
        .fm26_anchors
        .as_ref()
        .ok_or(WriteError::UnsupportedTarget)?;
    let anchor = anchors
        .players
        .binary_search_by_key(&confirmed.uid().get(), |a| a.uid)
        .ok()
        .map(|i| anchors.players[i])
        .ok_or(WriteError::UnsupportedTarget)?;
    let gp_base = observation
        .ticket()
        .fm26_incarnation
        .as_ref()
        .map(|i| i.game_plugin_base)
        .ok_or(WriteError::UnsupportedBuild)?;

    let process =
        open_with_rights(observation.pid(), WRITE_RIGHTS).map_err(WriteError::SessionInvalid)?;
    let verify_state = || -> Result<(), WriteError> {
        let date = check_bound_observation(&process, observation.ticket(), cancel).map_err(
            |e| match e {
                LiveError::Cancelled => WriteError::Cancelled,
                other => WriteError::SessionInvalid(other),
            },
        )?;
        if date != observation.ticket().date() {
            return Err(WriteError::SessionInvalid(LiveError::ChangingDate));
        }
        if !verify_player_anchor_64(&process, &anchor) {
            return Err(WriteError::UnsupportedTarget);
        }
        Ok(())
    };
    verify_state()?;

    let mut plan = Vec::with_capacity(confirmed.patches().len());
    for patch in confirmed.patches() {
        let addr = resolve_player_field_64(
            &process,
            &anchor,
            gp_base,
            observation.roster().attribute_definitions(),
            observation.roster().position_definitions(),
            patch.field(),
        )?;
        let (observed, before_raw) = read_decoded_player_field_64(&process, patch.field(), addr)
            .ok_or_else(|| WriteError::MemoryRegionInvalid(patch.field().clone()))?;
        if observed != patch.expected_old() {
            return Err(WriteError::StaleValue {
                field: patch.field().clone(),
                expected: patch.expected_old(),
                observed,
            });
        }
        let target_raw = encode_player_field_64(patch.field(), patch.proposed_new())?;
        plan.push((patch, addr, before_raw, target_raw));
    }

    let mut applied = Vec::with_capacity(plan.len());
    let mut failure = None;
    for (patch, addr, before_raw, target_raw) in plan {
        let slice = target_raw.as_slice();
        match write_remote_64_checked(&process, addr, slice) {
            Ok(written) if written == slice.len() => {}
            Ok(written) => {
                failure = Some(WriteError::WriteFailed {
                    field: patch.field().clone(),
                    expected_bytes: slice.len(),
                    written_bytes: written,
                });
                break;
            }
            Err(None) => {
                failure = Some(WriteError::MemoryRegionInvalid(patch.field().clone()));
                break;
            }
            Err(Some(written)) => {
                failure = Some(WriteError::WriteFailed {
                    field: patch.field().clone(),
                    expected_bytes: slice.len(),
                    written_bytes: written,
                });
                break;
            }
        }
        match read_decoded_player_field_64(&process, patch.field(), addr) {
            Some((observed, _)) if observed == patch.proposed_new() => {
                applied.push(AppliedField::new(
                    patch.field().clone(),
                    patch.expected_old(),
                    patch.proposed_new(),
                    before_raw,
                    target_raw,
                ));
            }
            other => {
                failure = Some(WriteError::ReadbackMismatch {
                    field: patch.field().clone(),
                    expected: patch.proposed_new(),
                    observed: other.map(|(v, _)| v),
                });
                break;
            }
        }
    }
    if failure.is_none()
        && let Err(e) = verify_state()
    {
        failure = Some(e);
    }
    Ok(ApplyReport::new(
        confirmed.uid(),
        confirmed.generation(),
        applied,
        failure,
    ))
}

pub(crate) fn compensate_patches(
    observation: &Observation,
    receipt: &CompensationReceipt,
    cancel: &AtomicBool,
) -> Result<ApplyReport, WriteError> {
    if observation.build() != SUPPORTED_FM26_BUILD {
        return Err(WriteError::UnsupportedBuild);
    }
    if observation.roster().mode() != ObservationMode::EditorPreview {
        return Err(WriteError::ReadOnlyMode);
    }
    if observation.ticket().generation() != receipt.generation() || observation.ticket().expired() {
        return Err(WriteError::SessionInvalid(LiveError::ChangingDate));
    }
    let anchors = observation
        .fm26_anchors
        .as_ref()
        .ok_or(WriteError::UnsupportedTarget)?;
    let anchor = anchors
        .players
        .binary_search_by_key(&receipt.uid().get(), |a| a.uid)
        .ok()
        .map(|i| anchors.players[i])
        .ok_or(WriteError::UnsupportedTarget)?;
    let gp_base = observation
        .ticket()
        .fm26_incarnation
        .as_ref()
        .map(|i| i.game_plugin_base)
        .ok_or(WriteError::UnsupportedBuild)?;

    let process =
        open_with_rights(observation.pid(), WRITE_RIGHTS).map_err(WriteError::SessionInvalid)?;
    let verify_state = || -> Result<(), WriteError> {
        let date = check_bound_observation(&process, observation.ticket(), cancel).map_err(
            |e| match e {
                LiveError::Cancelled => WriteError::Cancelled,
                other => WriteError::SessionInvalid(other),
            },
        )?;
        if date != observation.ticket().date() {
            return Err(WriteError::SessionInvalid(LiveError::ChangingDate));
        }
        if !verify_player_anchor_64(&process, &anchor) {
            return Err(WriteError::UnsupportedTarget);
        }
        Ok(())
    };
    verify_state()?;

    let mut plan = Vec::with_capacity(receipt.fields().len());
    for entry in receipt.fields().iter().rev() {
        let addr = resolve_player_field_64(
            &process,
            &anchor,
            gp_base,
            observation.roster().attribute_definitions(),
            observation.roster().position_definitions(),
            entry.field(),
        )?;
        let (observed, current_raw) =
            read_decoded_player_field_64(&process, entry.field(), addr)
                .ok_or_else(|| WriteError::MemoryRegionInvalid(entry.field().clone()))?;
        if current_raw != entry.after_raw() {
            return Err(WriteError::StaleValue {
                field: entry.field().clone(),
                expected: entry.after_display(),
                observed,
            });
        }
        plan.push((entry, addr));
    }

    let mut restored = Vec::with_capacity(plan.len());
    let mut failure = None;
    for (entry, addr) in plan {
        let before_raw = entry.before_raw();
        let slice = before_raw.as_slice();
        match write_remote_64_checked(&process, addr, slice) {
            Ok(w) if w == slice.len() => {}
            Ok(w) => {
                failure = Some(WriteError::WriteFailed {
                    field: entry.field().clone(),
                    expected_bytes: slice.len(),
                    written_bytes: w,
                });
                break;
            }
            Err(None) => {
                failure = Some(WriteError::MemoryRegionInvalid(entry.field().clone()));
                break;
            }
            Err(Some(w)) => {
                failure = Some(WriteError::WriteFailed {
                    field: entry.field().clone(),
                    expected_bytes: slice.len(),
                    written_bytes: w,
                });
                break;
            }
        }
        match read_decoded_player_field_64(&process, entry.field(), addr) {
            Some((_, raw_after)) if raw_after == entry.before_raw() => {
                restored.push(AppliedField::new(
                    entry.field().clone(),
                    entry.after_display(),
                    entry.before_display(),
                    entry.after_raw(),
                    entry.before_raw(),
                ));
            }
            other => {
                failure = Some(WriteError::ReadbackMismatch {
                    field: entry.field().clone(),
                    expected: entry.before_display(),
                    observed: other.map(|(v, _)| v),
                });
                break;
            }
        }
    }
    if failure.is_none()
        && let Err(e) = verify_state()
    {
        failure = Some(e);
    }
    Ok(ApplyReport::new(
        receipt.uid(),
        receipt.generation(),
        restored,
        failure,
    ))
}

#[derive(Clone, Copy)]
enum Fm26EntityAnchor {
    Club(Fm26ClubAnchor),
    Staff(Fm26StaffAnchor),
    Stadium(Fm26StadiumAnchor),
}

fn verify_entity_anchor_64(process: &OwnedHandle, anchor: Fm26EntityAnchor) -> bool {
    let (addr, expected_vt, expected_uid) = match anchor {
        Fm26EntityAnchor::Club(c) => (c.club_ptr, c.club_vt, c.uid),
        Fm26EntityAnchor::Staff(s) => (s.person, s.person_vt, s.uid),
        Fm26EntityAnchor::Stadium(st) => (st.stadium_ptr, st.stadium_vt, st.uid),
    };
    let mut hdr = [0u8; 16];
    read_remote_64(process, addr, &mut hdr)
        && u64::from_le_bytes([
            hdr[0], hdr[1], hdr[2], hdr[3], hdr[4], hdr[5], hdr[6], hdr[7],
        ]) == expected_vt
        && u32::from_le_bytes([hdr[12], hdr[13], hdr[14], hdr[15]]) == expected_uid
}

fn resolve_entity_field_64(
    process: &OwnedHandle,
    anchor: Fm26EntityAnchor,
    gp_base: u64,
    field: EntityField,
) -> Result<u64, EntityWriteError> {
    let prof = fm26_profile().map_err(|_| EntityWriteError::UnsupportedBuild)?;
    match (anchor, field) {
        (Fm26EntityAnchor::Club(c), EntityField::Club(cf)) => match cf {
            ClubField::Reputation => Ok(c.club_ptr + CLUB_REP_OFF),
            ClubField::BalanceGbp => valid_ptr64(c.finance_ptr)
                .map(|fp| fp + FIN_BALANCE_OFF)
                .ok_or(EntityWriteError::MemoryRegionInvalid(field)),
            ClubField::SeasonTransferBudget => valid_ptr64(c.finance_ptr)
                .map(|fp| fp + FIN_SEASON_TRANSFER_OFF)
                .ok_or(EntityWriteError::MemoryRegionInvalid(field)),
            ClubField::RemainingTransferBudget => valid_ptr64(c.finance_ptr)
                .map(|fp| fp + FIN_REMAINING_TRANSFER_OFF)
                .ok_or(EntityWriteError::MemoryRegionInvalid(field)),
            ClubField::WeeklyWageBudget => valid_ptr64(c.finance_ptr)
                .map(|fp| fp + FIN_ANNUAL_WAGE_OFF)
                .ok_or(EntityWriteError::MemoryRegionInvalid(field)),
            ClubField::TransferRevenuePct => valid_ptr64(c.finance_ptr)
                .map(|fp| fp + FIN_TRANSFER_REV_PCT_OFF)
                .ok_or(EntityWriteError::MemoryRegionInvalid(field)),
            ClubField::TrainingFacilities => valid_ptr64(c.finance_ptr)
                .map(|fp| fp + FIN_TRAINING_FAC_OFF)
                .ok_or(EntityWriteError::MemoryRegionInvalid(field)),
            ClubField::YouthFacilities => valid_ptr64(c.finance_ptr)
                .map(|fp| fp + FIN_YOUTH_FAC_OFF)
                .ok_or(EntityWriteError::MemoryRegionInvalid(field)),
            ClubField::YouthRecruitment => valid_ptr64(c.finance_ptr)
                .map(|fp| fp + FIN_YOUTH_RECRUIT_OFF)
                .ok_or(EntityWriteError::MemoryRegionInvalid(field)),
            _ => Err(EntityWriteError::MemoryRegionInvalid(field)),
        },
        (Fm26EntityAnchor::Staff(s), EntityField::Staff(sf)) => match sf {
            StaffField::HomeReputation => Ok(s.staff_base + STAFF_HOME_REP_OFF),
            StaffField::CurrentReputation => Ok(s.staff_base + STAFF_CURR_REP_OFF),
            StaffField::WorldReputation => Ok(s.staff_base + STAFF_WORLD_REP_OFF),
            StaffField::CurrentAbility => Ok(s.staff_base + STAFF_CA_OFF),
            StaffField::PotentialAbility => Ok(s.staff_base + STAFF_PA_OFF),
            StaffField::Adaptability => Ok(s.staff_base + 0x12),
            StaffField::LevelOfDiscipline => Ok(s.staff_base + 0x14),
            StaffField::WorkingWithYoungsters => Ok(s.staff_base + 0x1C),
            StaffField::Determination => Ok(s.staff_base + 0x1D),
            StaffField::PlayerCoaching => Ok(s.staff_base + 0x2A),
            StaffField::Goalkeepers => Ok(s.staff_base + 0x2B),
            StaffField::JudgingPlayerAbility => Ok(s.staff_base + 0x2C),
            StaffField::JudgingPlayerPotential => Ok(s.staff_base + 0x2D),
            StaffField::ManManagement => Ok(s.staff_base + 0x2E),
            StaffField::Motivating => Ok(s.staff_base + 0x2F),
            StaffField::Physiotherapy => Ok(s.staff_base + 0x30),
            StaffField::TacticalKnowledge => Ok(s.staff_base + 0x31),
            StaffField::Attacking => Ok(s.staff_base + 0x32),
            StaffField::Defending => Ok(s.staff_base + 0x33),
            StaffField::Fitness => Ok(s.staff_base + 0x34),
            StaffField::Mental => Ok(s.staff_base + 0x35),
            StaffField::Technical => Ok(s.staff_base + 0x36),
            StaffField::Tactical => Ok(s.staff_base + 0x37),
            StaffField::Personality(p) => {
                Ok(s.person + PERSON_PERSONALITY_OFF + u64::from(p.block_index()))
            }
            StaffField::ContractWeeklyWage | StaffField::ContractExpiryDate => {
                let cp = read_u64_direct(process, s.person + PERSON_CONTRACT_OFF)
                    .and_then(valid_ptr64)
                    .ok_or(EntityWriteError::MemoryRegionInvalid(field))?;
                let vt = read_u64_direct(process, cp)
                    .ok_or(EntityWriteError::MemoryRegionInvalid(field))?;
                if vt != gp_base.wrapping_add(u64::from(prof.vtables.full_contract_rva)) {
                    return Err(EntityWriteError::MemoryRegionInvalid(field));
                }
                Ok(cp
                    + if matches!(sf, StaffField::ContractWeeklyWage) {
                        CONTRACT_WAGE_OFF
                    } else {
                        CONTRACT_EXPIRY_DATE_OFF
                    })
            }
            _ => Err(EntityWriteError::MemoryRegionInvalid(field)),
        },
        (Fm26EntityAnchor::Stadium(st), EntityField::Stadium(stf)) => match stf {
            StadiumField::Capacity => Ok(st.stadium_ptr + STAD_CAPACITY_OFF),
            StadiumField::SeatingCapacity => Ok(st.stadium_ptr + STAD_SEATING_OFF),
            StadiumField::ExpansionCapacity => Ok(st.stadium_ptr + STAD_EXPANSION_OFF),
            StadiumField::PitchCondition => Ok(st.stadium_ptr + STAD_CONDITION_OFF),
            _ => Err(EntityWriteError::MemoryRegionInvalid(field)),
        },
        _ => Err(EntityWriteError::UnsupportedTarget),
    }
}

fn read_decoded_entity_field_64(
    process: &OwnedHandle,
    field: EntityField,
    addr: u64,
) -> Option<(i32, RawFieldBytes)> {
    match field {
        EntityField::Club(
            ClubField::BalanceGbp
            | ClubField::SeasonTransferBudget
            | ClubField::RemainingTransferBudget
            | ClubField::TransferRevenuePct,
        )
        | EntityField::Staff(StaffField::ContractWeeklyWage)
        | EntityField::Stadium(
            StadiumField::Capacity
            | StadiumField::SeatingCapacity
            | StadiumField::ExpansionCapacity,
        ) => {
            let mut b = [0u8; 4];
            read_remote_64(process, addr, &mut b).then_some(())?;
            Some((i32::from_le_bytes(b), RawFieldBytes::U32(b)))
        }
        EntityField::Club(ClubField::WeeklyWageBudget) => {
            let mut b = [0u8; 4];
            read_remote_64(process, addr, &mut b).then_some(())?;
            Some((i32::from_le_bytes(b) / 52, RawFieldBytes::U32(b)))
        }
        EntityField::Club(ClubField::Reputation)
        | EntityField::Staff(
            StaffField::CurrentAbility
            | StaffField::PotentialAbility
            | StaffField::HomeReputation
            | StaffField::CurrentReputation
            | StaffField::WorldReputation,
        )
        | EntityField::Stadium(StadiumField::PitchCondition) => {
            let mut b = [0u8; 2];
            read_remote_64(process, addr, &mut b).then_some(())?;
            Some((i32::from(i16::from_le_bytes(b)), RawFieldBytes::U16(b)))
        }
        EntityField::Club(
            ClubField::TrainingFacilities
            | ClubField::YouthFacilities
            | ClubField::YouthRecruitment,
        ) => {
            let mut b = [0u8; 1];
            read_remote_64(process, addr, &mut b).then_some(())?;
            Some((i32::from(b[0]), RawFieldBytes::U8(b[0])))
        }
        EntityField::Staff(
            StaffField::LevelOfDiscipline
            | StaffField::WorkingWithYoungsters
            | StaffField::Personality(_),
        ) => {
            let mut b = [0u8; 1];
            read_remote_64(process, addr, &mut b).then_some(())?;
            Some((i32::from(b[0].max(1)), RawFieldBytes::U8(b[0])))
        }
        EntityField::Staff(StaffField::ContractExpiryDate) => {
            let mut b = [0u8; 4];
            read_remote_64(process, addr, &mut b).then_some(())?;
            let date = decode_fm26_date(b)?;
            Some((date_to_yyyymmdd(date), RawFieldBytes::U32(b)))
        }
        EntityField::Staff(_) => {
            let mut b = [0u8; 1];
            read_remote_64(process, addr, &mut b).then_some(())?;
            Some((i32::from(scale5_display(b[0])?), RawFieldBytes::U8(b[0])))
        }
        _ => None,
    }
}

fn encode_entity_field_64(
    field: EntityField,
    value: i32,
) -> Result<RawFieldBytes, EntityWriteError> {
    let bad = || EntityWriteError::OutOfRange { field, value };
    match field {
        EntityField::Club(
            ClubField::BalanceGbp
            | ClubField::SeasonTransferBudget
            | ClubField::RemainingTransferBudget
            | ClubField::TransferRevenuePct,
        )
        | EntityField::Staff(StaffField::ContractWeeklyWage)
        | EntityField::Stadium(
            StadiumField::Capacity
            | StadiumField::SeatingCapacity
            | StadiumField::ExpansionCapacity,
        ) => Ok(RawFieldBytes::U32(value.to_le_bytes())),
        EntityField::Club(ClubField::WeeklyWageBudget) => {
            let annual = value.checked_mul(52).ok_or_else(bad)?;
            Ok(RawFieldBytes::U32(annual.to_le_bytes()))
        }
        EntityField::Club(ClubField::Reputation)
        | EntityField::Staff(
            StaffField::CurrentAbility
            | StaffField::PotentialAbility
            | StaffField::HomeReputation
            | StaffField::CurrentReputation
            | StaffField::WorldReputation,
        )
        | EntityField::Stadium(StadiumField::PitchCondition) => {
            let raw = i16::try_from(value).map_err(|_| bad())?;
            Ok(RawFieldBytes::U16(raw.to_le_bytes()))
        }
        EntityField::Club(
            ClubField::TrainingFacilities
            | ClubField::YouthFacilities
            | ClubField::YouthRecruitment,
        )
        | EntityField::Staff(
            StaffField::LevelOfDiscipline
            | StaffField::WorkingWithYoungsters
            | StaffField::Personality(_),
        ) => {
            let raw = u8::try_from(value).map_err(|_| bad())?;
            Ok(RawFieldBytes::U8(raw))
        }
        EntityField::Staff(StaffField::ContractExpiryDate) => {
            let enc = encode_fm26_date(value).ok_or_else(bad)?;
            Ok(RawFieldBytes::U32(enc))
        }
        EntityField::Staff(_) => {
            let raw = u8::try_from(value.checked_mul(5).ok_or_else(bad)?).map_err(|_| bad())?;
            Ok(RawFieldBytes::U8(raw))
        }
        _ => Err(EntityWriteError::MemoryRegionInvalid(field)),
    }
}

fn resolve_entity_anchor_for_target(
    observation: &Observation,
    target: EntityTarget,
) -> Result<Fm26EntityAnchor, EntityWriteError> {
    let anchors = observation
        .fm26_anchors
        .as_ref()
        .ok_or(EntityWriteError::UnsupportedTarget)?;
    match target {
        EntityTarget::Club(uid) => anchors
            .clubs
            .get(&uid.get())
            .copied()
            .map(Fm26EntityAnchor::Club)
            .ok_or(EntityWriteError::UnsupportedTarget),
        EntityTarget::Staff(uid) => anchors
            .staff
            .get(&uid.get())
            .copied()
            .map(Fm26EntityAnchor::Staff)
            .ok_or(EntityWriteError::UnsupportedTarget),
        EntityTarget::Stadium(uid) => anchors
            .stadiums
            .get(&uid.get())
            .copied()
            .map(Fm26EntityAnchor::Stadium)
            .ok_or(EntityWriteError::UnsupportedTarget),
        _ => Err(EntityWriteError::UnsupportedTarget),
    }
}

pub(crate) fn apply_entity_patches(
    observation: &Observation,
    batch: &EntityPatchBatch,
    cancel: &AtomicBool,
) -> Result<EntityApplyReport, EntityWriteError> {
    if observation.build() != SUPPORTED_FM26_BUILD {
        return Err(EntityWriteError::UnsupportedBuild);
    }
    if observation.roster().mode() != ObservationMode::EditorPreview {
        return Err(EntityWriteError::ReadOnlyMode);
    }
    if observation.ticket().generation() != batch.generation() || observation.ticket().expired() {
        return Err(EntityWriteError::SessionInvalid(LiveError::ChangingDate));
    }
    let anchor = resolve_entity_anchor_for_target(observation, batch.target())?;
    let gp_base = observation
        .ticket()
        .fm26_incarnation
        .as_ref()
        .map(|i| i.game_plugin_base)
        .ok_or(EntityWriteError::UnsupportedBuild)?;

    let process = open_with_rights(observation.pid(), WRITE_RIGHTS)
        .map_err(EntityWriteError::SessionInvalid)?;
    let verify_state = || -> Result<(), EntityWriteError> {
        let date = check_bound_observation(&process, observation.ticket(), cancel).map_err(
            |e| match e {
                LiveError::Cancelled => EntityWriteError::Cancelled,
                other => EntityWriteError::SessionInvalid(other),
            },
        )?;
        if date != observation.ticket().date() {
            return Err(EntityWriteError::SessionInvalid(LiveError::ChangingDate));
        }
        if !verify_entity_anchor_64(&process, anchor) {
            return Err(EntityWriteError::UnsupportedTarget);
        }
        Ok(())
    };
    verify_state()?;

    let mut plan = Vec::with_capacity(batch.patches().len());
    for patch in batch.patches() {
        let field = patch.field();
        let addr = resolve_entity_field_64(&process, anchor, gp_base, field)?;
        let (observed, before_raw) = read_decoded_entity_field_64(&process, field, addr)
            .ok_or(EntityWriteError::MemoryRegionInvalid(field))?;
        if observed != patch.expected_old() {
            return Err(EntityWriteError::StaleValue {
                field,
                expected: patch.expected_old(),
                observed,
            });
        }
        let target_raw = encode_entity_field_64(field, patch.proposed_new())?;
        plan.push((patch, addr, before_raw, target_raw));
    }

    let mut applied = Vec::with_capacity(plan.len());
    for (patch, addr, before_raw, target_raw) in plan {
        let field = patch.field();
        let slice = target_raw.as_slice();
        match write_remote_64_checked(&process, addr, slice) {
            Ok(w) if w == slice.len() => {}
            Ok(w) => {
                return Err(EntityWriteError::WriteFailed {
                    field,
                    expected_bytes: slice.len(),
                    written_bytes: w,
                });
            }
            Err(None) => return Err(EntityWriteError::MemoryRegionInvalid(field)),
            Err(Some(w)) => {
                return Err(EntityWriteError::WriteFailed {
                    field,
                    expected_bytes: slice.len(),
                    written_bytes: w,
                });
            }
        }
        match read_decoded_entity_field_64(&process, field, addr) {
            Some((observed, _)) if observed == patch.proposed_new() => {
                applied.push(AppliedEntityField {
                    field,
                    old_decoded: patch.expected_old(),
                    new_decoded: patch.proposed_new(),
                    old_raw: before_raw,
                    new_raw: target_raw,
                });
            }
            other => {
                return Err(EntityWriteError::ReadbackMismatch {
                    field,
                    expected: patch.proposed_new(),
                    readback: other.map_or(i32::MIN, |(v, _)| v),
                });
            }
        }
    }
    verify_state()?;
    let fields_applied = applied.len();
    Ok(EntityApplyReport {
        target: batch.target(),
        fields_applied,
        receipt: EntityCompensationReceipt {
            generation: batch.generation(),
            target: batch.target(),
            applied,
        },
    })
}

pub(crate) fn compensate_entity_patches(
    observation: &Observation,
    receipt: &EntityCompensationReceipt,
    cancel: &AtomicBool,
) -> Result<EntityApplyReport, EntityWriteError> {
    if observation.build() != SUPPORTED_FM26_BUILD {
        return Err(EntityWriteError::UnsupportedBuild);
    }
    if observation.roster().mode() != ObservationMode::EditorPreview {
        return Err(EntityWriteError::ReadOnlyMode);
    }
    if observation.ticket().generation() != receipt.generation() || observation.ticket().expired() {
        return Err(EntityWriteError::SessionInvalid(LiveError::ChangingDate));
    }
    let anchor = resolve_entity_anchor_for_target(observation, receipt.target())?;
    let gp_base = observation
        .ticket()
        .fm26_incarnation
        .as_ref()
        .map(|i| i.game_plugin_base)
        .ok_or(EntityWriteError::UnsupportedBuild)?;

    let process = open_with_rights(observation.pid(), WRITE_RIGHTS)
        .map_err(EntityWriteError::SessionInvalid)?;
    let verify_state = || -> Result<(), EntityWriteError> {
        let date = check_bound_observation(&process, observation.ticket(), cancel).map_err(
            |e| match e {
                LiveError::Cancelled => EntityWriteError::Cancelled,
                other => EntityWriteError::SessionInvalid(other),
            },
        )?;
        if date != observation.ticket().date() {
            return Err(EntityWriteError::SessionInvalid(LiveError::ChangingDate));
        }
        if !verify_entity_anchor_64(&process, anchor) {
            return Err(EntityWriteError::UnsupportedTarget);
        }
        Ok(())
    };
    verify_state()?;

    let mut plan = Vec::with_capacity(receipt.applied.len());
    for entry in receipt.applied.iter().rev() {
        let addr = resolve_entity_field_64(&process, anchor, gp_base, entry.field)?;
        let (observed, current_raw) = read_decoded_entity_field_64(&process, entry.field, addr)
            .ok_or(EntityWriteError::MemoryRegionInvalid(entry.field))?;
        if current_raw != entry.new_raw {
            return Err(EntityWriteError::StaleValue {
                field: entry.field,
                expected: entry.new_decoded,
                observed,
            });
        }
        plan.push((entry, addr));
    }

    let mut restored = Vec::with_capacity(plan.len());
    for (entry, addr) in plan {
        let slice = entry.old_raw.as_slice();
        match write_remote_64_checked(&process, addr, slice) {
            Ok(w) if w == slice.len() => {}
            Ok(w) => {
                return Err(EntityWriteError::WriteFailed {
                    field: entry.field,
                    expected_bytes: slice.len(),
                    written_bytes: w,
                });
            }
            Err(None) => return Err(EntityWriteError::MemoryRegionInvalid(entry.field)),
            Err(Some(w)) => {
                return Err(EntityWriteError::WriteFailed {
                    field: entry.field,
                    expected_bytes: slice.len(),
                    written_bytes: w,
                });
            }
        }
        match read_decoded_entity_field_64(&process, entry.field, addr) {
            Some((_, raw_after)) if raw_after == entry.old_raw => {
                restored.push(AppliedEntityField {
                    field: entry.field,
                    old_decoded: entry.new_decoded,
                    new_decoded: entry.old_decoded,
                    old_raw: entry.new_raw,
                    new_raw: entry.old_raw,
                });
            }
            other => {
                return Err(EntityWriteError::ReadbackMismatch {
                    field: entry.field,
                    expected: entry.old_decoded,
                    readback: other.map_or(i32::MIN, |(v, _)| v),
                });
            }
        }
    }
    verify_state()?;
    let fields_applied = restored.len();
    Ok(EntityApplyReport {
        target: receipt.target(),
        fields_applied,
        receipt: EntityCompensationReceipt {
            generation: receipt.generation(),
            target: receipt.target(),
            applied: restored,
        },
    })
}
