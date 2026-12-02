use crate::{DecodeError, game_db::reader::GameReader};

pub(in crate::game_db) fn skip_variant_value(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.nested(|r| {
        let tag = r.u8()?;
        if tag == 0x11 || tag == 0x13 {
            r.u8()?;
            return Ok(());
        }
        if tag == 0x12 || tag == 0x14 {
            r.i16()?;
            return Ok(());
        }
        if tag == 0x15 {
            r.i32()?;
            return Ok(());
        }
        match tag {
            0 => {}
            1 => {
                r.i32()?;
            }
            2 => {
                r.u32()?;
            }
            3 => {
                r.u8()?;
            }
            4 => {
                r.u32()?;
            }
            5 => {
                r.skip(8)?;
            }
            6 => {
                r.skip_string()?;
            }
            7 => {
                r.i32()?;
            }
            8 => {
                r.skip(4)?;
            }
            9 => {
                r.skip(8)?;
            }
            10 => {
                skip_variant_map(r)?;
            }
            11 | 12 => {
                skip_variant_list(r)?;
            }
            13 => {
                r.skip_date5()?;
            }
            14 => {
                r.skip_string()?;
            }
            15 => {
                r.skip(8)?;
            }
            16 => {
                let len = r.u32()?;
                r.skip(len)?;
            }
            22 => {
                r.skip(8)?;
            }
            _ => {
                return Err(DecodeError::CorruptDatabase);
            }
        }
        Ok(())
    })
}
pub(in crate::game_db) fn skip_variant_list(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let count = r.i32()?;
    if !(0..=200_000).contains(&count) {
        return Err(DecodeError::CorruptDatabase);
    }
    for _ in r.repeat(count)? {
        skip_variant_value(r)?;
    }
    Ok(())
}
pub(in crate::game_db) fn skip_variant_map(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let count = r.i32()?;
    if !(0..=200_000).contains(&count) {
        return Err(DecodeError::CorruptDatabase);
    }
    for _ in r.repeat(count)? {
        r.u32()?;
        skip_variant_value(r)?;
    }
    Ok(())
}
pub(in crate::game_db) fn skip_shared_metadata(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let iters = if r.ver >= 0x732 { 26 } else { 25 };
    for _ in r.repeat(iters)? {
        let f0 = r.u8()?;
        r.u8()?;
        if f0 != 0 {
            r.skip(8)?;
        } else {
            r.i32()?;
        }
    }
    Ok(())
}
pub(in crate::game_db) fn skip_ref_i32_save(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    if r.i32()? == -2 {
        r.i32()?;
    }
    Ok(())
}
pub(in crate::game_db) fn skip_ref_i16_save(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    if r.i16()? == -2 {
        r.i32()?;
    }
    Ok(())
}
pub(in crate::game_db) fn skip_ref_team_save(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let mode = r.u8()?;
    if mode == 2 {
        return Err(DecodeError::CorruptDatabase);
    }
    let value = r.i32()?;
    if value != -1 && mode == 1 {
        r.i32()?;
    }
    Ok(())
}
pub(in crate::game_db) fn skip_club_history(
    r: &mut GameReader<'_>,
    flag: bool,
) -> Result<(), DecodeError> {
    r.skip(98)?;
    if flag {
        let cnt = r.i16()?;
        if cnt > 0 {
            r.skip(cnt * 2)?;
        }
    }
    let n = r.i8()?;
    for _ in r.repeat(n)? {
        r.skip(10)?;
        if r.ver >= 0x762 {
            r.u8()?;
        }
    }
    Ok(())
}
pub(in crate::game_db) fn skip_preference_records(
    r: &mut GameReader<'_>,
) -> Result<(), DecodeError> {
    r.u8()?;
    let m = r.i16()?;
    for _ in r.repeat(m)? {
        let v = r.i8()?;
        r.skip(21)?;
        if v >= 3 {
            r.u8()?;
        }
    }
    Ok(())
}
pub(in crate::game_db) fn skip_comp_history(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.skip(18)?;
    if r.ver >= 0x740 {
        r.i32()?;
    }
    r.skip(17)?;
    Ok(())
}
pub(in crate::game_db) fn skip_flagged_variant(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let v = r.i32()?;
    if ((v >> 23) & 1) != 0 {
        skip_variant_value(r)?;
    }
    Ok(())
}
pub(in crate::game_db) fn skip_nation_entry(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    r.skip_string()?;
    r.skip_string()?;
    r.skip_string()?;
    r.skip(3)?;
    if r.ver >= 0x737 {
        r.u16()?;
    }
    r.skip(27)?;
    if r.ver >= 0x760 {
        r.i32()?;
    }
    Ok(())
}
pub(in crate::game_db) fn skip_team_history(r: &mut GameReader<'_>) -> Result<(), DecodeError> {
    let ver = r.u8()?;
    for _ in 0..2 {
        let n = r.i32()?;
        if n > 0 {
            r.skip(n * 48)?;
        }
    }
    r.skip(2 + 4 + 4 + 8 + 8 + 4 + 4 + 2 + 56 + 4)?;
    for _ in 0..2 {
        let n = r.i32()?;
        if n > 0 {
            r.skip(n * 18)?;
        }
    }
    if ver >= 8 {
        r.skip(12)?;
    }
    r.skip(8)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn recursive_variants_fail_closed_at_depth_limit() {
        let mut bytes = Vec::new();
        for _ in 0..40 {
            bytes.push(11); // nested list
            bytes.extend_from_slice(&1i32.to_le_bytes());
        }
        bytes.push(0);
        let cancel = AtomicBool::new(false);
        let mut reader = GameReader::new(&bytes, &cancel);
        assert_eq!(
            skip_variant_value(&mut reader),
            Err(DecodeError::SizeLimitExceeded)
        );
    }
}
