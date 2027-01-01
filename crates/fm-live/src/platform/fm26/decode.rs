//! Clean-room 64-bit entity decoders for Football Manager 26 (`26.3.2+2329565`).
//!
//! Reads directly from `game_plugin.dll`'s verified static `DATABASE_TABLE<T>` pointer tables
//! using [`super::memory::PageCache`], which is dropped immediately after indexing.

use super::{
    memory::{
        BOARD_CONTRACT_VTABLE_RVA, DUAL_NON_PLAYER_OFFSET, DUAL_PERSON_OFFSET, FIN_BALANCE_OFF,
        FM26_HIDDEN_OFFSETS, Fm26Anchors, Fm26ClubAnchor, Fm26PlayerAnchor, Fm26StadiumAnchor,
        Fm26StaffAnchor, HUMAN_PERSON_OFFSET, PLAYER_PERSON_OFFSET, PageCache, STAFF_PERSON_OFFSET,
        decode_fm26_active_injuries, decode_fm26_date, decode_fm26_staff_world_and_board,
        decode_player_season_stats, read_db_table_ptrs, read_name_obj, read_si_string,
        read_u64_direct, record_team_squad_members, scale5_display, valid_ptr64,
    },
    profile::Fm26Profile,
};
use crate::{
    AbilitySummary, CandidateKind, CandidatePlayer, ClubDetails, ClubFacilities, ClubFinance,
    ClubIndex, ClubLink, ClubRelation, CompetitionDetails, ContractObservation, EditorValues,
    GraphDiagnostics, HiddenAttributes, LinkedObject, LiveError, ObservationMode,
    ObservedCompetition, ObservedContract, ObservedNation, ObservedStadium, ObservedStaff,
    ObservedTeam, PersonalityAttributes, PlayerDynamic, PlayerFields, PlayerTeamMembership,
    PlayerVitals, RosterObservation, ScanStop, ScanTiming, StadiumDetails, StaffAbilityAndRatings,
    StaffEditorValues, check_cancel,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    os::windows::io::OwnedHandle,
    sync::atomic::AtomicBool,
    time::Instant,
};

fn decode_staff_ratings(
    read: &mut impl FnMut(u64, &mut [u8]) -> bool,
    staff_base: u64,
) -> Option<StaffAbilityAndRatings> {
    let mut buf = [0u8; 0xE0];
    if !read(staff_base, &mut buf) {
        return None;
    }
    let home_reputation = i16::from_le_bytes([buf[0xD4], buf[0xD5]]);
    let current_reputation = i16::from_le_bytes([buf[0xD6], buf[0xD7]]);
    let world_reputation = i16::from_le_bytes([buf[0xD8], buf[0xD9]]);
    let current_ability = i16::from_le_bytes([buf[0xDA], buf[0xDB]]);
    let potential_ability = i16::from_le_bytes([buf[0xDC], buf[0xDD]]);
    if !(0..=10_000).contains(&home_reputation)
        || !(0..=10_000).contains(&current_reputation)
        || !(0..=10_000).contains(&world_reputation)
        || !(0..=200).contains(&current_ability)
        || !(0..=200).contains(&potential_ability)
    {
        return None;
    }
    let direct = |v: u8| (v <= 20).then(|| v.max(1));
    Some(StaffAbilityAndRatings {
        current_ability,
        potential_ability,
        home_reputation,
        current_reputation,
        world_reputation,
        adaptability: scale5_display(buf[0x12])?,
        level_of_discipline: direct(buf[0x14])?,
        working_with_youngsters: direct(buf[0x1C])?,
        determination: scale5_display(buf[0x1D])?,
        player_coaching: scale5_display(buf[0x2A])?,
        goalkeepers: scale5_display(buf[0x2B])?,
        judging_player_ability: scale5_display(buf[0x2C])?,
        judging_player_potential: scale5_display(buf[0x2D])?,
        man_management: scale5_display(buf[0x2E])?,
        motivating: scale5_display(buf[0x2F])?,
        physiotherapy: scale5_display(buf[0x30])?,
        tactical_knowledge: scale5_display(buf[0x31])?,
        attacking: scale5_display(buf[0x32])?,
        defending: scale5_display(buf[0x33])?,
        fitness: scale5_display(buf[0x34])?,
        mental: scale5_display(buf[0x35])?,
        technical: scale5_display(buf[0x36])?,
        tactical: scale5_display(buf[0x37])?,
    })
}

fn decode_personality(bytes: &[u8]) -> Option<PersonalityAttributes> {
    if bytes.len() < 8 || bytes.iter().any(|&b| b > 20) {
        return None;
    }
    let c = |v: u8| v.max(1);
    Some(PersonalityAttributes {
        adaptability: c(bytes[0]),
        ambition: c(bytes[1]),
        loyalty: c(bytes[2]),
        pressure: c(bytes[3]),
        professionalism: c(bytes[4]),
        sportsmanship: c(bytes[5]),
        temperament: c(bytes[6]),
        controversy: c(bytes[7]),
    })
}

fn resolve_club_from_team(
    read: &mut impl FnMut(u64, &mut [u8]) -> bool,
    team_ptr: u64,
    club_by_team: Option<&HashMap<u64, LinkedObject>>,
) -> Option<LinkedObject> {
    if let Some(map) = club_by_team {
        return map.get(&team_ptr).cloned();
    }
    let tp = valid_ptr64(team_ptr)?;
    let mut tb = [0u8; 0x38];
    if !read(tp, &mut tb) {
        return None;
    }
    let cp = valid_ptr64(u64::from_le_bytes(tb[0x30..0x38].try_into().ok()?))?;
    let mut cb = [0u8; 0xD0];
    if !read(cp, &mut cb) {
        return None;
    }
    let cuid = u32::from_le_bytes([cb[12], cb[13], cb[14], cb[15]]);
    let short_p = u64::from_le_bytes(cb[0xC8..0xD0].try_into().ok()?);
    let full_p = u64::from_le_bytes(cb[0xC0..0xC8].try_into().ok()?);
    let cname = read_si_string(read, short_p, 128).or_else(|| read_si_string(read, full_p, 128))?;
    (cuid != 0).then_some(LinkedObject {
        uid: cuid,
        name: cname,
    })
}

fn decode_contract(
    read: &mut impl FnMut(u64, &mut [u8]) -> bool,
    contract_ptr: u64,
    expected_vt: u64,
    club_by_team: Option<&HashMap<u64, LinkedObject>>,
) -> Option<ObservedContract> {
    let contract_ptr = valid_ptr64(contract_ptr)?;
    let mut buf = [0u8; 0x60];
    if !read(contract_ptr, &mut buf) {
        return None;
    }
    if u64::from_le_bytes(buf[0..8].try_into().ok()?) != expected_vt {
        return None;
    }
    let team_ptr = u64::from_le_bytes(buf[0x10..0x18].try_into().ok()?);
    let club = resolve_club_from_team(read, team_ptr, club_by_team);
    let raw_wage = i32::from_le_bytes(buf[0x20..0x24].try_into().ok()?);
    let weekly_wage_gbp = (0..=5_000_000).contains(&raw_wage).then_some(raw_wage);
    let job_type = Some(buf[0x24]);
    let start_date = decode_fm26_date([buf[0x44], buf[0x45], buf[0x46], buf[0x47]]);
    let expiry_date = decode_fm26_date([buf[0x48], buf[0x49], buf[0x4A], buf[0x4B]]);
    Some(ObservedContract {
        club,
        start_date,
        expiry_date,
        weekly_wage_gbp,
        squad_number: None,
        job_type,
        team_status: None,
        happiness: None,
        clauses: Vec::new(),
    })
}

fn person_full_name(
    read: &mut impl FnMut(u64, &mut [u8]) -> bool,
    person_buf: &[u8],
) -> Option<String> {
    let fn_ptr = u64::from_le_bytes(person_buf[0x50..0x58].try_into().ok()?);
    let ln_ptr = u64::from_le_bytes(person_buf[0x58..0x60].try_into().ok()?);
    let cn_ptr = u64::from_le_bytes(person_buf[0x60..0x68].try_into().ok()?);
    if let Some(common) = read_name_obj(read, cn_ptr) {
        return Some(common);
    }
    let first = read_name_obj(read, fn_ptr).unwrap_or_default();
    let last = read_name_obj(read, ln_ptr).unwrap_or_default();
    let combined = match (first.is_empty(), last.is_empty()) {
        (false, false) => format!("{first} {last}"),
        (false, true) => first,
        (true, false) => last,
        (true, true) => return None,
    };
    Some(combined)
}

/// Decodes full `EditorValues` for one FM26 `ACTUAL_PLAYER` or `ACTUAL_PLAYER_AND_NON_PLAYER`.
pub(crate) fn decode_player_editor(
    read: &mut impl FnMut(u64, &mut [u8]) -> bool,
    anchor: &Fm26PlayerAnchor,
    profile: &Fm26Profile,
    game_plugin_base: u64,
    fields: PlayerFields,
    nation_by_ptr: Option<&HashMap<u64, LinkedObject>>,
    club_by_team: Option<&HashMap<u64, LinkedObject>>,
) -> Option<EditorValues> {
    let mut base_buf = [0u8; 0x280];
    let mut person_buf = [0u8; 0x140];
    if !read(anchor.base, &mut base_buf) || !read(anchor.person, &mut person_buf) {
        return None;
    }
    if u64::from_le_bytes(person_buf[0..8].try_into().ok()?) != anchor.person_vt {
        return None;
    }
    if u32::from_le_bytes(person_buf[0x0C..0x10].try_into().ok()?) != anchor.uid {
        return None;
    }

    let mut positions = [1u8; 15];
    for (i, pos) in profile.positions.iter().enumerate() {
        let raw = base_buf[pos.offset as usize];
        positions[i] = raw.clamp(1, 20);
    }
    let mut ratings = [1u8; 49];
    let mut hash = Sha256::new();
    hash.update(positions);
    for (i, attr) in profile.attributes.iter().enumerate() {
        let raw = base_buf[attr.offset as usize];
        hash.update([raw]);
        ratings[i] = scale5_display(raw)?;
    }
    let ratings_fingerprint = Some(hash.finalize().into());

    let ca = i16::from_le_bytes([base_buf[0x264], base_buf[0x265]]);
    let pa = i16::from_le_bytes([base_buf[0x266], base_buf[0x267]]);
    let ability =
        ((0..=200).contains(&ca) && (-10..=200).contains(&pa)).then_some(AbilitySummary {
            current_ability: ca,
            potential_ability: pa,
        });

    let mut hidden_vals = [1u8; 5];
    let mut hidden_ok = true;
    for (i, &off) in FM26_HIDDEN_OFFSETS.iter().enumerate() {
        if let Some(v) = scale5_display(base_buf[off as usize]) {
            hidden_vals[i] = v;
        } else {
            hidden_ok = false;
            break;
        }
    }
    let hidden = hidden_ok.then_some(HiddenAttributes {
        dirtiness: hidden_vals[0],
        consistency: hidden_vals[1],
        important_matches: hidden_vals[2],
        injury_proneness: hidden_vals[3],
        versatility: hidden_vals[4],
    });

    let personality = decode_personality(&person_buf[0x70..0x78]);
    let birth_date = decode_fm26_date([
        person_buf[0x88],
        person_buf[0x89],
        person_buf[0x8A],
        person_buf[0x8B],
    ]);

    let nation_ptr = u64::from_le_bytes(person_buf[0x68..0x70].try_into().ok()?);
    let primary_nation = if let Some(map) = nation_by_ptr {
        map.get(&nation_ptr).cloned()
    } else if let Some(np) = valid_ptr64(nation_ptr) {
        let mut nb = [0u8; 0x20];
        if read(np, &mut nb) {
            let nuid = u32::from_le_bytes([nb[12], nb[13], nb[14], nb[15]]);
            let sptr = u64::from_le_bytes(nb[0x18..0x20].try_into().ok()?);
            read_si_string(read, sptr, 80).map(|name| LinkedObject { uid: nuid, name })
        } else {
            None
        }
    } else {
        None
    };

    let height_cm = i16::from_le_bytes([base_buf[0x22E], base_buf[0x22F]]);
    let home_rep = i16::from_le_bytes([base_buf[0x25E], base_buf[0x25F]]);
    let curr_rep = i16::from_le_bytes([base_buf[0x260], base_buf[0x261]]);
    let world_rep = i16::from_le_bytes([base_buf[0x262], base_buf[0x263]]);
    let int_caps = u16::from_le_bytes([person_buf[0x134], person_buf[0x135]]).min(255) as u8;
    let int_goals = u16::from_le_bytes([person_buf[0x136], person_buf[0x137]]).min(255) as u8;
    let preferred_moves = u64::from_le_bytes(person_buf[0xC0..0xC8].try_into().ok()?);
    let vitals = ((0..=250).contains(&height_cm)
        && (0..=10_000).contains(&home_rep)
        && (0..=10_000).contains(&curr_rep)
        && (0..=10_000).contains(&world_rep))
    .then_some(PlayerVitals {
        height_cm,
        weight_kg: 0, // FM26 removed player weight
        home_reputation: home_rep,
        current_reputation: curr_rep,
        world_reputation: world_rep,
        int_caps,
        int_goals,
        u21_caps: 0,
        u21_goals: 0,
        preferred_moves,
    });

    let sharpness = i16::from_le_bytes([base_buf[0x258], base_buf[0x259]]);
    let jadedness = i16::from_le_bytes([base_buf[0x25A], base_buf[0x25B]]);
    let condition = i16::from_le_bytes([base_buf[0x25C], base_buf[0x25D]]);
    let morale = base_buf[0x26C];
    let raw_asking = i32::from_le_bytes([
        base_buf[0x240],
        base_buf[0x241],
        base_buf[0x242],
        base_buf[0x243],
    ]);
    let raw_value = i32::from_le_bytes([
        base_buf[0x234],
        base_buf[0x235],
        base_buf[0x236],
        base_buf[0x237],
    ]);
    let active_injuries = decode_fm26_active_injuries(read, anchor.base);
    let injury_count = active_injuries.len().min(u8::MAX as usize) as u8;
    let dynamic = ((0..=10_000).contains(&condition)
        && (0..=10_000).contains(&sharpness)
        && (1..=20).contains(&morale))
    .then_some(PlayerDynamic {
        condition_x100: condition,
        match_sharpness_x100: sharpness,
        jadedness,
        morale,
        market_value_gbp: raw_value.max(0),
        asking_price_gbp: (raw_asking >= 0).then_some(raw_asking),
        injury_count,
        ban_count: 0,
    });

    let contracts = if fields.contains(PlayerFields::CONTRACTS) {
        let cptr = u64::from_le_bytes(person_buf[0xA8..0xB0].try_into().ok()?);
        if cptr == 0 {
            ContractObservation::EmptyVector
        } else {
            let expected_vt =
                game_plugin_base.wrapping_add(u64::from(profile.vtables.full_contract_rva));
            match decode_contract(read, cptr, expected_vt, club_by_team) {
                Some(contract) => ContractObservation::Observed(vec![contract]),
                None => ContractObservation::Unavailable,
            }
        }
    } else {
        ContractObservation::Unavailable
    };

    let staff_data = (anchor.kind == CandidateKind::PlayerStaff)
        .then(|| decode_staff_ratings(read, anchor.base.wrapping_add(DUAL_NON_PLAYER_OFFSET)))
        .flatten();

    Some(EditorValues {
        ratings_fingerprint,
        ratings,
        positions,
        ability,
        hidden,
        personality,
        vitals,
        dynamic,
        active_injuries,
        active_bans: Vec::new(),
        spoken_languages: Vec::new(),
        relations: Vec::new(),
        staff_data,
        staff_roles: None,
        birth_date,
        primary_nation,
        contracts,
    })
}

/// Scans all FM26 `DATABASE_TABLE<T>` pointer tables into a complete [`RosterObservation`].
pub(crate) fn scan_fm26_tables(
    process: &OwnedHandle,
    game_plugin_base: u64,
    profile: &Fm26Profile,
    mode: ObservationMode,
    cancel: &AtomicBool,
) -> Result<(RosterObservation, Fm26Anchors, ScanTiming), LiveError> {
    let mut timing = ScanTiming::default();
    let t_start = Instant::now();
    let mut cache = PageCache::new(process);
    let mut diag = GraphDiagnostics::default();
    let mut anchors = Fm26Anchors::default();

    let vt_nation = game_plugin_base.wrapping_add(u64::from(profile.vtables.nation_rva));
    let vt_club = game_plugin_base.wrapping_add(u64::from(profile.vtables.club_rva));
    let vt_stad = game_plugin_base.wrapping_add(u64::from(profile.vtables.stadium_rva));
    let vt_comp = game_plugin_base.wrapping_add(u64::from(profile.vtables.comp_rva));
    let vt_team = game_plugin_base.wrapping_add(u64::from(profile.vtables.team_rva));
    let vt_contract = game_plugin_base.wrapping_add(u64::from(profile.vtables.full_contract_rva));
    let vt_board_contract = game_plugin_base.wrapping_add(u64::from(BOARD_CONTRACT_VTABLE_RVA));
    let vt_player_person =
        game_plugin_base.wrapping_add(u64::from(profile.vtables.actual_player_person_rva));
    let vt_dual_person = game_plugin_base.wrapping_add(u64::from(profile.vtables.dual_person_rva));
    let vt_staff_person =
        game_plugin_base.wrapping_add(u64::from(profile.vtables.staff_person_rva));
    let vt_human_person =
        game_plugin_base.wrapping_add(u64::from(profile.vtables.human_person_rva));

    // 1. Nations
    check_cancel(cancel)?;
    let (_, nation_ptrs) =
        read_db_table_ptrs(process, game_plugin_base, profile.roots.nation_table_rva)?;
    let mut nations = Vec::with_capacity(nation_ptrs.len());
    let mut nation_by_ptr = HashMap::<u64, LinkedObject>::with_capacity(nation_ptrs.len());
    for ptr in nation_ptrs {
        diag.nation.encountered += 1;
        let mut buf = [0u8; 0x30];
        if !cache.read(ptr, &mut buf)
            || u64::from_le_bytes(buf[0..8].try_into().unwrap_or([0; 8])) != vt_nation
        {
            diag.nation.rejected += 1;
            continue;
        }
        let uid = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let sptr = u64::from_le_bytes(buf[0x18..0x20].try_into().unwrap_or([0; 8]));
        let Some(name) = read_si_string(&mut |a, b| cache.read(a, b), sptr, 96) else {
            diag.nation.rejected += 1;
            continue;
        };
        if uid == 0 {
            diag.nation.rejected += 1;
            continue;
        }
        nation_by_ptr.insert(
            ptr,
            LinkedObject {
                uid,
                name: name.clone(),
            },
        );
        nations.push(ObservedNation {
            uid,
            name,
            details: None,
        });
        diag.nation.accepted += 1;
    }
    nations.sort_unstable_by_key(ObservedNation::uid);

    // 2. Stadiums
    check_cancel(cancel)?;
    let (_, stad_ptrs) =
        read_db_table_ptrs(process, game_plugin_base, profile.roots.stadium_table_rva)?;
    let mut stadiums = Vec::with_capacity(stad_ptrs.len());
    let mut stadium_uid_by_ptr = HashMap::<u64, u32>::with_capacity(stad_ptrs.len());
    for ptr in stad_ptrs {
        diag.stadium.encountered += 1;
        let mut buf = [0u8; 0xB0];
        if !cache.read(ptr, &mut buf)
            || u64::from_le_bytes(buf[0..8].try_into().unwrap_or([0; 8])) != vt_stad
        {
            diag.stadium.rejected += 1;
            continue;
        }
        let uid = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let sptr = u64::from_le_bytes(buf[0x40..0x48].try_into().unwrap_or([0; 8]));
        let Some(name) = read_si_string(&mut |a, b| cache.read(a, b), sptr, 128) else {
            diag.stadium.rejected += 1;
            continue;
        };
        if uid == 0 {
            diag.stadium.rejected += 1;
            continue;
        }
        let cap = u32::from_le_bytes([buf[0x7C], buf[0x7D], buf[0x7E], buf[0x7F]]);
        let seat = u32::from_le_bytes([buf[0x80], buf[0x81], buf[0x82], buf[0x83]]);
        let used = u32::from_le_bytes([buf[0x84], buf[0x85], buf[0x86], buf[0x87]]);
        let exp = u32::from_le_bytes([buf[0x8C], buf[0x8D], buf[0x8E], buf[0x8F]]);
        let cond = i16::from_le_bytes([buf[0xA8], buf[0xA9]]);
        let details = (cap <= 500_000).then(|| StadiumDetails {
            capacity: cap as i32,
            seating_capacity: seat.min(500_000) as i32,
            used_capacity: used.min(500_000) as i32,
            all_seater_capacity: seat.min(500_000) as i32,
            expansion_capacity: exp.min(500_000) as i32,
            owner_club_uid: None,
            build_date: None,
            pitch_condition: cond.clamp(0, 200) as u8,
            pitch_type: 0,
            decay: 0,
            extras: 0,
        });
        stadium_uid_by_ptr.insert(ptr, uid);
        anchors.stadiums.insert(
            uid,
            Fm26StadiumAnchor {
                uid,
                stadium_ptr: ptr,
                stadium_vt: vt_stad,
            },
        );
        stadiums.push(ObservedStadium { uid, name, details });
        diag.stadium.accepted += 1;
    }
    stadiums.sort_unstable_by_key(ObservedStadium::uid);

    // 3. Clubs + Club Finance
    check_cancel(cancel)?;
    let (_, club_ptrs) =
        read_db_table_ptrs(process, game_plugin_base, profile.roots.club_table_rva)?;
    let mut club_by_ptr = HashMap::<u64, LinkedObject>::with_capacity(club_ptrs.len());
    let mut club_details_by_uid = BTreeMap::<u32, ClubDetails>::new();
    let mut club_by_team = HashMap::<u64, LinkedObject>::with_capacity(club_ptrs.len() * 2);
    for ptr in club_ptrs {
        let mut buf = [0u8; 0x170];
        if !cache.read(ptr, &mut buf)
            || u64::from_le_bytes(buf[0..8].try_into().unwrap_or([0; 8])) != vt_club
        {
            continue;
        }
        let uid = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        if uid == 0 {
            continue;
        }
        let full_p = u64::from_le_bytes(buf[0xC0..0xC8].try_into().unwrap_or([0; 8]));
        let short_p = u64::from_le_bytes(buf[0xC8..0xD0].try_into().unwrap_or([0; 8]));
        let short_name = read_si_string(&mut |a, b| cache.read(a, b), short_p, 128);
        let full_name = read_si_string(&mut |a, b| cache.read(a, b), full_p, 128);
        let Some(name) = short_name.clone().or(full_name) else {
            continue;
        };
        let linked = LinkedObject {
            uid,
            name: name.clone(),
        };
        club_by_ptr.insert(ptr, linked.clone());

        let nation_ptr = u64::from_le_bytes(buf[0xD8..0xE0].try_into().unwrap_or([0; 8]));
        let nation_uid = nation_by_ptr.get(&nation_ptr).map(LinkedObject::uid);
        let rep = i16::from_le_bytes([buf[0x168], buf[0x169]]);
        let reputation = (0..=10_000).contains(&rep).then_some(rep);

        // Resolve Teams vector (+0x18..+0x20) -> first team's stadium (+0x78) & club_by_team mapping
        let tbeg = u64::from_le_bytes(buf[0x18..0x20].try_into().unwrap_or([0; 8]));
        let tend = u64::from_le_bytes(buf[0x20..0x28].try_into().unwrap_or([0; 8]));
        let mut stadium_uid = None;
        if let (Some(b), Some(e)) = (valid_ptr64(tbeg), valid_ptr64(tend))
            && e > b
            && (e - b) <= 64
            && (e - b).is_multiple_of(8)
        {
            for t_idx in 0..((e - b) / 8) {
                if let Some(tptr) = cache.read_u64(b + t_idx * 8).and_then(valid_ptr64) {
                    club_by_team.insert(tptr, linked.clone());
                    if t_idx == 0
                        && let Some(sp) = cache.read_u64(tptr + 0x78)
                    {
                        stadium_uid = stadium_uid_by_ptr.get(&sp).copied();
                    }
                }
            }
        }

        // Decode CLUB_FINANCE (+0x150) when Editor mode is enabled
        let fin_ptr = u64::from_le_bytes(buf[0x150..0x158].try_into().unwrap_or([0; 8]));
        let mut finance = None;
        let mut facilities = None;
        if mode == ObservationMode::EditorPreview
            && let Some(fp) = valid_ptr64(fin_ptr)
        {
            let mut bal_b = [0u8; 4];
            let mut tail = [0u8; 0xF8]; // 0x7C8..0x8C0
            if cache.read(fp + FIN_BALANCE_OFF, &mut bal_b) && cache.read(fp + 0x7C8, &mut tail) {
                let balance_gbp = i32::from_le_bytes(bal_b);
                let season_transfer_budget_gbp =
                    i32::from_le_bytes([tail[4], tail[5], tail[6], tail[7]]);
                let remaining_transfer_budget_gbp =
                    i32::from_le_bytes([tail[8], tail[9], tail[10], tail[11]]);
                let annual_wage = i32::from_le_bytes([tail[12], tail[13], tail[14], tail[15]]);
                let rev_pct = i32::from_le_bytes([tail[16], tail[17], tail[18], tail[19]]);
                let training = tail[0x8B2 - 0x7C8];
                let youth = tail[0x8B3 - 0x7C8];
                let recruit = tail[0x8B5 - 0x7C8];
                finance = Some(ClubFinance {
                    balance_gbp,
                    remaining_transfer_budget_gbp: remaining_transfer_budget_gbp.max(0),
                    season_transfer_budget_gbp: season_transfer_budget_gbp.max(0),
                    transfer_revenue_pct: rev_pct.clamp(0, 100) as i8,
                    weekly_wage_budget_gbp: (annual_wage / 52).max(0),
                    max_wage_gbp: 0,
                    weekly_wage_used_gbp: 0,
                    corporate_facilities: 0,
                    sugar_daddy: 0,
                    embargo_start_date: None,
                    embargo_end_date: None,
                    embargo_appeal_date: None,
                });
                if (1..=20).contains(&training) || (1..=20).contains(&youth) {
                    facilities = Some(ClubFacilities {
                        training_facilities: training.clamp(1, 20),
                        youth_facilities: youth.clamp(1, 20),
                        youth_recruitment: recruit.clamp(1, 20),
                        junior_coaching: 10,
                        average_attendance: 0,
                        min_attendance: 0,
                        max_attendance: 0,
                    });
                }
            }
        }

        anchors.clubs.insert(
            uid,
            Fm26ClubAnchor {
                uid,
                club_ptr: ptr,
                finance_ptr: fin_ptr,
                club_vt: vt_club,
            },
        );
        club_details_by_uid.insert(
            uid,
            ClubDetails {
                short_name,
                nation_uid,
                stadium_uid,
                year_founded: None,
                reputation,
                chairman_status: None,
                status: None,
                morale: None,
                finance,
                facilities,
            },
        );
    }

    // 4. Competitions
    check_cancel(cancel)?;
    let (_, comp_ptrs) =
        read_db_table_ptrs(process, game_plugin_base, profile.roots.comp_table_rva)?;
    let mut competitions = Vec::with_capacity(comp_ptrs.len());
    for ptr in comp_ptrs {
        diag.competition.encountered += 1;
        let mut buf = [0u8; 0x190];
        if !cache.read(ptr, &mut buf)
            || u64::from_le_bytes(buf[0..8].try_into().unwrap_or([0; 8])) != vt_comp
        {
            diag.competition.rejected += 1;
            continue;
        }
        let uid = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let name_p = u64::from_le_bytes(buf[0x40..0x48].try_into().unwrap_or([0; 8]));
        let short_p = u64::from_le_bytes(buf[0x48..0x50].try_into().unwrap_or([0; 8]));
        let Some(name) = read_si_string(&mut |a, b| cache.read(a, b), name_p, 128) else {
            diag.competition.rejected += 1;
            continue;
        };
        if uid == 0 {
            diag.competition.rejected += 1;
            continue;
        }
        let short_name = read_si_string(&mut |a, b| cache.read(a, b), short_p, 128);
        let nptr = u64::from_le_bytes(buf[0x60..0x68].try_into().unwrap_or([0; 8]));
        let nation_uid = nation_by_ptr.get(&nptr).map(LinkedObject::uid);
        let rep = i16::from_le_bytes([buf[0x188], buf[0x189]]);
        let prev_rep = i16::from_le_bytes([buf[0x18A], buf[0x18B]]);
        competitions.push(ObservedCompetition {
            uid,
            name,
            short_name,
            nation_uid,
            details: (0..=200).contains(&rep).then(|| CompetitionDetails {
                reputation: rep,
                previous_reputation: prev_rep.clamp(0, 200) as u8,
                fg_rgb: None,
                bg_rgb: None,
                trim_rgb: None,
            }),
        });
        diag.competition.accepted += 1;
    }
    competitions.sort_unstable_by_key(ObservedCompetition::uid);

    // 5. Teams
    check_cancel(cancel)?;
    let (_, team_ptrs) =
        read_db_table_ptrs(process, game_plugin_base, profile.roots.team_table_rva)?;
    let mut teams = Vec::with_capacity(team_ptrs.len().min(65_536));
    let mut managed_club_by_human = HashMap::<u64, ClubLink>::new();
    let mut team_info_by_ptr = HashMap::<u64, PlayerTeamMembership>::with_capacity(16_384);
    let mut team_by_player_base = HashMap::<u64, PlayerTeamMembership>::with_capacity(56_000);
    for ptr in team_ptrs {
        diag.team.encountered += 1;
        let mut buf = [0u8; 0x90];
        if !cache.read(ptr, &mut buf)
            || u64::from_le_bytes(buf[0..8].try_into().unwrap_or([0; 8])) != vt_team
        {
            diag.team.rejected += 1;
            continue;
        }
        let uid = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let team_type = buf[0x28];
        let max_age = (15..=100).contains(&buf[0x2C]).then_some(buf[0x2C]);
        let cptr = u64::from_le_bytes(buf[0x30..0x38].try_into().unwrap_or([0; 8]));
        if let Some(club) = club_by_ptr.get(&cptr) {
            club_by_team.entry(ptr).or_insert_with(|| club.clone());
            let mgr_ptr = u64::from_le_bytes(buf[0x80..0x88].try_into().unwrap_or([0; 8]));
            if mgr_ptr != 0 {
                managed_club_by_human
                    .entry(mgr_ptr)
                    .or_insert_with(|| ClubLink {
                        club: club.clone(),
                        relation: ClubRelation::PlayerTeam,
                    });
            }
            if uid != 0 {
                let membership = PlayerTeamMembership {
                    team_uid: uid,
                    team_type,
                    max_age,
                };
                team_info_by_ptr.insert(ptr, membership);
                record_team_squad_members(&mut cache, &buf, membership, &mut team_by_player_base);
                teams.push(ObservedTeam {
                    uid,
                    club_uid: club.uid,
                    team_type: Some(team_type),
                    max_age,
                });
                diag.team.accepted += 1;
            }
        }
    }
    teams.sort_unstable_by_key(|t| t.uid);
    timing.other_families = t_start.elapsed();

    // 6. Persons (Players, Dual PlayerStaff, Staff, Human Managers) from DATABASE_TABLE<PERSON>
    let t_players = Instant::now();
    check_cancel(cancel)?;
    let (_, person_ptrs) =
        read_db_table_ptrs(process, game_plugin_base, profile.roots.person_table_rva)?;
    let active_human_person = read_u64_direct(
        process,
        game_plugin_base.wrapping_add(u64::from(profile.roots.active_human_rva)),
    )
    .unwrap_or(0);

    let mut player_rows = Vec::<(CandidatePlayer, Fm26PlayerAnchor)>::with_capacity(56_000);
    let mut standalone_staff = Vec::<ObservedStaff>::with_capacity(32_000);
    let mut human_managers = Vec::<ObservedStaff>::with_capacity(4);

    for (idx, person_va) in person_ptrs.into_iter().enumerate() {
        if idx % 2048 == 0 {
            check_cancel(cancel)?;
        }
        let Some(vt) = cache.read_u64(person_va) else {
            continue;
        };
        if vt == vt_player_person || vt == vt_dual_person {
            let is_dual = vt == vt_dual_person;
            if is_dual {
                diag.player_staff.encountered += 1;
            } else {
                diag.player.encountered += 1;
            }
            let base = person_va.wrapping_sub(if is_dual {
                DUAL_PERSON_OFFSET
            } else {
                PLAYER_PERSON_OFFSET
            });
            let mut pbuf = [0u8; 0x118];
            if !cache.read(person_va, &mut pbuf) {
                continue;
            }
            let uid = u32::from_le_bytes([pbuf[12], pbuf[13], pbuf[14], pbuf[15]]);
            if uid == 0 {
                continue;
            }
            let Some(name) = person_full_name(&mut |a, b| cache.read(a, b), &pbuf) else {
                continue;
            };
            // Resolve active employing club strictly from current FULL_CONTRACT -> TEAM -> CLUB
            // (`person + 0x108` is a historical/favourite club pointer, NOT current employer).
            let cptr = u64::from_le_bytes(pbuf[0xA8..0xB0].try_into().unwrap_or([0; 8]));
            let mut club = None;
            if let Some(cp) = valid_ptr64(cptr)
                && cache.read_u64(cp) == Some(vt_contract)
                && let Some(tp) = cache.read_u64(cp + 0x10)
                && let Some(cl) = club_by_team.get(&tp)
            {
                club = Some(ClubLink {
                    club: cl.clone(),
                    relation: ClubRelation::FirstContractTeam,
                });
            }
            let anchor = Fm26PlayerAnchor {
                uid,
                kind: if is_dual {
                    CandidateKind::PlayerStaff
                } else {
                    CandidateKind::Player
                },
                base,
                person: person_va,
                person_vt: vt,
            };
            // Populate compact summary editor values on initial scan when in EditorPreview so
            // Squad/Search tables show live CA/PA/Age/Positions/Value/Morale/Condition immediately!
            let editor = (mode == ObservationMode::EditorPreview)
                .then(|| {
                    decode_player_editor(
                        &mut |a, b| cache.read(a, b),
                        &anchor,
                        profile,
                        game_plugin_base,
                        PlayerFields::ALL,
                        Some(&nation_by_ptr),
                        Some(&club_by_team),
                    )
                    .map(Box::new)
                })
                .flatten();
            let season_stats =
                decode_player_season_stats(&mut |a, b| cache.read(a, b), base).map(Box::new);
            player_rows.push((
                CandidatePlayer {
                    uid,
                    name,
                    kind: anchor.kind,
                    club,
                    team: team_by_player_base.get(&base).copied(),
                    world: crate::FootballWorld::from_person_flag(pbuf[0x19]),
                    season_stats,
                    editor,
                },
                anchor,
            ));
            if is_dual {
                diag.player_staff.accepted += 1;
            } else {
                diag.player.accepted += 1;
            }
        } else if vt == vt_staff_person || vt == vt_human_person {
            let is_human = vt == vt_human_person;
            let staff_base = person_va.wrapping_sub(if is_human {
                HUMAN_PERSON_OFFSET
            } else {
                STAFF_PERSON_OFFSET
            });
            if !is_human {
                diag.standalone_staff.encountered += 1;
            }
            let mut pbuf = [0u8; 0x118];
            if !cache.read(person_va, &mut pbuf) {
                continue;
            }
            let uid = u32::from_le_bytes([pbuf[12], pbuf[13], pbuf[14], pbuf[15]]);
            if uid == 0 {
                continue;
            }
            let Some(name) = person_full_name(&mut |a, b| cache.read(a, b), &pbuf) else {
                continue;
            };
            let cptr = u64::from_le_bytes(pbuf[0xA8..0xB0].try_into().unwrap_or([0; 8]));
            let team = valid_ptr64(cptr)
                .filter(|&cp| cache.read_u64(cp) == Some(vt_contract))
                .and_then(|cp| cache.read_u64(cp + 0x10))
                .and_then(|tp| team_info_by_ptr.get(&tp).copied());
            let contract = decode_contract(
                &mut |a, b| cache.read(a, b),
                cptr,
                vt_contract,
                Some(&club_by_team),
            );
            let club = managed_club_by_human
                .get(&staff_base)
                .or_else(|| managed_club_by_human.get(&person_va))
                .cloned()
                .or_else(|| {
                    contract.as_ref().and_then(|c| {
                        c.club.clone().map(|cl| ClubLink {
                            club: cl,
                            relation: ClubRelation::FirstContractTeam,
                        })
                    })
                });
            let editor = (mode == ObservationMode::EditorPreview).then(|| {
                let nptr = u64::from_le_bytes(pbuf[0x68..0x70].try_into().unwrap_or([0; 8]));
                let primary_nation = nation_by_ptr.get(&nptr).cloned();
                let birth_date = decode_fm26_date([pbuf[0x88], pbuf[0x89], pbuf[0x8A], pbuf[0x8B]]);
                let personality = decode_personality(&pbuf[0x70..0x78]);
                let staff_data = decode_staff_ratings(&mut |a, b| cache.read(a, b), staff_base);
                let contracts = match contract {
                    Some(c) => ContractObservation::Observed(vec![c]),
                    None if cptr == 0 => ContractObservation::EmptyVector,
                    None => ContractObservation::Unavailable,
                };
                StaffEditorValues {
                    birth_date,
                    primary_nation,
                    contracts,
                    personality,
                    staff_data,
                    staff_roles: None,
                    spoken_languages: Vec::new(),
                    relations: Vec::new(),
                }
            });
            anchors.staff.insert(
                uid,
                Fm26StaffAnchor {
                    uid,
                    staff_base,
                    person: person_va,
                    person_vt: vt,
                },
            );
            let (world, board_role) = if is_human {
                (
                    crate::FootballWorld::Men,
                    crate::StaffBoardRole::FootballStaff,
                )
            } else {
                decode_fm26_staff_world_and_board(
                    &mut |a, b| cache.read(a, b),
                    staff_base,
                    pbuf[0x19],
                    cptr,
                    vt_board_contract,
                )
            };
            let record = ObservedStaff {
                uid,
                name,
                club,
                team,
                world,
                board_role,
                editor,
            };
            if is_human {
                // Prioritize the exact active human manager pointed to by `active_human_rva`.
                if person_va == active_human_person {
                    human_managers.insert(0, record);
                } else {
                    human_managers.push(record);
                }
            } else {
                standalone_staff.push(record);
                diag.standalone_staff.accepted += 1;
            }
        }
    }

    // Sort and dedup players by UID so binary_search_by_key works identically to FM2013
    player_rows.sort_unstable_by_key(|(p, _)| p.uid);
    player_rows.dedup_by_key(|(p, _)| p.uid);
    standalone_staff.sort_unstable_by_key(ObservedStaff::uid);
    standalone_staff.dedup_by_key(|s| s.uid);

    let mut players = Vec::with_capacity(player_rows.len());
    anchors.players.reserve(player_rows.len());
    for (p, a) in player_rows {
        players.push(p);
        anchors.players.push(a);
    }

    let clubs = ClubIndex::build_with_details(&players, club_details_by_uid);
    diag.clubs_indexed = clubs.rows().len();
    timing.player_validation = t_players.elapsed();
    let attempted_bytes = cache.attempted_bytes();

    let roster = RosterObservation {
        players: players.into(),
        projection: None,
        human_managers,
        standalone_staff,
        stadiums,
        nations,
        competitions,
        teams,
        clubs,
        diagnostics: diag,
        mode,
        attributes: profile.attributes.clone(),
        positions: profile.positions.clone(),
        attempted_bytes,
        matches: anchors.players.len(),
        rejected: 0,
        duplicate_records: 0,
        read_faults: 0,
        stop: ScanStop::SelectedMappingsExhausted,
    };
    Ok((roster, anchors, timing))
}
