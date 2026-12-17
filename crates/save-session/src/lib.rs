mod artifacts;
mod review_summary;
mod workbench;
pub use review_summary::{ManualReviewSummary, summarize_manual_reviews};
mod workbench_legacy;
#[cfg(test)]
mod writer_candidate;
pub use workbench::{
    ComparedOpponentTrial, MAX_WORKBENCH_RECORDS, ManualMatchReview, OpponentTrialAssumption,
    ReviewedWorkbenchArchive, SavedOpponentTrialComparison, SavedWorkbenchRecord, WorkbenchChange,
    WorkbenchKind, WorkbenchLegacyBinding, WorkbenchRequest, WorkbenchSnapshot, WorkbenchValue,
};
pub mod file_export;
mod reports;
pub use reports::{ReportArtifact, ReportRequest};
pub mod historical_library;
mod historical_validation;
pub mod inspection_library;
pub mod live_stats;
pub mod player_library;
mod portable_json;
pub mod preferences;
pub mod recovery_inventory;
pub use artifacts::{
    ArtifactArchiveContent, ArtifactArchiveReview, ArtifactArchiveStatus, ArtifactKind,
    ReviewedArtifactArchive, SavedScoutShortlist, SavedSquadPlans, SavedTacticalScenarios,
    SquadPlanInput,
};
mod matchday;
mod staff_briefing;
pub use matchday::{
    MAX_COMPARED_OPPONENT_TRIALS, MatchdayData, MatchdayRequest, OpponentMatchupReport,
    OpponentTrialAdoption, OpponentTrialEvaluation, OpponentTrialReport,
    PlanKey as MatchdayPlanKey, ReviewContext, SessionMatchday,
};
mod club_planning;
mod club_strategy;
pub use club_planning::{
    CONTRACT_PAGE_SIZE, ClubPlanningRequest, PlanningData, SessionClubPlanning,
};
mod recruitment;
mod squad;
pub use managerhub_domain::squad::{Formation, Plan as SquadPlan};
pub use managerhub_domain::tactical::Scenario as TacticalScenario;
pub use recruitment::{
    MAX_SHORTLIST, ScoutRequest, ScoutResult, SessionScout, SlotCandidate, SlotNeed,
};
pub use squad::{
    SessionSetPiece, SessionSquad, SessionSquadCandidates, SessionTactical, ValidatedSquadPlans,
};
mod ability;
pub use ability::SessionAbilityBudget;
mod development;
mod development_library;
pub use development::{AllocationRequest, DevelopmentSource, SessionDevelopment};
pub use development_library::{
    DevelopmentLibrarySnapshot, DevelopmentRebase, DevelopmentRebaseStatus, DevelopmentRecord,
    MAX_DEVELOPMENT_RECORDS, ReviewedDevelopmentArchive,
};
mod batch_drafts;
pub use batch_drafts::{BatchCounts, BatchPreview, BatchRequest, BatchScope, MassField};
mod drafts;
pub use drafts::{DraftAction, DraftFields, DraftPage, DraftPreview};
pub use managerhub_domain::development::Scenario as DevelopmentScenario;
use managerhub_domain::drafts::{DraftBook, DraftError, DraftStatus, PreparedDraft};
pub use managerhub_domain::drafts::{DraftEntity, DraftInput};
pub use managerhub_domain::roles::RoleTarget;
use managerhub_domain::roles::{ScoredRole, analyze_roles, score_duty};
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use managerhub_fm_save::{
    Archive, ClubDetail, CompetitionDetail, DatabaseIndex, DatabaseIndexSummary, DecodeError,
    EntityIdentity, LanguageDb, MAX_GAME_DB_BYTES, MAX_LANG_DB_BYTES, MAX_SAVE_BYTES, ManagedClub,
    ManagedHuman, NationDetail, PersonListRow, PlayerDetail, SaveSummary, StadiumDetail,
    StaffDetail, TeamDetail, parse_game_db_index, parse_humans_member, parse_summary,
    read_language_db,
};
pub use managerhub_fm_save::{EntityKind, IdentityQuery, ReadMode};
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionError {
    Busy,
    Cancelled,
    InvalidPath,
    SourceChanged,
    SourceMismatch,
    StaleSelection,
    IdExhausted,
    InvalidQuery,
    EditorRequired,
    PendingDrafts,
    StalePreview,
    StorageConflict,
    StorageLimit,
    Draft(DraftError),
    Io,
    Decode(DecodeError),
}

impl From<std::io::Error> for SessionError {
    fn from(_: std::io::Error) -> Self {
        Self::Io
    }
}

impl From<DecodeError> for SessionError {
    fn from(error: DecodeError) -> Self {
        if error == DecodeError::Cancelled {
            Self::Cancelled
        } else {
            Self::Decode(error)
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSummary {
    pub path: String,
    pub file_name: String,
    pub size: u64,
    pub sha256: String,
    #[serde(skip)]
    inspection_signature: String,
    #[serde(skip)]
    inspection_modified_ms: Option<u64>,
    pub compressed: bool,
    pub member_count: usize,
    pub summary: Option<SaveSummary>,
    pub database: DatabaseIndexSummary,
    pub managed_humans: Vec<ManagedHuman>,
    pub language_db: Option<LanguageAttachment>,
    write_capability: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageAttachment {
    pub file_name: String,
    pub size: u64,
    pub sha256: String,
    pub version: u16,
    pub language_id: u32,
}

#[derive(Debug)]
pub struct OpenedLanguageDb {
    attachment: LanguageAttachment,
    database: LanguageDb,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    /// Opaque revision token scoped to every native read and context mutation.
    pub id: String,
    /// Stable for the lifetime of the active career, including mode and language changes.
    pub session_id: String,
    pub context: SessionContext,
    pub draft_pending: bool,
    pub draft: Option<DraftStatus>,
    pub source: SourceSummary,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionContext {
    pub mode: ReadMode,
    pub managed_club: Option<ManagedClub>,
}

#[derive(Debug)]
pub struct OpenedSave {
    source: SourceSummary,
    index: DatabaseIndex,
}

impl OpenedSave {
    pub fn source(&self) -> &SourceSummary {
        &self.source
    }
}

struct ActiveSelection {
    selection: Selection,
    index: DatabaseIndex,
    drafts: DraftBook,
    preview: Option<(u64, PreparedDraft)>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionPage<T> {
    pub id: String,
    pub kind: EntityKind,
    pub total: usize,
    pub offset: usize,
    pub query: IdentityQuery,
    pub records: Vec<T>,
}

pub type SessionIdentityPage = SessionPage<EntityIdentity>;
pub type SessionPersonPage = SessionPage<PersonListRow>;

#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "record", rename_all = "snake_case")]
pub enum EntityDetail {
    Player(Box<PlayerDetail>),
    Staff(StaffDetail),
    Club(ClubDetail),
    Team(TeamDetail),
    Stadium(StadiumDetail),
    Nation(NationDetail),
    Competition(CompetitionDetail),
}

#[derive(Debug, Serialize)]
pub struct SessionEntityDetail {
    pub id: String,
    pub mode: ReadMode,
    #[serde(flatten)]
    pub detail: EntityDetail,
}

#[derive(Debug, Serialize)]
pub struct SessionRoleFits {
    pub id: String,
    pub uid: i32,
    pub target: Option<RoleTarget>,
    pub roles: Vec<ScoredRole<'static>>,
}

#[derive(Default)]
pub struct SelectionSession {
    next_id: u64,
    next_preview_id: u64,
    active: Option<ActiveSelection>,
}

impl SelectionSession {
    pub fn selected(&self) -> Option<&Selection> {
        self.active.as_ref().map(|active| &active.selection)
    }

    pub fn select(&mut self, opened: OpenedSave) -> Result<&Selection, SessionError> {
        if self.has_pending_drafts() {
            return Err(SessionError::PendingDrafts);
        }
        self.next_id = self.next_revision()?;
        let id = self.next_id.to_string();
        let managed_club = opened
            .source
            .managed_humans
            .iter()
            .filter_map(|human| human.club_uid)
            .find_map(|uid| opened.index.managed_club(uid));
        Ok(&self
            .active
            .insert(ActiveSelection {
                selection: Selection {
                    id: id.clone(),
                    session_id: id,
                    context: SessionContext {
                        mode: ReadMode::Realism,
                        managed_club,
                    },
                    draft_pending: false,
                    draft: None,
                    source: opened.source,
                },
                index: opened.index,
                drafts: DraftBook::default(),
                preview: None,
            })
            .selection)
    }

    fn next_revision(&self) -> Result<u64, SessionError> {
        self.next_id.checked_add(1).ok_or(SessionError::IdExhausted)
    }

    fn active(&self, id: &str) -> Result<&ActiveSelection, SessionError> {
        self.active
            .as_ref()
            .filter(|active| active.selection.id == id)
            .ok_or(SessionError::StaleSelection)
    }

    pub fn page(
        &self,
        id: &str,
        kind: EntityKind,
        offset: usize,
        limit: usize,
    ) -> Result<SessionIdentityPage, SessionError> {
        self.query(id, kind, IdentityQuery::default(), offset, limit)
    }

    pub fn query(
        &self,
        id: &str,
        kind: EntityKind,
        query: IdentityQuery,
        offset: usize,
        limit: usize,
    ) -> Result<SessionIdentityPage, SessionError> {
        let active = self.active(id)?;
        let page = active
            .index
            .query(kind, &query, offset, limit)
            .ok_or(SessionError::InvalidQuery)?;
        Ok(SessionIdentityPage {
            id: id.to_owned(),
            kind,
            total: page.total,
            offset,
            query,
            records: page.records,
        })
    }

    /// Same filter/order/page bounds as the identity browser; only visible person facts are projected.
    pub fn query_people(
        &self,
        id: &str,
        kind: EntityKind,
        query: IdentityQuery,
        offset: usize,
        limit: usize,
    ) -> Result<SessionPersonPage, SessionError> {
        let active = self.active(id)?;
        let page = active
            .index
            .query_people(kind, &query, offset, limit)
            .ok_or(SessionError::InvalidQuery)?;
        Ok(SessionPersonPage {
            id: id.to_owned(),
            kind,
            total: page.total,
            offset,
            query,
            records: page.records,
        })
    }

    /// Atomically enrich only the active career; old revision tokens become stale.
    pub fn attach_language(
        &mut self,
        id: &str,
        opened: OpenedLanguageDb,
    ) -> Result<&Selection, SessionError> {
        self.active(id)?;
        let next_id = self.next_revision()?;
        let active = self.active.as_mut().ok_or(SessionError::StaleSelection)?;
        active.index.apply_language_db(opened.database);
        active.selection.source.language_db = Some(opened.attachment);
        active.selection.id = next_id.to_string();
        active.preview = None;
        self.next_id = next_id;
        Ok(&active.selection)
    }

    /// Change display permissions and global club atomically. New careers always start in Realism.
    /// No-op updates preserve the revision; invalid/stale updates preserve the entire session.
    pub fn set_context(
        &mut self,
        id: &str,
        mode: ReadMode,
        managed_club_uid: Option<i32>,
    ) -> Result<&Selection, SessionError> {
        let active = self.active(id)?;
        let managed_club = managed_club_uid
            .map(|uid| {
                active
                    .index
                    .managed_club(uid)
                    .ok_or(SessionError::InvalidQuery)
            })
            .transpose()?;
        let context = SessionContext { mode, managed_club };
        if context != active.selection.context {
            let next_id = self.next_revision()?;
            let active = self.active.as_mut().ok_or(SessionError::StaleSelection)?;
            active.selection.context = context;
            active.update_draft_status();
            active.preview = None;
            active.selection.id = next_id.to_string();
            self.next_id = next_id;
        }
        self.selected().ok_or(SessionError::StaleSelection)
    }

    /// Realism uses source attributes; Editor projects staged public attribute changes.
    pub fn role_fits(
        &self,
        id: &str,
        uid: i32,
        target: Option<RoleTarget>,
    ) -> Result<SessionRoleFits, SessionError> {
        let active = self.active(id)?;
        let attributes = active
            .index
            .public_player_attributes(uid)
            .ok_or(SessionError::InvalidQuery)?;
        let value = |key: &str| {
            attributes
                .get(key)
                .copied()
                .map(|original| active.working_rating(uid, "attributes", key, original))
        };
        let roles = match &target {
            Some(target) => {
                vec![score_duty("FM2013", target, value).ok_or(SessionError::InvalidQuery)?]
            }
            None => analyze_roles("FM2013", value),
        };
        Ok(SessionRoleFits {
            id: id.to_owned(),
            uid,
            target,
            roles,
        })
    }

    /// Project fields according to Rust-owned session mode, never a per-record renderer override.
    pub fn entity_detail(
        &self,
        id: &str,
        kind: EntityKind,
        uid: i32,
    ) -> Result<SessionEntityDetail, SessionError> {
        let active = self.active(id)?;
        let detail = match kind {
            EntityKind::Player => active
                .index
                .player_detail(uid, active.selection.context.mode)
                .map(|detail| EntityDetail::Player(Box::new(detail))),
            EntityKind::Staff => active
                .index
                .staff_detail(uid, active.selection.context.mode)
                .map(EntityDetail::Staff),
            EntityKind::Club => active.index.club_detail(uid).map(EntityDetail::Club),
            EntityKind::Team => active.index.team_detail(uid).map(EntityDetail::Team),
            EntityKind::Stadium => active.index.stadium_detail(uid).map(EntityDetail::Stadium),
            EntityKind::Nation => active.index.nation_detail(uid).map(EntityDetail::Nation),
            EntityKind::Competition => active
                .index
                .competition_detail(uid)
                .map(EntityDetail::Competition),
        }
        .ok_or(SessionError::InvalidQuery)?;
        Ok(SessionEntityDetail {
            id: id.to_owned(),
            mode: active.selection.context.mode,
            detail,
        })
    }

    pub fn close(&mut self, id: &str) -> Result<(), SessionError> {
        self.active(id)?;
        if self.has_pending_drafts() {
            return Err(SessionError::PendingDrafts);
        }
        self.active = None;
        Ok(())
    }
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), SessionError> {
    if cancel.load(Ordering::Relaxed) {
        Err(SessionError::Cancelled)
    } else {
        Ok(())
    }
}

fn is_link(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

/// This accepts only paths obtained by the native dialog, not renderer-supplied paths.
fn validate_path_shape(path: &Path, extension: &str) -> Result<(), SessionError> {
    if !path.is_absolute()
        || !path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(SessionError::InvalidPath);
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        if path.components().any(|component| match component {
            Component::Normal(name) => name.to_str().is_none_or(|name| name.contains(':')),
            _ => false,
        }) {
            return Err(SessionError::InvalidPath);
        }
        if !matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
        {
            return Err(SessionError::InvalidPath);
        }
    }
    Ok(())
}

fn reject_link_ancestors(path: &Path) -> Result<(), SessionError> {
    for ancestor in path.ancestors().filter(|path| !path.as_os_str().is_empty()) {
        if is_link(&fs::symlink_metadata(ancestor)?) {
            return Err(SessionError::InvalidPath);
        }
    }
    Ok(())
}

fn validate_path(path: &Path, extension: &str) -> Result<PathBuf, SessionError> {
    validate_path_shape(path, extension)?;
    reject_link_ancestors(path)?;
    let canonical = fs::canonicalize(path)?;
    if !fs::metadata(&canonical)?.is_file() {
        return Err(SessionError::InvalidPath);
    }
    Ok(canonical)
}

/// Bounded regular JSON file read for explicit native archive pickers.
pub(crate) fn read_bounded_json_path(path: &Path, limit: usize) -> Result<String, SessionError> {
    read_bounded_text_path(path, "json", limit)
}

fn read_bounded_text_path(
    path: &Path,
    extension: &str,
    limit: usize,
) -> Result<String, SessionError> {
    let canonical = validate_path(path, extension)?;
    let mut file = open_readonly(&canonical)?;
    let initial = file.metadata()?;
    if initial.len() == 0 || initial.len() > limit as u64 {
        return Err(SessionError::StorageLimit);
    }
    let mut raw = String::new();
    (&mut file)
        .take(limit as u64 + 1)
        .read_to_string(&mut raw)?;
    verify_unchanged(path, &canonical, extension, &file, &initial)?;
    if raw.len() > limit {
        return Err(SessionError::StorageLimit);
    }
    Ok(raw)
}

fn open_readonly(path: &Path) -> Result<File, SessionError> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Deny write/delete while inspecting, and never follow a final reparse point.
        options.share_mode(1).custom_flags(0x0020_0000);
    }
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || is_link(&metadata) {
        return Err(SessionError::InvalidPath);
    }
    Ok(file)
}

fn fingerprint(file: &mut File, size: u64, cancel: &AtomicBool) -> Result<String, SessionError> {
    file.seek(SeekFrom::Start(0))?;
    let mut hash = Sha256::new();
    let mut total = 0;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        check_cancel(cancel)?;
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > size {
            return Err(SessionError::SourceChanged);
        }
        hash.update(&buffer[..read]);
    }
    if total != size {
        return Err(SessionError::SourceChanged);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn verify_unchanged(
    path: &Path,
    canonical: &Path,
    extension: &str,
    file: &File,
    initial: &Metadata,
) -> Result<(), SessionError> {
    let final_metadata = file.metadata()?;
    let opened_identity = same_file::Handle::from_file(file.try_clone()?)?;
    let current_identity = same_file::Handle::from_path(canonical)?;
    if opened_identity != current_identity
        || final_metadata.len() != initial.len()
        || final_metadata.modified()? != initial.modified()?
        || validate_path(path, extension)? != canonical
    {
        return Err(SessionError::SourceChanged);
    }
    Ok(())
}

pub fn open_language_path(
    path: &Path,
    cancel: &AtomicBool,
) -> Result<OpenedLanguageDb, SessionError> {
    check_cancel(cancel)?;
    let canonical = validate_path(path, "dat")?;
    let mut file = open_readonly(&canonical)?;
    let initial = file.metadata()?;
    let size = initial.len();
    if !(20..=MAX_LANG_DB_BYTES).contains(&size) {
        return Err(DecodeError::SizeLimitExceeded.into());
    }
    let sha256 = fingerprint(&mut file, size, cancel)?;
    let database = read_language_db(&mut file, size, cancel)?;
    verify_unchanged(path, &canonical, "dat", &file, &initial)?;
    check_cancel(cancel)?;
    let attachment = LanguageAttachment {
        file_name: path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(SessionError::InvalidPath)?
            .to_owned(),
        size,
        sha256,
        version: database.version,
        language_id: database.language_id,
    };
    Ok(OpenedLanguageDb {
        attachment,
        database,
    })
}

struct CancellableBuffer<'a> {
    bytes: Vec<u8>,
    cancel: &'a AtomicBool,
}

impl Write for CancellableBuffer<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // Interrupted would be retried by Write::write_all; cancellation must terminate the decode.
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("Cancelled"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Open a source read-only; the retained repository owns compact person facts and entity identities.
pub fn open_selected_path(path: &Path, cancel: &AtomicBool) -> Result<OpenedSave, SessionError> {
    open_selected_path_with_identity(path, cancel, None)
}

/// Cache summaries supply only an expected digest, never facts, paths or decoded bytes.
pub fn validate_expected_sha256(expected: &str) -> Result<(), SessionError> {
    if expected.len() != 64
        || !expected
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(SessionError::InvalidQuery);
    }
    Ok(())
}

pub fn open_selected_path_with_identity(
    path: &Path,
    cancel: &AtomicBool,
    expected_sha256: Option<&str>,
) -> Result<OpenedSave, SessionError> {
    check_cancel(cancel)?;
    if let Some(expected) = expected_sha256 {
        validate_expected_sha256(expected)?;
    }
    let canonical = validate_path(path, "fm")?;
    let mut file = open_readonly(&canonical)?;
    let initial = file.metadata()?;
    let size = initial.len();
    if size == 0 || size > MAX_SAVE_BYTES {
        return Err(DecodeError::SizeLimitExceeded.into());
    }
    let sha256 = fingerprint(&mut file, size, cancel)?;
    check_cancel(cancel)?;
    if expected_sha256.is_some_and(|expected| expected != sha256) {
        return Err(SessionError::SourceMismatch);
    }
    // Capture only the original header and modification time from the verified
    // open handle. Historical metadata will never reopen or decode the source.
    file.seek(SeekFrom::Start(0))?;
    let mut prefix = [0u8; 16];
    if size < 16 {
        return Err(DecodeError::CorruptDirectory.into());
    }
    file.read_exact(&mut prefix)?;
    let inspection_signature = prefix
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ");
    let inspection_modified_ms = initial
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|duration| u64::try_from(duration.as_millis()).ok());
    let archive = Archive::read(&mut file, size)?;
    check_cancel(cancel)?;
    let summary = archive
        .read_member(&mut file, "save_game_summary.dat", 1024 * 1024)?
        .map(|bytes| parse_summary(&bytes))
        .transpose()?;
    let human_rows = archive
        .read_member(&mut file, "humans.dat", 1024 * 1024)?
        .map(|bytes| parse_humans_member(&bytes))
        .transpose()?
        .unwrap_or_default();
    let member = archive
        .members()
        .iter()
        .find(|member| member.path == "game_db.dat")
        .ok_or(DecodeError::MissingGameDb)?;
    let capacity =
        usize::try_from(member.uncompressed_bytes).map_err(|_| DecodeError::SizeLimitExceeded)?;
    if capacity > MAX_GAME_DB_BYTES {
        return Err(DecodeError::SizeLimitExceeded.into());
    }
    let mut buffer = CancellableBuffer {
        bytes: Vec::new(),
        cancel,
    };
    buffer
        .bytes
        .try_reserve_exact(capacity)
        .map_err(|_| DecodeError::SizeLimitExceeded)?;
    let decoded =
        archive.decode_member_into(&mut file, "game_db.dat", MAX_GAME_DB_BYTES, &mut buffer);
    check_cancel(cancel)?;
    decoded?.ok_or(DecodeError::MissingGameDb)?;
    let mut index = parse_game_db_index(&buffer.bytes, None, cancel)?;
    if let Some(summary) = &summary {
        index.apply_save_summary(summary);
    }
    drop(buffer);
    let managed_humans = index.managed_humans(summary.as_ref(), &human_rows);
    verify_unchanged(path, &canonical, "fm", &file, &initial)?;
    check_cancel(cancel)?;
    let source = SourceSummary {
        path: path.to_str().ok_or(SessionError::InvalidPath)?.to_owned(),
        file_name: path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(SessionError::InvalidPath)?
            .to_owned(),
        size,
        sha256,
        inspection_signature,
        inspection_modified_ms,
        compressed: archive.compressed(),
        member_count: archive.members().len(),
        summary,
        database: index.summary().clone(),
        managed_humans,
        language_db: None,
        write_capability: false,
    };
    Ok(OpenedSave { source, index })
}
