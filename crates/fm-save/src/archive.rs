use std::{
    collections::HashSet,
    io::{Read, Seek, SeekFrom, Write},
};

use aes::Aes128;
use ctr::cipher::{KeyIvInit, StreamCipher};
use flate2::{Decompress, FlushDecompress, Status};
use hmac::{Hmac, Mac};
use sha2::Sha512;

use crate::{DecodeError, binary::Reader};

#[cfg(feature = "writer-candidate")]
pub mod candidate;

pub const MAX_SAVE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_DIRECTORY_STORED: usize = 512 * 1024;
const MAX_DIRECTORY_BYTES: usize = 2 * 1024 * 1024;
pub(crate) const MAX_MEMBER_BYTES: usize = 200 * 1024 * 1024;
const DATA_START: u64 = 18;
const AFE_SIGNATURE: &[u8] = b"\x02\x01afe.";
const FMF_SIGNATURE: &[u8] = b"\x02\x01fmf.";
const DIRECTORY_HEADER: &[u8] = b"\x02\x01fmf.\x04\x00\x00";
const MAX_FILES: usize = 10_000;
const MAX_DEPTH: usize = 8;

#[derive(Debug, PartialEq, Eq)]
pub struct ArchiveMember {
    pub path: String,
    pub offset: u64,
    pub stored_bytes: u64,
    pub uncompressed_bytes: u64,
}

#[derive(Debug)]
pub struct Archive {
    compressed: bool,
    members: Vec<ArchiveMember>,
    #[cfg(feature = "writer-candidate")]
    directory_bytes: Vec<u8>,
    #[cfg(feature = "writer-candidate")]
    entry_remaining: Vec<usize>,
    #[cfg(feature = "writer-candidate")]
    directory_offset: u64,
}

pub(crate) fn inflate_into(
    mut input: impl Read,
    mut output: impl Write,
    limit: u64,
    error: DecodeError,
) -> Result<u64, DecodeError> {
    let mut decoder = Decompress::new(true);
    let mut compressed = [0u8; 32 * 1024];
    let mut plain = [0u8; 32 * 1024];
    let mut start = 0;
    let mut end = 0;
    loop {
        if start == end {
            end = input.read(&mut compressed)?;
            start = 0;
        }
        let before_in = decoder.total_in();
        let before_out = decoder.total_out();
        let status = decoder
            .decompress(&compressed[start..end], &mut plain, FlushDecompress::None)
            .map_err(|_| error)?;
        let consumed = (decoder.total_in() - before_in) as usize;
        let produced = (decoder.total_out() - before_out) as usize;
        start += consumed;
        if decoder.total_out() > limit {
            return Err(DecodeError::SizeLimitExceeded);
        }
        output.write_all(&plain[..produced])?;
        if status == Status::StreamEnd {
            return if start == end && input.read(&mut compressed[..1])? == 0 {
                Ok(decoder.total_out())
            } else {
                Err(error)
            };
        }
        if consumed == 0 && produced == 0 {
            return Err(error);
        }
    }
}

struct DecryptReader<R> {
    input: R,
    cipher: ctr::Ctr128BE<Aes128>,
}

impl<R: Read> Read for DecryptReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let read = self.input.read(buffer)?;
        self.cipher
            .try_apply_keystream(&mut buffer[..read])
            .map_err(|_| {
                std::io::Error::new(std::io::ErrorKind::InvalidData, "AES-CTR counter exhausted")
            })?;
        Ok(read)
    }
}

fn directory_text(reader: &mut Reader<'_>, allow_empty: bool) -> Result<String, DecodeError> {
    let count = reader.u32()? as usize;
    if count == 0 && allow_empty {
        return Ok(String::new());
    }
    if count == 0 || count > 128 {
        return Err(DecodeError::CorruptDirectory);
    }
    let text = reader.utf16(count, true)?;
    if reader.u16()? != 0
        || text.is_empty()
        || text
            .chars()
            .any(|c| c.is_control() || c == '/' || c == '\\')
    {
        return Err(DecodeError::CorruptDirectory);
    }
    Ok(text)
}

struct Directory {
    members: Vec<ArchiveMember>,
    paths: HashSet<String>,
    boundary: u64,
    #[cfg(feature = "writer-candidate")]
    entry_remaining: Vec<usize>,
}

impl Directory {
    fn parse_node(
        &mut self,
        reader: &mut Reader<'_>,
        prefix: &str,
        depth: usize,
    ) -> Result<(), DecodeError> {
        if depth > MAX_DEPTH {
            return Err(DecodeError::CorruptDirectory);
        }
        let prefix = if depth == 0 {
            if reader.u32()? != 0 {
                return Err(DecodeError::CorruptDirectory);
            }
            String::new()
        } else {
            format!("{}{}/", prefix, directory_text(reader, false)?)
        };
        let count = reader.u32()? as usize;
        if (depth == 0 && count == 0) || count > MAX_FILES - self.members.len() {
            return Err(DecodeError::CorruptDirectory);
        }
        for _ in 0..count {
            let path = format!(
                "{}{}{}",
                prefix,
                directory_text(reader, false)?,
                directory_text(reader, true)?
            );
            if !self.paths.insert(path.clone()) {
                return Err(DecodeError::CorruptDirectory);
            }
            #[cfg(feature = "writer-candidate")]
            self.entry_remaining.push(reader.remaining_len());
            let offset = u64::from(reader.u32()?);
            let stored_bytes = u64::from(reader.u32()?);
            let uncompressed_bytes = u64::from(reader.u32()?);
            if stored_bytes == 0 || uncompressed_bytes == 0 || offset + stored_bytes > self.boundary
            {
                return Err(DecodeError::CorruptDirectory);
            }
            self.members.push(ArchiveMember {
                path,
                offset,
                stored_bytes,
                uncompressed_bytes,
            });
        }
        if depth == 0 && reader.is_empty() {
            return Ok(());
        }
        let children = reader.u32()?;
        if children > 256 {
            return Err(DecodeError::CorruptDirectory);
        }
        for _ in 0..children {
            self.parse_node(reader, &prefix, depth + 1)?;
        }
        Ok(())
    }
}

impl Archive {
    pub fn read(source: &mut (impl Read + Seek), size: u64) -> Result<Self, DecodeError> {
        if size > MAX_SAVE_BYTES {
            return Err(DecodeError::SizeLimitExceeded);
        }
        if size < 28 {
            return Err(DecodeError::CorruptDirectory);
        }
        source.seek(SeekFrom::Start(0))?;
        let mut head = [0u8; DATA_START as usize];
        source.read_exact(&mut head)?;
        if head.starts_with(FMF_SIGNATURE) {
            return Err(DecodeError::UnsupportedContainer);
        }
        if !head.starts_with(AFE_SIGNATURE) || head[8] != 0 {
            return Err(DecodeError::InvalidSignature);
        }
        let mut header = Reader::new(&head[6..], DecodeError::CorruptDirectory);
        if header.u16()? != 4 {
            return Err(DecodeError::UnsupportedContainer);
        }
        header.take(1)?;
        let pointer = u64::from(header.u32()?);
        let base = u64::from(header.u32()?);
        let compressed = match header.take(1)?[0] {
            0 => false,
            1 => true,
            _ => return Err(DecodeError::CorruptDirectory),
        };
        if base != 0 && base != 9 {
            return Err(DecodeError::CorruptDirectory);
        }
        let directory_offset = pointer + base;
        if directory_offset < DATA_START || directory_offset + 9 >= size {
            return Err(DecodeError::CorruptDirectory);
        }
        let stored = (size - directory_offset - 9) as usize;
        if stored > MAX_DIRECTORY_STORED {
            return Err(DecodeError::SizeLimitExceeded);
        }
        source.seek(SeekFrom::Start(directory_offset))?;
        let mut magic = [0u8; 9];
        source.read_exact(&mut magic)?;
        if magic != DIRECTORY_HEADER {
            return Err(DecodeError::CorruptDirectory);
        }
        let mut compressed_directory = vec![0; stored];
        source.read_exact(&mut compressed_directory)?;
        let mut bytes = Vec::new();
        inflate_into(
            compressed_directory.as_slice(),
            &mut bytes,
            MAX_DIRECTORY_BYTES as u64,
            DecodeError::CorruptDirectory,
        )?;
        let mut reader = Reader::new(&bytes, DecodeError::CorruptDirectory);
        let mut directory = Directory {
            members: Vec::new(),
            paths: HashSet::new(),
            boundary: directory_offset - DATA_START,
            #[cfg(feature = "writer-candidate")]
            entry_remaining: Vec::new(),
        };
        directory.parse_node(&mut reader, "", 0)?;
        if !reader.is_empty() {
            return Err(DecodeError::CorruptDirectory);
        }
        let mut extents: Vec<_> = directory
            .members
            .iter()
            .map(|member| (member.offset, member.offset + member.stored_bytes))
            .collect();
        extents.sort_unstable();
        if extents
            .windows(2)
            .any(|entries| entries[0].1 > entries[1].0)
        {
            return Err(DecodeError::CorruptDirectory);
        }
        Ok(Self {
            compressed,
            members: directory.members,
            #[cfg(feature = "writer-candidate")]
            directory_bytes: bytes,
            #[cfg(feature = "writer-candidate")]
            entry_remaining: directory.entry_remaining,
            #[cfg(feature = "writer-candidate")]
            directory_offset,
        })
    }

    pub fn members(&self) -> &[ArchiveMember] {
        &self.members
    }

    pub fn compressed(&self) -> bool {
        self.compressed
    }

    /// Decode one member into a bounded sink. No full ciphertext or duplicate plaintext
    /// buffer is required; callers must discard partial sink output on error.
    pub fn decode_member_into(
        &self,
        source: &mut (impl Read + Seek),
        name: &str,
        budget: usize,
        mut output: impl Write,
    ) -> Result<Option<u64>, DecodeError> {
        let Some(member) = self.members.iter().find(|m| m.path == name) else {
            return Ok(None);
        };
        let limit = budget.min(MAX_MEMBER_BYTES);
        if member.uncompressed_bytes > limit as u64 {
            return Err(DecodeError::SizeLimitExceeded);
        }
        if member.stored_bytes < 40 {
            return Err(DecodeError::CorruptMember);
        }
        source.seek(SeekFrom::Start(DATA_START + member.offset))?;
        let mut envelope = [0u8; 40];
        source.read_exact(&mut envelope)?;
        let mut header = Reader::new(&envelope, DecodeError::CorruptMember);
        if header.u32()? != 16 || header.u32()? != 16 {
            return Err(DecodeError::CorruptMember);
        }
        let cipher = ctr::Ctr128BE::<Aes128>::new_from_slices(header.take(16)?, header.take(16)?)
            .map_err(|_| DecodeError::CorruptMember)?;
        let stored_payload = member.stored_bytes - 40;
        let mut reader = DecryptReader {
            input: source.take(stored_payload),
            cipher,
        };
        let actual = if self.compressed {
            inflate_into(
                &mut reader,
                &mut output,
                member.uncompressed_bytes,
                DecodeError::CorruptMember,
            )?
        } else {
            if stored_payload != member.uncompressed_bytes {
                return Err(DecodeError::CorruptMember);
            }
            std::io::copy(&mut reader, &mut output)?
        };
        if reader.input.limit() != 0 || actual != member.uncompressed_bytes {
            return Err(DecodeError::CorruptMember);
        }
        Ok(Some(actual))
    }

    /// For small metadata and fixtures. Large database readers should stream into a bounded sink.
    pub fn read_member(
        &self,
        source: &mut (impl Read + Seek),
        name: &str,
        budget: usize,
    ) -> Result<Option<Vec<u8>>, DecodeError> {
        let mut bytes = Vec::new();
        Ok(self
            .decode_member_into(source, name, budget, &mut bytes)?
            .map(|_| bytes))
    }
}

/// Validate the existing FM2013 footer contract without exposing or storing a signing key.
pub fn verify_game_db_hmac(bytes: &[u8], key: &[u8]) -> Result<(), DecodeError> {
    if bytes.len() < 77 || bytes[bytes.len() - 68..bytes.len() - 64] != 64i32.to_le_bytes() {
        return Err(DecodeError::CorruptDatabase);
    }
    let mut mac = Hmac::<Sha512>::new_from_slice(key).map_err(|_| DecodeError::CorruptDatabase)?;
    mac.update(&bytes[9..bytes.len() - 68]);
    mac.verify_slice(&bytes[bytes.len() - 64..])
        .map_err(|_| DecodeError::TamperedChecksum)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};

    fn compressed(bytes: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn streaming_inflate_enforces_output_and_exact_input() {
        let bytes = vec![42; 96 * 1024];
        let encoded = compressed(&bytes);
        let mut output = Vec::new();
        assert_eq!(
            inflate_into(
                encoded.as_slice(),
                &mut output,
                bytes.len() as u64,
                DecodeError::CorruptMember
            ),
            Ok(bytes.len() as u64)
        );
        assert_eq!(output, bytes);
        assert_eq!(
            inflate_into(
                encoded.as_slice(),
                std::io::sink(),
                bytes.len() as u64 - 1,
                DecodeError::CorruptMember
            ),
            Err(DecodeError::SizeLimitExceeded)
        );
        let mut trailing = encoded.clone();
        trailing.push(0);
        assert_eq!(
            inflate_into(
                trailing.as_slice(),
                std::io::sink(),
                bytes.len() as u64,
                DecodeError::CorruptMember
            ),
            Err(DecodeError::CorruptMember)
        );
        assert_eq!(
            inflate_into(
                &encoded[..encoded.len() - 1],
                std::io::sink(),
                bytes.len() as u64,
                DecodeError::CorruptMember
            ),
            Err(DecodeError::CorruptMember)
        );
    }

    fn word(output: &mut Vec<u8>, value: u32) {
        output.extend(value.to_le_bytes());
    }

    fn label(output: &mut Vec<u8>, value: &str) {
        let units: Vec<_> = value.encode_utf16().collect();
        word(output, units.len() as u32);
        if !units.is_empty() {
            for unit in units {
                output.extend(unit.to_le_bytes());
            }
            output.extend(0u16.to_le_bytes());
        }
    }

    fn entry(output: &mut Vec<u8>, stem: &str, offset: u32) {
        label(output, stem);
        label(output, ".dat");
        word(output, offset);
        word(output, 40);
        word(output, 1);
    }

    fn directory(child: &str, child_offset: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        word(&mut bytes, 0);
        word(&mut bytes, 1);
        entry(&mut bytes, "game_db", 0);
        word(&mut bytes, 1);
        label(&mut bytes, child);
        word(&mut bytes, 1);
        entry(&mut bytes, "data", child_offset);
        word(&mut bytes, 0);
        bytes
    }

    fn from_directory(raw: &[u8]) -> Result<Archive, DecodeError> {
        let offset = DATA_START + 80;
        let mut file = b"\x02\x01afe.\x04\x00\x00".to_vec();
        word(&mut file, offset as u32 - 9);
        word(&mut file, 9);
        file.push(0);
        file.resize(offset as usize, 0);
        file.extend(DIRECTORY_HEADER);
        file.extend(compressed(raw));
        let size = file.len() as u64;
        Archive::read(&mut std::io::Cursor::new(file), size)
    }

    #[test]
    fn nested_directory_is_validated_without_accessing_filesystem_paths() {
        let parsed = from_directory(&directory("group", 40)).unwrap();
        assert_eq!(parsed.members()[1].path, "group/data.dat");
        assert_eq!(
            from_directory(&directory("bad/name", 40)).unwrap_err(),
            DecodeError::CorruptDirectory
        );
        assert_eq!(
            from_directory(&directory("group", 39)).unwrap_err(),
            DecodeError::CorruptDirectory
        );
        assert_eq!(
            from_directory(&directory("group", 41)).unwrap_err(),
            DecodeError::CorruptDirectory
        );
        let mut raw = directory("group", 40);
        raw.push(0);
        assert_eq!(
            from_directory(&raw).unwrap_err(),
            DecodeError::CorruptDirectory
        );
    }
}
