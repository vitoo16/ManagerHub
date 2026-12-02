use super::{
    IndexBuilder, NamedRecord,
    entity_data::{ClubFacilities, RawClub, RawStadium, RawTeam},
    layout::*,
    reader::{GameReader, RecordId},
};
use crate::DecodeError;

fn t02_city(r: &mut GameReader<'_>) -> Result<RecordId, DecodeError> {
    r.skip(19)?;
    r.skip_string()?;
    r.skip(13)?;
    r.record()
}
fn t03_club(r: &mut GameReader<'_>) -> Result<RawClub, DecodeError> {
    let tag = r.u8()?;
    if tag == 0x0c {
        r.skip(9)?;
    }
    let nation_row_id = r.i32()? as i32;
    r.skip(8)?;
    let city_row_id = r.i32()? as i32;
    r.u8()?;
    let nickname = r.string()?;
    let training = r.u8()? as u8;
    let youth = r.u8()? as u8;
    let coaching = r.u8()? as u8;
    let year = r.u16()? as u16;
    r.skip(4)?;
    let professional_status = r.u8()? as u8;
    let recruitment = r.u8()? as u8;
    r.skip(9)?;
    let facilities = ClubFacilities::new(training, youth, coaching, recruitment);
    let year_founded = (1800..=2100).contains(&year).then_some(year);
    let mut m = r.i8()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    m = r.i8()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    let finance = parse_finance(r)?;
    m = r.i16()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    r.skip(40)?;
    m = r.i8()?;
    for _ in r.repeat(m)? {
        r.u8()?;
        skip_club_history(r, true)?;
    }
    m = r.i8()?;
    for _ in r.repeat(m)? {
        if r.ver >= 0x772 {
            r.skip(9)?;
        } else {
            r.skip(6)?;
        }
    }
    m = r.i8()?;
    for _ in r.repeat(m)? {
        r.skip(10)?;
        r.skip_string()?;
        r.skip(8)?;
    }
    m = r.i8()?;
    for _ in r.repeat(m)? {
        r.skip(9)?;
        if r.ver >= 0x736 {
            r.u16()?;
        }
    }
    if r.u8()? != 0 {
        r.skip(16)?;
        let k = r.i8()?;
        if k > 0 {
            r.skip(k * 4)?;
        }
    }
    if r.u8()? != 0 {
        skip_preference_records(r)?;
    }
    r.skip(34)?;
    if r.ver >= 0x761 {
        r.u8()?;
    }
    r.skip(33)?;
    m = r.i8()?;
    if m > 0 {
        r.skip(m * 21)?;
    }
    r.i32()?;
    m = r.i32()?;
    if m > 0 {
        r.skip(m * 17)?;
    }
    let base = parse_club_base(r)?;
    Ok(RawClub {
        base,
        nation_row_id,
        city_row_id,
        nickname,
        facilities,
        year_founded,
        professional_status,
        finance,
    })
}
fn t04_comp(r: &mut GameReader<'_>) -> Result<NamedRecord, DecodeError> {
    r.skip(14)?;
    let ct = r.u8()?;
    r.skip(17)?;
    let mut custom_name = "".to_owned();
    if ct == 4 {
        custom_name = r.string()?;
        r.skip_string()?;
    }
    r.skip(27)?;
    if r.ver >= 0x758 {
        let m = r.i32()?;
        if m > 0 {
            r.skip(m * 2)?;
        }
    }
    if r.u8()? != 0 {
        skip_comp_history(r)?;
    }
    r.skip(6)?;
    if r.u8()? != 0 {
        skip_variant_list(r)?;
    }
    let m = r.i32()?;
    if m > 0 {
        r.skip(m * 7)?;
    }
    if r.ver >= 0x738 && r.u8()? != 0 {
        skip_shared_metadata(r)?;
    }
    r.skip(42)?;
    let rec = r.record()?;
    Ok(NamedRecord {
        ids: rec,
        name: custom_name,
    })
}
fn t05_continent(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.skip(21)?;
    if r.u8()? != 0 {
        skip_variant_list(r)?;
    }
    if r.u8()? != 0 {
        skip_variant_list(r)?;
    }
    r.record()?;
    Ok(())
}
fn t06_currency(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.u8()?;
    r.skip_string()?;
    r.skip_string()?;
    r.skip_string()?;
    r.skip_string()?;
    r.skip(4)?;
    let m = r.i32()?;
    if m > 0 {
        r.skip(m * 6)?;
    }
    r.record()?;
    Ok(())
}
fn t08_media_source(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.u8()?;
    r.skip_string()?;
    r.u8()?;
    let mut m = r.i32()?;
    if m > 0 {
        r.skip(m)?;
    }
    r.skip_string()?;
    r.u8()?;
    m = r.i32()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    r.skip(8)?;
    m = r.i32()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    r.i32()?;
    m = r.i32()?;
    for _ in r.repeat(m)? {
        r.skip(8)?;
        r.skip_string()?;
    }
    r.skip(7)?;
    m = r.i8()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    m = r.i32()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    r.record()?;
    Ok(())
}
fn t09_language(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.u8()?;
    r.skip_string()?;
    r.u8()?;
    if r.ver < 0x74f {
        r.i32()?;
    }
    r.skip(24)?;
    Ok(())
}
fn t10_nation(r: &mut GameReader<'_>) -> Result<ClubBase, DecodeError> {
    r.skip(43)?;
    if r.ver >= 0x765 {
        r.skip(8)?;
    }
    r.skip(28)?;
    if r.ver >= 0x765 {
        r.skip(8)?;
    }
    r.skip(67)?;
    skip_variant_map(r)?;
    let mut m = r.i32()?;
    if m > 0 {
        r.skip(m * 2)?;
    }
    m = r.u8()?;
    if m > 0 {
        r.skip(m * 5)?;
    }
    m = r.i8()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    m = r.i8()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    m = r.i16()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    m = r.i16()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    for _ in 0..16 {
        r.i16()?;
        let k = r.i8()?;
        if k > 0 {
            r.skip(k * 4)?;
        }
    }
    m = r.i16()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    m = r.i32()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    for _ in 0..2 {
        let k = r.i16()?;
        for _ in r.repeat(k)? {
            skip_nation_entry(r)?;
        }
    }
    m = r.i16()?;
    for _ in r.repeat(m)? {
        r.skip_string()?;
        r.skip_string()?;
        r.skip_string()?;
        r.skip(16)?;
        if r.ver < 0x73c {
            r.u8()?;
        }
        r.skip_string()?;
    }
    m = r.i16()?;
    if m > 0 {
        r.skip(m * 9)?;
    }
    m = r.i32()?;
    if m > 0 {
        r.skip(m * 8)?;
    }
    if r.ver >= 0x732 {
        m = r.i32()?;
        for _ in r.repeat(m)? {
            r.skip(16)?;
            if r.ver < 0x765 {
                r.u8()?;
            } else {
                r.skip(4)?;
            }
            r.skip(2)?;
        }
    }
    if r.ver >= 0x745 {
        m = r.i16()?;
        if m > 0 {
            r.skip(m * 14)?;
        }
    }
    r.skip(5)?;
    if r.ver >= 0x738 && r.u8()? != 0 {
        skip_shared_metadata(r)?;
    }
    r.skip(6)?;
    if r.ver >= 0x73b {
        r.u8()?;
    }
    r.skip(46)?;
    m = r.i8()?;
    if m > 0 {
        r.skip(m * 5)?;
    }
    m = r.i8()?;
    if m > 0 {
        r.skip(m * 8)?;
    }
    m = r.i8()?;
    if m > 0 {
        r.skip(m * 7)?;
    }
    m = r.i8()?;
    if m > 0 {
        r.skip(m * 7)?;
    }
    for _ in 0..2 {
        m = r.i32()?;
        for _ in r.repeat(m)? {
            r.skip(20)?;
            if r.ver >= 0x771 {
                r.skip(8)?;
            }
        }
    }
    m = r.i32()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    r.skip(83)?;
    m = r.i8()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    m = r.i8()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    m = r.i32()?;
    if m > 0 {
        r.skip(m * 12)?;
    }
    let base = parse_club_base(r)?;
    Ok(base)
}
fn t16_sponsor(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.u8()?;
    r.skip_string()?;
    r.u8()?;
    r.skip_string()?;
    r.skip(14)?;
    Ok(())
}
fn t17_stadium(r: &mut GameReader<'_>) -> Result<RawStadium, DecodeError> {
    r.u8()?;
    let capacity = r.i32()? as i32;
    let seating_capacity = r.i32()? as i32;
    let expansion_capacity = r.i32()? as i32;
    r.i32()?;
    let owner_club_row_id = r.i32()? as i32;
    r.skip(84)?;
    let fl = r.u8()?;
    let custom_name = if (fl & 0x10) != 0 {
        r.string()?
    } else {
        "".to_owned()
    };
    r.u8()?;
    let city_row_id = r.i32()? as i32;
    r.skip(10)?;
    let latitude = r.f32()?;
    let longitude = r.f32()?;
    let ids = r.record()?;
    Ok(RawStadium {
        ids,
        name: custom_name,
        owner_club_row_id,
        city_row_id,
        capacity,
        seating_capacity,
        expansion_capacity,
        latitude: (latitude.is_finite() && latitude.abs() <= 90.0).then_some(latitude),
        longitude: (longitude.is_finite() && longitude.abs() <= 180.0).then_some(longitude),
    })
}
fn t19_stage_name(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.u8()?;
    if r.u8()? != 0 {
        r.skip_string()?;
    }
    r.record()?;
    Ok(())
}
fn t20_team(r: &mut GameReader<'_>) -> Result<RawTeam, DecodeError> {
    let tag = r.u8()?;
    let is_national_team = tag == 0x0b;
    if is_national_team {
        r.skip(18)?;
        let m = r.i8()?;
        if m > 0 {
            r.skip(m * 9)?;
        }
        r.skip(20)?;
        skip_club_history(r, true)?;
    }
    let team_type = r.u8()? as u8;
    r.u8()?;
    let reputation = r.i16()? as i16;
    r.i16()?;
    let comp_row_id = r.i32()? as i32;
    r.skip(8)?;
    let stadium_row_id = r.i32()? as i32;
    let manager_person_row_id = r.i32()? as i32;
    r.skip(33)?;
    let mut m = r.i16()?;
    if m > 0 {
        r.skip(m * 4)?;
    }
    m = r.i16()?;
    for _ in r.repeat(m)? {
        r.skip(12)?;
        if r.ver >= 0x772 {
            r.skip_date4()?;
        }
        r.skip(8)?;
    }
    if r.u8()? != 0 {
        r.u8()?;
        let k = r.i32()?;
        for _ in r.repeat(k)? {
            skip_team_history(r)?;
        }
    }
    let hm = r.i32()?;
    for _ in r.repeat(hm)? {
        r.skip_date4()?;
        let v = r.i32()?;
        if v <= -2 {
            r.i32()?;
        }
        r.skip(2)?;
        if v <= -2 {
            r.u8()?;
        }
    }
    r.skip(16)?;
    let pm = r.i32()?;
    if pm > 0 {
        r.skip(pm * 4)?;
    }
    r.skip(3)?;
    if r.ver >= 0x766 {
        let k = r.i32()?;
        if k > 0 {
            r.skip(k * 4)?;
        }
    }
    r.skip(5)?;
    let owner_club_row_id = r.i32()?;
    r.skip_string()?;
    r.u8()?;
    r.skip_string()?;
    r.u8()?;
    let rec = r.record()?;
    Ok(RawTeam {
        ids: rec,
        owner_club_row_id: owner_club_row_id as i32,
        is_national_team,
        team_type,
        reputation,
        comp_row_id,
        stadium_row_id,
        manager_person_row_id,
    })
}
fn t21_weather(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.u8()?;
    r.skip_string()?;
    r.skip(91)?;
    Ok(())
}
fn t23_derby(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.u8()?;
    r.skip_string()?;
    r.skip_string()?;
    r.skip_string()?;
    r.skip_string()?;
    r.skip(50)?;
    Ok(())
}
fn t29_comp_history(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.u8()?;
    skip_comp_history(r)?;
    r.record()?;
    Ok(())
}
fn t33_st_fut_trf(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.skip(27)?;
    let m = r.i32()?;
    if m > 0 {
        r.skip(m * 20)?;
    }
    r.record()?;
    Ok(())
}
fn t34_st_debt(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.skip(36)?;
    if r.ver >= 0x734 {
        r.i32()?;
    }
    if r.ver >= 0x735 {
        r.i32()?;
    }
    r.record()?;
    Ok(())
}
fn t35_st_hof(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.skip(9)?;
    r.skip_string()?;
    r.skip_string()?;
    r.skip_string()?;
    r.skip_date4()?;
    let m = r.i32()?;
    if m > 0 {
        r.skip(m * 10)?;
    }
    r.record()?;
    Ok(())
}
fn t39_st_avg_pts(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.skip(9)?;
    let m1 = r.i32()?;
    if m1 > 0 {
        r.skip(m1)?;
    }
    let m2 = r.i32()?;
    if m2 > 0 {
        r.skip(m2 * 2)?;
    }
    r.record()?;
    Ok(())
}
fn t42_extra_person(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let tag = r.u8()?;
    read_person(r, tag)?;
    Ok(())
}
fn t44_st_record_45(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.skip(6)?;
    skip_variant_map(r)?;
    r.record()?;
    Ok(())
}
pub(super) fn read_tables(
    r: &mut GameReader<'_>,
    index: &mut IndexBuilder,
) -> Result<(), DecodeError> {
    index.skip_fixed_table(r, 71)?; // T01_AWARD
    index.cities = index.read_table(r, t02_city, |_| 0)?;
    index.clubs = index.read_table(r, t03_club, |row| {
        row.base.full_name.len()
            + row.base.short_name.len()
            + row.base.six_letter_name.len()
            + row.nickname.len()
    })?;
    index.competitions = index.read_table(r, t04_comp, |row| row.name.len())?;
    index.skip_table(r, t05_continent)?;
    index.skip_table(r, t06_currency)?;
    index.skip_fixed_table(r, 35)?; // T07_INJURY
    index.skip_table(r, t08_media_source)?;
    index.skip_table(r, t09_language)?;
    index.nations = index.read_table(r, t10_nation, |row| {
        row.full_name.len() + row.short_name.len() + row.six_letter_name.len()
    })?;
    index.read_names(r)?;
    index.skip_fixed_table(r, 46)?; // T14_REGION
    index.skip_fixed_table(r, 39)?; // T15_LOCAL_REGION
    index.skip_table(r, t16_sponsor)?;
    index.stadiums = index.read_table(r, t17_stadium, |row| row.name.len())?;
    index.skip_fixed_table(r, 55)?; // T18_STADIUM_CHANGE
    index.skip_table(r, t19_stage_name)?;
    index.teams = index.read_table(r, t20_team, |_| 0)?;
    index.skip_table(r, t21_weather)?;
    index.skip_fixed_table(r, 15)?; // T22_PLAYER_TYPE
    index.skip_table(r, t23_derby)?;
    index.skip_fixed_table(r, 13)?; // T24_AGREEMENT
    index.read_persons(r)?;
    index.personality_rows = index.read_person_data(r)?; // T26
    index.playing_rows = index.read_person_data(r)?; // T27
    index.staff_rows = index.read_person_data(r)?; // T28
    index.skip_table(r, t29_comp_history)?;
    index.skip_fixed_table(r, 38)?; // T30_ST_LOAN
    index.skip_fixed_table(r, 33)?; // T31_ST_INJURY
    index.skip_fixed_table(r, 21)?; // T32_ST_CONF
    index.skip_table(r, t33_st_fut_trf)?;
    index.skip_table(r, t34_st_debt)?;
    index.skip_table(r, t35_st_hof)?;
    index.skip_fixed_table(r, 44)?; // T36_ST_CUP_HIST
    index.skip_fixed_table(r, 36)?; // T37_ST_LG_HIST
    index.skip_fixed_table(r, 27)?; // T38_ST_BAN
    index.skip_table(r, t39_st_avg_pts)?;
    index.skip_fixed_table(r, 33)?; // T40_ST_INTL_FR
    index.skip_fixed_table(r, 23)?; // T41_ST_RETIRE
    index.skip_table(r, t42_extra_person)?;
    index.skip_fixed_table(r, 45)?; // T43_ST_MONTHLY
    index.skip_table(r, t44_st_record_45)?;
    index.skip_fixed_table(r, 25)?; // T45_ST_DRAFT
    index.skip_table(r, t44_st_record_45)?; // T46_ST_RECORD_48
    index.skip_table(r, t44_st_record_45)?; // T47_ST_RECORD_49
    index.skip_fixed_table(r, 26)?; // T48_ST_MLS_SLOT
    index.skip_fixed_table(r, 23)?; // T49_ST_MLS_CAP
    index.skip_fixed_table(r, 30)?; // T50_ST_HAPPY
    index.skip_fixed_table(r, 29)?; // T51_FIXTURE_NAME
    Ok(())
}
