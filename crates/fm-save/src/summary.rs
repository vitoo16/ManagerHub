use serde::Serialize;

use crate::{DecodeError, binary::Reader};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSummary {
    pub database_label: String,
    pub game_version: String,
    pub game_date: Option<String>,
}

pub(crate) fn date(day: u16, year: u16) -> Option<String> {
    if !(1850..=2200).contains(&year) {
        return None;
    }
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let mut day = day;
    let months = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    for (month, length) in months.into_iter().enumerate() {
        if day < length {
            return Some(format!("{year:04}-{:02}-{:02}", month + 1, day + 1));
        }
        day -= length;
    }
    None
}

/// Metadata only: this is not a database decode or an exact-build compatibility claim.
pub fn parse_summary(bytes: &[u8]) -> Result<SaveSummary, DecodeError> {
    let mut reader = Reader::new(bytes, DecodeError::CorruptMember);
    if reader.take(6)? != b"\x02\x01tad." {
        return Err(DecodeError::CorruptMember);
    }
    reader.take(3)?;
    let database_label = reader.si_string()?;
    let game_version = reader.si_string()?;
    if database_label.len() > 512 || game_version.len() > 128 {
        return Err(DecodeError::SizeLimitExceeded);
    }
    reader.take(1)?;
    let humans = reader.u32()?;
    if humans > 256 {
        return Err(DecodeError::CorruptMember);
    }
    for _ in 0..humans {
        reader.si_string()?;
        reader.si_string()?;
    }
    let game_date = date(reader.u16()?, reader.u16()?);
    Ok(SaveSummary {
        database_label,
        game_version,
        game_date,
    })
}
