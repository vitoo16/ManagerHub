use std::{
    collections::{HashMap, HashSet},
    io::{self, Read, Seek, SeekFrom},
    sync::atomic::{AtomicBool, Ordering},
};

use crate::{DecodeError, archive::inflate_into, binary::Reader, game_db::supported_version};

pub const MAX_LANG_DB_BYTES: u64 = 128 * 1024 * 1024;
const MAX_BLOCK_BYTES: u64 = 20 * 1024 * 1024;
const MAX_TABLE_RECORDS: u32 = 250_000;
const MAX_NAME_BYTES: usize = 1024;
const ENGLISH_ID: u32 = 8;

#[derive(Debug)]
pub(crate) struct LocalizedName {
    pub full: String,
    pub short: String,
}

#[derive(Debug)]
pub struct LanguageDb {
    pub version: u16,
    pub language_id: u32,
    pub(crate) cities: HashMap<i32, String>,
    pub(crate) stadiums: HashMap<i32, String>,
    pub(crate) competitions: HashMap<i32, LocalizedName>,
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), DecodeError> {
    if cancel.load(Ordering::Relaxed) {
        Err(DecodeError::Cancelled)
    } else {
        Ok(())
    }
}

struct CancellableReader<'a, R> {
    reader: R,
    cancel: &'a AtomicBool,
}

impl<R: Read> Read for CancellableReader<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("Cancelled"));
        }
        self.reader.read(buffer)
    }
}

/// Read only the selected language block. Directory and zlib stream must be well-formed.
pub fn read_language_db(
    input: &mut (impl Read + Seek),
    size: u64,
    cancel: &AtomicBool,
) -> Result<LanguageDb, DecodeError> {
    check_cancel(cancel)?;
    if !(20..=MAX_LANG_DB_BYTES).contains(&size) {
        return Err(DecodeError::SizeLimitExceeded);
    }
    input.seek(SeekFrom::Start(0))?;
    let mut header = [0u8; 10];
    input.read_exact(&mut header)?;
    let mut r = Reader::new(&header, DecodeError::CorruptDatabase);
    if r.take(6)? != b"\x02\x01tad." {
        return Err(DecodeError::InvalidSignature);
    }
    let version = r.u16()?;
    if !supported_version(version) {
        return Err(DecodeError::UnsupportedDbVersion);
    }
    r.u8()?;
    let count = usize::from(r.u8()?);
    let directory_end = 10 + count as u64 * 8;
    if !(1..=128).contains(&count) || directory_end >= size {
        return Err(DecodeError::CorruptDirectory);
    }
    let mut directory = vec![0; count * 8];
    input.read_exact(&mut directory)?;
    let mut r = Reader::new(&directory, DecodeError::CorruptDirectory);
    let mut entries = Vec::with_capacity(count);
    let mut ids = HashSet::new();
    for _ in 0..count {
        let id = r.u32()?;
        let start = 9 + u64::from(r.u32()?);
        if start < directory_end
            || start >= size
            || entries
                .last()
                .is_some_and(|(_, previous)| start <= *previous)
            || !ids.insert(id)
        {
            return Err(DecodeError::CorruptDirectory);
        }
        entries.push((id, start));
    }
    let chosen = entries
        .iter()
        .position(|(id, _)| *id == ENGLISH_ID)
        .unwrap_or(0);
    let (language_id, start) = entries[chosen];
    let end = entries.get(chosen + 1).map_or(size, |(_, offset)| *offset);
    input.seek(SeekFrom::Start(start))?;
    let input = CancellableReader {
        reader: input.take(end - start),
        cancel,
    };
    let mut bytes = Vec::new();
    let decoded = inflate_into(
        input,
        &mut bytes,
        MAX_BLOCK_BYTES,
        DecodeError::CorruptDatabase,
    );
    check_cancel(cancel)?;
    decoded?;
    parse_block(&bytes, version, language_id, cancel)
}

fn name(r: &mut Reader<'_>) -> Result<String, DecodeError> {
    let name = r.si_string()?;
    if name.len() > MAX_NAME_BYTES {
        return Err(DecodeError::SizeLimitExceeded);
    }
    Ok(name)
}

fn skip_names(r: &mut Reader<'_>, count: u8) -> Result<(), DecodeError> {
    for _ in 0..count {
        r.skip_si_string()?;
    }
    Ok(())
}

fn skip_tagged_names(r: &mut Reader<'_>, count: u8) -> Result<(), DecodeError> {
    for _ in 0..count {
        r.skip_si_string()?;
        r.u8()?;
    }
    Ok(())
}

fn skip_name_list(r: &mut Reader<'_>) -> Result<(), DecodeError> {
    let count = r.u8()?;
    skip_names(r, count)
}

fn parse_block(
    bytes: &[u8],
    version: u16,
    language_id: u32,
    cancel: &AtomicBool,
) -> Result<LanguageDb, DecodeError> {
    let mut r = Reader::new(bytes, DecodeError::CorruptDatabase);
    let mut db = LanguageDb {
        version,
        language_id,
        cities: HashMap::new(),
        stadiums: HashMap::new(),
        competitions: HashMap::new(),
    };
    for table in 0..15 {
        let count = r.u32()?;
        if count > MAX_TABLE_RECORDS {
            return Err(DecodeError::SizeLimitExceeded);
        }
        for _ in 0..count {
            check_cancel(cancel)?;
            let uid = r.u32()? as i32;
            match table {
                0 | 6 => {
                    let value = name(&mut r)?;
                    r.u8()?;
                    if table == 0 {
                        skip_tagged_names(&mut r, 1)?;
                    }
                    if !value.is_empty() {
                        let map = if table == 0 {
                            &mut db.cities
                        } else {
                            &mut db.stadiums
                        };
                        map.insert(uid, value);
                    }
                }
                1 => {
                    skip_tagged_names(&mut r, 4)?;
                    r.skip_si_string()?;
                }
                2 => {
                    skip_tagged_names(&mut r, 1)?;
                    skip_names(&mut r, 2)?;
                    skip_tagged_names(&mut r, 2)?;
                    skip_name_list(&mut r)?;
                }
                3 | 5 | 12 => skip_tagged_names(&mut r, 2)?,
                4 => {
                    skip_tagged_names(&mut r, 2)?;
                    skip_names(&mut r, 2)?;
                    skip_name_list(&mut r)?;
                }
                7 => skip_tagged_names(&mut r, 3)?,
                8 => {
                    let full = name(&mut r)?;
                    r.u8()?;
                    let short = name(&mut r)?;
                    r.u8()?;
                    r.skip_si_string()?;
                    if !full.is_empty() || !short.is_empty() {
                        let full = if full.is_empty() { short.clone() } else { full };
                        let short = if short.is_empty() {
                            full.clone()
                        } else {
                            short
                        };
                        db.competitions.insert(uid, LocalizedName { full, short });
                    }
                }
                9 => {
                    r.skip_si_string()?;
                    skip_name_list(&mut r)?;
                }
                10 => {
                    r.u8()?;
                    skip_name_list(&mut r)?;
                    r.u8()?;
                    skip_name_list(&mut r)?;
                }
                11 | 14 => skip_tagged_names(&mut r, 1)?,
                13 => {
                    skip_names(&mut r, 4)?;
                    r.take(4)?;
                }
                _ => unreachable!(),
            }
        }
    }
    if !r.is_empty() {
        return Err(DecodeError::CorruptDatabase);
    }
    Ok(db)
}
