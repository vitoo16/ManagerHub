use super::{
    common::{
        skip_flagged_variant, skip_preference_records, skip_ref_i16_save, skip_ref_i32_save,
        skip_ref_team_save,
    },
    human::parse_human,
};
use crate::{
    DecodeError,
    game_db::{
        RawPerson,
        person_data::{Ability, PersonJob, PlayerBody, RawContract, SaveDate, StaffBody},
        reader::GameReader,
    },
};

pub(in crate::game_db) struct RawPersonBiography {
    pub(in crate::game_db) first_name_row_id: i64,
    pub(in crate::game_db) second_name_row_id: i64,
    pub(in crate::game_db) common_name_row_id: i64,
    pub(in crate::game_db) full_name: String,
    pub(in crate::game_db) birth_date: SaveDate,
    pub(in crate::game_db) nation_row_id: i32,
    pub(in crate::game_db) person_data_row_id: i32,
    pub(in crate::game_db) birth_city_row_id: i32,
}
fn parse_contract_base(r: &mut GameReader<'_>, tag: u8) -> Result<RawContract, DecodeError> {
    let wage = r.i32()? as i32;
    r.i32()?;
    if r.ver >= 0x753 {
        r.i32()?;
    }
    let expires = r.date4()?;
    r.skip(7)?;
    let nc = r.i32()?;
    if nc > 0 {
        r.skip(nc * 22)?;
    }
    r.u8()?;
    let joined = r.date4()?;
    r.skip(2)?;
    let squad = r.u8()? as u8;
    r.skip(3)?;
    if r.ver >= 0x75b {
        r.u16()?;
    } else {
        r.u8()?;
    }
    r.skip(6)?;
    let team = r.i32()? as i32;
    let job_type = r.u8()? as u8;
    r.u8()?;
    Ok(RawContract {
        tag,
        wage: (wage >= 0).then_some(wage),
        // The 1900-01-02 value does not represent an observed contract expiry.
        expires: if expires.day == 1 && expires.year == 1900 {
            SaveDate::default()
        } else {
            expires
        },
        joined,
        team_row_id: (team >= 0).then_some(team),
        job_type,
        squad_number: (1..=99).contains(&squad).then_some(squad),
    })
}
fn parse_contract_object(
    r: &mut GameReader<'_>,
    tag: i64,
) -> Result<Option<RawContract>, DecodeError> {
    match tag {
        0 => {
            r.skip(14)?;
            let n = r.i8()?;
            if n > 0 {
                r.skip(n * 6)?;
            }
            let n = r.i8()?;
            if n > 0 {
                r.skip(n * 5)?;
            }
            r.u8()?;
        }
        1 => r.skip(18)?,
        2 | 3 | 6 => {}
        7 => {
            r.i32()?;
            let team = r.i32()? as i32;
            let job_type = r.u8()? as u8;
            r.u8()?;
            return Ok(Some(RawContract {
                tag: 7,
                wage: None,
                expires: SaveDate::default(),
                joined: SaveDate::default(),
                team_row_id: (team >= 0).then_some(team),
                job_type,
                squad_number: None,
            }));
        }
        _ => return Ok(None),
    }
    Ok(Some(parse_contract_base(r, tag as u8)?))
}
pub(in crate::game_db) fn skip_contract_history(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let ct = r.u8()?;
    r.skip(10)?;
    if ct != 7 {
        parse_contract_object(r, ct)?;
        r.skip(12)?;
        if r.u8()? != 0 {
            r.skip(16)?;
            let m = r.i16()?;
            if m > 0 {
                r.skip(m * 8)?;
            }
        }
    }
    r.i32()?;
    Ok(())
}
pub(in crate::game_db) fn parse_person_job(
    r: &mut GameReader<'_>,
) -> Result<PersonJob, DecodeError> {
    r.skip(6)?;
    let int_caps = r.u8()? as u8;
    let int_goals = r.u8()? as u8;
    r.skip(10)?;
    let mut job = PersonJob {
        team_row_id: r.i32()? as i32,
        int_caps,
        int_goals,
        ..Default::default()
    };
    r.skip(5)?;
    let n = r.u8()?;
    if n > 0 {
        r.skip(n * 4)?;
    }
    r.skip(8)?;
    let nc = r.i8()?;
    for _ in r.repeat(nc)? {
        let ct = r.u8()?;
        if let Some(contract) = parse_contract_object(r, ct)? {
            job.push(contract);
        }
    }
    let n2 = r.i8()?;
    for _ in r.repeat(n2)? {
        skip_contract_history(r)?;
    }
    let n3 = r.i8()?;
    if n3 > 0 {
        r.skip(n3 * 5)?;
    }
    let n4 = r.i32()?;
    if n4 > 0 {
        r.skip(n4 * 11)?;
    }
    if r.u8()? != 0 {
        r.skip(8)?;
        if r.ver < 0x74a {
            r.skip(2)?;
        }
        r.skip(2)?;
    }
    let n5 = r.i16()?;
    if n5 > 0 {
        r.skip(n5 * 4)?;
    }
    r.skip(32)?;
    if r.ver >= 0x73a {
        r.skip(8)?;
    }
    Ok(job)
}
pub(in crate::game_db) fn skip_intl_base(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.skip(23)?;
    Ok(())
}
pub(in crate::game_db) fn skip_intl_player(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let ver = r.i16()?;
    r.u8()?;
    if ver >= 0x13 {
        let n = r.i32()?;
        for _ in r.repeat(n)? {
            r.skip(8)?;
            skip_flagged_variant(r)?;
            skip_flagged_variant(r)?;
            r.skip(8)?;
        }
    } else {
        r.skip(9)?;
    }
    let mut n = r.i8()?;
    for _ in r.repeat(n)? {
        skip_ref_i16_save(r)?;
    }
    n = r.i32()?;
    if n > 0 {
        r.skip(n * 7)?;
    }
    skip_ref_i16_save(r)?;
    n = r.i8()?;
    if n > 0 {
        r.skip(n)?;
    }
    r.skip(7)?;
    if ver < 0x14 {
        r.u8()?;
    } else {
        r.skip_date4()?;
    }
    r.skip(16)?;
    if ver >= 0x11 {
        r.skip(15)?;
        if ver >= 0x12 {
            r.i32()?;
        } else {
            r.u8()?;
        }
        if ver >= 0x15 {
            r.u8()?;
        }
        r.skip(9)?;
    }
    skip_intl_base(r)?;
    Ok(())
}
fn parse_ability(r: &mut GameReader<'_>) -> Result<Ability, DecodeError> {
    Ok(Ability {
        home: r.i16()? as i16,
        current: r.i16()? as i16,
        world: r.i16()? as i16,
        ca: r.i16()? as i16,
        pa: r.i16()? as i16,
    })
}
pub(in crate::game_db) fn parse_player_body(
    r: &mut GameReader<'_>,
) -> Result<PlayerBody, DecodeError> {
    let ability = parse_ability(r)?;
    let playing_row_id = r.i32()? as i32;
    let market_value = r.i32()? as i32;
    let morale = r.u8()? as u8;
    r.skip(15)?;
    let weight = r.i16()? as i16;
    let height = r.i16()? as i16;
    r.skip(9)?;
    let n = r.i32()?;
    if n > 0 {
        r.skip(n)?;
    }
    r.skip(13)?;
    let mut m = r.i8()?;
    if m > 0 {
        r.skip(m * 12)?;
    }
    m = r.i32()?;
    if m > 0 {
        r.skip(m * 8)?;
    }
    r.skip(47)?;
    if r.ver >= 0x73f {
        r.u8()?;
    }
    r.skip(16)?;
    r.skip_string()?;
    if r.u8()? != 0 {
        r.skip(13)?;
    }
    r.i32()?;
    if r.ver < 0x73a {
        r.skip(8)?;
    }
    r.skip(12)?;
    if r.u8()? != 0 {
        r.skip(18)?;
    }
    if r.u8()? != 0 {
        m = r.i8()?;
        if m > 0 {
            r.skip(m * 44)?;
        }
        m = r.i8()?;
        for _ in r.repeat(m)? {
            r.skip(21)?;
            if r.u8()? != 0 {
                r.skip(23)?;
            }
        }
        if r.u8()? != 0 {
            r.i32()?;
            if r.ver >= 0x75c {
                r.i32()?;
            }
            r.skip(16)?;
            if r.ver >= 0x750 {
                r.skip(3)?;
            }
            if r.ver >= 0x746 {
                r.u8()?;
            }
            r.skip_date4()?;
        }
        if r.u8()? != 0 {
            r.i32()?;
            if r.ver >= 0x75d {
                r.i32()?;
            }
            r.skip(57)?;
        }
        if r.u8()? != 0 {
            r.i32()?;
            skip_ref_i32_save(r)?;
            r.skip_date4()?;
        }
        if r.u8()? != 0 {
            r.i32()?;
            skip_ref_i32_save(r)?;
            skip_ref_i32_save(r)?;
            r.skip_date4()?;
        }
    }
    if r.u8()? != 0 {
        r.skip(9)?;
        if r.ver >= 0x76a {
            r.skip_date4()?;
        }
        r.u8()?;
        if r.ver < 0x75f {
            r.u8()?;
        }
        r.skip(19)?;
        if r.ver >= 0x74d {
            r.u8()?;
        }
    }
    if r.u8()? != 0 {
        skip_intl_player(r)?;
    }
    m = r.i8()?;
    for _ in r.repeat(m)? {
        let bt = r.u8()?;
        if bt == 0xff {
            continue;
        }
        if bt == 0 {
            r.skip(4)?;
        } else {
            if (1..=4).contains(&bt) {
                r.skip(6)?;
            } else {
                return Err(DecodeError::CorruptDatabase);
            }
        }
    }
    if r.u8()? != 0 {
        m = r.i32()?;
        for _ in r.repeat(m)? {
            r.i32()?;
            let k = r.i32()?;
            for _ in r.repeat(k)? {
                r.skip(13)?;
                if r.u8()? != 0 {
                    r.skip(32)?;
                }
            }
        }
        if r.u8()? != 0 {
            m = r.i32()?;
            for _ in r.repeat(m)? {
                r.skip(58)?;
                if r.u8()? != 0 {
                    r.skip(18)?;
                }
            }
        }
        if r.u8()? != 0 {
            m = r.i16()?;
            for _ in r.repeat(m)? {
                r.skip_date4()?;
                skip_ref_team_save(r)?;
                if r.ver >= 0x767 {
                    skip_ref_team_save(r)?;
                }
                r.skip(6)?;
                let k = r.i32()?;
                if k > 0 {
                    r.skip(k * 10)?;
                }
            }
        }
    }
    r.skip(36)?;
    Ok(PlayerBody {
        ability,
        playing_row_id,
        market_value,
        morale,
        weight,
        height,
    })
}
pub(in crate::game_db) fn parse_non_player_body(
    r: &mut GameReader<'_>,
) -> Result<StaffBody, DecodeError> {
    let ability = parse_ability(r)?;
    r.skip(4)?;
    let non_playing_row_id = r.i32()? as i32;
    r.skip(4)?;
    if r.ver >= 0x74c {
        r.i32()?;
    }
    r.skip(13)?;
    if r.ver >= 0x742 {
        r.u8()?;
    }
    r.skip(8)?;
    if r.u8()? != 0 {
        skip_preference_records(r)?;
    }
    if r.u8()? != 0 {
        let m = r.i8()?;
        if m > 0 {
            r.skip(m * 2)?;
        }
    }
    if r.u8()? != 0 {
        skip_intl_base(r)?;
    }
    Ok(StaffBody {
        ability,
        non_playing_row_id,
    })
}
pub(in crate::game_db) fn parse_person_biography(
    r: &mut GameReader<'_>,
) -> Result<RawPersonBiography, DecodeError> {
    let first_name_row_id = r.i32()?;
    let second_name_row_id = r.i32()?;
    let common_name_row_id = r.i32()?;
    let full_name = r.string()?;
    let birth_date = r.date4()?;
    r.skip(3)?;
    let nation_row_id = r.i32()? as i32;
    let person_data_row_id = r.i32()? as i32;
    let birth_city_row_id = r.i32()? as i32;
    if r.u8()? != 0 {
        let mut m = r.i8()?;
        if m > 0 {
            r.skip(m * 9)?;
        }
        m = r.i32()?;
        if m > 0 {
            r.skip(m * 9)?;
        }
        r.skip(3)?;
        m = r.i8()?;
        for _ in r.repeat(m)? {
            r.skip(3)?;
            if r.ver >= 0x739 {
                r.u8()?;
            }
            r.i32()?;
        }
    }
    let nl = r.i8()?;
    for _ in r.repeat(nl)? {
        r.skip_string()?;
        r.i32()?;
    }
    r.skip(5)?;
    Ok(RawPersonBiography {
        first_name_row_id,
        second_name_row_id,
        common_name_row_id,
        full_name,
        birth_date,
        nation_row_id,
        person_data_row_id,
        birth_city_row_id,
    })
}
pub(in crate::game_db) fn read_person(
    r: &mut GameReader<'_>,
    tag: i64,
) -> Result<Option<RawPerson>, DecodeError> {
    if tag == 9 {
        return Ok(Some(parse_human(r)?));
    }
    if matches!(tag, 1..=3) {
        let player = if tag == 2 || tag == 3 {
            Some(parse_player_body(r)?)
        } else {
            None
        };
        let staff = if tag == 1 || tag == 3 {
            Some(parse_non_player_body(r)?)
        } else {
            None
        };
        let job = parse_person_job(r)?;
        let name = parse_person_biography(r)?;
        r.u32()?;
        let ids = r.record()?;
        return Ok(Some(RawPerson {
            ids,
            name,
            job,
            tag,
            player,
            staff,
        }));
    }
    skip_other_person(r, tag)?;
    Ok(None)
}
fn skip_other_person(r: &mut GameReader<'_>, tag: i64) -> Result<(), DecodeError> {
    match tag {
        4 => {
            r.skip(20)?;
            let m = r.i8()?;
            for _ in r.repeat(m)? {
                r.skip(24)?;
            }
            for _ in 0..2 {
                let k = r.i32()?;
                if k > 0 {
                    r.skip(k * 4)?;
                }
            }
            r.skip_date4()?;
            parse_person_biography(r)?;
            r.skip(16)?;
        }
        5 => {
            r.skip_string()?;
            r.skip_string()?;
            r.skip(16)?;
        }
        6 => {
            r.skip(12)?;
            parse_person_biography(r)?;
            r.skip(16)?;
        }
        7 => {
            let f0 = r.i32()?;
            r.i32()?;
            if f0 < 0 {
                r.skip(12)?;
            }
            r.skip(16)?;
        }
        8 => {
            r.i32()?;
            parse_person_biography(r)?;
            r.skip(16)?;
        }
        16 => {
            if r.u8()? == 0 {
                r.i32()?;
            }
            r.skip(21)?;
        }
        17 => {
            let sub = r.u8()?;
            if sub != 5 && sub != 16 && sub != 19 {
                r.i32()?;
            }
            if sub == 4 {
                r.skip(4)?;
            } else {
                if sub != 5 && sub != 6 && sub != 8 && sub != 16 && sub != 18 && sub != 19 {
                    r.skip(28)?;
                }
            }
            r.skip(16)?;
        }
        18 => {
            r.skip(13)?;
            let m = r.i32()?;
            if m > 0 {
                r.skip(m * 4)?;
            }
            parse_person_biography(r)?;
            r.skip(16)?;
        }
        19 => {
            r.i32()?;
            if r.u8()? == 0 {
                r.i32()?;
            }
            r.skip(21)?;
        }
        _ => {
            return Err(DecodeError::CorruptDatabase);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;

    #[test]
    fn contract_expiry_placeholder_is_missing() {
        let cancel = AtomicBool::new(false);
        for (day, year, expected) in [
            (1_u16, 1900_u16, None),
            (180_u16, 2015_u16, Some("2015-06-30")),
        ] {
            let mut contract = [0; 52];
            contract[12..14].copy_from_slice(&day.to_le_bytes());
            contract[14..16].copy_from_slice(&year.to_le_bytes());
            let mut reader = GameReader::new(&contract, &cancel);
            reader.ver = 0x774;
            let decoded = parse_contract_base(&mut reader, 0).unwrap();
            assert_eq!(decoded.expires.iso().as_deref(), expected);
            assert!(reader.is_empty());
        }
    }
}
