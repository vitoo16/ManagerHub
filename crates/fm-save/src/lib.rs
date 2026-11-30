mod archive;
mod binary;
mod game_db;
mod summary;

pub use archive::{Archive, ArchiveMember, MAX_SAVE_BYTES, verify_game_db_hmac};
pub use game_db::{
    DatabaseIndex, DatabaseIndexSummary, EntityCounts, EntityIdentity, EntityKind, IdentityPage,
    MAX_GAME_DB_BYTES, MAX_IDENTITY_PAGE, PlayerDetail, ReadMode, StaffDetail, parse_game_db_index,
};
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
    UnsupportedDbVersion,
    MissingGameDb,
    Cancelled,
    TamperedChecksum,
}

impl From<std::io::Error> for DecodeError {
    fn from(_: std::io::Error) -> Self {
        Self::Io
    }
}
