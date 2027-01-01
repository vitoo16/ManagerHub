//! Vacation-safe Matchday Guard enforcer for FM2026 (`26.3.2+2329565`).
//!
//! Strictly limited to the 6 vital player fields (`Condition`, `MatchSharpness`, `Jadedness`,
//! `Morale`, `PrimaryInjuryMinDays`, `PrimaryInjuryExtraDays`). Allows enforcement while the
//! in-game date advances during **Go on Vacation** without requiring `date == ticket.date()` or
//! a full 68k-player roster reload, while preserving every memory-safety invariant:
//! - Exact supported build + `EditorPreview` mode + non-expired ticket.
//! - Same running process (`PID` + `creation_ticks`) + same career incarnation
//!   (`check_bound_observation`).
//! - Per-player live `vtable` + `UID` verification immediately before reading/writing.
//! - `VirtualQueryEx` `MEM_COMMIT | writable` check + exact byte-count write.

use super::{
    check_bound_observation,
    profile::SUPPORTED_FM26_BUILD,
    write::{
        WRITE_RIGHTS, encode_player_field_64, read_decoded_player_field_64,
        resolve_player_field_64, verify_player_anchor_64, write_remote_64_checked,
    },
};
use crate::{
    LiveError, MatchdayGuardReport, Observation, ObservationMode,
    platform::open_with_rights,
    writer::{LiveField, WriteError},
};
use std::sync::atomic::AtomicBool;

const GUARD_COND_THRESHOLD: i32 = 9_500;
const GUARD_SHARP_THRESHOLD: i32 = 9_500;
const GUARD_JADE_THRESHOLD: i32 = 50;
const GUARD_MORALE_THRESHOLD: i32 = 18;

const VITAL_TARGETS: [(LiveField, i32); 4] = [
    (LiveField::Condition, 10_000),
    (LiveField::MatchSharpness, 10_000),
    (LiveField::Jadedness, 0),
    (LiveField::Morale, 20),
];

const INJURY_FIELDS: [LiveField; 2] = [
    LiveField::PrimaryInjuryMinDays,
    LiveField::PrimaryInjuryExtraDays,
];

pub(crate) fn enforce_matchday_guard(
    observation: &Observation,
    uids: &[u32],
    strict_uids: &[u32],
    cancel: &AtomicBool,
) -> Result<MatchdayGuardReport, WriteError> {
    if uids.is_empty() {
        return Ok(MatchdayGuardReport::default());
    }
    if observation.build() != SUPPORTED_FM26_BUILD {
        return Err(WriteError::UnsupportedBuild);
    }
    if observation.roster().mode() != ObservationMode::EditorPreview {
        return Err(WriteError::ReadOnlyMode);
    }
    if observation.ticket().expired() {
        return Err(WriteError::SessionInvalid(LiveError::ChangingDate));
    }
    let anchors = observation
        .fm26_anchors
        .as_ref()
        .ok_or(WriteError::UnsupportedTarget)?;
    let gp_base = observation
        .ticket()
        .fm26_incarnation
        .as_ref()
        .map(|i| i.game_plugin_base)
        .ok_or(WriteError::UnsupportedBuild)?;

    let process =
        open_with_rights(observation.pid(), WRITE_RIGHTS).map_err(WriteError::SessionInvalid)?;
    // Verify PID + creation_ticks + career incarnation; deliberately allow date >= ticket.date()
    // so Matchday Guard keeps working across day ticks during Go on Vacation.
    let _live_date =
        check_bound_observation(&process, observation.ticket(), cancel).map_err(|e| match e {
            LiveError::Cancelled => WriteError::Cancelled,
            other => WriteError::SessionInvalid(other),
        })?;

    let attrs = observation.roster().attribute_definitions();
    let positions = observation.roster().position_definitions();
    let mut report = MatchdayGuardReport::default();

    for &uid in uids {
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            return Err(WriteError::Cancelled);
        }
        let Ok(idx) = anchors.players.binary_search_by_key(&uid, |a| a.uid) else {
            continue;
        };
        let anchor = anchors.players[idx];
        if !verify_player_anchor_64(&process, &anchor) {
            continue;
        }

        let strict = strict_uids.contains(&uid);
        let mut current = [0i32; 4];
        let mut addrs = [0u64; 4];
        let mut readable = true;
        for (i, (field, _)) in VITAL_TARGETS.iter().enumerate() {
            let Ok(addr) =
                resolve_player_field_64(&process, &anchor, gp_base, attrs, positions, field)
            else {
                readable = false;
                break;
            };
            let Some((val, _)) = read_decoded_player_field_64(&process, field, addr) else {
                readable = false;
                break;
            };
            addrs[i] = addr;
            current[i] = val;
        }

        let mut player_changed = false;
        if readable {
            let needs_heal = strict
                || current[0] < GUARD_COND_THRESHOLD
                || current[1] < GUARD_SHARP_THRESHOLD
                || current[2] > GUARD_JADE_THRESHOLD
                || current[3] < GUARD_MORALE_THRESHOLD;
            if needs_heal {
                for (i, (field, target)) in VITAL_TARGETS.iter().enumerate() {
                    if current[i] == *target {
                        continue;
                    }
                    if let Ok(raw) = encode_player_field_64(field, *target) {
                        let slice = raw.as_slice();
                        if let Ok(written) = write_remote_64_checked(&process, addrs[i], slice)
                            && written == slice.len()
                        {
                            report.fields_restored += 1;
                            player_changed = true;
                        }
                    }
                }
            }
        }

        // Also clear active injury days to 0 if the player currently has an injury record.
        for field in &INJURY_FIELDS {
            if let Ok(addr) =
                resolve_player_field_64(&process, &anchor, gp_base, attrs, positions, field)
                && let Some((days, _)) = read_decoded_player_field_64(&process, field, addr)
                && days > 0
                && let Ok(raw) = encode_player_field_64(field, 0)
            {
                let slice = raw.as_slice();
                if let Ok(written) = write_remote_64_checked(&process, addr, slice)
                    && written == slice.len()
                {
                    report.fields_restored += 1;
                    player_changed = true;
                }
            }
        }

        if player_changed {
            report.players_restored += 1;
        }
    }

    Ok(report)
}
