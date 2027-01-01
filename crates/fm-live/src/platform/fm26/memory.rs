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

// Verified FM26 writable ACTUAL_PLAYER dynamic / vitals / CA / PA & injury offsets.
pub(crate) const PLAYER_INJURY_BOX_OFF: u64 = 0x0F8;
pub(crate) const PLAYER_SEASON_SUMMARY_BOX_OFF: u64 = 0x108;
pub(crate) const INJURY_TYPE_NAME_OFF: u64 = 0x18;
pub(crate) const INJURY_DAYS_EXTRA_OFF: u64 = 0x28;
pub(crate) const INJURY_DAYS_MIN_OFF: u64 = 0x2A;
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
pub(crate) const STAFF_ROLE_CLASS_OFF: u64 = 0xDE;
pub(crate) const STAFF_WORLD_MASK_OFF: u64 = 0xEA;

// Verified FM26 writable FULL_CONTRACT offsets & Board/Executive contract vtable RVA.
pub(crate) const CONTRACT_WAGE_OFF: u64 = 0x20;
pub(crate) const CONTRACT_EXPIRY_DATE_OFF: u64 = 0x48;
pub(crate) const BOARD_CONTRACT_VTABLE_RVA: u32 = 0x0433_5368;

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

/// Decodes FM26 current-season stats from `ACTUAL_PLAYER + 0x108`.
///
/// Layout (`box_ptr = *(base + 0x108)`, `0x50+` bytes):
/// - `box + 0x00`: `[beg, end]` of 8-byte summary records (fallback if wrappers are unset)
/// - `box + 0x28`: League `wrap` ptr (`0x20` bytes)
/// - `box + 0x30`: Cup `wrap` ptr (`0x20` bytes)
/// - `box + 0x38`: Continental `wrap` ptr (`0x20` bytes)
/// - `box + 0x48`: Competitive all-comps `wrap` ptr (`0x20` bytes)
///
/// Each `wrap` (`0x20` bytes) stores core counts (`+0x08..+0x17`, `0xFF` = unset) and a `*wrap`
/// pointer (`+0x00`) to a `0x78`-byte (`60 × u16`) extended stats payload.
pub(crate) fn decode_player_season_stats(
    read: &mut impl FnMut(u64, &mut [u8]) -> bool,
    base: u64,
) -> Option<crate::PlayerSeasonStats> {
    let mut ptr_buf = [0u8; 8];
    if !read(
        base.wrapping_add(PLAYER_SEASON_SUMMARY_BOX_OFF),
        &mut ptr_buf,
    ) {
        return None;
    }
    let box_ptr = valid_ptr64(u64::from_le_bytes(ptr_buf))?;
    let mut box_buf = [0u8; 0x50];
    if !read(box_ptr, &mut box_buf) {
        return None;
    }
    let u64_at = |off: usize| -> u64 {
        u64::from_le_bytes(box_buf[off..off + 8].try_into().unwrap_or([0; 8]))
    };

    let league = decode_fm26_stat_wrapper(read, u64_at(0x28));
    let cup = decode_fm26_stat_wrapper(read, u64_at(0x30));
    let continental = decode_fm26_stat_wrapper(read, u64_at(0x38));
    let mut competitive = decode_fm26_stat_wrapper(read, u64_at(0x48));

    if competitive.is_none() {
        competitive = decode_fm26_summary_vector(read, u64_at(0x00), u64_at(0x08));
    }

    if competitive.is_none() && league.is_none() && cup.is_none() && continental.is_none() {
        return None;
    }
    Some(crate::PlayerSeasonStats {
        competitive,
        league,
        cup,
        continental,
        ..crate::PlayerSeasonStats::default()
    })
}

fn decode_fm26_stat_wrapper(
    read: &mut impl FnMut(u64, &mut [u8]) -> bool,
    raw_ptr: u64,
) -> Option<crate::SeasonStatLine> {
    let wrap_ptr = valid_ptr64(raw_ptr)?;
    let mut wrap = [0u8; 0x20];
    if !read(wrap_ptr, &mut wrap) {
        return None;
    }
    let opt_u8 = |b: u8| if b == 0xFF { 0 } else { u16::from(b) };
    let rating_sum_x10 = u16::from_le_bytes([wrap[8], wrap[9]]);
    let minutes = u16::from_le_bytes([wrap[10], wrap[11]]);
    let starts = opt_u8(wrap[12]);
    let subs = opt_u8(wrap[13]);
    let rated_appearances = opt_u8(wrap[14]);
    let goals = opt_u8(wrap[15]);
    let assists = opt_u8(wrap[16]);
    let goals_conceded = opt_u8(wrap[17]);
    let penalties_taken = opt_u8(wrap[18]);
    let penalties_scored = opt_u8(wrap[19]);
    let player_of_match = opt_u8(wrap[20]);
    let red_cards = opt_u8(wrap[21]);
    let yellow_cards = opt_u8(wrap[22]);
    let clean_sheets = opt_u8(wrap[23]);

    if starts == 0 && subs == 0 && minutes == 0 && goals == 0 && assists == 0 {
        return None;
    }

    let mut extended = crate::ExtendedSeasonStats::default();
    let payload_ptr = valid_ptr64(u64::from_le_bytes(wrap[0..8].try_into().ok()?));
    if let Some(p_ptr) = payload_ptr {
        let mut raw = [0u8; 0x78];
        if read(p_ptr, &mut raw) {
            let w = |idx: usize| -> u16 { u16::from_le_bytes([raw[idx * 2], raw[idx * 2 + 1]]) };
            let xg_faced = w(19);
            let xg_prevented_raw = w(47) as i16;
            let is_gk = xg_faced > 0 || xg_prevented_raw != 0;
            extended = crate::ExtendedSeasonStats {
                has_extended: true,
                passes_attempted: w(4),
                passes_completed: w(5),
                tackles_attempted: w(6),
                tackles_won: w(7),
                headers_attempted: if is_gk { 0 } else { w(8) },
                headers_won: if is_gk { 0 } else { w(9) },
                dribbles: w(10),
                fouls_made: w(11),
                fouls_against: w(12),
                shots: w(13),
                shots_on_target: w(14),
                distance_km_x10: w(23),
                clearances: w(30),
                xg_x100: w(36),
                xa_x100: w(37),
                xg_prevented_x100: xg_prevented_raw,
                progressive_passes: w(51),
                interceptions: w(52),
                key_passes: w(53),
                np_xg_x100: w(54),
                crosses_attempted: w(56),
                crosses_completed: w(57),
                saves: if is_gk {
                    w(8).saturating_add(w(9)).saturating_add(w(25))
                } else {
                    0
                },
            };
        }
    }

    Some(crate::SeasonStatLine {
        starts,
        subs,
        goals,
        assists,
        goals_conceded,
        clean_sheets,
        penalties_taken,
        penalties_scored,
        yellow_cards,
        red_cards,
        player_of_match,
        minutes,
        rating_sum_x10,
        rated_appearances,
        extended,
    })
}

fn decode_fm26_summary_vector(
    read: &mut impl FnMut(u64, &mut [u8]) -> bool,
    beg_raw: u64,
    end_raw: u64,
) -> Option<crate::SeasonStatLine> {
    let beg = valid_ptr64(beg_raw)?;
    let end = valid_ptr64(end_raw)?;
    if end <= beg || !(end - beg).is_multiple_of(8) {
        return None;
    }
    let count = ((end - beg) / 8).min(16) as usize;
    let mut raw = [0u8; 16 * 8];
    if !read(beg, &mut raw[..count * 8]) {
        return None;
    }
    let mut line = crate::SeasonStatLine::default();
    for entry in raw[..count * 8].as_chunks::<8>().0 {
        let rating_sum = u16::from_le_bytes([entry[0], entry[1]]);
        let apps = u16::from(entry[3]);
        let goals = u16::from(entry[4]);
        let assists = u16::from(entry[5]);
        let rated = u16::from(entry[6]);
        line.starts = line.starts.saturating_add(apps);
        line.goals = line.goals.saturating_add(goals);
        line.assists = line.assists.saturating_add(assists);
        line.rating_sum_x10 = line.rating_sum_x10.saturating_add(rating_sum);
        line.rated_appearances = line.rated_appearances.saturating_add(rated);
    }
    (line.appearances() > 0 || line.goals > 0 || line.assists > 0).then_some(line)
}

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

/// Fast region-clamped 64 KiB chunk cache used strictly inside a single `observe` scan and dropped immediately.
///
/// Windows OS virtual memory regions are 4 KiB-aligned, NOT 64 KiB-aligned. Querying at the exact
/// `cursor` and clamping `[chunk_start, chunk_end)` to both the 64 KiB window and `[rbase, rend)`
/// guarantees every readable 4 KiB page is served cleanly without cross-region truncation.
pub(crate) struct PageCache<'a> {
    process: &'a OwnedHandle,
    chunks: BTreeMap<u64, Box<[u8]>>,
    attempted_bytes: u64,
}

impl<'a> PageCache<'a> {
    pub(crate) fn new(process: &'a OwnedHandle) -> Self {
        Self {
            process,
            chunks: BTreeMap::new(),
            attempted_bytes: 0,
        }
    }

    pub(crate) fn attempted_bytes(&self) -> u64 {
        self.attempted_bytes
    }

    fn lookup_cached(&self, cursor: u64) -> Option<(usize, &[u8])> {
        let (&start, buf) = self.chunks.range(..=cursor).next_back()?;
        let offset = usize::try_from(cursor.checked_sub(start)?).ok()?;
        (offset < buf.len()).then_some((offset, buf.as_ref()))
    }

    #[allow(unsafe_code)]
    fn fetch_chunk_containing(&mut self, cursor: u64) -> bool {
        if self.chunks.len() >= MAX_CACHED_PAGES {
            self.chunks.clear();
        }
        let Some(region) = query_region_64(self.process, cursor) else {
            return false;
        };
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
            return false;
        }
        let rbase = region.BaseAddress as u64;
        let rend = rbase.saturating_add(region.RegionSize as u64);
        let Some((chunk_start, len)) = clamped_chunk_bounds(cursor, rbase, rend) else {
            return false;
        };
        let mut buf = vec![0u8; len].into_boxed_slice();
        let mut read = 0usize;
        // SAFETY: validated committed readable region range and writable boxed buffer.
        let ok = unsafe {
            ReadProcessMemory(
                self.process.as_raw_handle(),
                chunk_start as usize as *const _,
                buf.as_mut_ptr().cast(),
                len,
                &mut read,
            )
        };
        self.attempted_bytes = self.attempted_bytes.saturating_add(read as u64);
        if ok == 0 || read == 0 {
            return false;
        }
        if read < len {
            buf = buf[..read].to_vec().into_boxed_slice();
        }
        let covered = cursor
            .checked_sub(chunk_start)
            .is_some_and(|off| (off as usize) < buf.len());
        self.chunks.insert(chunk_start, buf);
        covered
    }

    pub(crate) fn read(&mut self, address: u64, out: &mut [u8]) -> bool {
        if out.is_empty() || valid_ptr64(address).is_none() {
            return false;
        }
        let mut cursor = address;
        let mut written = 0usize;
        while written < out.len() {
            if self.lookup_cached(cursor).is_none() && !self.fetch_chunk_containing(cursor) {
                return false;
            }
            let Some((offset, chunk)) = self.lookup_cached(cursor) else {
                return false;
            };
            let take = (out.len() - written).min(chunk.len() - offset);
            out[written..written + take].copy_from_slice(&chunk[offset..offset + take]);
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

pub(crate) fn decode_fm26_active_injuries(
    read: &mut impl FnMut(u64, &mut [u8]) -> bool,
    player_base: u64,
) -> Vec<crate::ActiveInjury> {
    let mut box_ptr_b = [0u8; 8];
    if !read(
        player_base.wrapping_add(PLAYER_INJURY_BOX_OFF),
        &mut box_ptr_b,
    ) {
        return Vec::new();
    }
    let Some(inj_box) = valid_ptr64(u64::from_le_bytes(box_ptr_b)) else {
        return Vec::new();
    };
    let mut bounds = [0u8; 16];
    if !read(inj_box, &mut bounds) {
        return Vec::new();
    }
    let (Some(beg), Some(end)) = (
        valid_ptr64(u64::from_le_bytes(
            bounds[0..8].try_into().unwrap_or([0; 8]),
        )),
        valid_ptr64(u64::from_le_bytes(
            bounds[8..16].try_into().unwrap_or([0; 8]),
        )),
    ) else {
        return Vec::new();
    };
    let Some(bytes) = end.checked_sub(beg) else {
        return Vec::new();
    };
    if bytes == 0 || !bytes.is_multiple_of(8) || bytes > 8 * 8 {
        return Vec::new();
    }
    let count = (bytes / 8) as usize;
    let mut ptrs_raw = vec![0u8; count * 8];
    if !read(beg, &mut ptrs_raw) {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(count);
    for chunk in ptrs_raw.as_chunks::<8>().0 {
        let Some(inj_ptr) = valid_ptr64(u64::from_le_bytes(*chunk)) else {
            continue;
        };
        let mut ib = [0u8; 0x34];
        if !read(inj_ptr, &mut ib) {
            continue;
        }
        let type_ptr = u64::from_le_bytes(ib[0x08..0x10].try_into().unwrap_or([0; 8]));
        let name = valid_ptr64(type_ptr)
            .and_then(|tp| {
                let mut np = [0u8; 8];
                read(tp.wrapping_add(INJURY_TYPE_NAME_OFF), &mut np).then(|| u64::from_le_bytes(np))
            })
            .and_then(|sp| read_si_string(read, sp, 96))
            .unwrap_or_else(|| "Injury".to_owned());
        let extra_days = i16::from_le_bytes([ib[0x28], ib[0x29]]).max(0);
        let minimum_days = i16::from_le_bytes([ib[0x2A], ib[0x2B]]).max(0);
        let treatment = ib[0x30];
        if minimum_days > 0 || extra_days > 0 || !name.is_empty() {
            out.push(crate::ActiveInjury {
                name,
                minimum_days,
                extra_days,
                treatment,
            });
        }
    }
    out
}

pub(crate) fn decode_fm26_staff_world_and_board(
    read: &mut impl FnMut(u64, &mut [u8]) -> bool,
    staff_base: u64,
    person_flag: u8,
    contract_ptr: u64,
    vt_board_contract: u64,
) -> (crate::FootballWorld, crate::StaffBoardRole) {
    let mut sb = [0u8; 0x10];
    let (role_class, world) = if read(staff_base.wrapping_add(STAFF_ROLE_CLASS_OFF), &mut sb) {
        let rc = sb[0];
        let wm = sb[(STAFF_WORLD_MASK_OFF - STAFF_ROLE_CLASS_OFF) as usize];
        let w = if matches!(wm & 0b11, 1..=3) {
            crate::FootballWorld::from_mask(wm)
        } else {
            crate::FootballWorld::from_person_flag(person_flag)
        };
        (Some(rc), w)
    } else {
        (None, crate::FootballWorld::from_person_flag(person_flag))
    };

    let board_role = if let Some(cp) = valid_ptr64(contract_ptr) {
        let mut cb = [0u8; 0x28];
        if read(cp, &mut cb)
            && u64::from_le_bytes(cb[0..8].try_into().unwrap_or([0; 8])) == vt_board_contract
        {
            match cb[0x24] {
                1 => crate::StaffBoardRole::Chairman,
                _ => crate::StaffBoardRole::Director,
            }
        } else {
            classify_board_role_class(role_class)
        }
    } else {
        classify_board_role_class(role_class)
    };
    (world, board_role)
}

const fn classify_board_role_class(role_class: Option<u8>) -> crate::StaffBoardRole {
    match role_class {
        Some(0x04) => crate::StaffBoardRole::Chairman,
        Some(0x06) => crate::StaffBoardRole::Director,
        _ => crate::StaffBoardRole::FootballStaff,
    }
}

fn clamped_chunk_bounds(cursor: u64, rbase: u64, rend: u64) -> Option<(u64, usize)> {
    if cursor < rbase || cursor >= rend {
        return None;
    }
    let window_start = cursor & !(PAGE_SIZE - 1);
    let window_end = window_start.saturating_add(PAGE_SIZE);
    let chunk_start = window_start.max(rbase);
    let chunk_end = window_end.min(rend);
    let len = usize::try_from(chunk_end.checked_sub(chunk_start)?).ok()?;
    (len > 0).then_some((chunk_start, len))
}

#[cfg(test)]
mod tests {
    use super::{clamped_chunk_bounds, classify_board_role_class, decode_player_season_stats};
    use crate::{FootballWorld, StaffBoardRole};

    #[test]
    fn football_world_and_board_role_classification_match_fm26_semantics() {
        assert_eq!(FootballWorld::from_person_flag(0x00), FootballWorld::Men);
        assert_eq!(FootballWorld::from_person_flag(0x12), FootballWorld::Women);
        assert_eq!(FootballWorld::from_mask(1), FootballWorld::Men);
        assert_eq!(FootballWorld::from_mask(2), FootballWorld::Women);
        assert_eq!(FootballWorld::from_mask(3), FootballWorld::Both);
        assert!(FootballWorld::Both.available_in(FootballWorld::Men));
        assert!(FootballWorld::Both.available_in(FootballWorld::Women));
        assert!(!FootballWorld::Women.available_in(FootballWorld::Men));
        assert!(!FootballWorld::Men.available_in(FootballWorld::Women));
        assert_eq!(
            classify_board_role_class(Some(0x04)),
            StaffBoardRole::Chairman
        );
        assert_eq!(
            classify_board_role_class(Some(0x06)),
            StaffBoardRole::Director
        );
        assert_eq!(
            classify_board_role_class(Some(0x10)),
            StaffBoardRole::FootballStaff
        );
    }

    #[test]
    fn clamped_chunk_bounds_covers_split_4k_region_inside_64k_window() {
        // Reproduces real FM26 heap layout where a 64 KiB window crosses a 4 KiB region boundary
        // (e.g., [..2E0000, ..2EC000) followed by [..2EC000, ..2F4000), cursor at ..2EEF50).
        let (start, len) =
            clamped_chunk_bounds(0x0220_A22E_EF50, 0x0220_A22E_C000, 0x0220_A22F_4000).unwrap();
        assert_eq!(start, 0x0220_A22E_C000);
        assert_eq!(len, 0x4000);
        assert!(0x0220_A22E_EF50 >= start && 0x0220_A22E_EF50 < start + len as u64);

        let (start_a, len_a) =
            clamped_chunk_bounds(0x0220_A22E_1000, 0x0220_A22E_0000, 0x0220_A22E_C000).unwrap();
        assert_eq!(start_a, 0x0220_A22E_0000);
        assert_eq!(len_a, 0xC000);

        assert!(
            clamped_chunk_bounds(0x0220_A22E_EF50, 0x0220_A22E_0000, 0x0220_A22E_C000).is_none()
        );
    }

    #[test]
    fn decode_player_season_stats_reads_outfield_and_gk_extended_wrappers() {
        let base_addr = 0x1000_0000u64;
        let box_addr = 0x2000_0000u64;
        let league_wrap = 0x3000_0000u64;
        let comp_wrap = 0x3000_0100u64;
        let comp_payload = 0x4000_0000u64;
        let gk_payload = 0x4000_0100u64;

        let mut base_mem = [0u8; 0x118];
        base_mem[0x108..0x110].copy_from_slice(&box_addr.to_le_bytes());

        let mut box_mem = [0u8; 0x50];
        box_mem[0x28..0x30].copy_from_slice(&league_wrap.to_le_bytes());
        box_mem[0x48..0x50].copy_from_slice(&comp_wrap.to_le_bytes());

        let mut comp_w = [0u8; 0x20];
        comp_w[0..8].copy_from_slice(&comp_payload.to_le_bytes());
        comp_w[8..10].copy_from_slice(&4509u16.to_le_bytes());
        comp_w[10..12].copy_from_slice(&5121u16.to_le_bytes());
        comp_w[12] = 55; // starts
        comp_w[13] = 4; // subs
        comp_w[14] = 59; // rated
        comp_w[15] = 45; // goals
        comp_w[16] = 24; // assists
        comp_w[17] = 0xFF; // sentinel -> 0
        comp_w[23] = 0xFF; // sentinel -> 0

        let mut comp_p = [0u8; 0x78];
        let set_w = |buf: &mut [u8], idx: usize, val: u16| {
            buf[idx * 2..idx * 2 + 2].copy_from_slice(&val.to_le_bytes());
        };
        set_w(&mut comp_p, 4, 2652);
        set_w(&mut comp_p, 5, 2342);
        set_w(&mut comp_p, 6, 48);
        set_w(&mut comp_p, 7, 32);
        set_w(&mut comp_p, 8, 95);
        set_w(&mut comp_p, 9, 29);
        set_w(&mut comp_p, 10, 73);
        set_w(&mut comp_p, 13, 210);
        set_w(&mut comp_p, 14, 119);
        set_w(&mut comp_p, 30, 12);
        set_w(&mut comp_p, 36, 3631);
        set_w(&mut comp_p, 37, 2217);
        set_w(&mut comp_p, 51, 267);
        set_w(&mut comp_p, 52, 78);
        set_w(&mut comp_p, 53, 164);
        set_w(&mut comp_p, 54, 2787);
        set_w(&mut comp_p, 56, 394);
        set_w(&mut comp_p, 57, 113);

        let mut gk_w = [0u8; 0x20];
        gk_w[0..8].copy_from_slice(&gk_payload.to_le_bytes());
        gk_w[10..12].copy_from_slice(&4220u16.to_le_bytes());
        gk_w[12] = 47;
        gk_w[13] = 0;
        gk_w[17] = 39; // goals conceded
        gk_w[23] = 22; // clean sheets

        let mut gk_p = [0u8; 0x78];
        set_w(&mut gk_p, 8, 18); // parried
        set_w(&mut gk_p, 9, 59); // held
        set_w(&mut gk_p, 19, 4111); // xg faced
        set_w(&mut gk_p, 25, 15); // tipped
        set_w(&mut gk_p, 47, 211); // xg prevented +2.11

        let mut read = |addr: u64, dst: &mut [u8]| -> bool {
            let src: &[u8] = match addr {
                a if a == base_addr + 0x108 => &base_mem[0x108..0x110],
                a if a == box_addr => &box_mem,
                a if a == league_wrap => &gk_w,
                a if a == comp_wrap => &comp_w,
                a if a == comp_payload => &comp_p,
                a if a == gk_payload => &gk_p,
                _ => return false,
            };
            if dst.len() > src.len() {
                return false;
            }
            dst.copy_from_slice(&src[..dst.len()]);
            true
        };

        let stats = decode_player_season_stats(&mut read, base_addr).unwrap();
        let comp = stats.competitive.unwrap();
        assert_eq!(comp.minutes, 5121);
        assert_eq!(comp.goals, 45);
        assert_eq!(comp.assists, 24);
        assert_eq!(comp.goals_conceded, 0);
        assert_eq!(comp.extended.xg_x100, 3631);
        assert_eq!(comp.extended.np_xg_x100, 2787);
        assert_eq!(comp.extended.xa_x100, 2217);
        assert_eq!(comp.extended.key_passes, 164);
        assert_eq!(comp.extended.progressive_passes, 267);
        assert_eq!(comp.extended.interceptions, 78);
        assert_eq!(comp.extended.crosses_attempted, 394);
        assert_eq!(comp.extended.crosses_completed, 113);
        assert_eq!(comp.extended.saves, 0);

        let gk = stats.league.unwrap();
        assert_eq!(gk.clean_sheets, 22);
        assert_eq!(gk.goals_conceded, 39);
        assert_eq!(gk.extended.saves, 92);
        assert_eq!(gk.extended.xg_prevented_x100, 211);
        assert!((gk.save_pct().unwrap() - 70.229).abs() < 0.01);
    }
}
