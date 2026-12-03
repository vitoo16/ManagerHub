//! Exact-layout fixed-width edit for the non-default synthetic candidate encoder.
use super::{IndexBuilder, parse_game_db_tables, person_data::FINISHING_INDEX};
use crate::DecodeError;
use hmac::{Hmac, Mac};
use sha2::Sha512;
use std::sync::atomic::AtomicBool;

pub(super) const WRITE_DB_VERSION: u16 = 0x774;

pub(crate) fn patch_finishing(
    bytes: &mut [u8],
    key: &[u8; 32],
    uid: i32,
    expected: u8,
    value: u8,
    cancel: &AtomicBool,
) -> Result<(), DecodeError> {
    if !(1..=20).contains(&expected) || !(1..=20).contains(&value) || expected == value {
        return Err(DecodeError::CorruptDatabase);
    }
    let builder = IndexBuilder {
        playing_offsets: Some(Default::default()),
        ..Default::default()
    };
    let (index, version, date) = parse_game_db_tables(bytes, Some(key), cancel, builder)?;
    if version != WRITE_DB_VERSION {
        return Err(DecodeError::UnsupportedDbVersion);
    }
    let mut people = index.persons.iter().filter(|p| p.ids.uid == uid);
    let row = people
        .next()
        .and_then(|p| p.player)
        .ok_or(DecodeError::CorruptDatabase)?
        .playing_row_id;
    // A row shared with another person would not be a single-entity edit.
    if people.next().is_some()
        || index
            .persons
            .iter()
            .filter(|p| p.player.is_some_and(|body| body.playing_row_id == row))
            .count()
            != 1
    {
        return Err(DecodeError::CorruptDatabase);
    }
    let remaining = index
        .playing_offsets
        .as_ref()
        .and_then(|positions| positions.get(&row))
        .ok_or(DecodeError::CorruptDatabase)?;
    let offset = bytes.len() - remaining + FINISHING_INDEX;
    let footer = bytes.len() - 64;
    if !(9..footer - 4).contains(&offset) || !(1..=100).contains(&bytes[offset]) {
        return Err(DecodeError::CorruptDatabase);
    }
    let parsed = index.finish(version, date, true, cancel)?;
    if parsed
        .public_player_attributes(uid)
        .and_then(|attrs| attrs.get("finishing").copied())
        != Some(expected)
    {
        return Err(DecodeError::CorruptDatabase);
    }
    bytes[offset] = value * 5;
    let mut mac = Hmac::<Sha512>::new_from_slice(key).map_err(|_| DecodeError::CorruptDatabase)?;
    mac.update(&bytes[9..footer - 4]);
    bytes[footer..].copy_from_slice(&mac.finalize().into_bytes());
    Ok(())
}
