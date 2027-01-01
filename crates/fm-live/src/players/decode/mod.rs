//! Exact-build FM2013 binary memory codecs for players, staff, contracts, and season stats.
use super::model::*;
use crate::ObservationMode;
use chrono::NaiveDate;
use serde::Deserialize;

// Exact-build coordinates corroborated by the prior file-derived RTTI discovery.
pub(crate) const PLAYER_MARKER_RVA: u32 = 34_118_796;
pub(crate) const DUAL_MARKER_RVA: u32 = 34_449_828;
pub(crate) const STAFF_MARKER_RVA: u32 = 34_078_900;
pub(crate) const STAFF_PERSON_OFFSET: u32 = 100;
pub(crate) const STAFF_DECORATED_NAME: &str = ".?AVACTUAL_NON_PLAYER@@";
pub(crate) const HUMAN_MARKER_RVA: u32 = 34_009_644;
pub(crate) const HUMAN_PERSON_OFFSET: u32 = 1644;
pub(crate) const HUMAN_DECORATED_NAME: &str = ".?AVHUMAN_NON_PLAYER@@";
pub(crate) const STADIUM_MARKER_RVA: u32 = 34_368_020;
pub(crate) const STADIUM_DECORATED_NAME: &str = ".?AVSTADIUM@@";
pub(crate) const NATION_MARKER_RVA: u32 = 34_123_580;
pub(crate) const NATION_DECORATED_NAME: &str = ".?AVNATION@@";
pub(crate) const COMP_MARKER_RVA: u32 = 33_348_804;
pub(crate) const COMP_DECORATED_NAME: &str = ".?AVCOMP@@";
pub(crate) const TEAM_MARKER_RVA: u32 = 34_116_580;
pub(crate) const TEAM_DECORATED_NAME: &str = ".?AVTEAM@@";
const PLAYER_STATS_INFO_VTABLE_RVA: u32 = 0x01FC_DBB8;
const PLAYER_STATS_VTABLE_RVA: u32 = 0x01FC_DBA0;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NativeKind {
    pub decorated_name: String,
    pub person_offset: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NativeKinds {
    pub player: NativeKind,
    pub player_staff: NativeKind,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScanLimits {
    pub max_bytes: u64,
    pub max_duration_ms: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BiographyLayout {
    birth_date_offset: u32,
    primary_nation_offset: u32,
    nation_id_offset: u32,
    nation_name_pointer_offset: u32,
}

impl BiographyLayout {
    pub(crate) fn valid(&self) -> bool {
        self.birth_date_offset == 80
            && self.primary_nation_offset == 108
            && self.nation_id_offset == 20
            && self.nation_name_pointer_offset == 32
    }
}

pub(crate) fn valid_layout(
    kinds: &NativeKinds,
    limits: &ScanLimits,
    attributes: &[AttributeDefinition],
    positions: &[PositionDefinition],
    image_size: u32,
) -> bool {
    let unique_offsets = |offsets: Vec<u32>, start: u32, end: u32, count: usize| {
        offsets.len() == count
            && offsets.iter().all(|offset| (start..=end).contains(offset))
            && offsets
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == count
    };
    let unique_keys = |keys: Vec<&str>, count| {
        keys.len() == count
            && keys.iter().all(|k| !k.is_empty() && k.len() <= 64)
            && keys
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == count
    };
    kinds.player.person_offset == 356
        && kinds.player.decorated_name == ".?AVACTUAL_PLAYER@@"
        && kinds.player_staff.person_offset == 452
        && kinds.player_staff.decorated_name == ".?AVACTUAL_PLAYER_AND_NON_PLAYER@@"
        && PLAYER_MARKER_RVA + 12 <= image_size
        && DUAL_MARKER_RVA + 12 <= image_size
        && (4..=1_073_741_824).contains(&limits.max_bytes)
        && (1..=20_000).contains(&limits.max_duration_ms)
        && unique_offsets(attributes.iter().map(|f| f.offset).collect(), 47, 100, 49)
        && unique_offsets(positions.iter().map(|f| f.offset).collect(), 32, 46, 15)
        && unique_keys(attributes.iter().map(|f| f.key.as_str()).collect(), 49)
        && unique_keys(positions.iter().map(|f| f.key.as_str()).collect(), 15)
        && attributes
            .iter()
            .all(|f| !f.source_name.is_empty() && f.source_name.len() <= 64)
        && positions
            .iter()
            .all(|f| !f.native_code.is_empty() && f.native_code.len() <= 4)
}

pub(crate) fn pointer(value: u32) -> Option<u32> {
    ((0x10000..=0xfffff000).contains(&value) && value.is_multiple_of(4)).then_some(value)
}

pub(crate) fn word(read: &mut impl FnMut(u32, &mut [u8]) -> bool, address: u32) -> Option<u32> {
    let mut buf = [0; 4];
    read(address, &mut buf).then(|| u32::from_le_bytes(buf))
}

fn name(read: &mut impl FnMut(u32, &mut [u8]) -> bool, slot: u32) -> Option<String> {
    let object = pointer(word(read, slot)?)?;
    let header = pointer(word(read, object.checked_add(40)?)?)?;
    let value = header_name(read, header, 64)?;
    if word(read, slot)? != object || word(read, object.checked_add(40)?)? != header {
        return None;
    }
    Some(value)
}

pub(crate) fn person_full_name(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
) -> Option<String> {
    let first = name(read, person.checked_add(92)?)?;
    let last = name(read, person.checked_add(96)?)?;
    Some(format!("{first} {last}"))
}

pub(crate) fn header_name(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    header: u32,
    maximum: u8,
) -> Option<String> {
    let header = pointer(header)?;
    let mut prefix = [0; 4];
    if !read(header, &mut prefix) || prefix[0] != 1 || !(1..=maximum).contains(&prefix[1]) {
        return None;
    }
    let mut bytes = [0; 256];
    let len = usize::from(prefix[1]) * 2;
    if !read(header.checked_add(4)?, &mut bytes[..len]) {
        return None;
    }
    let mut repeat = [0; 4];
    if !read(header, &mut repeat) || prefix != repeat {
        return None;
    }
    let units: Vec<_> = bytes[..len]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let result = String::from_utf16(&units).ok()?;
    (!result.trim().is_empty() && !result.chars().any(char::is_control)).then_some(result)
}

#[derive(PartialEq, Eq)]
struct Identity {
    uid: u32,
    sid: u32,
    first: String,
    last: String,
}

fn timed<T>(elapsed: Option<&mut std::time::Duration>, work: impl FnOnce() -> T) -> T {
    if let Some(elapsed) = elapsed {
        let start = std::time::Instant::now();
        let result = work();
        *elapsed += start.elapsed();
        result
    } else {
        work()
    }
}

fn identity(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    names: Option<&mut std::time::Duration>,
) -> Option<Identity> {
    let uid = word(read, person.checked_add(20)?)?;
    let sid = word(read, person.checked_add(24)?)?;
    if uid == 0
        || uid > i32::MAX as u32
        || sid > i32::MAX as u32
        || word(read, person.checked_add(28)?)? != uid
    {
        return None;
    }
    let (first, last) = timed(names, || {
        Some((
            name(read, person.checked_add(92)?)?,
            name(read, person.checked_add(96)?)?,
        ))
    })?;
    Some(Identity {
        uid,
        sid,
        first,
        last,
    })
}

fn linked_object(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    object: u32,
    id_offset: u32,
    name_offset: u32,
) -> Option<LinkedObject> {
    let id_slot = object.checked_add(id_offset)?;
    let name_slot = object.checked_add(name_offset)?;
    let uid = word(read, id_slot)?;
    let header = pointer(word(read, name_slot)?)?;
    let name = header_name(read, header, 128)?;
    if uid == 0
        || uid > i32::MAX as u32
        || word(read, id_slot)? != uid
        || word(read, name_slot)? != header
        || header_name(read, header, 128)? != name
    {
        return None;
    }
    Some(LinkedObject { uid, name })
}

fn team_pointer(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    base: u32,
    person: u32,
    kind: CandidateKind,
) -> Option<u32> {
    match kind {
        CandidateKind::Player => pointer(word(read, base.checked_add(664)?)?),
        CandidateKind::PlayerStaff => {
            let slot = base.checked_add(608)?;
            let begin = pointer(word(read, slot)?)?;
            let end = pointer(word(read, slot.checked_add(4)?)?)?;
            if !matches!(end.checked_sub(begin)?, 4 | 8 | 12 | 16) {
                return None;
            }
            let contract = pointer(word(read, begin)?)?;
            if word(read, contract.checked_add(4)?)? != person {
                return None;
            }
            let team = pointer(word(read, contract.checked_add(8)?)?)?;
            if word(read, slot)? != begin
                || word(read, slot.checked_add(4)?)? != end
                || word(read, begin)? != contract
                || word(read, contract.checked_add(4)?)? != person
                || word(read, contract.checked_add(8)?)? != team
            {
                return None;
            }
            Some(team)
        }
    }
}

fn club_from_team(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    team: u32,
) -> Option<LinkedObject> {
    let slot = team.checked_add(32)?;
    let club = pointer(word(read, slot)?)?;
    let value = linked_object(read, club, 20, 32)?;
    (word(read, slot)? == club).then_some(value)
}

pub(super) fn team_membership_from_team(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    team: u32,
) -> Option<PlayerTeamMembership> {
    let mut buf = [0u8; 48];
    if !read(team, &mut buf) {
        return None;
    }
    let uid = u32::from_le_bytes([buf[20], buf[21], buf[22], buf[23]]);
    let uid2 = u32::from_le_bytes([buf[28], buf[29], buf[30], buf[31]]);
    if uid == 0 || uid > i32::MAX as u32 || uid != uid2 {
        return None;
    }
    let team_type = buf[44];
    Some(PlayerTeamMembership {
        team_uid: uid,
        team_type,
        max_age: None,
    })
}

fn club_link(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    base: u32,
    person: u32,
    kind: CandidateKind,
) -> Option<(ClubLink, Option<PlayerTeamMembership>)> {
    let team = team_pointer(read, base, person, kind)?;
    let value = club_from_team(read, team)?;
    let membership = team_membership_from_team(read, team);
    if team_pointer(read, base, person, kind)? != team {
        return None;
    }
    Some((
        ClubLink {
            club: value,
            relation: match kind {
                CandidateKind::Player => ClubRelation::PlayerTeam,
                CandidateKind::PlayerStaff => ClubRelation::FirstContractTeam,
            },
        },
        membership,
    ))
}

mod entities;
pub(in crate::players) use entities::observed_contracts;
pub(crate) use entities::{
    competition_record, human_manager, nation_record, stadium, standalone_staff,
    team_record_with_club_ptr,
};

pub(crate) const HIDDEN_OFFSETS: [u32; 5] = [88, 91, 94, 95, 96];

pub(crate) const REPUTATION_HOME_OFFSET: u32 = 330;
pub(crate) const REPUTATION_CURRENT_OFFSET: u32 = 332;
pub(crate) const REPUTATION_WORLD_OFFSET: u32 = 334;
pub(crate) const CA_OFFSET: u32 = 336;
pub(crate) const PA_OFFSET: u32 = 338;
pub(crate) const WEIGHT_OFFSET: u32 = 340;
pub(crate) const HEIGHT_OFFSET: u32 = 342;
pub(crate) const CAPS_OFFSET: u32 = 328;
pub(crate) const PREFERRED_MOVES_OFFSET: u32 = 276;
pub(crate) const PERSONALITY_PTR_OFFSET: u32 = 112;
pub(crate) const PERSONALITY_BLOCK_OFFSET: u32 = 32;

pub(crate) fn decode_ca_mode3(raw: u16, eff_addr: u32) -> i16 {
    let shift = eff_addr & 15;
    let step1 = !raw.rotate_left(shift);
    let step2 = step1.rotate_right(12) ^ 47_114;
    step2.rotate_left(shift) as i16
}

pub(crate) fn decode_pa_mode3(raw: u16, eff_addr: u32) -> i16 {
    let shift = eff_addr & 15;
    let step1 = !(raw ^ 51_768);
    let step2 = step1.rotate_right(14) ^ 20_102;
    step2.rotate_left(shift) as i16
}

pub(crate) fn encode_ca_mode3(ca: i16, eff_addr: u32) -> u16 {
    let shift = eff_addr & 15;
    let step1 = (ca as u16).rotate_right(shift) ^ 47_114;
    let step2 = !step1.rotate_left(12);
    step2.rotate_right(shift)
}

pub(crate) fn encode_pa_mode3(pa: i16, eff_addr: u32) -> u16 {
    let shift = eff_addr & 15;
    let step1 = (pa as u16).rotate_right(shift) ^ 20_102;
    let step2 = !step1.rotate_left(14);
    step2 ^ 51_768
}

fn ability_and_vitals(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    base: u32,
    person: u32,
) -> (Option<AbilitySummary>, Option<PlayerVitals>) {
    let Some(block_addr) = base.checked_add(330) else {
        return (None, None);
    };
    let mut before = [0u8; 14];
    let mut after = [0u8; 14];
    if !read(block_addr, &mut before) || !read(block_addr, &mut after) || before != after {
        return (None, None);
    }
    let home_reputation = i16::from_le_bytes([before[0], before[1]]);
    let current_reputation = i16::from_le_bytes([before[2], before[3]]);
    let world_reputation = i16::from_le_bytes([before[4], before[5]]);
    let ca_raw = u16::from_le_bytes([before[6], before[7]]);
    let pa_raw = u16::from_le_bytes([before[8], before[9]]);
    let weight_kg = i16::from_le_bytes([before[10], before[11]]);
    let height_cm = i16::from_le_bytes([before[12], before[13]]);

    let ability =
        base.checked_add(336)
            .zip(base.checked_add(338))
            .and_then(|(ca_addr, pa_addr)| {
                let ca = decode_ca_mode3(ca_raw, ca_addr);
                let pa = decode_pa_mode3(pa_raw, pa_addr);
                let ca_ok = (0..=200).contains(&ca);
                let pa_ok = (0..=200).contains(&pa) || (-10..=-1).contains(&pa);
                (ca_ok && pa_ok).then_some(AbilitySummary {
                    current_ability: ca,
                    potential_ability: pa,
                })
            });

    let caps = person.checked_add(328).and_then(|caps_addr| {
        let mut c1 = [0u8; 4];
        let mut c2 = [0u8; 4];
        (read(caps_addr, &mut c1) && read(caps_addr, &mut c2) && c1 == c2).then_some(c1)
    });
    let preferred_moves = person
        .checked_add(PREFERRED_MOVES_OFFSET)
        .and_then(|ppm_addr| {
            let mut p1 = [0u8; 8];
            let mut p2 = [0u8; 8];
            (read(ppm_addr, &mut p1) && read(ppm_addr, &mut p2) && p1 == p2)
                .then(|| u64::from_le_bytes(p1))
        })
        .unwrap_or(0);
    let vitals = caps.and_then(|c| {
        let reps_ok = (0..=10_000).contains(&home_reputation)
            && (0..=10_000).contains(&current_reputation)
            && (0..=10_000).contains(&world_reputation);
        let body_ok = (0..=250).contains(&height_cm) && (0..=200).contains(&weight_kg);
        (reps_ok && body_ok).then_some(PlayerVitals {
            height_cm,
            weight_kg,
            home_reputation,
            current_reputation,
            world_reputation,
            int_caps: c[0],
            u21_caps: c[1],
            int_goals: c[2],
            u21_goals: c[3],
            preferred_moves,
        })
    });
    (ability, vitals)
}

fn hidden_attributes(first: &[u8; 69]) -> Option<HiddenAttributes> {
    let mut decoded = [0u8; 5];
    for (i, &offset) in HIDDEN_OFFSETS.iter().enumerate() {
        let raw = first[(offset - 32) as usize];
        if raw > 100 {
            return None;
        }
        decoded[i] = ((raw + 2) / 5).max(1);
    }
    Some(HiddenAttributes {
        dirtiness: decoded[0],
        consistency: decoded[1],
        important_matches: decoded[2],
        injury_proneness: decoded[3],
        versatility: decoded[4],
    })
}

fn personality(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
) -> Option<PersonalityAttributes> {
    let slot = person.checked_add(112)?;
    let ptr = pointer(word(read, slot)?)?;
    let start = ptr.checked_add(32)?;
    let mut before = [0u8; 8];
    let mut after = [0u8; 8];
    if !read(start, &mut before)
        || !read(start, &mut after)
        || before != after
        || word(read, slot)? != ptr
        || !before.iter().all(|&v| (1..=20).contains(&v))
    {
        return None;
    }
    Some(PersonalityAttributes {
        adaptability: before[0],
        ambition: before[1],
        loyalty: before[2],
        pressure: before[3],
        professionalism: before[4],
        sportsmanship: before[5],
        temperament: before[6],
        controversy: before[7],
    })
}

fn birth_date(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    layout: &BiographyLayout,
) -> Option<NaiveDate> {
    let slot = person.checked_add(layout.birth_date_offset)?;
    let mut before = [0; 4];
    let mut after = [0; 4];
    if !read(slot, &mut before) || !read(slot, &mut after) {
        return None;
    }
    crate::stable_date(before, after).ok()
}

fn nation(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    layout: &BiographyLayout,
) -> Option<LinkedObject> {
    let slot = person.checked_add(layout.primary_nation_offset)?;
    let object = pointer(word(read, slot)?)?;
    let value = linked_object(
        read,
        object,
        layout.nation_id_offset,
        layout.nation_name_pointer_offset,
    )?;
    (word(read, slot)? == object).then_some(value)
}

fn decode_season_stat_line(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    ptr: u32,
    stats_vtable: u32,
) -> Option<SeasonStatLine> {
    let ptr = pointer(ptr)?;
    let mut first = [0u8; 0x68];
    let mut second = [0u8; 0x68];
    if !read(ptr, &mut first) || !read(ptr, &mut second) || first != second {
        return None;
    }
    let vt = u32::from_le_bytes(first[0..4].try_into().ok()?);
    if vt != stats_vtable {
        return None;
    }
    let u16_at = |off: usize| u16::from_le_bytes([first[off], first[off + 1]]);
    let penalties_taken = u16_at(0x14);
    let penalties_scored = u16_at(0x16);
    if penalties_scored > penalties_taken {
        return None;
    }
    Some(SeasonStatLine {
        starts: u16_at(0x0C),
        subs: u16_at(0x0E),
        goals: u16_at(0x10),
        goals_conceded: u16_at(0x12),
        penalties_taken,
        penalties_scored,
        assists: u16_at(0x18),
        yellow_cards: u16_at(0x22),
        red_cards: u16_at(0x24),
        player_of_match: u16_at(0x26),
        minutes: u16_at(0x3E),
        rating_sum_x10: u16_at(0x40),
        clean_sheets: u16_at(0x42),
        rated_appearances: u16_at(0x54),
        extended: Default::default(),
    })
}

fn decode_season_stats(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    base: u32,
    marker: u32,
    kind: CandidateKind,
    competitive_only: bool,
) -> Option<PlayerSeasonStats> {
    let marker_rva = match kind {
        CandidateKind::Player => PLAYER_MARKER_RVA,
        CandidateKind::PlayerStaff => DUAL_MARKER_RVA,
    };
    let image_base = marker.checked_sub(marker_rva)?;
    let info_vt = image_base.checked_add(PLAYER_STATS_INFO_VTABLE_RVA)?;
    let stats_vt = image_base.checked_add(PLAYER_STATS_VTABLE_RVA)?;
    let info_slot = base.checked_add(252)?;
    let info_ptr = pointer(word(read, info_slot)?)?;
    let mut first = [0u8; 0x4C];
    let mut second = [0u8; 0x4C];
    if !read(info_ptr, &mut first) || !read(info_ptr, &mut second) || first != second {
        return None;
    }
    let vt = u32::from_le_bytes(first[0..4].try_into().ok()?);
    if vt != info_vt {
        return None;
    }
    let scope = |read: &mut dyn FnMut(u32, &mut [u8]) -> bool,
                 off: usize|
     -> Option<Option<SeasonStatLine>> {
        let ptr = u32::from_le_bytes(first[off..off + 4].try_into().ok()?);
        if ptr == 0 {
            return Some(None);
        }
        decode_season_stat_line(&mut |a, b| read(a, b), ptr, stats_vt).map(Some)
    };
    let mut stats = PlayerSeasonStats {
        competitive: scope(read, 0x40)?,
        ..PlayerSeasonStats::default()
    };
    if !competitive_only {
        stats.friendlies = scope(read, 0x2C)?;
        stats.league = scope(read, 0x30)?;
        stats.cup = scope(read, 0x34)?;
        stats.continental = scope(read, 0x38)?;
        stats.international = scope(read, 0x3C)?;
    }
    // Revalidate both container slot and all scope pointers after decoding.
    let mut after = [0u8; 0x4C];
    (word(read, info_slot)? == info_ptr && read(info_ptr, &mut after) && after == first)
        .then_some(stats)
}

/// Identity and field stability checks precede projection. In public mode
/// restricted exact ratings, biography and nation never enter the output.
#[cfg(test)]
pub(crate) fn candidate(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    marker: u32,
    kind: CandidateKind,
    profile: &crate::Profile,
    mode: ObservationMode,
) -> Option<CandidatePlayer> {
    candidate_with_anchor(read, person, marker, kind, profile, mode, PlayerFields::ALL)
        .map(|(player, _)| player)
}

pub(crate) fn candidate_with_anchor(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    marker: u32,
    kind: CandidateKind,
    profile: &crate::Profile,
    mode: ObservationMode,
    fields: PlayerFields,
) -> Option<(CandidatePlayer, crate::ObjectAnchor)> {
    candidate_profiled(read, person, marker, kind, profile, mode, (fields, None))
}

pub(crate) fn candidate_profiled(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    marker: u32,
    kind: CandidateKind,
    profile: &crate::Profile,
    mode: ObservationMode,
    (fields, mut timing): (PlayerFields, Option<&mut crate::ScanTiming>),
) -> Option<(CandidatePlayer, crate::ObjectAnchor)> {
    let layout = match kind {
        CandidateKind::Player => &profile.native_kinds.player,
        CandidateKind::PlayerStaff => &profile.native_kinds.player_staff,
    };
    let person = pointer(person)?;
    let base = pointer(person.checked_sub(layout.person_offset)?)?;
    if word(read, person)? != marker {
        return None;
    }
    let first_name_ptr = pointer(word(read, person.checked_add(92)?)?)?;
    let last_name_ptr = pointer(word(read, person.checked_add(96)?)?)?;
    let before = identity(
        read,
        person,
        timing.as_deref_mut().map(|scan| &mut scan.player_names),
    )?;
    let attr_slot = base.checked_add(228)?;
    let attr = pointer(word(read, attr_slot)?)?;
    let mut first = [0u8; 69];
    let mut second = [0u8; 69];
    let start = attr.checked_add(32)?;
    if !read(start, &mut first) {
        return None;
    }
    let fields = fields.for_mode(mode);
    let (club, team) = match timed(
        timing
            .as_deref_mut()
            .map(|scan| &mut scan.player_club_links),
        || club_link(read, base, person, kind),
    ) {
        Some((c, t)) => (Some(c), t),
        None => (None, None),
    };
    let season = fields.contains(PlayerFields::SEASON);
    let season_stats = if season || fields.contains(PlayerFields::COMPETITIVE) {
        decode_season_stats(read, base, marker, kind, !season).map(Box::new)
    } else {
        None
    };
    let editor = if fields.has_private_groups() {
        let mut ratings = [0; 49];
        let mut positions = [0; 15];
        if fields.contains(PlayerFields::RATINGS) {
            for (rating, f) in ratings.iter_mut().zip(&profile.attributes) {
                let raw = first[(f.offset - 32) as usize];
                // Candidate scale from the independent reference comparison.
                if raw > 100 {
                    return None;
                }
                *rating = ((raw + 2) / 5).max(1);
            }
            for (position, f) in positions.iter_mut().zip(&profile.positions) {
                *position = first[(f.offset - 32) as usize];
            }
        }
        let (ability, vitals) = if fields.contains(PlayerFields::ABILITY) {
            ability_and_vitals(read, base, person)
        } else {
            (None, None)
        };
        let (dynamic, active_injuries, active_bans) = if fields.contains(PlayerFields::ABILITY) {
            let dyn_state = crate::entities::decode_player_dynamic(read, base);
            let injuries = if dyn_state.is_some_and(|d| d.injury_count > 0) {
                crate::entities::decode_player_injuries(read, base)
            } else {
                Vec::new()
            };
            let bans = if dyn_state.is_some_and(|d| d.ban_count > 0) {
                crate::person_meta::decode_player_bans(read, base)
            } else {
                Vec::new()
            };
            (dyn_state, injuries, bans)
        } else {
            (None, Vec::new(), Vec::new())
        };
        let staff_data = if kind == CandidateKind::PlayerStaff
            && (fields.contains(PlayerFields::ABILITY)
                || fields.contains(PlayerFields::PERSONALITY))
        {
            base.checked_add(352)
                .and_then(|sb| crate::entities::decode_staff_ability_and_ratings(read, sb))
        } else {
            None
        };
        let staff_roles = if kind == CandidateKind::PlayerStaff
            && (fields.contains(PlayerFields::ABILITY)
                || fields.contains(PlayerFields::PERSONALITY))
        {
            crate::staff_roles::decode_staff_roles(read, person)
        } else {
            None
        };
        let biography = fields.contains(PlayerFields::BIOGRAPHY);
        let personality_requested = fields.contains(PlayerFields::PERSONALITY);
        let ratings_fingerprint = fields.contains(PlayerFields::RATINGS).then(|| {
            use sha2::{Digest, Sha256};
            let mut hash = Sha256::new();
            for field in &profile.attributes {
                hash.update([first[(field.offset - 32) as usize]]);
            }
            hash.update(positions);
            hash.finalize().into()
        });
        Some(Box::new(EditorValues {
            ratings_fingerprint,
            ratings,
            positions,
            ability,
            hidden: personality_requested
                .then(|| hidden_attributes(&first))
                .flatten(),
            personality: personality_requested
                .then(|| personality(read, person))
                .flatten(),
            vitals,
            dynamic,
            active_injuries,
            active_bans,
            spoken_languages: if biography {
                crate::person_meta::decode_spoken_languages(read, person)
            } else {
                Vec::new()
            },
            relations: if biography {
                crate::person_meta::decode_person_relations(read, person)
            } else {
                Vec::new()
            },
            staff_data,
            staff_roles,
            birth_date: biography
                .then(|| birth_date(read, person, &profile.biography))
                .flatten(),
            primary_nation: biography
                .then(|| nation(read, person, &profile.biography))
                .flatten(),
            contracts: fields
                .contains(PlayerFields::CONTRACTS)
                .then(|| observed_contracts(read, base, person, kind))
                .flatten()
                .unwrap_or(ContractObservation::Unavailable),
        }))
    } else {
        None
    };
    if !read(start, &mut second)
        || !profile.attributes.iter().all(|f| {
            let index = (f.offset - 32) as usize;
            first[index] == second[index] && first[index] <= 100
        })
        || !profile.positions.iter().all(|f| {
            let index = (f.offset - 32) as usize;
            first[index] == second[index] && first[index] <= 20
        })
        || (mode == ObservationMode::EditorPreview
            && !HIDDEN_OFFSETS.iter().all(|&offset| {
                let index = (offset - 32) as usize;
                first[index] == second[index] && first[index] <= 100
            }))
        || before != identity(read, person, timing.map(|scan| &mut scan.player_names))?
        || word(read, person.checked_add(92)?)? != first_name_ptr
        || word(read, person.checked_add(96)?)? != last_name_ptr
        || word(read, attr_slot)? != attr
        || word(read, person)? != marker
    {
        return None;
    }
    let anchor = crate::ObjectAnchor {
        person,
        base,
        marker,
        uid: before.uid,
        sid: before.sid,
        attr,
        first_name: first_name_ptr,
        last_name: last_name_ptr,
    };
    Some((
        CandidatePlayer {
            uid: before.uid,
            name: format!("{} {}", before.first, before.last),
            kind,
            club,
            team,
            world: crate::FootballWorld::Men,
            season_stats,
            editor,
        },
        anchor,
    ))
}
