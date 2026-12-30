//! Low-level 64-bit read-only memory primitives, verified FM26 struct offsets, and temporary
//! 64 KiB page cache for Football Manager 26 (`26.3.2+2329565`).

use crate::{CandidateKind, LiveError};
use chrono::NaiveDate;
use std::{
    collections::{BTreeMap, HashMap},
    os::windows::io::{AsRawHandle, OwnedHandle},
};
use windows_sys::Win32::System::{
    Diagnostics::Debug::ReadProcessMemory,
    Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
        PAGE_EXECUTE_WRITECOPY, PAGE_READONLY, PAGE_READWRITE, PAGE_WRITECOPY, VirtualQueryEx,
    },
};

const PAGE_SIZE: u64 = 65_536;
const MAX_CACHED_PAGES: usize = 4_096; // 256 MiB temporary ceiling during Load Game
const MAX_TABLE_ENTRIES: usize = 250_000;

pub(crate) const PLAYER_PERSON_OFFSET: u64 = 648;
pub(crate) const DUAL_PERSON_OFFSET: u64 = 896;
pub(crate) const DUAL_NON_PLAYER_OFFSET: u64 = 648;
pub(crate) const STAFF_PERSON_OFFSET: u64 = 256;
pub(crate) const HUMAN_PERSON_OFFSET: u64 = 1_104;

// Verified FM26 PLAYING_DATA hidden attribute offsets inside ACTUAL_PLAYER (FM13 + 304).
pub(crate) const FM26_HIDDEN_OFFSETS: [u64; 5] = [392, 395, 398, 399, 400];

// Verified FM26 writable db::PERSON subobject offsets.
pub(crate) const PERSON_PERSONALITY_OFF: u64 = 0x70;
pub(crate) const PERSON_DOB_OFF: u64 = 0x88;
pub(crate) const PERSON_CONTRACT_OFF: u64 = 0xA8;
pub(crate) const PERSON_PPM_OFF: u64 = 0xC0;
pub(crate) const PERSON_INT_CAPS_OFF: u64 = 0x134;
pub(crate) const PERSON_INT_GOALS_OFF: u64 = 0x136;

// Verified FM26 writable ACTUAL_PLAYER dynamic / vitals / CA / PA offsets.
pub(crate) const PLAYER_HEIGHT_OFF: u64 = 0x22E;
pub(crate) const PLAYER_ASKING_PRICE_OFF: u64 = 0x240;
pub(crate) const PLAYER_MARKET_VALUE_OFF: u64 = 0x234;
pub(crate) const PLAYER_SHARPNESS_OFF: u64 = 0x258;
pub(crate) const PLAYER_JADEDNESS_OFF: u64 = 0x25A;
pub(crate) const PLAYER_CONDITION_OFF: u64 = 0x25C;
pub(crate) const PLAYER_HOME_REP_OFF: u64 = 0x25E;
pub(crate) const PLAYER_CURR_REP_OFF: u64 = 0x260;
pub(crate) const PLAYER_WORLD_REP_OFF: u64 = 0x262;
pub(crate) const PLAYER_CA_OFF: u64 = 0x264;
pub(crate) const PLAYER_PA_OFF: u64 = 0x266;
pub(crate) const PLAYER_MORALE_OFF: u64 = 0x26C;

// Verified FM26 writable NON_PLAYING_DATA offsets inside ACTUAL_NON_PLAYER / HUMAN_NON_PLAYER.
pub(crate) const STAFF_HOME_REP_OFF: u64 = 0xD4;
pub(crate) const STAFF_CURR_REP_OFF: u64 = 0xD6;
pub(crate) const STAFF_WORLD_REP_OFF: u64 = 0xD8;
pub(crate) const STAFF_CA_OFF: u64 = 0xDA;
pub(crate) const STAFF_PA_OFF: u64 = 0xDC;

// Verified FM26 writable FULL_CONTRACT offsets.
pub(crate) const CONTRACT_WAGE_OFF: u64 = 0x20;
pub(crate) const CONTRACT_EXPIRY_DATE_OFF: u64 = 0x48;

// Verified FM26 writable CLUB & CLUB_FINANCE offsets.
pub(crate) const CLUB_REP_OFF: u64 = 0x168;
pub(crate) const FIN_BALANCE_OFF: u64 = 0x14;
pub(crate) const FIN_SEASON_TRANSFER_OFF: u64 = 0x7CC;
pub(crate) const FIN_REMAINING_TRANSFER_OFF: u64 = 0x7D0;
pub(crate) const FIN_ANNUAL_WAGE_OFF: u64 = 0x7D4;
pub(crate) const FIN_TRANSFER_REV_PCT_OFF: u64 = 0x7D8;
pub(crate) const FIN_TRAINING_FAC_OFF: u64 = 0x8B2;
pub(crate) const FIN_YOUTH_FAC_OFF: u64 = 0x8B3;
pub(crate) const FIN_YOUTH_RECRUIT_OFF: u64 = 0x8B5;

// Verified FM26 writable STADIUM offsets.
pub(crate) const STAD_CAPACITY_OFF: u64 = 0x7C;
pub(crate) const STAD_SEATING_OFF: u64 = 0x80;
pub(crate) const STAD_EXPANSION_OFF: u64 = 0x8C;
pub(crate) const STAD_CONDITION_OFF: u64 = 0xA8;

/// Private 64-bit native locators for FM26 entities (never exposed outside `fm-live`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fm26PlayerAnchor {
    pub uid: u32,
    pub kind: CandidateKind,
    pub base: u64,
    pub person: u64,
    pub person_vt: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fm26StaffAnchor {
    pub uid: u32,
    pub staff_base: u64,
    pub person: u64,
    pub person_vt: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fm26ClubAnchor {
    pub uid: u32,
    pub club_ptr: u64,
    pub finance_ptr: u64,
    pub club_vt: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fm26StadiumAnchor {
    pub uid: u32,
    pub stadium_ptr: u64,
    pub stadium_vt: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Fm26Anchors {
    pub players: Vec<Fm26PlayerAnchor>,
    pub staff: BTreeMap<u32, Fm26StaffAnchor>,
    pub clubs: BTreeMap<u32, Fm26ClubAnchor>,
    pub stadiums: BTreeMap<u32, Fm26StadiumAnchor>,
}

pub(crate) fn valid_ptr64(addr: u64) -> Option<u64> {
    (0x0001_0000..=0x0000_7FFF_FFFF_0000)
        .contains(&addr)
        .then_some(addr)
}

#[allow(unsafe_code)]
pub(crate) fn query_region_64(
    process: &OwnedHandle,
    address: u64,
) -> Option<MEMORY_BASIC_INFORMATION> {
    let mut region = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: numeric x64 address and initialized local output struct.
    let size = unsafe {
        VirtualQueryEx(
            process.as_raw_handle(),
            address as usize as *const _,
            &mut region,
            std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    (size == std::mem::size_of::<MEMORY_BASIC_INFORMATION>()).then_some(region)
}

#[allow(unsafe_code)]
pub(crate) fn read_remote_64(process: &OwnedHandle, address: u64, out: &mut [u8]) -> bool {
    if out.is_empty() || valid_ptr64(address).is_none() {
        return false;
    }
    let Some(end) = address.checked_add(out.len() as u64) else {
        return false;
    };
    if end > 0x0000_7FFF_FFFF_FFFF {
        return false;
    }
    let Some(region) = query_region_64(process, address) else {
        return false;
    };
    let rbase = region.BaseAddress as u64;
    let rend = rbase.saturating_add(region.RegionSize as u64);
    let readable = region.State == MEM_COMMIT
        && matches!(
            region.Protect & 0xFF,
            PAGE_READONLY
                | PAGE_READWRITE
                | PAGE_WRITECOPY
                | PAGE_EXECUTE_READ
                | PAGE_EXECUTE_READWRITE
                | PAGE_EXECUTE_WRITECOPY
        );
    if !readable || address < rbase || end > rend {
        return false;
    }
    let mut read = 0usize;
    // SAFETY: validated committed readable remote range and writable local buffer.
    let ok = unsafe {
        ReadProcessMemory(
            process.as_raw_handle(),
            address as usize as *const _,
            out.as_mut_ptr().cast(),
            out.len(),
            &mut read,
        )
    };
    ok != 0 && read == out.len()
}

/// Fast 64 KiB page cache used strictly inside a single `observe` scan and dropped immediately.
pub(crate) struct PageCache<'a> {
    process: &'a OwnedHandle,
    pages: HashMap<u64, Box<[u8]>>,
    attempted_bytes: u64,
}

impl<'a> PageCache<'a> {
    pub(crate) fn new(process: &'a OwnedHandle) -> Self {
        Self {
            process,
            pages: HashMap::with_capacity(512),
            attempted_bytes: 0,
        }
    }

    pub(crate) fn attempted_bytes(&self) -> u64 {
        self.attempted_bytes
    }

    #[allow(unsafe_code)]
    fn fetch_page(&mut self, page_base: u64) -> Option<&[u8]> {
        if !self.pages.contains_key(&page_base) {
            if self.pages.len() >= MAX_CACHED_PAGES {
                self.pages.clear();
            }
            let region = query_region_64(self.process, page_base)?;
            if region.State != MEM_COMMIT
                || !matches!(
                    region.Protect & 0xFF,
                    PAGE_READONLY
                        | PAGE_READWRITE
                        | PAGE_WRITECOPY
                        | PAGE_EXECUTE_READ
                        | PAGE_EXECUTE_READWRITE
                        | PAGE_EXECUTE_WRITECOPY
                )
            {
                return None;
            }
            let rbase = region.BaseAddress as u64;
            let rend = rbase.saturating_add(region.RegionSize as u64);
            let len = (rend.saturating_sub(page_base)).min(PAGE_SIZE) as usize;
            if len == 0 {
                return None;
            }
            let mut buf = vec![0u8; len].into_boxed_slice();
            let mut read = 0usize;
            // SAFETY: validated committed readable region range and writable boxed buffer.
            let ok = unsafe {
                ReadProcessMemory(
                    self.process.as_raw_handle(),
                    page_base as usize as *const _,
                    buf.as_mut_ptr().cast(),
                    len,
                    &mut read,
                )
            };
            self.attempted_bytes = self.attempted_bytes.saturating_add(read as u64);
            if ok == 0 || read == 0 {
                return None;
            }
            if read < len {
                buf = buf[..read].to_vec().into_boxed_slice();
            }
            self.pages.insert(page_base, buf);
        }
        self.pages.get(&page_base).map(|b| b.as_ref())
    }

    pub(crate) fn read(&mut self, address: u64, out: &mut [u8]) -> bool {
        if out.is_empty() || valid_ptr64(address).is_none() {
            return false;
        }
        let mut cursor = address;
        let mut written = 0usize;
        while written < out.len() {
            let page_base = cursor & !(PAGE_SIZE - 1);
            let offset = (cursor - page_base) as usize;
            let Some(page) = self.fetch_page(page_base) else {
                return false;
            };
            if offset >= page.len() {
                return false;
            }
            let take = (out.len() - written).min(page.len() - offset);
            out[written..written + take].copy_from_slice(&page[offset..offset + take]);
            cursor = cursor.saturating_add(take as u64);
            written += take;
        }
        true
    }

    pub(crate) fn read_u64(&mut self, address: u64) -> Option<u64> {
        let mut b = [0u8; 8];
        self.read(address, &mut b).then(|| u64::from_le_bytes(b))
    }
}

pub(crate) fn read_u64_direct(process: &OwnedHandle, address: u64) -> Option<u64> {
    let mut b = [0u8; 8];
    read_remote_64(process, address, &mut b).then(|| u64::from_le_bytes(b))
}

pub(crate) fn read_si_string(
    read: &mut impl FnMut(u64, &mut [u8]) -> bool,
    ptr: u64,
    max_len: usize,
) -> Option<String> {
    let ptr = valid_ptr64(ptr)?;
    let mut len_b = [0u8; 4];
    if !read(ptr, &mut len_b) {
        return None;
    }
    let len = u32::from_le_bytes(len_b) as usize;
    if len == 0 || len > max_len {
        return None;
    }
    let mut buf = vec![0u8; len];
    if !read(ptr.checked_add(4)?, &mut buf) {
        return None;
    }
    let text = String::from_utf8(buf).ok()?;
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

pub(crate) fn read_name_obj(
    read: &mut impl FnMut(u64, &mut [u8]) -> bool,
    name_obj_ptr: u64,
) -> Option<String> {
    let name_obj_ptr = valid_ptr64(name_obj_ptr)?;
    let mut str_ptr_b = [0u8; 8];
    if !read(name_obj_ptr, &mut str_ptr_b) {
        return None;
    }
    read_si_string(read, u64::from_le_bytes(str_ptr_b), 80)
}

/// Decodes FM26 `SI_DATE` (`u16 doy_and_flags, u16 year`), where low 9 bits of the first
/// `u16` hold the 1-indexed day of year (`1..=366`) and the second `u16` holds the calendar year.
pub(crate) fn decode_fm26_date(bytes: [u8; 4]) -> Option<NaiveDate> {
    let raw_day = u16::from_le_bytes([bytes[0], bytes[1]]);
    let year = u16::from_le_bytes([bytes[2], bytes[3]]);
    let doy = u32::from(raw_day & 0x01FF);
    if !(1901..=2200).contains(&year) || !(1..=366).contains(&doy) {
        return None;
    }
    NaiveDate::from_yo_opt(i32::from(year), doy)
}

pub(crate) fn encode_fm26_date(yyyymmdd: i32) -> Option<[u8; 4]> {
    let year = yyyymmdd / 10_000;
    let month = ((yyyymmdd / 100) % 100) as u32;
    let day = (yyyymmdd % 100) as u32;
    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let doy = u16::try_from(chrono::Datelike::ordinal(&date)).ok()?;
    let yr = u16::try_from(year).ok()?;
    let d = doy.to_le_bytes();
    let y = yr.to_le_bytes();
    Some([d[0], d[1], y[0], y[1]])
}

pub(crate) fn date_to_yyyymmdd(date: NaiveDate) -> i32 {
    use chrono::Datelike;
    date.year() * 10_000 + (date.month() as i32) * 100 + (date.day() as i32)
}

pub(crate) fn scale5_display(raw: u8) -> Option<u8> {
    (raw <= 100).then(|| ((u16::from(raw) + 2) / 5).clamp(1, 20) as u8)
}

pub(crate) fn read_db_table_ptrs(
    process: &OwnedHandle,
    game_plugin_base: u64,
    table_rva: u32,
) -> Result<(u64, Vec<u64>), LiveError> {
    let slot = game_plugin_base
        .checked_add(u64::from(table_rva))
        .ok_or(LiveError::MemoryUnavailable)?;
    let table_ptr = read_u64_direct(process, slot)
        .and_then(valid_ptr64)
        .ok_or(LiveError::NoStableCareer)?;
    let vec_obj = read_u64_direct(process, table_ptr.wrapping_add(0x80))
        .and_then(valid_ptr64)
        .ok_or(LiveError::NoStableCareer)?;
    let mut bounds = [0u8; 16];
    if !read_remote_64(process, vec_obj, &mut bounds) {
        return Err(LiveError::MemoryUnavailable);
    }
    let beg = u64::from_le_bytes(bounds[0..8].try_into().unwrap_or([0; 8]));
    let end = u64::from_le_bytes(bounds[8..16].try_into().unwrap_or([0; 8]));
    if beg == 0 && end == 0 {
        return Ok((table_ptr, Vec::new()));
    }
    valid_ptr64(beg).ok_or(LiveError::MemoryUnavailable)?;
    valid_ptr64(end).ok_or(LiveError::MemoryUnavailable)?;
    let byte_len = end.checked_sub(beg).ok_or(LiveError::MemoryUnavailable)?;
    if !byte_len.is_multiple_of(8) || (byte_len / 8) as usize > MAX_TABLE_ENTRIES {
        return Err(LiveError::MemoryUnavailable);
    }
    let count = (byte_len / 8) as usize;
    let mut raw = vec![0u8; count * 8];
    if count > 0 && !read_remote_64(process, beg, &mut raw) {
        return Err(LiveError::MemoryUnavailable);
    }
    let ptrs = raw
        .as_chunks::<8>()
        .0
        .iter()
        .map(|&c| u64::from_le_bytes(c))
        .collect();
    Ok((table_ptr, ptrs))
}

/// Reads an FM26 `TEAM`'s live squad player-base pointer vector (`team + 0x38..+0x48`)
/// and records `base_ptr -> PlayerTeamMembership`, preferring senior tiers on duplicates.
pub(crate) fn record_team_squad_members(
    cache: &mut PageCache<'_>,
    team_buf: &[u8; 0x90],
    membership: crate::PlayerTeamMembership,
    out: &mut HashMap<u64, crate::PlayerTeamMembership>,
) {
    let pbeg = u64::from_le_bytes(team_buf[0x38..0x40].try_into().unwrap_or([0; 8]));
    let pend = u64::from_le_bytes(team_buf[0x40..0x48].try_into().unwrap_or([0; 8]));
    let (Some(b), Some(e)) = (valid_ptr64(pbeg), valid_ptr64(pend)) else {
        return;
    };
    let Some(bytes) = e.checked_sub(b) else {
        return;
    };
    if bytes == 0 || !bytes.is_multiple_of(8) || bytes > 128 * 8 {
        return;
    }
    let count = (bytes / 8) as usize;
    let mut raw = vec![0u8; count * 8];
    if !cache.read(b, &mut raw) {
        return;
    }
    for chunk in raw.as_chunks::<8>().0 {
        if let Some(base_ptr) = valid_ptr64(u64::from_le_bytes(*chunk)) {
            out.entry(base_ptr)
                .and_modify(|existing| {
                    if membership.tier() < existing.tier() {
                        *existing = membership;
                    }
                })
                .or_insert(membership);
        }
    }
}
