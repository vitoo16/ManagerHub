//! Small, explicitly saved user artifacts. No save/cache bytes or arbitrary paths.
use super::{SelectionSession, SessionError, portable_json::StrictValue};
use managerhub_domain::{calendar::calendar_day, squad::Plan, tactical::Scenario};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub(super) const MAX_RECORD_BYTES: usize = 12_000;
const MAX_RECORDS: usize = 2048;
const ARTIFACT_LOCK: &str = "artifact.lock";
const ARCHIVE_SCHEMA: &str = "managerhub.user-artifact-archive.v1";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Archive {
    pub(super) schema: String,
    pub(super) kind: ArtifactKind,
    pub(super) raw: String,
    pub(super) sha256: String,
}

pub(super) fn encode_archive(kind: ArtifactKind, raw: String) -> Result<String, SessionError> {
    if raw.is_empty() || raw.len() > kind.maximum() {
        return Err(SessionError::InvalidQuery);
    }
    let archive = Archive {
        schema: ARCHIVE_SCHEMA.into(),
        kind,
        sha256: format!("{:x}", Sha256::digest(raw.as_bytes())),
        raw,
    };
    let text = serde_json::to_string(&archive).map_err(|_| SessionError::InvalidQuery)?;
    if text.len() > kind.maximum() * 2 + 512 {
        return Err(SessionError::StorageLimit);
    }
    Ok(text)
}

pub(super) fn decode_archive(kind: ArtifactKind, text: &str) -> Result<Archive, SessionError> {
    if text.is_empty() || text.len() > kind.archive_maximum() {
        return Err(SessionError::InvalidQuery);
    }
    let archive: Archive = serde_json::from_str(text).map_err(|_| SessionError::InvalidQuery)?;
    if archive.schema != ARCHIVE_SCHEMA
        || archive.kind != kind
        || archive.raw.is_empty()
        || archive.raw.len() > kind.maximum()
        || archive.sha256 != format!("{:x}", Sha256::digest(archive.raw.as_bytes()))
    {
        return Err(SessionError::InvalidQuery);
    }
    Ok(archive)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactArchiveStatus {
    Available,
    Identical,
    Conflict,
    Restored,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactArchiveReview {
    pub kind: ArtifactKind,
    pub sha256: String,
    pub status: ArtifactArchiveStatus,
}

/// Typed preview of an already validated artifact; not a working scenario.
#[derive(Debug)]
pub enum ArtifactArchiveContent {
    Squad(Box<SavedSquadPlans>),
    Tactical(Box<SavedTacticalScenarios>),
    Scout(SavedScoutShortlist),
}

impl ArtifactArchiveContent {
    pub fn saved_at(&self) -> &str {
        match self {
            Self::Squad(value) => &value.saved_at,
            Self::Tactical(value) => &value.saved_at,
            Self::Scout(value) => &value.saved_at,
        }
    }
    fn raw(&self) -> &str {
        match self {
            Self::Squad(value) => &value.raw,
            Self::Tactical(value) => &value.raw,
            Self::Scout(value) => &value.raw,
        }
    }
}

/// Frozen local review, only constructible by the authoritative session.
#[derive(Debug)]
pub struct ReviewedArtifactArchive {
    id: String,
    kind: ArtifactKind,
    path: PathBuf,
    status: ArtifactArchiveStatus,
    sha256: String,
    content: ArtifactArchiveContent,
}
impl ReviewedArtifactArchive {
    pub fn kind(&self) -> ArtifactKind {
        self.kind
    }
    pub fn status(&self) -> ArtifactArchiveStatus {
        self.status
    }
    pub fn sha256(&self) -> &str {
        &self.sha256
    }
    pub fn content(&self) -> &ArtifactArchiveContent {
        &self.content
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind {
    SquadPlans,
    TacticalScenarios,
    ScoutShortlist,
}

impl ArtifactKind {
    fn prefix(self) -> &'static str {
        match self {
            Self::SquadPlans => "squad",
            Self::TacticalScenarios => "tactical",
            Self::ScoutShortlist => "scout",
        }
    }

    fn archive_maximum(self) -> usize {
        self.maximum() * 2 + 512
    }

    fn maximum(self) -> usize {
        match self {
            Self::ScoutShortlist => 5_000,
            _ => MAX_RECORD_BYTES,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Pair<T> {
    #[serde(rename = "A")]
    a: T,
    #[serde(rename = "B")]
    b: T,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SquadRecord {
    schema: String,
    dataset_sha256: String,
    saved_at: String,
    active: super::MatchdayPlanKey,
    plans: Pair<Plan>,
}

/// Typed presentation of the existing v1 squad plan record.
#[derive(Debug)]
pub struct SavedSquadPlans {
    pub raw: String,
    pub plans: [Plan; 2],
    pub active: super::MatchdayPlanKey,
    pub saved_at: String,
}
#[derive(Debug)]
pub struct SquadPlanInput {
    pub plans: [Plan; 2],
    pub active: super::MatchdayPlanKey,
    pub saved_at: String,
}
pub(super) fn validated_squad_record(
    raw: &str,
    digest: &str,
    validate: impl FnOnce(&[Plan; 2]) -> Result<(), SessionError>,
) -> Result<SavedSquadPlans, SessionError> {
    if raw.is_empty() || raw.len() > MAX_RECORD_BYTES {
        return Err(SessionError::InvalidQuery);
    }
    let record: SquadRecord = serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?;
    if record.schema != "managerhub.squad-plans.v1"
        || record.dataset_sha256 != digest
        || !timestamp(&record.saved_at)
    {
        return Err(SessionError::InvalidQuery);
    }
    let raw = serde_json::to_string(&record).map_err(|_| SessionError::InvalidQuery)?;
    let plans = [record.plans.a, record.plans.b];
    validate(&plans)?;
    if raw.len() > MAX_RECORD_BYTES {
        return Err(SessionError::InvalidQuery);
    }
    Ok(SavedSquadPlans {
        raw,
        plans,
        active: record.active,
        saved_at: record.saved_at,
    })
}

pub(super) fn squad_record_json(
    digest: &str,
    input: SquadPlanInput,
) -> Result<String, SessionError> {
    let [a, b] = input.plans;
    serde_json::to_string(&SquadRecord {
        schema: "managerhub.squad-plans.v1".into(),
        dataset_sha256: digest.into(),
        saved_at: input.saved_at,
        active: input.active,
        plans: Pair { a, b },
    })
    .map_err(|_| SessionError::InvalidQuery)
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TacticalRecord {
    schema: String,
    dataset_sha256: String,
    saved_at: String,
    scenarios: Pair<Scenario>,
}

#[derive(Debug)]
pub struct SavedTacticalScenarios {
    pub raw: String,
    pub scenarios: [Scenario; 2],
    pub saved_at: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScoutRecord {
    schema: String,
    roster_sha256: String,
    saved_at: String,
    player_ids: Vec<String>,
}

#[derive(Debug)]
pub struct SavedScoutShortlist {
    pub raw: String,
    pub player_ids: Vec<String>,
    pub saved_at: String,
}
pub(super) fn validated_scout_record(
    raw: &str,
    digest: &str,
    validate_ids: impl FnOnce(&[String]) -> Result<(), SessionError>,
) -> Result<SavedScoutShortlist, SessionError> {
    if raw.is_empty() || raw.len() > ArtifactKind::ScoutShortlist.maximum() {
        return Err(SessionError::InvalidQuery);
    }
    let record: ScoutRecord = serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?;
    if record.schema != "managerhub.scout-shortlist.v1"
        || record.roster_sha256 != digest
        || !timestamp(&record.saved_at)
    {
        return Err(SessionError::InvalidQuery);
    }
    validate_ids(&record.player_ids)?;
    let raw = serde_json::to_string(&record).map_err(|_| SessionError::InvalidQuery)?;
    if raw.len() > ArtifactKind::ScoutShortlist.maximum() {
        return Err(SessionError::InvalidQuery);
    }
    Ok(SavedScoutShortlist {
        raw,
        player_ids: record.player_ids,
        saved_at: record.saved_at,
    })
}

pub(super) fn scout_record_json(
    digest: &str,
    player_ids: Vec<String>,
    saved_at: String,
) -> Result<String, SessionError> {
    serde_json::to_string(&ScoutRecord {
        schema: "managerhub.scout-shortlist.v1".into(),
        roster_sha256: digest.into(),
        saved_at,
        player_ids,
    })
    .map_err(|_| SessionError::InvalidQuery)
}
// Keep the existing v1 JS binding byte-for-byte: property order is significant.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Scope<'a> {
    source: &'static str,
    source_sha256: &'a str,
    club_uid: Option<i32>,
}

fn scope_digest(sha: &str, club_uid: Option<i32>) -> Result<String, SessionError> {
    let bytes = serde_json::to_vec(&Scope {
        source: "native-save",
        source_sha256: sha,
        club_uid,
    })
    .map_err(|_| SessionError::InvalidQuery)?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

pub(super) fn timestamp(value: &str) -> bool {
    if value.len() != 24 || !value.is_ascii() {
        return false;
    }
    let digits = |s: &str, maximum: u16| {
        s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u16>().is_ok_and(|n| n <= maximum)
    };
    calendar_day(&value[..10]).is_some()
        && &value[10..11] == "T"
        && digits(&value[11..13], 23)
        && &value[13..14] == ":"
        && digits(&value[14..16], 59)
        && &value[16..17] == ":"
        && digits(&value[17..19], 59)
        && &value[19..20] == "."
        && digits(&value[20..23], 999)
        && &value[23..] == "Z"
}

fn reparse(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    let reparse_point = {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let reparse_point = false;
    metadata.file_type().is_symlink() || reparse_point
}

fn safe_root(root: &Path, create: bool) -> Result<bool, SessionError> {
    if create {
        fs::create_dir_all(root)?;
    }
    match fs::symlink_metadata(root) {
        Ok(meta) if meta.is_dir() && !reparse(&meta) => Ok(true),
        Ok(_) => Err(SessionError::InvalidPath),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err.into()),
    }
}

pub(super) fn regular_file(path: &Path) -> Result<Option<Metadata>, SessionError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && !reparse(&meta) => Ok(Some(meta)),
        Ok(_) => Err(SessionError::InvalidPath),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.into()),
    }
}

/// An advisory, fixed-name lock protects an app-private catalogue across hosts.
/// Readers need no lock because the catalogue itself is replaced atomically.
// Explicitly unlock before descriptor close. On Unix a subprocess created
// concurrently may temporarily inherit the locked open file description
// until exec; close-only release can spuriously reject the next operation.
pub(super) struct CatalogueLock(pub(super) File);
impl Drop for CatalogueLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

pub(super) fn lock_catalogue(root: &Path, name: &str) -> Result<CatalogueLock, SessionError> {
    safe_root(root, true)?;
    let path = root.join(name);
    regular_file(&path)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)?;
    if reparse(&file.metadata()?) || !file.metadata()?.is_file() {
        return Err(SessionError::InvalidPath);
    }
    file.try_lock().map_err(|_| SessionError::StorageConflict)?;
    Ok(CatalogueLock(file))
}

pub(super) fn read_record(
    root: &Path,
    path: &Path,
    limit: usize,
) -> Result<Option<String>, SessionError> {
    if !safe_root(root, false)? {
        return Ok(None);
    }
    let Some(meta) = regular_file(path)? else {
        return Ok(None);
    };
    if meta.len() > limit as u64 {
        return Err(SessionError::InvalidQuery);
    }
    let mut raw = String::new();
    File::open(path)?
        .take(limit as u64 + 1)
        .read_to_string(&mut raw)?;
    if raw.is_empty() || raw.len() > limit {
        return Err(SessionError::InvalidQuery);
    }
    Ok(Some(raw))
}

pub(super) fn persist_record(
    root: &Path,
    path: &Path,
    raw: &str,
    import_only: bool,
) -> Result<(), SessionError> {
    safe_root(root, true)?;
    let existing = regular_file(path)?.is_some();
    if import_only && existing {
        return Err(SessionError::StorageConflict);
    }
    // Bound storage growth. Never evict an existing user artifact or touch other directories.
    if !existing {
        let mut count = 0;
        for entry in fs::read_dir(root)? {
            entry?;
            count += 1;
            if count >= MAX_RECORDS {
                return Err(SessionError::StorageLimit);
            }
        }
    }
    let mut temp = NamedTempFile::new_in(root)?;
    temp.write_all(raw.as_bytes())?;
    temp.as_file().sync_all()?;
    // Same-directory temporary + replacement; import cannot clobber an existing record.
    if import_only {
        temp.persist_noclobber(path).map_err(|err| {
            if err.error.kind() == std::io::ErrorKind::AlreadyExists {
                SessionError::StorageConflict
            } else {
                SessionError::Io
            }
        })?;
    } else {
        temp.persist(path).map_err(|_| SessionError::Io)?;
    }
    #[cfg(unix)]
    File::open(root)?.sync_all()?;
    if read_record(root, path, raw.len())?.as_deref() != Some(raw) {
        return Err(SessionError::Io);
    }
    Ok(())
}

impl SelectionSession {
    fn artifact_binding(
        &self,
        id: &str,
        kind: ArtifactKind,
        root: &Path,
    ) -> Result<(String, PathBuf), SessionError> {
        let selection = &self.active(id)?.selection;
        let sha = &selection.source.sha256;
        let digest = match kind {
            ArtifactKind::ScoutShortlist => sha.clone(),
            _ => scope_digest(
                sha,
                selection.context.managed_club.as_ref().map(|club| club.uid),
            )?,
        };
        let path = root.join(format!("{}-{digest}.json", kind.prefix()));
        Ok((digest, path))
    }

    fn validated_artifact(
        &self,
        id: &str,
        kind: ArtifactKind,
        digest: &str,
        raw: &str,
    ) -> Result<String, SessionError> {
        if raw.is_empty() || raw.len() > kind.maximum() {
            return Err(SessionError::InvalidQuery);
        }
        // Reject duplicate keys recursively before maps can collapse them.
        let _: StrictValue = serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?;
        let invalid = |_| SessionError::InvalidQuery;
        let record = match kind {
            ArtifactKind::SquadPlans => {
                return Ok(validated_squad_record(raw, digest, |plans| {
                    self.validate_squad_plans(id, plans.clone()).map(|_| ())
                })?
                .raw);
            }
            ArtifactKind::TacticalScenarios => {
                let record: TacticalRecord = serde_json::from_str(raw).map_err(invalid)?;
                if record.schema != "managerhub.tactical-scenarios.v1"
                    || record.dataset_sha256 != digest
                    || !timestamp(&record.saved_at)
                    || !record.scenarios.a.valid()
                    || !record.scenarios.b.valid()
                {
                    return Err(SessionError::InvalidQuery);
                }
                serde_json::to_string(&record)
            }
            ArtifactKind::ScoutShortlist => {
                return Ok(validated_scout_record(raw, digest, |ids| {
                    self.active(id)?.scout_ids(ids).map(|_| ())
                })?
                .raw);
            }
        }
        .map_err(invalid)?;
        if record.len() > kind.maximum() {
            return Err(SessionError::InvalidQuery);
        }
        Ok(record)
    }

    /// A selected revision determines both scope and storage path; no renderer key or path.
    pub fn read_artifact(
        &self,
        id: &str,
        kind: ArtifactKind,
        root: &Path,
    ) -> Result<Option<String>, SessionError> {
        let (digest, path) = self.artifact_binding(id, kind, root)?;
        read_record(root, &path, kind.maximum())?
            .map(|raw| self.validated_artifact(id, kind, &digest, &raw))
            .transpose()
    }

    pub fn write_artifact(
        &self,
        id: &str,
        kind: ArtifactKind,
        root: &Path,
        raw: &str,
        import_only: bool,
    ) -> Result<(), SessionError> {
        self.active(id)?;
        let _lock = lock_catalogue(root, ARTIFACT_LOCK)?;
        self.write_artifact_locked(id, kind, root, raw, import_only)
    }

    fn write_artifact_locked(
        &self,
        id: &str,
        kind: ArtifactKind,
        root: &Path,
        raw: &str,
        import_only: bool,
    ) -> Result<(), SessionError> {
        let (digest, path) = self.artifact_binding(id, kind, root)?;
        let canonical = self.validated_artifact(id, kind, &digest, raw)?;
        if !import_only {
            // Fail closed on corrupt or incompatible old records. Explicit Forget is separate.
            self.read_artifact(id, kind, root)?;
        }
        persist_record(root, &path, &canonical, import_only)
    }

    pub fn read_saved_squad_plans(
        &self,
        id: &str,
        root: &Path,
    ) -> Result<Option<SavedSquadPlans>, SessionError> {
        let Some(raw) = self.read_artifact(id, ArtifactKind::SquadPlans, root)? else {
            return Ok(None);
        };
        let record: SquadRecord =
            serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
        Ok(Some(SavedSquadPlans {
            raw,
            plans: [record.plans.a, record.plans.b],
            active: record.active,
            saved_at: record.saved_at,
        }))
    }

    /// Reuse the v1 envelope and compare the reviewed record under the shared catalogue lock.
    pub fn save_squad_plans(
        &self,
        id: &str,
        root: &Path,
        input: SquadPlanInput,
        expected: Option<&str>,
    ) -> Result<SavedSquadPlans, SessionError> {
        self.active(id)?;
        let _lock = lock_catalogue(root, ARTIFACT_LOCK)?;
        let current = self.read_saved_squad_plans(id, root)?;
        if current.as_ref().map(|record| record.raw.as_str()) != expected {
            return Err(SessionError::StorageConflict);
        }
        let (digest, _) = self.artifact_binding(id, ArtifactKind::SquadPlans, root)?;
        let raw = squad_record_json(&digest, input)?;
        self.write_artifact_locked(id, ArtifactKind::SquadPlans, root, &raw, expected.is_none())?;
        self.read_saved_squad_plans(id, root)?
            .ok_or(SessionError::Io)
    }

    pub fn read_saved_tactical_scenarios(
        &self,
        id: &str,
        root: &Path,
    ) -> Result<Option<SavedTacticalScenarios>, SessionError> {
        let Some(raw) = self.read_artifact(id, ArtifactKind::TacticalScenarios, root)? else {
            return Ok(None);
        };
        let record: TacticalRecord =
            serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
        Ok(Some(SavedTacticalScenarios {
            raw,
            scenarios: [record.scenarios.a, record.scenarios.b],
            saved_at: record.saved_at,
        }))
    }

    pub fn save_tactical_scenarios(
        &self,
        id: &str,
        root: &Path,
        scenarios: [Scenario; 2],
        saved_at: String,
        expected: Option<&str>,
    ) -> Result<SavedTacticalScenarios, SessionError> {
        self.active(id)?;
        let _lock = lock_catalogue(root, ARTIFACT_LOCK)?;
        let current = self.read_saved_tactical_scenarios(id, root)?;
        if current.as_ref().map(|record| record.raw.as_str()) != expected {
            return Err(SessionError::StorageConflict);
        }
        let (digest, _) = self.artifact_binding(id, ArtifactKind::TacticalScenarios, root)?;
        let [a, b] = scenarios;
        let raw = serde_json::to_string(&TacticalRecord {
            schema: "managerhub.tactical-scenarios.v1".into(),
            dataset_sha256: digest,
            saved_at,
            scenarios: Pair { a, b },
        })
        .map_err(|_| SessionError::InvalidQuery)?;
        self.write_artifact_locked(
            id,
            ArtifactKind::TacticalScenarios,
            root,
            &raw,
            expected.is_none(),
        )?;
        self.read_saved_tactical_scenarios(id, root)?
            .ok_or(SessionError::Io)
    }

    pub fn read_saved_scout_shortlist(
        &self,
        id: &str,
        root: &Path,
    ) -> Result<Option<SavedScoutShortlist>, SessionError> {
        let Some(raw) = self.read_artifact(id, ArtifactKind::ScoutShortlist, root)? else {
            return Ok(None);
        };
        let record: ScoutRecord =
            serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
        Ok(Some(SavedScoutShortlist {
            raw,
            player_ids: record.player_ids,
            saved_at: record.saved_at,
        }))
    }
    pub fn save_scout_shortlist(
        &self,
        id: &str,
        root: &Path,
        player_ids: Vec<String>,
        saved_at: String,
        expected: Option<&str>,
    ) -> Result<SavedScoutShortlist, SessionError> {
        self.active(id)?;
        let _lock = lock_catalogue(root, ARTIFACT_LOCK)?;
        let current = self.read_saved_scout_shortlist(id, root)?;
        if current.as_ref().map(|r| r.raw.as_str()) != expected {
            return Err(SessionError::StorageConflict);
        }
        let (digest, _) = self.artifact_binding(id, ArtifactKind::ScoutShortlist, root)?;
        let raw = scout_record_json(&digest, player_ids, saved_at)?;
        self.write_artifact_locked(
            id,
            ArtifactKind::ScoutShortlist,
            root,
            &raw,
            expected.is_none(),
        )?;
        self.read_saved_scout_shortlist(id, root)?
            .ok_or(SessionError::Io)
    }
    /// Export a previously read record. A stale review does not export changed data.
    pub fn export_artifact_archive(
        &self,
        id: &str,
        kind: ArtifactKind,
        root: &Path,
        expected: &str,
    ) -> Result<String, SessionError> {
        let raw = self
            .read_artifact(id, kind, root)?
            .filter(|raw| raw == expected)
            .ok_or(SessionError::StorageConflict)?;
        encode_archive(kind, raw)
    }

    /// Review a bounded file. Keep the destination state and validated content
    /// frozen; a file replaced after review is never reread by confirmation.
    pub fn review_artifact_file(
        &self,
        id: &str,
        kind: ArtifactKind,
        root: &Path,
        expected: Option<&str>,
        file: &Path,
    ) -> Result<ReviewedArtifactArchive, SessionError> {
        let (digest, path) = self.artifact_binding(id, kind, root)?;
        let previous = self.read_artifact(id, kind, root)?;
        if previous.as_deref() != expected {
            return Err(SessionError::StorageConflict);
        }
        let encoded = crate::read_bounded_json_path(file, kind.archive_maximum())?;
        let archive = decode_archive(kind, &encoded)?;
        let raw = self.validated_artifact(id, kind, &digest, &archive.raw)?;
        let status = match previous {
            Some(previous) if previous == raw => ArtifactArchiveStatus::Identical,
            Some(_) => ArtifactArchiveStatus::Conflict,
            None => ArtifactArchiveStatus::Available,
        };
        let content = match kind {
            ArtifactKind::SquadPlans => {
                let record: SquadRecord =
                    serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
                ArtifactArchiveContent::Squad(Box::new(SavedSquadPlans {
                    raw,
                    plans: [record.plans.a, record.plans.b],
                    active: record.active,
                    saved_at: record.saved_at,
                }))
            }
            ArtifactKind::TacticalScenarios => {
                let record: TacticalRecord =
                    serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
                ArtifactArchiveContent::Tactical(Box::new(SavedTacticalScenarios {
                    raw,
                    scenarios: [record.scenarios.a, record.scenarios.b],
                    saved_at: record.saved_at,
                }))
            }
            ArtifactKind::ScoutShortlist => {
                let record: ScoutRecord =
                    serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
                ArtifactArchiveContent::Scout(SavedScoutShortlist {
                    raw,
                    player_ids: record.player_ids,
                    saved_at: record.saved_at,
                })
            }
        };
        Ok(ReviewedArtifactArchive {
            id: id.into(),
            kind,
            path,
            status,
            sha256: archive.sha256,
            content,
        })
    }

    pub fn confirm_artifact_file(
        &self,
        id: &str,
        kind: ArtifactKind,
        root: &Path,
        review: ReviewedArtifactArchive,
    ) -> Result<(), SessionError> {
        let (digest, path) = self.artifact_binding(id, kind, root)?;
        if review.id != id || review.kind != kind || review.path != path {
            return Err(SessionError::StaleSelection);
        }
        if review.status != ArtifactArchiveStatus::Available {
            return Err(SessionError::StorageConflict);
        }
        let raw = self.validated_artifact(id, kind, &digest, review.content.raw())?;
        let _lock = lock_catalogue(root, ARTIFACT_LOCK)?;
        if self.read_artifact(id, kind, root)?.is_some() {
            return Err(SessionError::StorageConflict);
        }
        persist_record(root, &path, &raw, true)
    }

    /// A portable backup is one existing user-owned record. Review is read-only;
    /// confirmation must bind the exact reviewed bytes and can only create a missing record.
    pub fn review_artifact_archive(
        &self,
        id: &str,
        kind: ArtifactKind,
        root: &Path,
        archive: &str,
        expected_sha256: Option<&str>,
    ) -> Result<ArtifactArchiveReview, SessionError> {
        let archive = decode_archive(kind, archive)?;
        let sha256 = archive.sha256;
        if expected_sha256.is_some_and(|expected| expected != sha256) {
            return Err(SessionError::InvalidQuery);
        }
        let (digest, path) = self.artifact_binding(id, kind, root)?;
        let canonical = self.validated_artifact(id, kind, &digest, &archive.raw)?;
        let _lock = expected_sha256
            .map(|_| lock_catalogue(root, ARTIFACT_LOCK))
            .transpose()?;
        let previous = self.read_artifact(id, kind, root)?;
        let status = match previous {
            Some(previous) if previous == canonical => ArtifactArchiveStatus::Identical,
            Some(_) => ArtifactArchiveStatus::Conflict,
            None if expected_sha256.is_some() => {
                persist_record(root, &path, &canonical, true)?;
                ArtifactArchiveStatus::Restored
            }
            None => ArtifactArchiveStatus::Available,
        };
        Ok(ArtifactArchiveReview {
            kind,
            sha256,
            status,
        })
    }

    pub fn forget_artifact(
        &self,
        id: &str,
        kind: ArtifactKind,
        root: &Path,
    ) -> Result<(), SessionError> {
        self.artifact_binding(id, kind, root)?;
        if !safe_root(root, false)? {
            return Ok(());
        }
        let _lock = lock_catalogue(root, ARTIFACT_LOCK)?;
        self.forget_artifact_locked(id, kind, root)
    }

    /// Native delete is bound to the reviewed record and serialized with writes.
    pub fn forget_reviewed_artifact(
        &self,
        id: &str,
        kind: ArtifactKind,
        root: &Path,
        expected: &str,
    ) -> Result<(), SessionError> {
        self.active(id)?;
        let _lock = lock_catalogue(root, ARTIFACT_LOCK)?;
        if self.read_artifact(id, kind, root)?.as_deref() != Some(expected) {
            return Err(SessionError::StorageConflict);
        }
        self.forget_artifact_locked(id, kind, root)
    }

    fn forget_artifact_locked(
        &self,
        id: &str,
        kind: ArtifactKind,
        root: &Path,
    ) -> Result<(), SessionError> {
        let (_, path) = self.artifact_binding(id, kind, root)?;
        if safe_root(root, false)? && regular_file(&path)?.is_some() {
            fs::remove_file(path)?;
            #[cfg(unix)]
            File::open(root)?.sync_all()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_timestamps_and_byte_bounds() {
        assert!(timestamp("2024-02-29T23:59:59.999Z"));
        for value in [
            "2023-02-29T00:00:00.000Z",
            "2024-01-01T24:00:00.000Z",
            "2024-01-01T00:60:00.000Z",
            "2024-01-01T00:00:00.00AZ",
            "2024-01-01T00:00:00.000+00:00",
        ] {
            assert!(!timestamp(value));
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("artifacts");
        let path = root.join("record.json");
        assert!(read_record(&root, &path, 10).unwrap().is_none());
        persist_record(&root, &path, "first", true).unwrap();
        assert_eq!(
            read_record(&root, &path, 10).unwrap().as_deref(),
            Some("first")
        );
        assert_eq!(
            persist_record(&root, &path, "second", true),
            Err(SessionError::StorageConflict)
        );
        persist_record(&root, &path, "second", false).unwrap();
        assert_eq!(
            read_record(&root, &path, 10).unwrap().as_deref(),
            Some("second")
        );
        assert_eq!(
            read_record(&root, &path, 5),
            Err(SessionError::InvalidQuery)
        );
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_links_without_modifying_target() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("original.fm");
        fs::write(&original, "original").unwrap();
        let root = dir.path().join("artifacts");
        fs::create_dir(&root).unwrap();
        let path = root.join("record.json");
        symlink(&original, &path).unwrap();
        assert_eq!(
            read_record(&root, &path, 100),
            Err(SessionError::InvalidPath)
        );
        assert_eq!(
            persist_record(&root, &path, "replacement", false),
            Err(SessionError::InvalidPath)
        );
        assert_eq!(fs::read_to_string(original).unwrap(), "original");
        let indirect = dir.path().join("indirect");
        symlink(&root, &indirect).unwrap();
        assert_eq!(safe_root(&indirect, false), Err(SessionError::InvalidPath));
    }
}

#[cfg(all(test, unix))]
#[test]
fn catalogue_lock_releases_even_with_duplicated_descriptor() {
    let dir = tempfile::tempdir().unwrap();
    let lock = lock_catalogue(dir.path(), "test.lock").unwrap();
    // Model the inherited file description without a nondeterministic
    // subprocess scheduling race.
    let inherited = lock.0.try_clone().unwrap();
    assert!(matches!(
        lock_catalogue(dir.path(), "test.lock"),
        Err(SessionError::StorageConflict)
    ));
    drop(lock);
    let next = lock_catalogue(dir.path(), "test.lock").unwrap();
    drop(inherited);
    assert!(matches!(
        lock_catalogue(dir.path(), "test.lock"),
        Err(SessionError::StorageConflict)
    ));
    drop(next);
    assert!(lock_catalogue(dir.path(), "test.lock").is_ok());
}
