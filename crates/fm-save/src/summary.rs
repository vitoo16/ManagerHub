use serde::Serialize;

use crate::{DecodeError, binary::Reader};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSummary {
    pub database_label: String,
    pub game_version: String,
    pub game_date: Option<String>,
    #[serde(skip)]
    pub(crate) managers: Vec<SummaryManager>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SummaryManager {
    pub manager_name: String,
    pub club_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedHuman {
    pub person_uid: Option<i32>,
    pub person_row_id: Option<i32>,
    pub manager_name: String,
    pub club_uid: Option<i32>,
    pub club_name: String,
}

const MAX_HUMANS: usize = 256;

fn bounded_name(reader: &mut Reader<'_>) -> Result<String, DecodeError> {
    let name = reader.si_string()?;
    if name.len() > 1024 {
        return Err(DecodeError::SizeLimitExceeded);
    }
    Ok(name)
}

pub fn parse_humans_member(bytes: &[u8]) -> Result<Vec<i32>, DecodeError> {
    let mut reader = Reader::new(bytes, DecodeError::CorruptMember);
    if reader.take(6)? != b"\x02\x01tad." {
        return Err(DecodeError::CorruptMember);
    }
    reader.take(3)?;
    let count = usize::from(reader.u16()?);
    if count > MAX_HUMANS {
        return Err(DecodeError::CorruptMember);
    }
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(reader.i32()?);
        reader.i32()?;
    }
    Ok(rows)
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

/// Save metadata and bounded summary manager names; not an exact-build compatibility claim.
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
    let humans = reader.u32()? as usize;
    if humans > MAX_HUMANS {
        return Err(DecodeError::CorruptMember);
    }
    let mut managers = Vec::with_capacity(humans);
    for _ in 0..humans {
        managers.push(SummaryManager {
            manager_name: bounded_name(&mut reader)?,
            club_name: bounded_name(&mut reader)?,
        });
    }
    let game_date = date(reader.u16()?, reader.u16()?);
    Ok(SaveSummary {
        database_label,
        game_version,
        game_date,
        managers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn humans_member_is_bounded_and_requires_all_rows() {
        let mut bytes = b"\x02\x01tad.\x05\x00\x00\x02\x00".to_vec();
        bytes.extend_from_slice(&(-1i32).to_le_bytes());
        bytes.extend_from_slice(&0i32.to_le_bytes());
        bytes.extend_from_slice(&42i32.to_le_bytes());
        bytes.extend_from_slice(&0i32.to_le_bytes());
        assert_eq!(parse_humans_member(&bytes), Ok(vec![-1, 42]));
        assert_eq!(
            parse_humans_member(&bytes[..bytes.len() - 1]),
            Err(DecodeError::CorruptMember)
        );
        bytes[9..11].copy_from_slice(&257u16.to_le_bytes());
        assert_eq!(parse_humans_member(&bytes), Err(DecodeError::CorruptMember));
    }
}
