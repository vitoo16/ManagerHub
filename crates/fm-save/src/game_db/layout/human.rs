use super::{
    common::{skip_flagged_variant, skip_variant_map},
    person::{PersonName, parse_person_job, parse_person_name, skip_non_player_body},
};
use crate::{
    DecodeError,
    game_db::reader::{GameReader, RecordId},
};

pub(in crate::game_db) struct Human {
    pub(in crate::game_db) ids: RecordId,
    pub(in crate::game_db) name: PersonName,
    pub(in crate::game_db) team_row_id: i64,
}
pub(in crate::game_db) fn skip_human_configuration(
    r: &mut GameReader<'_>,
) -> Result<(), DecodeError> {
    r.u8()?;
    if r.ver >= 0x764 {
        r.u8()?;
    }
    if r.ver < 0x73d {
        r.u8()?;
    }
    r.skip(13)?;
    if r.ver < 0x76c {
        r.skip(8)?;
    }
    r.skip(3)?;
    if r.ver >= 0x741 {
        r.skip(25)?;
    }
    for _ in 0..6 {
        r.skip(6)?;
        if r.ver >= 0x73d {
            r.u8()?;
        }
        r.skip(4)?;
    }
    Ok(())
}
pub(in crate::game_db) fn skip_human_list(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let n = r.i32()?;
    for _ in r.repeat(n)? {
        let v = r.i32()?;
        r.skip(13)?;
        if v >= 2 {
            r.skip(17)?;
        }
    }
    Ok(())
}
pub(in crate::game_db) fn skip_human_settings(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let ver = r.i16()?;
    r.skip(171)?;
    if ver >= 0x1a {
        r.u8()?;
    }
    r.skip(47)?;
    if ver < 0x19 {
        r.u8()?;
    }
    r.skip(2)?;
    if ver >= 0x17 {
        r.u8()?;
    }
    r.skip(17)?;
    if ver >= 0x16 {
        r.u8()?;
    }
    if ver >= 0x1b {
        r.i16()?;
    }
    if ver < 0x19 {
        skip_human_list(r)?;
    } else {
        let n = r.i32()?;
        for _ in r.repeat(n)? {
            r.skip(13)?;
            skip_human_list(r)?;
        }
    }
    if ver >= 0x18 {
        skip_human_list(r)?;
    }
    Ok(())
}
pub(in crate::game_db) fn skip_bookmark_folder(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.nested(|r| {
        skip_variant_map(r)?;
        let n1 = r.i32()?;
        for _ in r.repeat(n1)? {
            skip_variant_map(r)?;
        }
        let n2 = r.i32()?;
        for _ in r.repeat(n2)? {
            skip_bookmark_folder(r)?;
        }
        Ok(())
    })
}
pub(in crate::game_db) fn skip_human_sublist(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let v = r.i32()?;
    r.skip(13)?;
    let n1 = r.i32()?;
    if n1 > 0 {
        return Err(DecodeError::CorruptDatabase);
    }
    let n2 = r.i32()?;
    if n2 > 0 {
        r.skip(n2 * 4)?;
    }
    if v >= 2 {
        r.skip(13)?;
        let n3 = r.i32()?;
        if n3 > 0 {
            return Err(DecodeError::CorruptDatabase);
        }
        if v >= 4 {
            r.u32()?;
            let n4 = r.i32()?;
            if n4 > 0 {
                r.skip(n4 * 12)?;
            }
        } else {
            let n4 = r.i32()?;
            if n4 > 0 {
                r.skip(n4 * 8)?;
            }
        }
    }
    Ok(())
}
pub(in crate::game_db) fn parse_human(r: &mut GameReader<'_>) -> Result<Human, DecodeError> {
    r.skip(6)?;
    if r.ver >= 0x75a {
        r.i32()?;
    }
    r.skip(16)?;
    r.skip_string()?;
    skip_human_configuration(r)?;
    skip_human_configuration(r)?;
    r.skip(14)?;
    if r.ver < 0x744 {
        r.u8()?;
    }
    r.i16()?;
    let mut n = r.u8()?;
    if n > 0 {
        r.skip(n * 8)?;
    }
    r.skip(129)?;
    if r.ver < 0x752 {
        r.skip(7)?;
    }
    r.u8()?;
    if r.ver < 0x752 {
        r.skip(8)?;
    }
    n = r.i8()?;
    for _ in r.repeat(n)? {
        skip_variant_map(r)?;
    }
    n = r.u16()?;
    for _ in r.repeat(n)? {
        skip_human_settings(r)?;
    }
    n = r.u16()?;
    for _ in r.repeat(n)? {
        skip_human_settings(r)?;
    }
    r.skip(16)?;
    n = r.i16()?;
    if n > 0 {
        r.skip(n * 16)?;
    }
    n = r.i16()?;
    if n > 0 {
        r.skip(n * 16)?;
    }
    n = r.i16()?;
    if n > 0 {
        r.skip(n * 8)?;
    }
    r.skip(12)?;
    if r.ver >= 0x751 {
        r.skip(12)?;
    }
    n = r.i32()?;
    for _ in r.repeat(n)? {
        let v = r.i32()?;
        if v >= 2 {
            skip_flagged_variant(r)?;
        } else {
            r.skip(8)?;
        }
        let m = r.i32()?;
        if m > 0 {
            r.skip(m * 4)?;
        }
        if v >= 5 {
            r.u32()?;
        }
        if v >= 3 {
            r.u8()?;
        }
        if v >= 4 {
            r.u8()?;
        }
        if v >= 6 {
            r.u8()?;
        }
    }
    n = r.i32()?;
    for _ in r.repeat(n)? {
        let v = r.i32()?;
        r.u8()?;
        skip_flagged_variant(r)?;
        r.skip(11)?;
        if v >= 2 {
            r.i16()?;
        }
    }
    r.i32()?;
    n = r.i32()?;
    for _ in r.repeat(n)? {
        skip_human_sublist(r)?;
    }
    if r.ver >= 0x749 {
        r.i32()?;
        n = r.i32()?;
        if n > 0 {
            r.skip(n * 30)?;
        }
        r.i32()?;
        n = r.i32()?;
        if n > 0 {
            r.skip(n * 29)?;
        }
        r.i32()?;
        n = r.i32()?;
        if n > 0 {
            r.skip(n * 29)?;
        }
    }
    n = r.i32()?;
    for _ in r.repeat(n)? {
        r.skip(18)?;
        if r.ver >= 0x754 {
            r.u8()?;
        }
    }
    r.skip(29)?;
    r.skip_string()?;
    r.skip_string()?;
    r.u8()?;
    r.skip_string()?;
    r.skip_string()?;
    r.skip_string()?;
    if r.i16()? != 0 {
        skip_bookmark_folder(r)?;
    }
    if r.u8()? != 0 {
        skip_variant_map(r)?;
    }
    if r.ver >= 0x73e {
        r.u32()?;
    }
    if r.ver >= 0x763 {
        r.u32()?;
    }
    if r.ver >= 0x76e {
        r.u32()?;
    }
    if r.ver >= 0x755 {
        r.u8()?;
    }
    if r.ver >= 0x759 {
        n = r.i32()?;
        if n > 0 {
            r.skip(n * 2)?;
        }
    }
    if r.ver >= 0x75e {
        r.skip(8)?;
    }
    if r.ver >= 0x769 {
        r.skip_date4()?;
    }
    skip_non_player_body(r)?;
    let job = parse_person_job(r)?;
    let person = parse_person_name(r)?;
    r.u32()?;
    let rec = r.record()?;
    Ok(Human {
        ids: rec,
        name: person,
        team_row_id: job,
    })
}
