mod archive;
mod binary;
mod summary;

pub use archive::{Archive, ArchiveMember, MAX_SAVE_BYTES, verify_game_db_hmac};
pub use summary::{SaveSummary, parse_summary};

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DecodeError {
    Io,
    SizeLimitExceeded,
    InvalidSignature,
    UnsupportedContainer,
    CorruptDirectory,
    CorruptMember,
    CorruptDatabase,
    TamperedChecksum,
}

impl From<std::io::Error> for DecodeError {
    fn from(_: std::io::Error) -> Self {
        Self::Io
    }
}
