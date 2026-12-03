mod archive;
mod binary;
mod game_db;
mod lang_db;
mod summary;

#[cfg(feature = "writer-candidate")]
pub use archive::candidate;
pub use archive::{Archive, ArchiveMember, MAX_SAVE_BYTES, verify_game_db_hmac};
pub use game_db::{
    ClubDetail, CompetitionDetail, DatabaseIndex, DatabaseIndexSummary, EntityCounts,
    EntityIdentity, EntityKind, Finance, FinanceType, IdentityPage, IdentityQuery, IdentitySort,
    MAX_GAME_DB_BYTES, MAX_IDENTITY_PAGE, ManagedClub, NationDetail, OpponentClub, PersonListRow,
    PlayerDetail, PublicContract, PublicFootball, QueryPage, ReadMode, StadiumDetail, StaffDetail,
    TeamDetail, parse_game_db_index, position_summary,
};
pub use lang_db::{LanguageDb, MAX_LANG_DB_BYTES, read_language_db};
pub use summary::{ManagedHuman, SaveSummary, parse_humans_member, parse_summary};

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
