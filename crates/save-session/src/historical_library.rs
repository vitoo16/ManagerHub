//! App-private Historical Snapshots storage. Never opens an FM save or process.
//! A bounded, unpublished staging slot per mode lets callers transfer one
//! projection at a time. Only the atomic catalogue replacement publishes a pair.
pub use crate::historical_validation::{
    HistoricalPlayerDetail, HistoricalPlayerRow, MAX_PROJECTION_BYTES, Mode, Summary,
};
use crate::{
    SessionError,
    artifacts::{lock_catalogue, persist_record, read_record, regular_file},
    historical_validation::{
        IndexedPlayer, Validated, digest, hash, player_detail, profile, validate, validate_indexed,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

const SCHEMA: &str = "managerhub.historical-library.v1";
const MANIFEST: &str = "catalogue.json";
const LOCK: &str = "catalogue.lock";
const MAX_MANIFEST_BYTES: usize = 128 * 1024;
const MAX_PER_MODE: usize = 10;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Catalogue {
    schema: String,
    revision: u64,
    entries: Vec<Validated>,
    #[serde(default)]
    realism: Migration,
    #[serde(default)]
    editor: Migration,
}
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Migration {
    initialized: bool,
    pending: Vec<Summary>,
}
impl Catalogue {
    fn migration(&self, mode: Mode) -> &Migration {
        match mode {
            Mode::Realism => &self.realism,
            Mode::Editor => &self.editor,
        }
    }
    fn migration_mut(&mut self, mode: Mode) -> &mut Migration {
        match mode {
            Mode::Realism => &mut self.realism,
            Mode::Editor => &mut self.editor,
        }
    }
}
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Control {
    Begin { summaries: Vec<Summary> },
    FinishPartial,
}
impl Default for Catalogue {
    fn default() -> Self {
        Self {
            schema: SCHEMA.into(),
            revision: 0,
            entries: vec![],
            realism: Migration::default(),
            editor: Migration::default(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub token: String,
    pub exists: bool,
    pub items: Vec<Summary>,
    pub initialized: bool,
    pub pending: Vec<Summary>,
}

/// Bind a portable single-mode restore to exact validated projection bytes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchiveBinding {
    pub sha256: String,
    pub realism_sha256: Option<String>,
}

/// One bounded commit DTO shared by normal save, migration and portable restore.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommitRequest {
    mode: Mode,
    expected: String,
    primary_token: String,
    realism_token: Option<String>,
    legacy: Option<Summary>,
    archive: Option<ArchiveBinding>,
}
pub fn commit_request(root: &Path, request: CommitRequest) -> Result<SaveResult, SessionError> {
    let CommitRequest {
        mode,
        expected,
        primary_token,
        realism_token,
        legacy,
        archive,
    } = request;
    match archive {
        Some(binding) if realism_token.is_none() && legacy.is_none() => {
            commit_archive(root, &expected, mode, &primary_token, &binding)
        }
        Some(_) => invalid(),
        None => commit(
            root,
            &expected,
            mode,
            &primary_token,
            realism_token.as_deref(),
            legacy.as_ref(),
        ),
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SaveResult {
    Saved { summary: Summary },
    Duplicate { summary: Summary },
    Upgraded { summary: Summary },
}

fn invalid<T>() -> Result<T, SessionError> {
    Err(SessionError::InvalidQuery)
}
fn conflict<T>() -> Result<T, SessionError> {
    Err(SessionError::StorageConflict)
}
fn json<T: Serialize>(value: &T) -> Result<String, SessionError> {
    serde_json::to_string(value).map_err(|_| SessionError::InvalidQuery)
}
fn pair(editor: &Validated, realism: &Validated) -> bool {
    let e = &editor.summary;
    let r = &realism.summary;
    e.mode == Mode::Editor
        && r.mode == Mode::Realism
        && e.id == r.id
        && e.source_sha256 == r.source_sha256
        && e.source_size == r.source_size
        && e.file_name == r.file_name
        && e.imported_at == r.imported_at
        && e.captured_at == r.captured_at
        && e.status == r.status
        && e.player_count == r.player_count
        && e.career_label == r.career_label
        && editor.pair_digest == realism.pair_digest
        && editor.career_digest == realism.career_digest
}
fn valid_pending(mode: Mode, rows: &[Summary]) -> bool {
    let mut ids = HashSet::new();
    let mut sources = HashSet::new();
    rows.len() <= MAX_PER_MODE
        && rows.iter().all(|s| {
            s.mode == mode && s.valid() && ids.insert(&s.id) && sources.insert(&s.source_sha256)
        })
}
fn valid(c: &Catalogue) -> bool {
    if c.schema != SCHEMA || c.entries.len() > MAX_PER_MODE * 2 {
        return false;
    }
    let mut ids = HashSet::new();
    let mut sources = HashSet::new();
    for mode in [Mode::Realism, Mode::Editor] {
        let migration = c.migration(mode);
        if (!migration.initialized && !migration.pending.is_empty())
            || !valid_pending(mode, &migration.pending)
        {
            return false;
        }
        if c.entries.iter().filter(|e| e.summary.mode == mode).count() > MAX_PER_MODE {
            return false;
        }
    }
    for e in &c.entries {
        let s = &e.summary;
        if !s.valid()
            || !hash(&e.sha256)
            || !hash(&e.pair_digest)
            || !hash(&e.career_digest)
            || !ids.insert((s.mode, &s.id))
            || !sources.insert((s.mode, &s.source_sha256))
        {
            return false;
        }
        if s.mode == Mode::Editor && !c.entries.iter().any(|r| pair(e, r)) {
            return false;
        }
    }
    true
}
fn load(root: &Path) -> Result<(Catalogue, String, bool), SessionError> {
    let raw = read_record(root, &root.join(MANIFEST), MAX_MANIFEST_BYTES)?;
    let exists = raw.is_some();
    if !exists {
        // Do not treat a missing manifest with published records as an empty library.
        match fs::read_dir(root) {
            Ok(items) => {
                for item in items {
                    if managed_record(&item?.path()) {
                        return invalid();
                    }
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(err.into()),
        }
    }
    let raw = raw.unwrap_or(json(&Catalogue::default())?);
    let c = serde_json::from_str::<Catalogue>(&raw).map_err(|_| SessionError::InvalidQuery)?;
    if !valid(&c) {
        return invalid();
    }
    // Distinguish an absent catalogue from an explicitly committed empty one.
    let token = digest(format!("{}:{raw}", u8::from(exists)));
    Ok((c, token, exists))
}
fn check(root: &Path, expected: &str) -> Result<(Catalogue, bool), SessionError> {
    let (c, token, exists) = load(root)?;
    if token != expected {
        return conflict();
    }
    Ok((c, exists))
}
fn stage_path(root: &Path, mode: Mode) -> PathBuf {
    root.join(format!("stage-{}.json", mode.name()))
}
fn record_path(root: &Path, e: &Validated) -> PathBuf {
    root.join(format!(
        "record-{}-{}.json",
        e.summary.mode.name(),
        e.sha256
    ))
}
fn stage_token(expected: &str, e: &Validated) -> String {
    digest(format!("{expected}:{}:{}", e.summary.mode.name(), e.sha256))
}
fn read_validated(root: &Path, path: &Path) -> Result<(String, Validated), SessionError> {
    let raw =
        read_record(root, path, MAX_PROJECTION_BYTES)?.ok_or(SessionError::StorageConflict)?;
    let e = validate(&raw)?;
    Ok((raw, e))
}
fn read_entry(root: &Path, e: &Validated) -> Result<String, SessionError> {
    let (raw, actual) = read_validated(root, &record_path(root, e))?;
    if &actual != e {
        return invalid();
    }
    Ok(raw)
}
fn staged(root: &Path, expected: &str, mode: Mode, token: &str) -> Result<Validated, SessionError> {
    let (_, e) = read_validated(root, &stage_path(root, mode))?;
    if e.summary.mode != mode || stage_token(expected, &e) != token {
        return conflict();
    }
    Ok(e)
}
fn commit_manifest(root: &Path, c: &Catalogue) -> Result<(), SessionError> {
    if !valid(c) {
        return invalid();
    }
    let raw = json(c)?;
    if raw.len() > MAX_MANIFEST_BYTES {
        return Err(SessionError::StorageLimit);
    }
    persist_record(root, &root.join(MANIFEST), &raw, false)
}
// Only managed, unreferenced record paths are reclaimed. Unrelated files,
// reparse points and temporary files are not touched.
fn managed_record(path: &Path) -> bool {
    path.file_name().and_then(|s| s.to_str()).is_some_and(|s| {
        ["record-editor-", "record-realism-"].iter().any(|p| {
            s.strip_prefix(p)
                .and_then(|h| h.strip_suffix(".json"))
                .is_some_and(hash)
        })
    })
}
fn cleanup(root: &Path, c: &Catalogue) -> Result<(), SessionError> {
    let live: HashSet<_> = c.entries.iter().map(|e| record_path(root, e)).collect();
    for item in fs::read_dir(root)? {
        let path = item?.path();
        if managed_record(&path) && !live.contains(&path) && regular_file(&path)?.is_some() {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}
fn clear_stage(root: &Path, mode: Mode) -> Result<(), SessionError> {
    let path = stage_path(root, mode);
    if regular_file(&path)?.is_some() {
        fs::remove_file(path)?;
    }
    Ok(())
}
/// Explicitly abandon a staged projection without touching the published library.
pub fn abort(root: &Path, expected: &str, mode: Mode, token: &str) -> Result<(), SessionError> {
    let _lock = lock_catalogue(root, LOCK)?;
    check(root, expected)?;
    staged(root, expected, mode, token)?;
    clear_stage(root, mode)
}
fn publish_record(root: &Path, e: &Validated) -> Result<(), SessionError> {
    // The caller already validated this staged projection under the catalogue
    // lock. Recheck exact bytes before publishing instead of parsing every
    // expanded player a second time.
    let raw = read_record(
        root,
        &stage_path(root, e.summary.mode),
        MAX_PROJECTION_BYTES,
    )?
    .ok_or(SessionError::StorageConflict)?;
    if digest(&raw) != e.sha256 {
        return conflict();
    }
    let path = record_path(root, e);
    if regular_file(&path)?.is_some() {
        // An earlier interrupted publication may have left this exact record.
        if read_entry(root, e)? != raw {
            return conflict();
        }
        return Ok(());
    }
    persist_record(root, &path, &raw, true)
}

/// Lists only the requested mode; no Editor payload or summary is returned to
/// Realism. The opaque token is for optimistic catalogue concurrency, not identity.
pub fn read(root: &Path, mode: Mode) -> Result<Snapshot, SessionError> {
    let (c, token, exists) = load(root)?;
    let initialized = c.migration(mode).initialized;
    let pending = c.migration(mode).pending.clone();
    let mut items: Vec<_> = c
        .entries
        .into_iter()
        .filter(|e| e.summary.mode == mode)
        .map(|e| e.summary)
        .collect();
    items.sort_by(|a, b| {
        b.imported_at
            .cmp(&a.imported_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(Snapshot {
        token,
        exists,
        items,
        initialized,
        pending,
    })
}

/// Persist a mode-specific consent plan, or explicitly leave remaining legacy
/// summaries behind. No browser records are touched by the native layer.
pub fn control(
    root: &Path,
    expected: &str,
    mode: Mode,
    action: Control,
) -> Result<Snapshot, SessionError> {
    let _lock = lock_catalogue(root, LOCK)?;
    let (mut c, _) = check(root, expected)?;
    let migration = c.migration_mut(mode);
    match action {
        Control::Begin { summaries } => {
            if migration.initialized || !valid_pending(mode, &summaries) {
                return conflict();
            }
            migration.initialized = true;
            migration.pending = summaries;
        }
        Control::FinishPartial => {
            if !migration.initialized || migration.pending.is_empty() {
                return conflict();
            }
            migration.pending.clear();
        }
    }
    c.revision = c
        .revision
        .checked_add(1)
        .ok_or(SessionError::StorageLimit)?;
    clear_stage(root, Mode::Realism)?;
    clear_stage(root, Mode::Editor)?;
    commit_manifest(root, &c)?;
    read(root, mode)
}

fn planned(c: &Catalogue, mode: Mode, record: &Summary, legacy: Option<&Summary>) -> bool {
    let migration = c.migration(mode);
    if !migration.initialized {
        return false;
    }
    match legacy {
        None => migration.pending.is_empty(),
        Some(previous) => {
            migration.pending.contains(previous)
                && previous.mode == mode
                && previous.source_sha256 == record.source_sha256
                && previous.source_size == record.source_size
                && previous.status == record.status
                && previous.player_count == record.player_count
                && previous.coverage_count == record.coverage_count
                && (previous == record
                    || (mode == Mode::Editor
                        && c.entries.iter().any(|e| {
                            e.summary.mode == Mode::Realism
                                && e.summary.source_sha256 == record.source_sha256
                        })))
        }
    }
}
fn finish_item(c: &mut Catalogue, mode: Mode, legacy: Option<&Summary>) {
    if let Some(previous) = legacy {
        c.migration_mut(mode).pending.retain(|s| s != previous);
    }
}

/// Retrieve exactly one mode, checking the record hash, strict validation and
/// catalogue summary. Locking prevents a concurrent removal midway through read.
pub fn open(root: &Path, mode: Mode, id: &str) -> Result<Option<String>, SessionError> {
    if !load(root)?.2 {
        return Ok(None);
    }
    let _lock = lock_catalogue(root, LOCK)?;
    let (c, _, _) = load(root)?;
    c.entries
        .iter()
        .find(|e| e.summary.mode == mode && e.summary.id == id)
        .map(|e| read_entry(root, e))
        .transpose()
}

/// One validated historical payload and compact offset/name index. UI queries
/// never deserialize another complete copy of the projection.
pub struct OpenHistorical {
    summary: Summary,
    raw: String,
    index: Vec<IndexedPlayer>,
}
pub struct HistoryPage {
    pub summary: Summary,
    pub query: String,
    pub offset: usize,
    pub total: usize,
    pub rows: Vec<HistoricalPlayerRow>,
}
pub fn open_indexed(
    root: &Path,
    mode: Mode,
    expected: &str,
    id: &str,
) -> Result<OpenHistorical, SessionError> {
    let _lock = lock_catalogue(root, LOCK)?;
    let (c, _) = check(root, expected)?;
    let e = c
        .entries
        .iter()
        .find(|e| e.summary.mode == mode && e.summary.id == id)
        .ok_or(SessionError::InvalidQuery)?;
    let raw = read_record(root, &record_path(root, e), MAX_PROJECTION_BYTES)?
        .ok_or(SessionError::InvalidQuery)?;
    let mut index = Vec::new();
    let actual = validate_indexed(&raw, Some(&mut index))?;
    if actual != *e {
        return invalid();
    }
    Ok(OpenHistorical {
        summary: e.summary.clone(),
        raw,
        index,
    })
}
/// Compact selection bound to a strictly validated snapshot-local record.
/// No raw projection, identity/lineage inference, or player development claim.
#[derive(Debug, Clone)]
pub struct HistoricalObservation {
    summary: Summary,
    player: HistoricalPlayerDetail,
}
impl HistoricalObservation {
    pub fn summary(&self) -> &Summary {
        &self.summary
    }
    pub fn player(&self) -> &HistoricalPlayerDetail {
        &self.player
    }
    pub fn compatible(&self, other: &Summary) -> bool {
        self.summary.id != other.id
            && self.summary.source_sha256 != other.source_sha256
            && self.summary.mode == other.mode
            && self.summary.edition == other.edition
            && self.summary.build == other.build
        // Both observations are validated against the same fixed bundled
        // readerVersion and binarySha256, not inferred from filenames.
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HistoricalDifference {
    pub key: String,
    pub label: String,
    pub first: Option<u8>,
    pub second: Option<u8>,
    pub difference: Option<i16>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HistoricalComparison {
    pub attributes: Vec<HistoricalDifference>,
    pub positions: Vec<HistoricalDifference>,
}
/// Caller must collect explicit pair confirmation. Null is never zero.
pub fn compare_observations(
    first: &HistoricalObservation,
    second: &HistoricalObservation,
) -> Result<HistoricalComparison, SessionError> {
    if !first.compatible(second.summary()) {
        return invalid();
    }
    let fields = |group: &str,
                  label: &str,
                  left: &std::collections::BTreeMap<String, Option<u8>>,
                  right: &std::collections::BTreeMap<String, Option<u8>>| {
        profile()[group]
            .as_array()
            .expect("bundled definitions")
            .iter()
            .map(|def| {
                let key = def["key"].as_str().expect("definition key");
                let a = left.get(key).copied().flatten();
                let b = right.get(key).copied().flatten();
                // Validation requires every non-null value to be provisional
                // live_game evidence. Redacted/missing values remain absent.
                HistoricalDifference {
                    key: key.into(),
                    label: def[label].as_str().expect("definition label").into(),
                    first: a,
                    second: b,
                    difference: a.zip(b).map(|(a, b)| i16::from(b) - i16::from(a)),
                }
            })
            .collect()
    };
    Ok(HistoricalComparison {
        attributes: fields(
            "attributes",
            "sourceName",
            &first.player.attributes,
            &second.player.attributes,
        ),
        positions: fields(
            "positions",
            "nativeCode",
            &first.player.positions,
            &second.player.positions,
        ),
    })
}
impl OpenHistorical {
    pub fn summary(&self) -> &Summary {
        &self.summary
    }
    pub fn observation(&self, native_id: u32) -> Result<HistoricalObservation, SessionError> {
        Ok(HistoricalObservation {
            summary: self.summary.clone(),
            player: self.detail(native_id)?,
        })
    }
    pub fn page(&self, query: &str, offset: usize) -> Result<HistoryPage, SessionError> {
        if query.encode_utf16().count() > 120 || offset > 10_000 || !offset.is_multiple_of(50) {
            return invalid();
        }
        let search = query.trim().to_lowercase();
        let mut total = 0;
        let mut rows = Vec::new();
        for item in &self.index {
            let r = &item.row;
            if search.is_empty()
                || r.native_id.to_string().contains(&search)
                || r.name
                    .as_ref()
                    .is_some_and(|name| name.to_lowercase().contains(&search))
                || r.club
                    .as_ref()
                    .is_some_and(|name| name.to_lowercase().contains(&search))
            {
                if total >= offset && rows.len() < 50 {
                    rows.push(r.clone());
                }
                total += 1;
            }
        }
        if offset > 0 && offset >= total {
            return invalid();
        }
        Ok(HistoryPage {
            summary: self.summary.clone(),
            query: query.into(),
            offset,
            total,
            rows,
        })
    }
    pub fn detail(&self, native_id: u32) -> Result<HistoricalPlayerDetail, SessionError> {
        let row = self
            .index
            .iter()
            .find(|r| r.row.native_id == native_id)
            .ok_or(SessionError::InvalidQuery)?;
        player_detail(
            self.raw
                .get(row.start..row.end)
                .ok_or(SessionError::InvalidQuery)?,
        )
    }
}

const ARCHIVE_SCHEMA: &str = "managerhub.historical-projection-archive.v1";
const MAX_ARCHIVE_BYTES: usize = MAX_PROJECTION_BYTES + 256;
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ArchiveHeader {
    schema: String,
    mode: Mode,
    sha256: String,
    realism_sha256: Option<String>,
}
fn archive_prefix(mode: Mode, binding: &ArchiveBinding) -> String {
    let sibling = binding
        .realism_sha256
        .as_ref()
        .map_or_else(|| "null".into(), |sha| format!(r#""{sha}""#));
    format!(
        r#"{{"schema":"{ARCHIVE_SCHEMA}","mode":"{}","sha256":"{}","realismSha256":{sibling},"record":"#,
        mode.name(),
        binding.sha256
    )
}
pub struct HistoricalArchive {
    pub summary: Summary,
    binding: ArchiveBinding,
    validated: Validated,
    raw: String,
    offset: usize,
}
impl HistoricalArchive {
    fn record(&self) -> &str {
        &self.raw[self.offset..self.raw.len() - 1]
    }
    pub fn review(&self, root: &Path, expected: &str) -> Result<(), SessionError> {
        let _lock = lock_catalogue(root, LOCK)?;
        let (c, _) = check(root, expected)?;
        let mode = self.summary.mode;
        if !planned(&c, mode, &self.summary, None) {
            return conflict();
        }
        if c.entries.iter().any(|e| {
            e.summary.mode == mode
                && (e.summary.id == self.summary.id
                    || e.summary.source_sha256 == self.summary.source_sha256)
        }) {
            return conflict();
        }
        if c.entries.iter().filter(|e| e.summary.mode == mode).count() >= MAX_PER_MODE {
            return Err(SessionError::StorageLimit);
        }
        if mode == Mode::Editor {
            let sibling = c
                .entries
                .iter()
                .find(|e| {
                    pair(&self.validated, e)
                        && e.summary.coverage_count == self.summary.coverage_count
                        && self.binding.realism_sha256.as_deref() == Some(e.sha256.as_str())
                })
                .ok_or(SessionError::StorageConflict)?;
            // Stream the companion hash during preview; commit revalidates its
            // typed record after staging and releasing the reviewed payload.
            let path = record_path(root, sibling);
            let canonical = crate::validate_path(&path, "json")?;
            let mut file = crate::open_readonly(&canonical)?;
            let initial = file.metadata()?;
            if initial.len() == 0 || initial.len() > MAX_PROJECTION_BYTES as u64 {
                return invalid();
            }
            let sha = crate::fingerprint(
                &mut file,
                initial.len(),
                &std::sync::atomic::AtomicBool::new(false),
            )?;
            crate::verify_unchanged(&path, &canonical, "json", &file, &initial)?;
            if sha != sibling.sha256 {
                return invalid();
            }
        }
        Ok(())
    }
    pub fn import(self, root: &Path, expected: &str) -> Result<SaveResult, SessionError> {
        self.review(root, expected)?;
        let mode = self.summary.mode;
        let token = stage(root, expected, mode, self.record())?;
        let binding = self.binding;
        drop(self.raw);
        let result = commit_archive(root, expected, mode, &token, &binding);
        if result.is_err() {
            let _ = abort(root, expected, mode, &token);
        }
        result
    }
}

pub fn read_archive_path(path: &Path, mode: Mode) -> Result<HistoricalArchive, SessionError> {
    use std::io::Read;
    let canonical = crate::validate_path(path, "json")?;
    let mut file = crate::open_readonly(&canonical)?;
    let initial = file.metadata()?;
    if initial.len() == 0 || initial.len() > MAX_ARCHIVE_BYTES as u64 {
        return Err(SessionError::StorageLimit);
    }
    let mut bytes = Vec::with_capacity(256);
    (&mut file)
        .take(initial.len().min(256))
        .read_to_end(&mut bytes)?;
    let marker = b",\"record\":";
    let offset = bytes
        .windows(marker.len())
        .position(|v| v == marker)
        .map(|i| i + marker.len())
        .ok_or(SessionError::InvalidQuery)?;
    let head = std::str::from_utf8(&bytes[..offset - marker.len()])
        .map_err(|_| SessionError::InvalidQuery)?;
    let header: ArchiveHeader =
        serde_json::from_str(&format!("{head}}}")).map_err(|_| SessionError::InvalidQuery)?;
    let binding = ArchiveBinding {
        sha256: header.sha256,
        realism_sha256: header.realism_sha256,
    };
    if header.schema != ARCHIVE_SCHEMA
        || header.mode != mode
        || !hash(&binding.sha256)
        || match mode {
            Mode::Realism => binding.realism_sha256.is_some(),
            Mode::Editor => !binding.realism_sha256.as_deref().is_some_and(hash),
        }
        || archive_prefix(mode, &binding).as_bytes() != &bytes[..offset]
    {
        return invalid();
    }
    bytes
        .try_reserve_exact(initial.len() as usize - bytes.len())
        .map_err(|_| SessionError::StorageLimit)?;
    (&mut file)
        .take(MAX_ARCHIVE_BYTES as u64 + 1 - bytes.len() as u64)
        .read_to_end(&mut bytes)?;
    crate::verify_unchanged(path, &canonical, "json", &file, &initial)?;
    if bytes.len() > MAX_ARCHIVE_BYTES || bytes.len() as u64 != initial.len() {
        return Err(SessionError::StorageLimit);
    }
    let raw = String::from_utf8(bytes).map_err(|_| SessionError::InvalidQuery)?;
    if !raw.ends_with('}') || raw.len() <= offset + 1 {
        return invalid();
    }
    let record = &raw[offset..raw.len() - 1];
    if !crate::portable_json::compact_record(record) {
        return invalid();
    }
    let validated = validate(record)?;
    if validated.summary.mode != mode || validated.sha256 != binding.sha256 {
        return invalid();
    }
    Ok(HistoricalArchive {
        summary: validated.summary.clone(),
        validated,
        binding,
        raw,
        offset,
    })
}

pub struct HistoricalExport {
    pub prefix: String,
    pub raw: String,
}
pub fn export_archive(
    root: &Path,
    mode: Mode,
    expected: &str,
    id: &str,
) -> Result<HistoricalExport, SessionError> {
    let _lock = lock_catalogue(root, LOCK)?;
    let (c, _) = check(root, expected)?;
    let e = c
        .entries
        .iter()
        .find(|e| e.summary.mode == mode && e.summary.id == id)
        .ok_or(SessionError::InvalidQuery)?;
    let realism_sha256 = if mode == Mode::Editor {
        let sibling = c
            .entries
            .iter()
            .find(|r| pair(e, r))
            .ok_or(SessionError::StorageConflict)?;
        let companion = read_entry(root, sibling)?;
        if !crate::portable_json::compact_record(&companion) {
            return invalid();
        }
        Some(sibling.sha256.clone())
    } else {
        None
    };
    let raw = read_entry(root, e)?;
    if !crate::portable_json::compact_record(&raw) {
        return invalid();
    }
    let binding = ArchiveBinding {
        sha256: e.sha256.clone(),
        realism_sha256,
    };
    Ok(HistoricalExport {
        prefix: archive_prefix(mode, &binding),
        raw,
    })
}

/// Writes only an unpublished, mode-specific slot. A replaced slot invalidates
/// its former token; a stale catalogue token cannot publish it.
pub fn stage(root: &Path, expected: &str, mode: Mode, raw: &str) -> Result<String, SessionError> {
    let _lock = lock_catalogue(root, LOCK)?;
    let (c, _) = check(root, expected)?;
    let e = validate(raw)?;
    if e.summary.mode != mode {
        return invalid();
    }
    cleanup(root, &c)?;
    persist_record(root, &stage_path(root, mode), raw, false)?;
    Ok(stage_token(expected, &e))
}

/// Commit Realism alone, or Editor with a matching Realism projection. An
/// Editor-only stage is allowed solely for a verified, canonically aligned
/// upgrade of existing Realism. The existing redacted bytes are never rewritten.
pub fn commit(
    root: &Path,
    expected: &str,
    mode: Mode,
    primary_token: &str,
    realism_token: Option<&str>,
    legacy: Option<&Summary>,
) -> Result<SaveResult, SessionError> {
    commit_bound(
        root,
        expected,
        mode,
        primary_token,
        realism_token,
        legacy,
        None,
    )
}

/// Archive restore is add-only. Editor requires the original redacted companion
/// already present; it cannot rewrite it, align metadata, or publish another mode.
pub fn commit_archive(
    root: &Path,
    expected: &str,
    mode: Mode,
    primary_token: &str,
    binding: &ArchiveBinding,
) -> Result<SaveResult, SessionError> {
    commit_bound(
        root,
        expected,
        mode,
        primary_token,
        None,
        None,
        Some(binding),
    )
}

fn commit_bound(
    root: &Path,
    expected: &str,
    mode: Mode,
    primary_token: &str,
    realism_token: Option<&str>,
    legacy: Option<&Summary>,
    archive: Option<&ArchiveBinding>,
) -> Result<SaveResult, SessionError> {
    let _lock = lock_catalogue(root, LOCK)?;
    let (mut c, exists) = check(root, expected)?;
    if mode == Mode::Realism && realism_token.is_some() {
        return invalid();
    }
    let primary = staged(root, expected, mode, primary_token)?;
    let s = &primary.summary;
    if let Some(binding) = archive {
        if !hash(&binding.sha256) || binding.sha256 != primary.sha256 {
            return invalid();
        }
        match (mode, &binding.realism_sha256) {
            (Mode::Realism, None) => {}
            (Mode::Editor, Some(sha)) if hash(sha) => {
                let sibling = c.entries.iter().find(|r| {
                    pair(&primary, r)
                        && r.summary.coverage_count == primary.summary.coverage_count
                        && r.sha256 == *sha
                });
                if sibling.is_none() {
                    return conflict();
                }
            }
            _ => return invalid(),
        }
    }
    if !planned(&c, mode, s, legacy) {
        return conflict();
    }
    if let Some(existing) = c
        .entries
        .iter()
        .find(|e| e.summary.mode == mode && e.summary.source_sha256 == s.source_sha256)
    {
        if archive.is_some() {
            return conflict();
        }
        if legacy.is_some()
            && (existing.pair_digest != primary.pair_digest
                || existing.summary.source_size != s.source_size
                || existing.summary.status != s.status
                || existing.summary.player_count != s.player_count)
        {
            return conflict();
        }
        read_entry(root, existing)?;
        if mode == Mode::Editor {
            let sibling = c
                .entries
                .iter()
                .find(|r| pair(existing, r))
                .ok_or(SessionError::StorageConflict)?;
            read_entry(root, sibling)?;
        }
        clear_stage(root, mode)?;
        if let Some(token) = realism_token {
            // Never erase a slot owned by a different transaction.
            staged(root, expected, Mode::Realism, token)?;
            clear_stage(root, Mode::Realism)?;
        }
        let summary = existing.summary.clone();
        if legacy.is_some() {
            finish_item(&mut c, mode, legacy);
            c.revision = c
                .revision
                .checked_add(1)
                .ok_or(SessionError::StorageLimit)?;
            commit_manifest(root, &c)?;
        }
        return Ok(SaveResult::Duplicate { summary });
    }
    if c.entries
        .iter()
        .any(|e| e.summary.mode == mode && e.summary.id == s.id)
    {
        return conflict();
    }
    let mut additions = Vec::new();
    let mut upgraded = false;
    if mode == Mode::Editor {
        let existing = c.entries.iter().find(|e| {
            e.summary.mode == Mode::Realism && e.summary.source_sha256 == s.source_sha256
        });
        if let Some(r) = existing {
            if realism_token.is_some() || !pair(&primary, r) {
                return conflict();
            }
            read_entry(root, r)?;
            upgraded = true;
        } else {
            let Some(token) = realism_token else {
                return invalid();
            };
            let r = staged(root, expected, Mode::Realism, token)?;
            if !pair(&primary, &r)
                || c.entries
                    .iter()
                    .any(|e| e.summary.mode == Mode::Realism && e.summary.id == r.summary.id)
            {
                return conflict();
            }
            additions.push(r);
        }
    }
    additions.push(primary);
    for m in [Mode::Realism, Mode::Editor] {
        if c.entries
            .iter()
            .chain(&additions)
            .filter(|e| e.summary.mode == m)
            .count()
            > MAX_PER_MODE
        {
            return Err(SessionError::StorageLimit);
        }
    }
    let summary = additions.last().expect("primary addition").summary.clone();
    cleanup(root, &c)?;
    // Establish a durable empty manifest before the first record publication.
    // An interrupted initial commit cannot masquerade as a missing catalogue.
    if !exists {
        commit_manifest(root, &c)?;
    }
    for e in &additions {
        publish_record(root, e)?;
    }
    // Publication is one catalogue replacement. Until here neither staged
    // record is visible, even if the app crashes between record writes.
    // All outstanding stages are now stale. Remove before catalogue commit.
    clear_stage(root, Mode::Realism)?;
    clear_stage(root, Mode::Editor)?;
    c.entries.extend(additions);
    finish_item(&mut c, mode, legacy);
    c.revision = c
        .revision
        .checked_add(1)
        .ok_or(SessionError::StorageLimit)?;
    commit_manifest(root, &c)?;
    Ok(if upgraded {
        SaveResult::Upgraded { summary }
    } else {
        SaveResult::Saved { summary }
    })
}

/// Delete only an ID visible in the specified mode (both projections if paired).
/// First publish the new catalogue; physical cleanup can be retried on next stage.
pub fn remove(root: &Path, expected: &str, mode: Mode, id: &str) -> Result<(), SessionError> {
    let _lock = lock_catalogue(root, LOCK)?;
    let (mut c, _) = check(root, expected)?;
    if !c.migration(mode).initialized
        || !c.migration(mode).pending.is_empty()
        || !c
            .entries
            .iter()
            .any(|e| e.summary.mode == mode && e.summary.id == id)
    {
        return conflict();
    }
    clear_stage(root, Mode::Realism)?;
    clear_stage(root, Mode::Editor)?;
    c.entries.retain(|e| e.summary.id != id);
    c.revision = c
        .revision
        .checked_add(1)
        .ok_or(SessionError::StorageLimit)?;
    commit_manifest(root, &c)?;
    cleanup(root, &c)?;
    Ok(())
}
