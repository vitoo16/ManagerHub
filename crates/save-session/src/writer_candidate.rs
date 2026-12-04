//! D4 isolated transaction candidate. Compiled only by the test harness, never by the host.
//! The only destination is a newly created, owned temporary fixture directory.
use crate::artifacts::{lock_catalogue, persist_record, read_record, regular_file};
use crate::{
    MAX_SAVE_BYTES, SessionError, check_cancel, fingerprint, open_readonly, reject_link_ancestors,
    verify_unchanged,
};
use same_file::Handle;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::SystemTime,
};
use tempfile::{Builder, TempDir, TempPath};

const SOURCE: &str = "source.fm";
const CANDIDATE: &str = "candidate.fm";
const BACKUP: &str = "backup.fm";
const JOURNAL: &str = "intent.json";
const LOCK: &str = "transaction.lock";
const DISPLACED_SOURCE: &str = "displaced-source.fm";
const RESTORE_STAGE: &str = "restore-stage.fm";
const DISPLACED_CANDIDATE: &str = "displaced-candidate.fm";
const JOURNAL_LIMIT: usize = 4096;
// Conservative allowance for journal, filesystem allocation rounding and metadata.
// Free-space checks do not reserve disk blocks; every actual I/O can still fail.
const SPACE_MARGIN: u64 = 1024 * 1024;

#[cfg(windows)]
use managerhub_windows_fixture_ops::available_bytes;

#[cfg(unix)]
fn available_bytes(root: &Path) -> std::io::Result<u64> {
    let stats = rustix::fs::statvfs(root)?;
    stats
        .f_bavail
        .checked_mul(stats.f_frsize)
        .ok_or_else(|| std::io::Error::other("free-space count overflow"))
}

#[cfg(not(any(unix, windows)))]
fn available_bytes(_: &Path) -> std::io::Result<u64> {
    Err(std::io::Error::other("free-space probe unavailable"))
}

type SpaceProbe = Box<dyn Fn(&Path) -> std::io::Result<u64>>;

type Result<T> = std::result::Result<T, SessionError>;

// On Windows ReplaceFileW opens the incoming file without sharing. A live
// identity handle would itself block replacement. Hold only the captured
// volume/file ID across the call, and recheck it both before and after.
#[cfg(windows)]
type FileIdentity = managerhub_windows_fixture_ops::FileIdentity;
#[cfg(not(windows))]
type FileIdentity = Handle;

fn file_identity(file: &File) -> Result<FileIdentity> {
    #[cfg(windows)]
    {
        Ok(managerhub_windows_fixture_ops::file_identity(file)?)
    }
    #[cfg(not(windows))]
    {
        Ok(Handle::from_file(file.try_clone()?)?)
    }
}

#[cfg(windows)]
use managerhub_windows_fixture_ops::replace_file;

#[cfg(not(windows))]
fn replace_file(replaced: &Path, replacement: &Path, _: &Path) -> std::io::Result<()> {
    fs::rename(replacement, replaced)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Digest {
    size: u64,
    sha256: String,
}

impl Digest {
    fn valid(&self) -> bool {
        (1..=MAX_SAVE_BYTES).contains(&self.size)
            && self.sha256.len() == 64
            && self
                .sha256
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Stamp {
    digest: Digest,
    identity: FileIdentity,
    modified: SystemTime,
}

fn stamp(path: &Path, cancel: &AtomicBool) -> Result<Option<Stamp>> {
    let mut remaining = u64::MAX;
    stamp_bounded(path, cancel, &mut remaining)
}

fn stamp_bounded(path: &Path, cancel: &AtomicBool, remaining: &mut u64) -> Result<Option<Stamp>> {
    let Some(initial) = regular_file(path)? else {
        return Ok(None);
    };
    if !(1..=MAX_SAVE_BYTES).contains(&initial.len()) {
        return Err(SessionError::StorageLimit);
    }
    *remaining = remaining
        .checked_sub(initial.len())
        .ok_or(SessionError::StorageLimit)?;
    let mut file = open_readonly(path)?;
    let identity = file_identity(&file)?;
    if file_identity(&open_readonly(path)?)? != identity {
        return Err(SessionError::SourceChanged);
    }
    let digest = Digest {
        size: initial.len(),
        sha256: fingerprint(&mut file, initial.len(), cancel)?,
    };
    verify_unchanged(path, path, "fm", &file, &initial)?;
    Ok(Some(Stamp {
        digest,
        identity,
        modified: initial.modified()?,
    }))
}

// ReplaceFileW preserves the incoming file ID but may merge target metadata.
// Verify payload and identity across the move; preflight/reinspection still
// compare complete stamps, including modified time.
fn moved(actual: Option<&Stamp>, before: Option<&Stamp>) -> bool {
    matches!((actual, before), (Some(a), Some(b)) if a.identity == b.identity && a.digest == b.digest)
}

fn displacement_matches(actual: Option<&Stamp>, before: Option<&Stamp>) -> bool {
    #[cfg(windows)]
    {
        moved(actual, before)
    }
    #[cfg(not(windows))]
    {
        let _ = before;
        actual.is_none()
    }
}

fn required(path: &Path, cancel: &AtomicBool) -> Result<Stamp> {
    stamp(path, cancel)?.ok_or(SessionError::SourceChanged)
}

fn sync_directory(path: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Bounded streaming staging, with cancellation and no mutation of the selected file.
/// Closing the writable handle before validation avoids holding a write handle during reparse.
fn stage(root: &Path, input: impl Read, cancel: &AtomicBool) -> Result<TempPath> {
    stage_bounded(root, input, MAX_SAVE_BYTES, cancel)
}

fn stage_bounded(
    root: &Path,
    mut input: impl Read,
    limit: u64,
    cancel: &AtomicBool,
) -> Result<TempPath> {
    let mut temp = Builder::new().suffix(".fm").tempfile_in(root)?;
    let mut total = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        check_cancel(cancel)?;
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        total += count as u64;
        if total > limit {
            return Err(SessionError::StorageLimit);
        }
        temp.write_all(&buffer[..count])?;
    }
    if total == 0 {
        return Err(SessionError::InvalidQuery);
    }
    temp.as_file().sync_all()?;
    Ok(temp.into_temp_path())
}

fn publish_new(temp: TempPath, target: &Path) -> Result<()> {
    temp.persist_noclobber(target).map_err(|error| {
        if error.error.kind() == std::io::ErrorKind::AlreadyExists {
            SessionError::StorageConflict
        } else {
            SessionError::Io
        }
    })?;
    sync_directory(target.parent().ok_or(SessionError::InvalidPath)?)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Intent {
    version: u8,
    original: Digest,
    replacement: Digest,
}

impl Intent {
    fn valid(&self) -> bool {
        self.version == 1
            && self.original.valid()
            && self.replacement.valid()
            && self.original != self.replacement
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Recovery {
    Unprepared,
    UnjournaledStage,
    Prepared,
    BackupReady,
    ReplacementBytesMatch,
    OriginalPreserved,
    RestoreAvailable,
    Conflict,
}

/// Recovery is based on disk evidence, not the last in-memory step or an optimistic flag.
#[derive(Debug, PartialEq, Eq)]
struct Inspection {
    intent: Option<Intent>,
    source: Option<Stamp>,
    candidate: Option<Stamp>,
    backup: Option<Stamp>,
    displaced_source: Option<Stamp>,
    restore_stage: Option<Stamp>,
    displaced_candidate: Option<Stamp>,
}

impl Inspection {
    fn same_preserved_evidence(&self, before: &Self) -> bool {
        self.intent == before.intent
            && self.backup == before.backup
            && self.candidate == before.candidate
            && self.displaced_source == before.displaced_source
    }

    fn restored(&self) -> bool {
        matches!(
            self.state(),
            Recovery::OriginalPreserved | Recovery::BackupReady
        )
    }

    fn state(&self) -> Recovery {
        let has_replacement_evidence = self.displaced_source.is_some()
            || self.restore_stage.is_some()
            || self.displaced_candidate.is_some();
        let Some(intent) = &self.intent else {
            return if self.source.is_none() || self.backup.is_some() || has_replacement_evidence {
                Recovery::Conflict
            } else if self.candidate.is_some() {
                Recovery::UnjournaledStage
            } else {
                Recovery::Unprepared
            };
        };
        let source = self.source.as_ref().map(|s| &s.digest);
        let candidate = self.candidate.as_ref().map(|s| &s.digest);
        let backup = self.backup.as_ref().map(|s| &s.digest);
        // Never trust aliased files or silently ignore corrupt evidence.
        let stamps: Vec<_> = [
            &self.source,
            &self.candidate,
            &self.backup,
            &self.displaced_source,
            &self.restore_stage,
            &self.displaced_candidate,
        ]
        .into_iter()
        .flatten()
        .collect();
        if stamps.iter().enumerate().any(|(i, s)| {
            stamps[i + 1..]
                .iter()
                .any(|other| s.identity == other.identity)
        }) || candidate.is_some_and(|s| s != &intent.replacement)
            || backup.is_some_and(|s| s != &intent.original)
            || (has_replacement_evidence && backup != Some(&intent.original))
            || self
                .displaced_source
                .as_ref()
                .is_some_and(|s| s.digest != intent.original)
            || self
                .restore_stage
                .as_ref()
                .is_some_and(|s| s.digest != intent.original)
            || self
                .displaced_candidate
                .as_ref()
                .is_some_and(|s| s.digest != intent.replacement)
        {
            return Recovery::Conflict;
        }
        if source == Some(&intent.original) {
            return match (candidate.is_some(), backup.is_some()) {
                (true, false) => Recovery::Prepared,
                (true, true) => Recovery::BackupReady,
                (false, true) => Recovery::OriginalPreserved,
                (false, false) => Recovery::Conflict,
            };
        }
        if backup != Some(&intent.original) {
            return Recovery::Conflict;
        }
        match source {
            Some(s) if s == &intent.replacement => Recovery::ReplacementBytesMatch,
            None => Recovery::RestoreAvailable,
            _ => Recovery::Conflict,
        }
    }
}

// Explicit unlock before closing the descriptor. A concurrent subprocess creation can
// temporarily inherit the open file description until exec, delaying close-only unlock.
struct TransactionLock(File);

impl Drop for TransactionLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// No method accepts a caller-chosen destination or opens an actual career for writing.
struct Fixture {
    // Normal fixtures own their temporary directory. Startup reviews borrow the
    // enclosing test namespace and must never delete an attached transaction.
    _directory: Option<TempDir>,
    root: PathBuf,
    identity: Handle,
    space: SpaceProbe,
}

impl Fixture {
    fn new(input: impl Read, cancel: &AtomicBool) -> Result<Self> {
        Self::create(tempfile::tempdir()?, input, cancel)
    }

    fn create(directory: TempDir, input: impl Read, cancel: &AtomicBool) -> Result<Self> {
        let root = fs::canonicalize(directory.path())?;
        reject_link_ancestors(&root)?;
        let identity = Handle::from_path(&root)?;
        let fixture = Self {
            _directory: Some(directory),
            root,
            identity,
            space: Box::new(available_bytes),
        };
        publish_new(stage(&fixture.root, input, cancel)?, &fixture.path(SOURCE))?;
        Ok(fixture)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn verify_root(&self) -> Result<()> {
        reject_link_ancestors(&self.root)?;
        if Handle::from_path(&self.root)? != self.identity {
            return Err(SessionError::StorageConflict);
        }
        Ok(())
    }

    fn require_space(&self, additional: u64) -> Result<()> {
        self.verify_root()?;
        let required = additional
            .checked_add(SPACE_MARGIN)
            .ok_or(SessionError::StorageLimit)?;
        if (self.space)(&self.root)? < required {
            return Err(SessionError::StorageLimit);
        }
        Ok(())
    }

    fn lock(&self) -> Result<TransactionLock> {
        self.verify_root()?;
        let lock = TransactionLock(lock_catalogue(&self.root, LOCK)?);
        self.verify_root()?;
        Ok(lock)
    }

    fn inspect_locked(&self, cancel: &AtomicBool) -> Result<Inspection> {
        let mut remaining = u64::MAX;
        self.inspect_bounded(cancel, &mut remaining)
    }

    fn inspect_bounded(&self, cancel: &AtomicBool, remaining: &mut u64) -> Result<Inspection> {
        self.verify_root()?;
        let intent = read_record(&self.root, &self.path(JOURNAL), JOURNAL_LIMIT)?
            .map(|raw| {
                let intent: Intent =
                    serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
                if !intent.valid() {
                    return Err(SessionError::InvalidQuery);
                }
                Ok(intent)
            })
            .transpose()?;
        Ok(Inspection {
            intent,
            source: stamp_bounded(&self.path(SOURCE), cancel, remaining)?,
            candidate: stamp_bounded(&self.path(CANDIDATE), cancel, remaining)?,
            backup: stamp_bounded(&self.path(BACKUP), cancel, remaining)?,
            displaced_source: stamp_bounded(&self.path(DISPLACED_SOURCE), cancel, remaining)?,
            restore_stage: stamp_bounded(&self.path(RESTORE_STAGE), cancel, remaining)?,
            displaced_candidate: stamp_bounded(&self.path(DISPLACED_CANDIDATE), cancel, remaining)?,
        })
    }

    fn inspect(&self, cancel: &AtomicBool) -> Result<Inspection> {
        let _lock = self.lock()?;
        self.inspect_locked(cancel)
    }

    fn prepare<'a, V>(
        &'a self,
        opened: &Stamp,
        input: impl Read,
        verify: V,
        cancel: &AtomicBool,
    ) -> Result<Prepared<'a, V>>
    where
        V: Fn(&mut File, &mut File, &AtomicBool) -> Result<()>,
    {
        self.prepare_bounded(opened, input, MAX_SAVE_BYTES, verify, cancel)
    }

    fn prepare_bytes<'a, V>(
        &'a self,
        opened: &Stamp,
        input: &[u8],
        verify: V,
        cancel: &AtomicBool,
    ) -> Result<Prepared<'a, V>>
    where
        V: Fn(&mut File, &mut File, &AtomicBool) -> Result<()>,
    {
        self.prepare_bounded(opened, input, input.len() as u64, verify, cancel)
    }

    fn prepare_bounded<'a, V>(
        &'a self,
        opened: &Stamp,
        input: impl Read,
        candidate_limit: u64,
        verify: V,
        cancel: &AtomicBool,
    ) -> Result<Prepared<'a, V>>
    where
        V: Fn(&mut File, &mut File, &AtomicBool) -> Result<()>,
    {
        let _lock = self.lock()?;
        self.prepare_bounded_locked(opened, input, candidate_limit, verify, cancel)
    }

    fn prepare_bounded_locked<'a, V>(
        &'a self,
        opened: &Stamp,
        input: impl Read,
        candidate_limit: u64,
        verify: V,
        cancel: &AtomicBool,
    ) -> Result<Prepared<'a, V>>
    where
        V: Fn(&mut File, &mut File, &AtomicBool) -> Result<()>,
    {
        let observed = self.inspect_locked(cancel)?;
        if observed.state() != Recovery::Unprepared || observed.source.as_ref() != Some(opened) {
            return Err(SessionError::SourceChanged);
        }
        // Generic readers budget their entire capped size. Immutable preview bytes
        // have an exact length. Both must leave room for the independent backup.
        if !(1..=MAX_SAVE_BYTES).contains(&candidate_limit) {
            return Err(SessionError::StorageLimit);
        }
        self.require_space(candidate_limit + opened.digest.size)?;
        let temp = stage_bounded(&self.root, input, candidate_limit, cancel)?;
        let staged = required(temp.as_ref(), cancel)?;
        if staged.digest == opened.digest {
            return Err(SessionError::InvalidQuery);
        }
        verify(
            &mut open_readonly(&self.path(SOURCE))?,
            &mut open_readonly(temp.as_ref())?,
            cancel,
        )?;
        if required(&self.path(SOURCE), cancel)? != *opened
            || required(temp.as_ref(), cancel)? != staged
        {
            return Err(SessionError::SourceChanged);
        }
        self.require_space(opened.digest.size)?;
        check_cancel(cancel)?;
        publish_new(temp, &self.path(CANDIDATE))?;
        let candidate = required(&self.path(CANDIDATE), cancel)?;
        if candidate != staged {
            return Err(SessionError::StorageConflict);
        }
        let intent = Intent {
            version: 1,
            original: opened.digest.clone(),
            replacement: candidate.digest.clone(),
        };
        let raw = serde_json::to_string(&intent).map_err(|_| SessionError::InvalidQuery)?;
        persist_record(&self.root, &self.path(JOURNAL), &raw, true)?;
        let snapshot = self.inspect_locked(cancel)?;
        if snapshot.state() != Recovery::Prepared
            || snapshot.source.as_ref() != Some(opened)
            || snapshot.candidate.as_ref() != Some(&candidate)
            || snapshot.intent.as_ref() != Some(&intent)
        {
            return Err(SessionError::StorageConflict);
        }
        Ok(Prepared {
            fixture: self,
            snapshot,
            verify,
        })
    }

    /// No retry or rename fallback on any native error. The API can fail after
    /// changing names: inspect the known evidence under the lock, ignoring cancellation.
    /// Even recognized replacement bytes cannot turn a failed API call into success.
    fn replace_checked(
        &self,
        incoming: &Path,
        displaced: &Path,
        replace: impl FnOnce(&Path, &Path, &Path) -> std::io::Result<()>,
    ) -> Result<()> {
        self.verify_root()?;
        if regular_file(displaced)?.is_some() {
            return Err(SessionError::StorageConflict);
        }
        if replace(&self.path(SOURCE), incoming, displaced).is_err() {
            let observed = self.inspect_locked(&AtomicBool::new(false))?;
            return Err(if observed.state() == Recovery::Conflict {
                SessionError::StorageConflict
            } else {
                SessionError::Io
            });
        }
        sync_directory(&self.root)
    }

    /// Explicit confirmed restore from a previously inspected, still identical recovery state.
    /// Missing source is restored add-only; a changed unknown source is never overwritten.
    fn restore(&self, confirmed: &Inspection, cancel: &AtomicBool) -> Result<Inspection> {
        self.restore_with_replace(confirmed, cancel, replace_file)
    }

    fn restore_with_replace(
        &self,
        confirmed: &Inspection,
        cancel: &AtomicBool,
        replace: impl FnOnce(&Path, &Path, &Path) -> std::io::Result<()>,
    ) -> Result<Inspection> {
        let _lock = self.lock()?;
        self.restore_locked(confirmed, cancel, replace)
    }

    fn restore_locked(
        &self,
        confirmed: &Inspection,
        cancel: &AtomicBool,
        replace: impl FnOnce(&Path, &Path, &Path) -> std::io::Result<()>,
    ) -> Result<Inspection> {
        let observed = self.inspect_locked(cancel)?;
        if &observed != confirmed
            || !matches!(
                observed.state(),
                Recovery::ReplacementBytesMatch | Recovery::RestoreAvailable
            )
        {
            return Err(SessionError::StorageConflict);
        }
        let backup_size = observed
            .backup
            .as_ref()
            .ok_or(SessionError::StorageConflict)?
            .digest
            .size;
        if observed.source.is_none() {
            self.require_space(backup_size)?;
            // No existing source to replace. Preserve all prior failed-restore evidence;
            // add-only publication never clobbers a source that appears in the meantime.
            let temp = stage_bounded(
                &self.root,
                open_readonly(&self.path(BACKUP))?,
                backup_size,
                cancel,
            )?;
            let staged = required(temp.as_ref(), cancel)?;
            if Some(&staged.digest) != observed.backup.as_ref().map(|s| &s.digest)
                || self.inspect_locked(cancel)? != observed
            {
                return Err(SessionError::StorageConflict);
            }
            self.require_space(0)?;
            check_cancel(cancel)?;
            publish_new(temp, &self.path(SOURCE))?;
            let restored = self.inspect_locked(&AtomicBool::new(false))?;
            if !moved(restored.source.as_ref(), Some(&staged))
                || !restored.same_preserved_evidence(&observed)
                || restored.restore_stage != observed.restore_stage
                || restored.displaced_candidate != observed.displaced_candidate
                || !restored.restored()
            {
                return Err(SessionError::StorageConflict);
            }
            return Ok(restored);
        }

        // Never overwrite an existing native displacement. A prior intact stage
        // may be reused only after a fresh explicit inspection/confirmation.
        if observed.displaced_candidate.is_some() {
            return Err(SessionError::StorageConflict);
        }
        let new_stage = if observed.restore_stage.is_none() {
            self.require_space(backup_size)?;
            let temp = stage_bounded(
                &self.root,
                open_readonly(&self.path(BACKUP))?,
                backup_size,
                cancel,
            )?;
            let staged = required(temp.as_ref(), cancel)?;
            if Some(&staged.digest) != observed.backup.as_ref().map(|s| &s.digest)
                || self.inspect_locked(cancel)? != observed
            {
                return Err(SessionError::StorageConflict);
            }
            self.require_space(0)?;
            check_cancel(cancel)?;
            publish_new(temp, &self.path(RESTORE_STAGE))?;
            Some(staged)
        } else {
            None
        };
        let ready = self.inspect_locked(cancel)?;
        let expected_stage = new_stage.as_ref().or(observed.restore_stage.as_ref());
        if ready.source != observed.source
            || !ready.same_preserved_evidence(&observed)
            || ready.displaced_candidate != observed.displaced_candidate
            || ready.restore_stage.as_ref() != expected_stage
            || ready.state() != Recovery::ReplacementBytesMatch
        {
            return Err(SessionError::StorageConflict);
        }
        self.require_space(0)?;
        check_cancel(cancel)?;
        self.replace_checked(
            &self.path(RESTORE_STAGE),
            &self.path(DISPLACED_CANDIDATE),
            replace,
        )?;
        let restored = self.inspect_locked(&AtomicBool::new(false))?;
        if !moved(restored.source.as_ref(), ready.restore_stage.as_ref())
            || !restored.same_preserved_evidence(&ready)
            || restored.restore_stage.is_some()
            || !displacement_matches(restored.displaced_candidate.as_ref(), ready.source.as_ref())
            || !restored.restored()
        {
            return Err(SessionError::StorageConflict);
        }
        Ok(restored)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cut {
    IntentDurable,
    BackupDurable,
    Replaced,
    Verified,
}

struct Prepared<'a, V> {
    fixture: &'a Fixture,
    snapshot: Inspection,
    verify: V,
}

impl<V: Fn(&mut File, &mut File, &AtomicBool) -> Result<()>> Prepared<'_, V> {
    /// Consumes the exact preview. In this fixture-only candidate, calling commit represents
    /// confirmation. After interruption a fresh inspection is required, never automatic retry.
    fn commit(
        self,
        cancel: &AtomicBool,
        checkpoint: impl FnMut(Cut) -> Result<()>,
    ) -> Result<Inspection> {
        self.commit_with_replace(cancel, checkpoint, replace_file)
    }

    fn commit_with_replace(
        self,
        cancel: &AtomicBool,
        checkpoint: impl FnMut(Cut) -> Result<()>,
        replace: impl FnOnce(&Path, &Path, &Path) -> std::io::Result<()>,
    ) -> Result<Inspection> {
        let _lock = self.fixture.lock()?;
        self.commit_locked(cancel, checkpoint, replace)
    }

    fn commit_locked(
        self,
        cancel: &AtomicBool,
        mut checkpoint: impl FnMut(Cut) -> Result<()>,
        replace: impl FnOnce(&Path, &Path, &Path) -> std::io::Result<()>,
    ) -> Result<Inspection> {
        let fixture = self.fixture;
        if fixture.inspect_locked(cancel)? != self.snapshot {
            return Err(SessionError::SourceChanged);
        }
        checkpoint(Cut::IntentDurable)?;
        let source = fixture.path(SOURCE);
        let candidate = fixture.path(CANDIDATE);
        let backup = fixture.path(BACKUP);
        let source_size = self
            .snapshot
            .source
            .as_ref()
            .ok_or(SessionError::SourceChanged)?
            .digest
            .size;
        fixture.require_space(source_size)?;
        let temp = stage_bounded(&fixture.root, open_readonly(&source)?, source_size, cancel)?;
        let staged = required(temp.as_ref(), cancel)?;
        if Some(&staged.digest) != self.snapshot.source.as_ref().map(|s| &s.digest)
            || fixture.inspect_locked(cancel)? != self.snapshot
        {
            return Err(SessionError::SourceChanged);
        }
        fixture.require_space(0)?;
        check_cancel(cancel)?;
        publish_new(temp, &backup)?;
        let ready = fixture.inspect_locked(cancel)?;
        if ready.state() != Recovery::BackupReady
            || ready.source != self.snapshot.source
            || ready.candidate != self.snapshot.candidate
            || ready.intent != self.snapshot.intent
            || ready.backup.as_ref() != Some(&staged)
        {
            return Err(SessionError::StorageConflict);
        }
        checkpoint(Cut::BackupDurable)?;
        // Recheck after the potentially long backup copy. No cancellation after replacement
        // until verification; ambiguous outcomes leave the original backup and journal intact.
        if fixture.inspect_locked(cancel)? != ready {
            return Err(SessionError::SourceChanged);
        }
        fixture.require_space(0)?;
        check_cancel(cancel)?;
        fixture.replace_checked(&candidate, &fixture.path(DISPLACED_SOURCE), replace)?;
        checkpoint(Cut::Replaced)?;
        let verify_cancel = AtomicBool::new(false);
        let installed = fixture.inspect_locked(&verify_cancel)?;
        if installed.state() != Recovery::ReplacementBytesMatch
            || !moved(installed.source.as_ref(), ready.candidate.as_ref())
            || installed.backup != ready.backup
            || installed.intent != ready.intent
            || installed.candidate.is_some()
            || !displacement_matches(installed.displaced_source.as_ref(), ready.source.as_ref())
            || installed.restore_stage.is_some()
            || installed.displaced_candidate.is_some()
        {
            return Err(SessionError::StorageConflict);
        }
        (self.verify)(
            &mut open_readonly(&backup)?,
            &mut open_readonly(&source)?,
            &verify_cancel,
        )?;
        if fixture.inspect_locked(&verify_cancel)? != installed {
            return Err(SessionError::StorageConflict);
        }
        checkpoint(Cut::Verified)?;
        Ok(installed)
    }
}

mod admission;
mod startup;
mod tests;
