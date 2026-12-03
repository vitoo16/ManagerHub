//! Synthetic candidate encoding only. Never enable this feature in a desktop/runtime build.
//! This slice accepts small immutable in-memory fixtures, not paths, sessions or user saves.
use super::{Archive, DATA_START, DIRECTORY_HEADER, MAX_DIRECTORY_STORED};
use crate::{DecodeError, game_db, parse_summary};
use aes::Aes128;
use ctr::cipher::{KeyIvInit, StreamCipher};
use flate2::{Compression, write::ZlibEncoder};
use std::{
    io::{Cursor, Write},
    sync::atomic::{AtomicBool, Ordering},
};

const MAX_FIXTURE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct FinishingEdit {
    pub uid: i32,
    pub expected: u8,
    pub value: u8,
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), DecodeError> {
    if cancel.load(Ordering::Relaxed) {
        Err(DecodeError::Cancelled)
    } else {
        Ok(())
    }
}

fn deflate(bytes: &[u8]) -> Result<Vec<u8>, DecodeError> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes)?;
    Ok(encoder.finish()?)
}

fn write_word(target: &mut [u8], offset: usize, value: usize) -> Result<(), DecodeError> {
    let word = u32::try_from(value).map_err(|_| DecodeError::SizeLimitExceeded)?;
    target
        .get_mut(offset..offset + 4)
        .ok_or(DecodeError::CorruptDirectory)?
        .copy_from_slice(&word.to_le_bytes());
    Ok(())
}

/// Encode precisely one public finishing edit on a synthetic 13.3.3f359652 fixture.
/// The caller supplies a fresh synthetic envelope key/IV pair and signing key.
/// Errors or cancellation return no candidate; original bytes are immutable.
/// No arbitrary offset edits, paths, IO publication, or production authorization.
pub fn encode_finishing_fixture(
    source: &[u8],
    signing_key: &[u8; 32],
    edit: FinishingEdit,
    envelope_key_iv: [u8; 32],
    cancel: &AtomicBool,
) -> Result<Vec<u8>, DecodeError> {
    check_cancel(cancel)?;
    if source.len() > MAX_FIXTURE_BYTES {
        return Err(DecodeError::SizeLimitExceeded);
    }
    let mut input = Cursor::new(source);
    let mut archive = Archive::read(&mut input, source.len() as u64)?;
    let summary = archive
        .read_member(&mut input, "save_game_summary.dat", 1024 * 1024)?
        .ok_or(DecodeError::CorruptMember)?;
    if parse_summary(&summary)?.game_version != "13.3.3f359652" {
        return Err(DecodeError::UnsupportedDbVersion);
    }
    let mut game_db = archive
        .read_member(&mut input, "game_db.dat", MAX_FIXTURE_BYTES)?
        .ok_or(DecodeError::MissingGameDb)?;
    game_db::candidate::patch_finishing(
        &mut game_db,
        signing_key,
        edit.uid,
        edit.expected,
        edit.value,
        cancel,
    )?;
    check_cancel(cancel)?;
    let member = archive
        .members
        .iter()
        .find(|m| m.path == "game_db.dat")
        .ok_or(DecodeError::MissingGameDb)?;
    let old_offset = member.offset as usize;
    let old_stored = member.stored_bytes as usize;
    let start = DATA_START as usize + old_offset;
    let end = start + old_stored;
    if source[start + 8..start + 40] == envelope_key_iv {
        return Err(DecodeError::CorruptMember);
    }
    let mut payload = if archive.compressed {
        deflate(&game_db)?
    } else {
        game_db
    };
    let mut cipher =
        ctr::Ctr128BE::<Aes128>::new_from_slices(&envelope_key_iv[..16], &envelope_key_iv[16..])
            .map_err(|_| DecodeError::CorruptMember)?;
    cipher
        .try_apply_keystream(&mut payload)
        .map_err(|_| DecodeError::CorruptMember)?;
    let new_stored = payload.len() + 40;
    let old_directory = archive.directory_offset as usize;
    // Retain directory strings, recursion and all unknown bytes verbatim; only extent words change.
    for (entry, remaining) in archive.members.iter().zip(&archive.entry_remaining) {
        let pos = archive.directory_bytes.len() - remaining;
        if entry.path == "game_db.dat" {
            write_word(&mut archive.directory_bytes, pos + 4, new_stored)?;
        } else if entry.offset > member.offset {
            let offset = entry.offset as usize - old_stored + new_stored;
            write_word(&mut archive.directory_bytes, pos, offset)?;
        }
    }
    let directory = deflate(&archive.directory_bytes)?;
    if directory.len() > MAX_DIRECTORY_STORED {
        return Err(DecodeError::SizeLimitExceeded);
    }
    let new_directory = old_directory - old_stored + new_stored;
    let size = new_directory + DIRECTORY_HEADER.len() + directory.len();
    if size > MAX_FIXTURE_BYTES {
        return Err(DecodeError::SizeLimitExceeded);
    }
    check_cancel(cancel)?;
    let mut output = Vec::with_capacity(size);
    output.extend_from_slice(&source[..start]);
    output.extend_from_slice(&16u32.to_le_bytes());
    output.extend_from_slice(&16u32.to_le_bytes());
    output.extend_from_slice(&envelope_key_iv);
    output.extend_from_slice(&payload);
    output.extend_from_slice(&source[end..old_directory]);
    output.extend_from_slice(DIRECTORY_HEADER);
    output.extend_from_slice(&directory);
    // Preserve the validated header's pointer base (legacy absolute or relative).
    let base = u32::from_le_bytes(
        source[13..17]
            .try_into()
            .map_err(|_| DecodeError::CorruptDirectory)?,
    ) as usize;
    write_word(&mut output, 9, new_directory - base)?;
    check_cancel(cancel)?;
    Ok(output)
}
