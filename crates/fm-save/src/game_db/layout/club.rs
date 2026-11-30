use super::super::entity_data::{Finance, FinanceType};
use super::common::{skip_shared_metadata, skip_variant_map};
use crate::{
    DecodeError,
    game_db::reader::{GameReader, RecordId},
};

pub(in crate::game_db) struct ClubBase {
    pub(in crate::game_db) ids: RecordId,
    pub(in crate::game_db) full_name: String,
    pub(in crate::game_db) short_name: String,
    pub(in crate::game_db) six_letter_name: String,
}
fn parse_finance_basic(r: &mut GameReader<'_>) -> Result<i32, DecodeError> {
    let balance = r.i32()? as i32;
    r.skip(16)?;
    if r.ver >= 0x768 {
        r.u8()?;
    }
    if r.ver < 0x748 {
        r.skip(8)?;
    }
    r.skip(38)?;
    Ok(balance)
}
fn parse_finance_full(r: &mut GameReader<'_>) -> Result<Finance, DecodeError> {
    let transfer_budget_gbp = r.i32()? as i32;
    let transfer_budget_season_gbp = r.i32()? as i32;
    r.skip(84)?;
    if r.ver < 0x748 {
        r.u8()?;
    }
    r.skip(5)?;
    let weekly_wage_bill_gbp = r.i32()? as i32;
    r.skip(12)?;
    if r.ver >= 0x748 {
        r.skip(5)?;
    }
    r.skip(16)?;
    let weekly_wage_budget_gbp = r.i32()? as i32;
    r.skip(578)?;
    let n1 = r.i8()?;
    if n1 > 0 {
        r.skip(n1 * 33 * 4)?;
    }
    let n2 = r.i8()?;
    if n2 > 0 {
        r.skip(n2 * 5 * 4)?;
    }
    r.skip(57)?;
    if r.ver < 0x770 {
        r.u8()?;
    }
    r.skip(8)?;
    if r.ver >= 0x735 {
        r.i32()?;
    }
    if r.ver >= 0x770 {
        r.i32()?;
    }
    Ok(Finance {
        finance_type: FinanceType::Full,
        balance_gbp: Some(parse_finance_basic(r)?),
        transfer_budget_gbp: Some(transfer_budget_gbp),
        transfer_budget_season_gbp: Some(transfer_budget_season_gbp),
        weekly_wage_bill_gbp: Some(weekly_wage_bill_gbp),
        weekly_wage_budget_gbp: Some(weekly_wage_budget_gbp),
    })
}
pub(in crate::game_db) fn parse_finance(r: &mut GameReader<'_>) -> Result<Finance, DecodeError> {
    match r.i8()? {
        0 => Ok(Finance {
            finance_type: FinanceType::Basic,
            balance_gbp: Some(parse_finance_basic(r)?),
            ..Finance::default()
        }),
        1 => parse_finance_full(r),
        _ => Ok(Finance::default()),
    }
}
pub(in crate::game_db) fn skip_club_info_item(
    r: &mut GameReader<'_>,
    tag: i64,
) -> Result<(), DecodeError> {
    match tag {
        0 | 2 | 13 | 14 | 18 | 19 | 20 | 21 => {
            r.skip(5)?;
        }
        1 | 17 | 27 | 32 => {
            r.u8()?;
        }
        3 | 31 => {
            r.skip(12)?;
        }
        4 => {
            r.skip(20)?;
        }
        5 => {
            r.skip(24)?;
        }
        6 => {
            r.skip(19)?;
        }
        7 => {
            r.skip(16)?;
        }
        8 | 16 => {
            let n = r.i8()?;
            if n > 0 {
                r.skip(n * 4)?;
            }
        }
        9 => {
            r.skip(20)?;
            r.skip_string()?;
            r.skip_string()?;
            r.skip_string()?;
            r.skip_string()?;
        }
        10 => {
            r.skip(14)?;
        }
        12 => {
            r.skip(16)?;
        }
        15 => {
            r.skip(5)?;
        }
        22 => {
            let rc = r.i32()?;
            for _ in r.repeat(rc)? {
                r.i16()?;
                let rt = r.u8()?;
                if rt == 0x66 {
                    r.skip(13)?;
                } else {
                    if rt == 0x65 {
                        r.u8()?;
                        skip_variant_map(r)?;
                        r.i32()?;
                    } else {
                        r.i32()?;
                    }
                }
            }
            let b1 = r.u8()?;
            let ver22 = if b1 == 0xff { r.u8()? } else { 1 };
            if ver22 >= 2 {
                r.i32()?;
            }
            let nv = r.i8()?;
            if nv > 0 {
                r.skip(nv * 4)?;
            }
            if r.u8()? != 0 {
                let nw = r.i32()?;
                if nw > 0 {
                    r.skip(nw * 4)?;
                }
            }
            r.skip(11)?;
        }
        23 => {
            r.skip(6)?;
        }
        24 => {
            r.skip(9)?;
        }
        25 | 26 | 29 => {
            r.i32()?;
        }
        28 => {
            let n = r.i32()?;
            if n > 0 {
                r.skip(n * 4)?;
            }
            r.u8()?;
        }
        30 => {
            let n = r.i16()?;
            if n > 0 {
                r.skip(n * 5)?;
            }
        }
        33 => {}
        _ => {
            return Err(DecodeError::CorruptDatabase);
        }
    }
    Ok(())
}
pub(in crate::game_db) fn parse_club_base(r: &mut GameReader<'_>) -> Result<ClubBase, DecodeError> {
    r.skip(4)?;
    let full_name = r.string()?;
    let short_name = r.string()?;
    let six_letter_name = r.string()?;
    let n_kits = r.i8()?;
    if n_kits > 0 {
        r.skip(n_kits * 25)?;
    }
    r.u16()?;
    for _ in 0..4 {
        let n = r.i8()?;
        if n > 0 {
            r.skip(n * 4)?;
        }
    }
    let mut n = r.i8()?;
    if n > 0 {
        r.skip(n * 9)?;
    }
    n = r.i16()?;
    if n > 0 {
        r.skip(n * 27)?;
    }
    n = r.i16()?;
    if n > 0 {
        r.skip(n * 18)?;
    }
    n = r.i8()?;
    if n > 0 {
        r.skip(n * 6)?;
    }
    r.skip(17 + 12)?;
    let n_info = r.i16()?;
    for _ in r.repeat(n_info)? {
        let tag = r.u8()?;
        skip_club_info_item(r, tag)?;
    }
    if r.u8()? != 0 {
        skip_shared_metadata(r)?;
    }
    let rec = r.record()?;
    Ok(ClubBase {
        ids: rec,
        full_name,
        short_name,
        six_letter_name,
    })
}
