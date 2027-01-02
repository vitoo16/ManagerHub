//! Exact-build FM2013 root incarnation, live simulation date, career marker, and object anchor guards.

use crate::{LiveError, players};
use chrono::NaiveDate;
use std::num::NonZeroU32;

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

#[cfg(any(windows, test))]
pub(crate) fn stable_career_marker(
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
pub(crate) fn require_same_career(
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
fn sufficient_anchor_matches(matched: usize, total: usize) -> bool {
    total > 0
        && if total >= 4 {
            matched * 4 >= total * 3
        } else {
            matched == total
        }
}

#[cfg(any(windows, test))]
pub(crate) fn require_refresh_continuity(
    prior: &IncarnationSnapshot,
    roots: &RootIncarnation,
    locations: &[ObjectAnchor],
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
) -> Result<(), LiveError> {
    // A retired object can remain readable or be pruned across multi-month Vacation.
    // Require exact identity match on at least 75% of sampled anchors (100% when < 4)
    // while roots and career marker still require 100% exact match.
    let matched = prior
        .anchors
        .iter()
        .filter(|anchor| {
            locations
                .binary_search_by_key(&anchor.uid, |entry| entry.uid)
                .ok()
                .is_some_and(|index| locations[index] == **anchor)
        })
        .count();
    if !sufficient_anchor_matches(matched, prior.anchors.len()) {
        return Err(LiveError::CareerChanged);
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
    let matched = expected
        .anchors
        .iter()
        .filter(|anchor| verify_object_anchor(read, anchor))
        .count();
    if !sufficient_anchor_matches(matched, expected.anchors.len()) {
        return Err(LiveError::CareerChanged);
    }
    Ok(())
}

#[cfg(any(windows, test))]
pub(crate) fn decode_date(bytes: [u8; 4]) -> Result<NaiveDate, LiveError> {
    let day = i16::from_le_bytes([bytes[0], bytes[1]]);
    let year = i16::from_le_bytes([bytes[2], bytes[3]]);
    if !(1001..3000).contains(&year) || day < 0 {
        return Err(LiveError::InvalidDate);
    }
    NaiveDate::from_yo_opt(i32::from(year), day as u32 + 1).ok_or(LiveError::InvalidDate)
}

#[cfg(any(windows, test))]
pub(crate) fn stable_date(first: [u8; 4], second: [u8; 4]) -> Result<NaiveDate, LiveError> {
    if first != second {
        return Err(LiveError::ChangingDate);
    }
    decode_date(first)
}
