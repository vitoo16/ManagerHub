use super::{
    common::{
        skip_flagged_variant, skip_preference_records, skip_ref_i16_save, skip_ref_i32_save,
        skip_ref_team_save,
    },
    human::parse_human,
};
use crate::{
    DecodeError,
    game_db::{RawPerson, reader::GameReader},
};

pub(in crate::game_db) struct PersonName {
    pub(in crate::game_db) first_name_row_id: i64,
    pub(in crate::game_db) second_name_row_id: i64,
    pub(in crate::game_db) common_name_row_id: i64,
    pub(in crate::game_db) full_name: String,
}
pub(in crate::game_db) fn skip_contract_base(
    r: &mut GameReader<'_>,
    _ctag: i64,
) -> Result<(), DecodeError> {
    r.skip(8)?;
    if r.ver >= 0x753 {
        r.i32()?;
    }
    r.skip(11)?;
    let nc = r.i32()?;
    if nc > 0 {
        r.skip(nc * 22)?;
    }
    r.skip(11)?;
    if r.ver >= 0x75b {
        r.u16()?;
    } else {
        r.u8()?;
    }
    r.skip(12)?;
    Ok(())
}
pub(in crate::game_db) fn skip_contract_object(
    r: &mut GameReader<'_>,
    ctag: i64,
) -> Result<(), DecodeError> {
    if ctag == 0 {
        r.skip(14)?;
        let n1 = r.i8()?;
        if n1 > 0 {
            r.skip(n1 * 6)?;
        }
        let n2 = r.i8()?;
        if n2 > 0 {
            r.skip(n2 * 5)?;
        }
        r.u8()?;
        return skip_contract_base(r, ctag);
    }
    if ctag == 1 {
        r.skip(18)?;
        return skip_contract_base(r, ctag);
    }
    if ctag == 2 || ctag == 3 || ctag == 6 {
        return skip_contract_base(r, ctag);
    }
    if ctag == 7 {
        r.skip(10)?;
        return Ok(());
    }
    Ok(())
}
pub(in crate::game_db) fn skip_contract_history(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let ct = r.u8()?;
    r.skip(10)?;
    if ct != 7 {
        skip_contract_object(r, ct)?;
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
pub(in crate::game_db) fn parse_person_job(r: &mut GameReader<'_>) -> Result<i64, DecodeError> {
    r.skip(18)?;
    let current_team_row_id = r.i32()?;
    r.skip(5)?;
    let n = r.u8()?;
    if n > 0 {
        r.skip(n * 4)?;
    }
    r.skip(8)?;
    let nc = r.i8()?;
    for _ in r.repeat(nc)? {
        let ct = r.u8()?;
        skip_contract_object(r, ct)?;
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
    Ok(current_team_row_id)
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
pub(in crate::game_db) fn parse_player_body(r: &mut GameReader<'_>) -> Result<i64, DecodeError> {
    r.skip(10)?;
    let playing_data_row_id = r.i32()?;
    r.skip(33)?;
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
    Ok(playing_data_row_id)
}
pub(in crate::game_db) fn skip_non_player_body(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.skip(22)?;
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
    Ok(())
}
pub(in crate::game_db) fn parse_person_name(
    r: &mut GameReader<'_>,
) -> Result<PersonName, DecodeError> {
    let first_name_row_id = r.i32()?;
    let second_name_row_id = r.i32()?;
    let common_name_row_id = r.i32()?;
    let full_name = r.string()?;
    r.skip(19)?;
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
    Ok(PersonName {
        first_name_row_id,
        second_name_row_id,
        common_name_row_id,
        full_name,
    })
}
pub(in crate::game_db) fn read_person(
    r: &mut GameReader<'_>,
    tag: i64,
) -> Result<Option<RawPerson>, DecodeError> {
    if tag == 9 {
        let human = parse_human(r)?;
        return Ok(Some(RawPerson {
            ids: human.ids,
            name: human.name,
            team_row_id: human.team_row_id,
            tag,
            playing_row_id: None,
        }));
    }
    if matches!(tag, 1..=3) {
        let playing_row_id = if tag == 2 || tag == 3 {
            Some(parse_player_body(r)?)
        } else {
            None
        };
        if tag == 1 || tag == 3 {
            skip_non_player_body(r)?;
        }
        let team_row_id = parse_person_job(r)?;
        let name = parse_person_name(r)?;
        r.u32()?;
        let ids = r.record()?;
        return Ok(Some(RawPerson {
            ids,
            name,
            team_row_id,
            tag,
            playing_row_id,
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
            parse_person_name(r)?;
            r.skip(16)?;
        }
        5 => {
            r.skip_string()?;
            r.skip_string()?;
            r.skip(16)?;
        }
        6 => {
            r.skip(12)?;
            parse_person_name(r)?;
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
            parse_person_name(r)?;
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
            parse_person_name(r)?;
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
