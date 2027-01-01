//! Address-free provisional player projections and exact-build FM2013 memory codecs.
//!
//! Organized by feature into:
//! - [`model`]: data types, field definitions, contracts, ability/vitals, and season stats.
//! - [`roster`]: indexed roster observation, graph diagnostics, bounded search, and staff facets.
//! - `decode`: exact-build binary memory decoders and mode-3 CA/PA codecs (`cfg(any(windows, test))`).

#[cfg(any(windows, test))]
pub(crate) mod decode;
mod model;
mod roster;
#[cfg(test)]
mod tests;

pub use model::{
    AbilitySummary, AttributeCategory, AttributeDefinition, CandidateKind, CandidatePlayer,
    ClubLink, ClubRelation, CompetitionPage, ContractClause, ContractObservation, EditorValues,
    ExtendedSeasonStats, FootballWorld, HiddenAttributes, LinkedObject, NationPage,
    ObservedCompetition, ObservedContract, ObservedNation, ObservedStadium, ObservedStaff,
    ObservedTeam, PersonalityAttributes, PlayerFields, PlayerSeasonStats, PlayerTeamMembership,
    PlayerVitals, PositionDefinition, ScanStop, SeasonStatLine, SquadTier, StadiumPage,
    StaffBoardRole, StaffEditorValues, StaffKind, TeamPage,
};
#[cfg(feature = "test-fixtures")]
pub use roster::SyntheticPlayerFixture;
#[cfg(any(windows, test))]
pub(crate) use roster::insert_player_with_dedup;
pub use roster::{
    FamilyCoverage, FamilyDiagnostics, GraphDiagnostics, ObjectFamily, PlayerOrder, PlayerPage,
    PlayerSearch, PlayerSearchResult, PlayerUidLookup, RosterObservation, StaffFacet, StaffPage,
};

#[cfg(any(windows, test))]
pub(crate) use decode::{
    BiographyLayout, COMP_DECORATED_NAME, COMP_MARKER_RVA, DUAL_MARKER_RVA, HUMAN_DECORATED_NAME,
    HUMAN_MARKER_RVA, HUMAN_PERSON_OFFSET, NATION_DECORATED_NAME, NATION_MARKER_RVA, NativeKinds,
    PLAYER_MARKER_RVA, STADIUM_DECORATED_NAME, STADIUM_MARKER_RVA, STAFF_DECORATED_NAME,
    STAFF_MARKER_RVA, STAFF_PERSON_OFFSET, ScanLimits, TEAM_DECORATED_NAME, TEAM_MARKER_RVA,
    candidate_profiled, candidate_with_anchor, competition_record, header_name, human_manager,
    nation_record, person_full_name, pointer, stadium, standalone_staff, team_record_with_club_ptr,
    valid_layout, word,
};
