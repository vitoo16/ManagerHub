//! Modular exact-build (`13.3.3f359652`) live decoders for Player dynamic state,
//! Staff coaching/mental/ability data, Club finance & facilities, and Stadium details.
//!
//! Every reader uses checked 32-bit pointer arithmetic and double-read stability
//! checks, failing closed (`None`) on torn reads or out-of-range values.

#[cfg(any(windows, test))]
use crate::ObservationMode;
#[cfg(any(windows, test))]
use crate::players::{header_name, pointer, word};
use chrono::NaiveDate;

/// Live active injury entry decoded from `*(base + 236)` -> `*(inj_box + 0)` vector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveInjury {
    /// Human-readable injury name from `*(injury_def + 32)` (e.g., `"broken ribs"`).
    pub name: String,
    /// Minimum remaining recovery days (`pi + 8`, `i16` LE).
    pub minimum_days: i16,
    /// Upper-bound remaining recovery days (`pi + 10`, `i16` LE).
    pub extra_days: i16,
    /// Treatment flags (`pi + 15`: `1=Physio, 2=Specialist, 4=Injection, 8=Isolation`).
    pub treatment: u8,
}

impl ActiveInjury {
    pub const fn is_recovered(&self) -> bool {
        self.minimum_days <= 0 && self.extra_days <= 0
    }

    pub const fn treated_by_physio(&self) -> bool {
        self.treatment & 0x01 != 0
    }

    pub const fn treated_by_specialist(&self) -> bool {
        self.treatment & 0x02 != 0
    }

    pub const fn treated_by_injection(&self) -> bool {
        self.treatment & 0x04 != 0
    }

    pub const fn treated_by_isolation(&self) -> bool {
        self.treatment & 0x08 != 0
    }
}

/// Live runtime condition, sharpness, morale, market value, and active injury/ban counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerDynamic {
    /// Raw match condition in `0..=10_000` (e.g., `9850` = `98.5%`).
    pub condition_x100: i16,
    /// Raw match sharpness/fitness in `0..=10_000` (e.g., `8500` = `85.0%`).
    pub match_sharpness_x100: i16,
    /// Signed jadedness counter (lower/negative = fresher, higher = jaded).
    pub jadedness: i16,
    /// Morale rating (`1..=20`).
    pub morale: u8,
    /// Estimated market value in GBP (`>= 0`).
    pub market_value_gbp: i32,
    /// Club asking price in GBP (`None` when unset / `-1`).
    pub asking_price_gbp: Option<i32>,
    /// Number of active injury entries observed in the player's injury vector.
    pub injury_count: u8,
    /// Number of active ban entries observed in the player's ban vector.
    pub ban_count: u8,
}

impl PlayerDynamic {
    pub fn condition_percent(self) -> f32 {
        f32::from(self.condition_x100) / 100.0
    }

    pub fn sharpness_percent(self) -> f32 {
        f32::from(self.match_sharpness_x100) / 100.0
    }
}

/// Live Staff ability, reputations, and 18 `NON_PLAYING_DATA` coaching/scouting/mental/medical ratings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaffAbilityAndRatings {
    pub current_ability: i16,
    pub potential_ability: i16,
    pub home_reputation: i16,
    pub current_reputation: i16,
    pub world_reputation: i16,
    // Coaching (10)
    pub attacking: u8,
    pub defending: u8,
    pub fitness: u8,
    pub goalkeepers: u8,
    pub man_management: u8,
    pub mental: u8,
    pub player_coaching: u8,
    pub tactical: u8,
    pub technical: u8,
    pub working_with_youngsters: u8,
    // Mental / Scouting / Medical (8)
    pub adaptability: u8,
    pub determination: u8,
    pub judging_player_ability: u8,
    pub judging_player_potential: u8,
    pub level_of_discipline: u8,
    pub motivating: u8,
    pub physiotherapy: u8,
    pub tactical_knowledge: u8,
}

/// Live Club financial state from `FINANCE_FULL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClubFinance {
    pub balance_gbp: i32,
    pub remaining_transfer_budget_gbp: i32,
    pub season_transfer_budget_gbp: i32,
    pub transfer_revenue_pct: i8,
    pub weekly_wage_budget_gbp: i32,
    pub max_wage_gbp: i32,
    pub weekly_wage_used_gbp: i32,
    pub corporate_facilities: u8,
}

/// Live Club training, youth, and attendance metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClubFacilities {
    pub training_facilities: u8,
    pub youth_facilities: u8,
    pub youth_recruitment: u8,
    pub junior_coaching: u8,
    pub average_attendance: i32,
    pub min_attendance: i32,
    pub max_attendance: i32,
}

/// Extended live Club record decoded from native `CLUB` + first `TEAM` + `FINANCE_FULL`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubDetails {
    pub short_name: Option<String>,
    pub nation_uid: Option<u32>,
    pub stadium_uid: Option<u32>,
    pub year_founded: Option<i16>,
    pub reputation: Option<i16>,
    pub status: Option<u8>,
    pub morale: Option<u8>,
    pub facilities: Option<ClubFacilities>,
    pub finance: Option<ClubFinance>,
}

/// Extended live Stadium record decoded from native `STADIUM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StadiumDetails {
    pub capacity: i32,
    pub seating_capacity: i32,
    pub used_capacity: i32,
    pub all_seater_capacity: i32,
    pub expansion_capacity: i32,
    pub owner_club_uid: Option<u32>,
    pub build_date: Option<NaiveDate>,
    pub pitch_condition: u8,
    pub pitch_type: u8,
    pub decay: u8,
    pub extras: u8,
}

/// Extended live Nation record decoded from native `NATION` (`13.3.3f359652`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NationDetails {
    /// Nation Youth Rating (`1..=200`, `object + 1350`, `u8`).
    pub youth_rating: u8,
    /// Development status (`1..=3`, `object + 1364`, `u8`: 1=Developed, 2=Developing, 3=Third World).
    pub development: u8,
    /// Game importance (`1..=4`, `object + 1366`, `u8`: 1=Very Important..4=Completely Useless).
    pub game_importance: u8,
    /// Economy factor (`1..=20`, `object + 1368`, `u8`).
    pub economy: u8,
    /// Years required to gain nationality (`0..=50`, `object + 1370`, `i8`).
    pub years_to_gain_nationality: i8,
    /// FIFA world ranking position (`object + 576`, `u8`).
    pub fifa_position: u8,
    /// FIFA ranking points (`object + 578`, `i16` LE).
    pub fifa_score: i16,
}

/// Extended live Competition record decoded from native `COMP` (`13.3.3f359652`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompetitionDetails {
    /// Competition reputation (`1..=200`, mode-3 `PA`-encoded `u16` at `object + 60`).
    pub reputation: i16,
    /// Previous competition reputation (`0..=200`, `object + 62`, `u8`).
    pub previous_reputation: u8,
}

impl StadiumDetails {
    pub fn has_retractable_roof(self) -> bool {
        self.extras & 0x01 != 0
    }

    pub fn has_undersoil_heating(self) -> bool {
        self.extras & 0x02 != 0
    }

    pub fn is_covered(self) -> bool {
        self.extras & 0x04 != 0
    }
}

/// Exact-build `13.3.3f359652` mode-3 decoder for `FINANCE_FULL::Balance` (`u32` at `+12`).
#[cfg(any(windows, test))]
pub(crate) fn decode_balance_mode3(raw: u32, eff_addr: u32) -> i32 {
    let shift = eff_addr & 31;
    let step1 = !raw.rotate_left(shift);
    let step2 = !(step1 ^ 0x6FA8_8E90);
    step2.rotate_left(6) as i32
}

/// Exact inverse mode-3 encoder for `FINANCE_FULL::Balance` (`u32` at `+12`).
#[cfg(any(windows, test))]
pub(crate) fn encode_balance_mode3(balance: i32, eff_addr: u32) -> u32 {
    let shift = eff_addr & 31;
    let step2 = (balance as u32).rotate_right(6);
    let step1 = (!step2) ^ 0x6FA8_8E90;
    (!step1).rotate_right(shift)
}

/// Exact-build `13.3.3f359652` mode-3 decoder for `STADIUM` capacity words (`+140..=+156`).
#[cfg(any(windows, test))]
pub(crate) fn decode_stadium_cap_mode3(raw: u32, eff_addr: u32) -> i32 {
    let shift = eff_addr & 31;
    let step1 = (!raw.rotate_left(shift)) ^ 0xD92D_68D3;
    (step1.rotate_left(25) ^ 0x0F92_AEB2) as i32
}

/// Exact inverse mode-3 encoder for `STADIUM` capacity words (`+140..=+156`).
#[cfg(any(windows, test))]
pub(crate) fn encode_stadium_cap_mode3(capacity: i32, eff_addr: u32) -> u32 {
    let shift = eff_addr & 31;
    let step1 = ((capacity as u32) ^ 0x0F92_AEB2).rotate_right(25);
    (!(step1 ^ 0xD92D_68D3)).rotate_right(shift)
}

/// Exact-build `13.3.3f359652` mode-3 decoder for `TEAM::Reputation` (`u16` at `+340`).
#[cfg(any(windows, test))]
pub(crate) fn decode_team_rep_mode3(raw: u16, eff_addr: u32) -> i16 {
    let shift = eff_addr & 15;
    let step1 = !raw.rotate_left(shift);
    let step2 = !step1.rotate_left(12);
    step2.rotate_left(shift) as i16
}

/// Exact inverse mode-3 encoder for `TEAM::Reputation` (`u16` at `+340`).
#[cfg(any(windows, test))]
pub(crate) fn encode_team_rep_mode3(reputation: i16, eff_addr: u32) -> u16 {
    let shift = eff_addr & 15;
    let step2 = (reputation as u16).rotate_right(shift);
    let step1 = (!step2).rotate_right(12);
    (!step1).rotate_right(shift)
}

/// Private native memory anchor for a verified live Club. Never exposed outside `fm-live`.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClubAnchor {
    pub club_ptr: u32,
    pub uid: u32,
    pub finance_ptr: Option<u32>,
    pub first_team_ptr: Option<u32>,
}

/// Private native memory anchor for a verified live Staff / Human Manager / Dual PlayerStaff.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct StaffAnchor {
    pub person: u32,
    pub staff_base: u32,
    pub marker: u32,
    pub uid: u32,
}

/// Private native memory anchor for a verified live Stadium.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct StadiumAnchor {
    pub object: u32,
    pub marker: u32,
    pub uid: u32,
}

/// Private native memory anchor for a verified live Nation.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct NationAnchor {
    pub object: u32,
    pub marker: u32,
    pub uid: u32,
}

/// Private native memory anchor for a verified live Competition.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct CompetitionAnchor {
    pub object: u32,
    pub marker: u32,
    pub uid: u32,
}

/// Private collection of verified live entity anchors retained inside [`crate::Observation`].
#[cfg(any(windows, test))]
#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct EntityAnchors {
    pub clubs: std::collections::BTreeMap<u32, ClubAnchor>,
    pub staff: std::collections::BTreeMap<u32, StaffAnchor>,
    pub stadiums: std::collections::BTreeMap<u32, StadiumAnchor>,
    pub nations: std::collections::BTreeMap<u32, NationAnchor>,
    pub competitions: std::collections::BTreeMap<u32, CompetitionAnchor>,
}

#[cfg(any(windows, test))]
fn scale5_rating(raw: u8) -> Option<u8> {
    (raw <= 100).then(|| ((raw + 2) / 5).max(1))
}

#[cfg(any(windows, test))]
fn direct_rating(raw: u8) -> Option<u8> {
    (raw <= 20).then(|| raw.max(1))
}

#[cfg(any(windows, test))]
fn vec_ptr_count(read: &mut impl FnMut(u32, &mut [u8]) -> bool, slot: u32, max: u32) -> Option<u8> {
    let begin = word(read, slot)?;
    let end = word(read, slot.checked_add(4)?)?;
    if begin == 0 && end == 0 {
        return Some(0);
    }
    pointer(begin)?;
    pointer(end)?;
    let bytes = end.checked_sub(begin)?;
    if !bytes.is_multiple_of(4) || bytes / 4 > max {
        return None;
    }
    if word(read, slot)? != begin || word(read, slot.checked_add(4)?)? != end {
        return None;
    }
    u8::try_from(bytes / 4).ok()
}

/// Decode live runtime condition, sharpness, jadedness, morale, market value, and active injury/ban counts.
#[cfg(any(windows, test))]
pub(crate) fn decode_player_dynamic(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    base: u32,
) -> Option<PlayerDynamic> {
    // Market value (+276) & asking price (+280)
    let val_addr = base.checked_add(276)?;
    let mut v1 = [0u8; 8];
    let mut v2 = [0u8; 8];
    if !read(val_addr, &mut v1) || !read(val_addr, &mut v2) || v1 != v2 {
        return None;
    }
    let market_value_gbp = i32::from_le_bytes([v1[0], v1[1], v1[2], v1[3]]);
    let raw_asking = i32::from_le_bytes([v1[4], v1[5], v1[6], v1[7]]);
    if !(0..=2_000_000_000).contains(&market_value_gbp)
        || !(-1..=2_000_000_000).contains(&raw_asking)
    {
        return None;
    }
    let asking_price_gbp = (raw_asking > 0).then_some(raw_asking);

    // Condition (+324), Fitness/Sharpness (+326), Jadedness (+328), and Morale (+348)
    let dyn_addr = base.checked_add(324)?;
    let mut d1 = [0u8; 25];
    let mut d2 = [0u8; 25];
    if !read(dyn_addr, &mut d1) || !read(dyn_addr, &mut d2) || d1 != d2 {
        return None;
    }
    let condition_x100 = i16::from_le_bytes([d1[0], d1[1]]);
    let match_sharpness_x100 = i16::from_le_bytes([d1[2], d1[3]]);
    let jadedness = i16::from_le_bytes([d1[4], d1[5]]);
    let morale = d1[24];
    if !(0..=10_000).contains(&condition_x100)
        || !(0..=10_000).contains(&match_sharpness_x100)
        || !(-10_000..=10_000).contains(&jadedness)
        || !(1..=20).contains(&morale)
    {
        return None;
    }

    // Injury container pointer at base + 236 (optional — null means 0 injuries/bans)
    // Verified on live FM2013 13.3.3f359652: active injuries vector at inj_ptr + 0,
    // active bans vector at inj_ptr + 40.
    let (injury_count, ban_count) = match word(read, base.checked_add(236)?).and_then(pointer) {
        Some(inj_ptr) => {
            let injuries = vec_ptr_count(read, inj_ptr, 16).unwrap_or(0);
            let bans = inj_ptr
                .checked_add(40)
                .and_then(|slot| vec_ptr_count(read, slot, 32))
                .unwrap_or(0);
            (injuries, bans)
        }
        None => (0, 0),
    };

    Some(PlayerDynamic {
        condition_x100,
        match_sharpness_x100,
        jadedness,
        morale,
        market_value_gbp,
        asking_price_gbp,
        injury_count,
        ban_count,
    })
}

/// Decode live active injuries from `*(base + 236)` -> `*(inj_box + 0)` vector (`PlayerInjury` entries).
/// Never mutates memory; fails closed to an empty Vec on torn or invalid pointers.
#[cfg(any(windows, test))]
pub(crate) fn decode_player_injuries(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    base: u32,
) -> Vec<ActiveInjury> {
    let Some(inj_ptr) = base
        .checked_add(236)
        .and_then(|slot| word(read, slot))
        .and_then(pointer)
    else {
        return Vec::new();
    };
    let Some(begin) = word(read, inj_ptr).and_then(pointer) else {
        return Vec::new();
    };
    let Some(end) = inj_ptr
        .checked_add(4)
        .and_then(|s| word(read, s))
        .and_then(pointer)
    else {
        return Vec::new();
    };
    let Some(bytes) = end.checked_sub(begin) else {
        return Vec::new();
    };
    if bytes == 0 || !bytes.is_multiple_of(4) || bytes / 4 > 16 {
        return Vec::new();
    }
    let count = bytes / 4;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let Some(pi) = begin
            .checked_add(i * 4)
            .and_then(|slot| word(read, slot))
            .and_then(pointer)
        else {
            continue;
        };
        let mut r1 = [0u8; 20];
        let mut r2 = [0u8; 20];
        if !read(pi, &mut r1) || !read(pi, &mut r2) || r1 != r2 {
            continue;
        }
        let min_days = i16::from_le_bytes([r1[8], r1[9]]);
        let extra_days = i16::from_le_bytes([r1[10], r1[11]]);
        if !(0..=2_000).contains(&min_days) || !(0..=2_000).contains(&extra_days) {
            continue;
        }
        let def_ptr = u32::from_le_bytes([r1[0], r1[1], r1[2], r1[3]]);
        let name = pointer(def_ptr)
            .and_then(|d| d.checked_add(32))
            .and_then(|slot| word(read, slot))
            .and_then(pointer)
            .and_then(|hdr| header_name(read, hdr, 128))
            .unwrap_or_else(|| "Injury".to_owned());
        out.push(ActiveInjury {
            name,
            minimum_days: min_days,
            extra_days,
            treatment: r1[15],
        });
    }
    // Revalidate vector header stability
    if word(read, inj_ptr) != Some(begin)
        || inj_ptr.checked_add(4).and_then(|s| word(read, s)) != Some(end)
    {
        return Vec::new();
    }
    out
}

/// Decode Staff CA/PA, reputations (`+76..+85`) and 18 `NON_PLAYING_DATA` attributes via `*(staff_base + 8)`.
#[cfg(any(windows, test))]
pub(crate) fn decode_staff_ability_and_ratings(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    staff_base: u32,
) -> Option<StaffAbilityAndRatings> {
    let staff_base = pointer(staff_base)?;
    let ab_addr = staff_base.checked_add(76)?;
    let mut a1 = [0u8; 10];
    let mut a2 = [0u8; 10];
    if !read(ab_addr, &mut a1) || !read(ab_addr, &mut a2) || a1 != a2 {
        return None;
    }
    let home_reputation = i16::from_le_bytes([a1[0], a1[1]]);
    let current_reputation = i16::from_le_bytes([a1[2], a1[3]]);
    let world_reputation = i16::from_le_bytes([a1[4], a1[5]]);
    let current_ability = i16::from_le_bytes([a1[6], a1[7]]);
    let potential_ability = i16::from_le_bytes([a1[8], a1[9]]);
    if !(0..=10_000).contains(&home_reputation)
        || !(0..=10_000).contains(&current_reputation)
        || !(0..=10_000).contains(&world_reputation)
        || !(0..=200).contains(&current_ability)
        || !(0..=200).contains(&potential_ability)
    {
        return None;
    }

    let attr_slot = staff_base.checked_add(8)?;
    let attr_ptr = pointer(word(read, attr_slot)?)?;
    let block_addr = attr_ptr.checked_add(34)?;
    let mut b1 = [0u8; 38];
    let mut b2 = [0u8; 38];
    if !read(block_addr, &mut b1)
        || !read(block_addr, &mut b2)
        || b1 != b2
        || word(read, attr_slot)? != attr_ptr
    {
        return None;
    }
    let at = |off: usize| b1[off - 34];

    Some(StaffAbilityAndRatings {
        current_ability,
        potential_ability,
        home_reputation,
        current_reputation,
        world_reputation,
        attacking: scale5_rating(at(66))?,
        defending: scale5_rating(at(67))?,
        fitness: scale5_rating(at(68))?,
        goalkeepers: scale5_rating(at(59))?,
        man_management: scale5_rating(at(62))?,
        mental: scale5_rating(at(69))?,
        player_coaching: scale5_rating(at(58))?,
        tactical: scale5_rating(at(71))?,
        technical: scale5_rating(at(70))?,
        working_with_youngsters: direct_rating(at(44))?,
        adaptability: scale5_rating(at(34))?,
        determination: scale5_rating(at(45))?,
        judging_player_ability: scale5_rating(at(60))?,
        judging_player_potential: scale5_rating(at(61))?,
        level_of_discipline: direct_rating(at(36))?,
        motivating: scale5_rating(at(63))?,
        physiotherapy: scale5_rating(at(64))?,
        tactical_knowledge: scale5_rating(at(65))?,
    })
}

#[cfg(any(windows, test))]
fn decode_club_finance(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    fin_ptr: u32,
) -> Option<ClubFinance> {
    let fin_ptr = pointer(fin_ptr)?;
    let bal_addr = fin_ptr.checked_add(12)?;
    let raw_bal_1 = word(read, bal_addr)?;
    let mut mid1 = [0u8; 24];
    if !read(fin_ptr.checked_add(74)?, &mut mid1) {
        return None;
    }
    let mut wage1 = [0u8; 12];
    if !read(fin_ptr.checked_add(248)?, &mut wage1) {
        return None;
    }
    let raw_bal_2 = word(read, bal_addr)?;
    let mut mid2 = [0u8; 24];
    let mut wage2 = [0u8; 12];
    if raw_bal_1 != raw_bal_2
        || !read(fin_ptr.checked_add(74)?, &mut mid2)
        || mid1 != mid2
        || !read(fin_ptr.checked_add(248)?, &mut wage2)
        || wage1 != wage2
    {
        return None;
    }
    let balance_gbp = decode_balance_mode3(raw_bal_1, bal_addr);
    let corporate_facilities = mid1[3]; // 77 - 74
    let remaining_transfer_budget_gbp =
        i32::from_le_bytes([mid1[14], mid1[15], mid1[16], mid1[17]]); // 88 - 74
    let season_transfer_budget_gbp = i32::from_le_bytes([mid1[18], mid1[19], mid1[20], mid1[21]]); // 92 - 74
    let transfer_revenue_pct = mid1[22] as i8; // 96 - 74
    let weekly_wage_budget_gbp = i32::from_le_bytes([wage1[0], wage1[1], wage1[2], wage1[3]]);
    let max_wage_gbp = i32::from_le_bytes([wage1[4], wage1[5], wage1[6], wage1[7]]);
    let weekly_wage_used_gbp = i32::from_le_bytes([wage1[8], wage1[9], wage1[10], wage1[11]]);

    if !(-2_000_000_000..=2_000_000_000).contains(&balance_gbp)
        || !(-500_000_000..=2_000_000_000).contains(&remaining_transfer_budget_gbp)
        || !(-500_000_000..=2_000_000_000).contains(&season_transfer_budget_gbp)
        || !(-1..=100_000_000).contains(&weekly_wage_budget_gbp)
        || !(-1..=100_000_000).contains(&weekly_wage_used_gbp)
        || corporate_facilities > 20
    {
        return None;
    }
    Some(ClubFinance {
        balance_gbp,
        remaining_transfer_budget_gbp,
        season_transfer_budget_gbp,
        transfer_revenue_pct,
        weekly_wage_budget_gbp,
        max_wage_gbp,
        weekly_wage_used_gbp,
        corporate_facilities,
    })
}

/// Decode live Club details + its private native anchor for verified live writes.
#[cfg(any(windows, test))]
pub(crate) fn decode_club_details_with_anchor(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    club_ptr: u32,
    expected_uid: u32,
    mode: ObservationMode,
) -> Option<(ClubDetails, ClubAnchor)> {
    let club_ptr = pointer(club_ptr)?;
    if word(read, club_ptr.checked_add(20)?)? != expected_uid {
        return None;
    }
    let short_name = word(read, club_ptr.checked_add(36)?)
        .and_then(pointer)
        .and_then(|hdr| header_name(read, hdr, 128));
    let nation_uid = word(read, club_ptr.checked_add(280)?)
        .and_then(pointer)
        .and_then(|nat| word(read, nat.checked_add(20)?))
        .filter(|&uid| uid > 0 && uid <= i32::MAX as u32);

    // Attendance (+228..+240)
    let mut att1 = [0u8; 12];
    let mut att2 = [0u8; 12];
    let att_ok = club_ptr
        .checked_add(228)
        .is_some_and(|a| read(a, &mut att1) && read(a, &mut att2) && att1 == att2);
    let (avg_att, min_att, max_att) = if att_ok {
        (
            i32::from_le_bytes([att1[0], att1[1], att1[2], att1[3]]),
            i32::from_le_bytes([att1[4], att1[5], att1[6], att1[7]]),
            i32::from_le_bytes([att1[8], att1[9], att1[10], att1[11]]),
        )
    } else {
        (0, 0, 0)
    };

    // Year founded (+292), Youth facilities (+294), Youth recruitment (+295), Junior coaching (+297)
    let mut yf1 = [0u8; 6];
    let mut yf2 = [0u8; 6];
    let yf_ok = club_ptr
        .checked_add(292)
        .is_some_and(|a| read(a, &mut yf1) && read(a, &mut yf2) && yf1 == yf2);
    let year_founded = yf_ok
        .then(|| i16::from_le_bytes([yf1[0], yf1[1]]))
        .filter(|&y| (1800..=2100).contains(&y));

    // Status (+622), Morale (+623), Training ground (+626)
    let mut st1 = [0u8; 5];
    let mut st2 = [0u8; 5];
    let st_ok = club_ptr
        .checked_add(622)
        .is_some_and(|a| read(a, &mut st1) && read(a, &mut st2) && st1 == st2);
    let status = st_ok.then_some(st1[0]);
    let morale = st_ok.then_some(st1[1]).filter(|&m| m <= 20);

    let facilities = if yf_ok && st_ok {
        let training = st1[4];
        let youth = yf1[2];
        let recruitment = yf1[3];
        let junior = yf1[5];
        ((training <= 20) && (youth <= 20) && (recruitment <= 20) && (junior <= 20)).then_some(
            ClubFacilities {
                training_facilities: training,
                youth_facilities: youth,
                youth_recruitment: recruitment,
                junior_coaching: junior,
                average_attendance: avg_att.clamp(0, 250_000),
                min_attendance: min_att.clamp(0, 250_000),
                max_attendance: max_att.clamp(0, 250_000),
            },
        )
    } else {
        None
    };

    // First team via club+76 vector -> Stadium (+280) and Reputation (+340, mode-3)
    let (first_team_ptr, stadium_uid, reputation) = club_ptr
        .checked_add(76)
        .and_then(|vec_slot| {
            let begin = pointer(word(read, vec_slot)?)?;
            let end = pointer(word(read, vec_slot.checked_add(4)?)?)?;
            if end <= begin || !(end - begin).is_multiple_of(4) || (end - begin) > 64 {
                return None;
            }
            let team_ptr = pointer(word(read, begin)?)?;
            let st_uid = word(read, team_ptr.checked_add(280)?)
                .and_then(pointer)
                .and_then(|st| word(read, st.checked_add(20)?))
                .filter(|&uid| uid > 0 && uid <= i32::MAX as u32);
            let rep = if mode == ObservationMode::EditorPreview {
                team_ptr.checked_add(340).and_then(|rep_addr| {
                    let mut r1 = [0u8; 2];
                    let mut r2 = [0u8; 2];
                    (read(rep_addr, &mut r1) && read(rep_addr, &mut r2) && r1 == r2)
                        .then(|| decode_team_rep_mode3(u16::from_le_bytes(r1), rep_addr))
                        .filter(|&rep| (0..=10_000).contains(&rep))
                })
            } else {
                None
            };
            Some((Some(team_ptr), st_uid, rep))
        })
        .unwrap_or((None, None, None));

    // Finances via club+580
    let finance_ptr = word(read, club_ptr.checked_add(580)?).and_then(pointer);
    let finance = finance_ptr.and_then(|ptr| decode_club_finance(read, ptr));

    if word(read, club_ptr.checked_add(20)?)? != expected_uid {
        return None;
    }

    Some((
        ClubDetails {
            short_name,
            nation_uid,
            stadium_uid,
            year_founded,
            reputation,
            status,
            morale,
            facilities,
            finance,
        },
        ClubAnchor {
            club_ptr,
            uid: expected_uid,
            finance_ptr: finance.and(finance_ptr),
            first_team_ptr,
        },
    ))
}

/// Decode live Stadium capacity (mode-3 encrypted), owner, build date, pitch, and facilities.
#[cfg(any(windows, test))]
pub(crate) fn decode_stadium_details(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    object: u32,
) -> Option<StadiumDetails> {
    let base = object.checked_add(140)?;
    let mut b1 = [0u8; 86]; // +140..+226
    let mut b2 = [0u8; 86];
    if !read(base, &mut b1) || !read(base, &mut b2) || b1 != b2 {
        return None;
    }
    let cap_at = |rel: usize| {
        let raw = u32::from_le_bytes([b1[rel], b1[rel + 1], b1[rel + 2], b1[rel + 3]]);
        decode_stadium_cap_mode3(raw, base + rel as u32)
    };
    let capacity = cap_at(0); // +140
    let seating_capacity = cap_at(4); // +144
    let used_capacity = cap_at(8); // +148
    let all_seater_capacity = cap_at(12); // +152
    let expansion_capacity = cap_at(16); // +156
    if !(0..=500_000).contains(&capacity)
        || !(0..=500_000).contains(&seating_capacity)
        || !(0..=500_000).contains(&expansion_capacity)
    {
        return None;
    }
    let owner_ptr = u32::from_le_bytes([b1[20], b1[21], b1[22], b1[23]]); // +160
    let owner_club_uid = pointer(owner_ptr)
        .and_then(|club| word(read, club.checked_add(20)?))
        .filter(|&uid| uid > 0 && uid <= i32::MAX as u32);
    let decay = b1[36]; // +176
    let pitch_type = b1[39]; // +179
    let build_date = crate::decode_date([b1[72], b1[73], b1[74], b1[75]]).ok(); // +212
    let extras = b1[82]; // +222
    let pitch_condition = b1[84]; // +224

    Some(StadiumDetails {
        capacity,
        seating_capacity,
        used_capacity: used_capacity.clamp(0, 500_000),
        all_seater_capacity: all_seater_capacity.clamp(0, 500_000),
        expansion_capacity,
        owner_club_uid,
        build_date,
        pitch_condition,
        pitch_type,
        decay,
        extras,
    })
}

/// Decode live Nation youth rating, game importance, economy, nationality years, and FIFA rank.
#[cfg(any(windows, test))]
pub(crate) fn decode_nation_details(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    object: u32,
) -> Option<NationDetails> {
    let mut y1 = [0u8; 1];
    let mut y2 = [0u8; 1];
    let yr_addr = object.checked_add(1350)?;
    if !read(yr_addr, &mut y1) || !read(yr_addr, &mut y2) || y1 != y2 {
        return None;
    }
    let youth_rating = y1[0];
    if youth_rating == 0 || youth_rating > 200 {
        return None;
    }

    let mut d1 = [0u8; 7]; // +1364..+1371 (dev=0, imp=2, eco=4, yrs=6)
    let mut d2 = [0u8; 7];
    let d_addr = object.checked_add(1364)?;
    if !read(d_addr, &mut d1) || !read(d_addr, &mut d2) || d1 != d2 {
        return None;
    }
    let development = d1[0];
    let game_importance = d1[2];
    let economy = d1[4];
    let years_to_gain_nationality = d1[6] as i8;
    if !(1..=3).contains(&development)
        || !(1..=4).contains(&game_importance)
        || economy > 20
        || !(-1..=50).contains(&years_to_gain_nationality)
    {
        return None;
    }

    let mut f1 = [0u8; 4]; // +576..+580 (pos=0, score=2..4)
    let mut f2 = [0u8; 4];
    let (fifa_position, fifa_score) = object
        .checked_add(576)
        .filter(|&a| read(a, &mut f1) && read(a, &mut f2) && f1 == f2)
        .map_or((0, 0), |_| {
            (f1[0], i16::from_le_bytes([f1[2], f1[3]]).clamp(0, 10_000))
        });

    Some(NationDetails {
        youth_rating,
        development,
        game_importance,
        economy,
        years_to_gain_nationality,
        fifa_position,
        fifa_score,
    })
}

/// Decode live Competition reputation (`+60` mode-3 `PA` codec) and previous reputation (`+62`).
#[cfg(any(windows, test))]
pub(crate) fn decode_competition_details(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    object: u32,
) -> Option<CompetitionDetails> {
    let addr = object.checked_add(60)?;
    let mut b1 = [0u8; 3];
    let mut b2 = [0u8; 3];
    if !read(addr, &mut b1) || !read(addr, &mut b2) || b1 != b2 {
        return None;
    }
    let raw_rep = u16::from_le_bytes([b1[0], b1[1]]);
    let reputation = crate::players::decode::decode_pa_mode3(raw_rep, addr);
    let previous_reputation = b1[2];
    if !(0..=200).contains(&reputation) || previous_reputation > 200 {
        return None;
    }
    Some(CompetitionDetails {
        reputation,
        previous_reputation,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode3_transforms_roundtrip_bit_exact_for_all_shifts() {
        for addr in (0x1000_0000u32..0x1000_0080).step_by(4) {
            for bal in [
                -250_000_000i32,
                -1,
                0,
                9_798_117,
                148_115_464,
                1_500_000_000,
            ] {
                let raw = encode_balance_mode3(bal, addr);
                assert_eq!(decode_balance_mode3(raw, addr), bal);
            }
            for cap in [0i32, 12_000, 38_000, 42_785, 75_797, 150_000, 500_000] {
                let raw = encode_stadium_cap_mode3(cap, addr);
                assert_eq!(decode_stadium_cap_mode3(raw, addr), cap);
            }
            for rep in [0i16, 1, 5_300, 8_350, 9_150, 10_000] {
                let raw = encode_team_rep_mode3(rep, addr);
                assert_eq!(decode_team_rep_mode3(raw, addr), rep);
            }
        }
    }
}
