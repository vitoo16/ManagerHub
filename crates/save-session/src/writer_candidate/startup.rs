//! Restart discovery for the disposable transaction harness only.
//! A scan is observational: no creation, cleanup, resume, restore or success receipt.
use super::*;
use crate::is_link;
use std::{
    ffi::{OsStr, OsString},
    fs::OpenOptions,
};

const PREFIX: &str = "txn-";
const RANDOM_LEN: usize = 12;
const MAX_TRANSACTIONS: usize = 16;
const MAX_ENTRIES: usize = 16;
const MAX_HASH_BYTES: u64 = 1024 * 1024 * 1024;
const KNOWN: [&str; 8] = [
    SOURCE,
    CANDIDATE,
    BACKUP,
    JOURNAL,
    LOCK,
    DISPLACED_SOURCE,
    RESTORE_STAGE,
    DISPLACED_CANDIDATE,
];

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Block {
    UnknownEntry,
    MissingLock,
    MissingRegistration,
    MissingTransaction,
    RegistrationMismatch,
    UnreviewedArtifacts(Vec<OsString>),
    Invalid(SessionError),
}

impl From<SessionError> for Block {
    fn from(error: SessionError) -> Self {
        Self::Invalid(error)
    }
}

impl From<std::io::Error> for Block {
    fn from(error: std::io::Error) -> Self {
        Self::Invalid(error.into())
    }
}

pub(super) type Reviewed<T> = std::result::Result<T, Block>;

#[derive(Debug, PartialEq, Eq)]
struct EntryStamp {
    name: OsString,
    identity: FileIdentity,
    size: u64,
    modified: SystemTime,
}

fn names(root: &Path, limit: usize, cancel: &AtomicBool) -> Result<Vec<OsString>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(root)? {
        check_cancel(cancel)?;
        if names.len() == limit {
            return Err(SessionError::StorageLimit);
        }
        names.push(entry?.file_name());
    }
    names.sort_unstable();
    Ok(names)
}

fn transaction_name(name: &OsStr) -> bool {
    name.to_str()
        .and_then(|s| s.strip_prefix(PREFIX))
        .is_some_and(|tail| {
            tail.len() == RANDOM_LEN && tail.bytes().all(|b| b.is_ascii_alphanumeric())
        })
}

/// Only the test harness can instantiate this namespace; directory names are not
/// authorization for use in a production save directory.
pub(super) struct Workspace {
    _directory: Option<TempDir>,
    root: PathBuf,
    identity: Handle,
}

impl Workspace {
    pub(super) fn new() -> Result<Self> {
        let directory = tempfile::tempdir()?;
        let mut workspace = Self::attach(directory.path().canonicalize()?)?;
        workspace._directory = Some(directory);
        Ok(workspace)
    }

    fn attach(root: PathBuf) -> Result<Self> {
        reject_link_ancestors(&root)?;
        let identity = Handle::from_path(&root)?;
        Ok(Self {
            _directory: None,
            root,
            identity,
        })
    }

    pub(super) fn path(&self) -> &Path {
        &self.root
    }

    fn verify(&self) -> Result<()> {
        reject_link_ancestors(&self.root)?;
        if Handle::from_path(&self.root)? != self.identity {
            return Err(SessionError::StorageConflict);
        }
        Ok(())
    }

    /// Child process can only create a NEW random fixture, not open an existing career.
    pub(super) fn new_fixture(
        parent: &Path,
        input: impl Read,
        cancel: &AtomicBool,
    ) -> Result<Fixture> {
        reject_link_ancestors(parent)?;
        Fixture::create(
            Builder::new()
                .prefix(PREFIX)
                .rand_bytes(RANDOM_LEN)
                .tempdir_in(parent)?,
            input,
            cancel,
        )
    }

    pub(super) fn scan(&self, cancel: &AtomicBool) -> Result<Vec<Discovery<'_>>> {
        self.scan_bounded(MAX_HASH_BYTES, cancel)
    }

    fn scan_bounded(&self, mut remaining: u64, cancel: &AtomicBool) -> Result<Vec<Discovery<'_>>> {
        check_cancel(cancel)?;
        self.verify()?;
        let entries = names(&self.root, MAX_TRANSACTIONS, cancel)?;
        let mut reviews = Vec::with_capacity(entries.len());
        for name in &entries {
            check_cancel(cancel)?;
            let result = self.review(name, &mut remaining, cancel);
            if matches!(result, Err(Block::Invalid(SessionError::Cancelled))) {
                return Err(SessionError::Cancelled);
            }
            reviews.push(Discovery {
                name: name.clone(),
                result,
            });
        }
        check_cancel(cancel)?;
        self.verify()?;
        if names(&self.root, MAX_TRANSACTIONS, cancel)? != entries {
            return Err(SessionError::StorageConflict);
        }
        Ok(reviews)
    }

    fn review<'a>(
        &'a self,
        name: &OsStr,
        remaining: &mut u64,
        cancel: &AtomicBool,
    ) -> Reviewed<Review<'a>> {
        if !transaction_name(name) {
            return Err(Block::UnknownEntry);
        }
        let root = self.root.join(name);
        let meta = fs::symlink_metadata(&root)?;
        if !meta.is_dir() || is_link(&meta) {
            return Err(Block::Invalid(SessionError::InvalidPath));
        }
        reject_link_ancestors(&root)?;
        let identity = Handle::from_path(&root)?;
        let fixture = Fixture {
            _directory: None,
            root,
            identity,
            space: Box::new(available_bytes),
        };
        // Before opening a lock or hashing anything, surface unrecognized files,
        // such as an abandoned partial tempfile. Never traverse or remove them.
        recognized_names(&fixture, cancel)?;
        let lock = existing_lock(&fixture)?;
        let inventory = inventory(&fixture, &lock, cancel)?;
        let snapshot = fixture.inspect_bounded(cancel, remaining)?;
        self.verify()?;
        if inventory != self::inventory(&fixture, &lock, cancel)? {
            return Err(Block::Invalid(SessionError::StorageConflict));
        }
        Ok(Review {
            workspace: self,
            fixture,
            inventory,
            snapshot,
        })
    }
}

fn recognized_names(fixture: &Fixture, cancel: &AtomicBool) -> Reviewed<Vec<OsString>> {
    fixture.verify_root()?;
    let entries = names(&fixture.root, MAX_ENTRIES, cancel)?;
    let unexpected: Vec<_> = entries
        .iter()
        .filter(|name| !KNOWN.iter().any(|known| name.as_os_str() == *known))
        .cloned()
        .collect();
    if !unexpected.is_empty() {
        return Err(Block::UnreviewedArtifacts(unexpected));
    }
    if !entries.iter().any(|name| name == LOCK) {
        return Err(Block::MissingLock);
    }
    Ok(entries)
}

/// Acquire an EXISTING cooperative lock without creating/truncating anything.
fn existing_lock(fixture: &Fixture) -> Reviewed<TransactionLock> {
    fixture.verify_root()?;
    let lock = open_existing_lock(&fixture.path(LOCK))?;
    fixture.verify_root()?;
    Ok(lock)
}

fn open_existing_lock(path: &Path) -> Reviewed<TransactionLock> {
    if regular_file(path)?.is_none() {
        return Err(Block::MissingLock);
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x0020_0000); // OPEN_REPARSE_POINT
    }
    let file = options.open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || is_link(&meta) {
        return Err(Block::Invalid(SessionError::InvalidPath));
    }
    file.try_lock().map_err(|error| match error {
        std::fs::TryLockError::WouldBlock => SessionError::Busy,
        std::fs::TryLockError::Error(_) => SessionError::Io,
    })?;
    Ok(TransactionLock(file))
}

fn inventory(
    fixture: &Fixture,
    lock: &TransactionLock,
    cancel: &AtomicBool,
) -> Reviewed<Vec<EntryStamp>> {
    let entries = recognized_names(fixture, cancel)?;
    let mut stamps: Vec<EntryStamp> = Vec::with_capacity(entries.len());
    for name in entries {
        check_cancel(cancel)?;
        let path = fixture.root.join(&name);
        regular_file(&path)?.ok_or(SessionError::StorageConflict)?;
        // Lock file uses a second read handle with normal sharing (Windows lock
        // is held R/W); payloads use the existing inspection sharing policy.
        let file = if name == LOCK {
            File::open(&path)?
        } else {
            open_readonly(&path)?
        };
        let metadata = file.metadata()?;
        if !metadata.is_file() || is_link(&metadata) {
            return Err(Block::Invalid(SessionError::InvalidPath));
        }
        let identity = file_identity(&file)?;
        if (name == LOCK && identity != file_identity(&lock.0)?)
            || stamps.iter().any(|old| old.identity == identity)
        {
            return Err(Block::Invalid(SessionError::StorageConflict));
        }
        stamps.push(EntryStamp {
            name,
            identity,
            size: metadata.len(),
            modified: metadata.modified()?,
        });
    }
    fixture.verify_root()?;
    Ok(stamps)
}

pub(super) struct Discovery<'a> {
    pub(super) name: OsString,
    result: Reviewed<Review<'a>>,
}

impl<'a> Discovery<'a> {
    pub(super) fn reviewed(self) -> Reviewed<Review<'a>> {
        self.result
    }
}

/// In-memory inspection, not a persisted authorization or independent semantic
/// certification. The receipt can only restore once and under a new exact lock.
pub(super) struct Review<'a> {
    workspace: &'a Workspace,
    fixture: Fixture,
    inventory: Vec<EntryStamp>,
    snapshot: Inspection,
}

impl Review<'_> {
    pub(super) fn state(&self) -> Recovery {
        self.snapshot.state()
    }

    pub(super) fn restore(self, cancel: &AtomicBool) -> Reviewed<Inspection> {
        check_cancel(cancel)?;
        self.workspace.verify()?;
        if !matches!(
            self.state(),
            Recovery::ReplacementBytesMatch | Recovery::RestoreAvailable
        ) {
            return Err(Block::Invalid(SessionError::StorageConflict));
        }
        let lock = existing_lock(&self.fixture)?;
        if inventory(&self.fixture, &lock, cancel)? != self.inventory {
            return Err(Block::Invalid(SessionError::StorageConflict));
        }
        // The existing kernel rechecks full disk stamps and backup digest
        // before its explicit restore, under this SAME lock.
        let restored = self
            .fixture
            .restore_locked(&self.snapshot, cancel, replace_file)?;
        // Never report a clean restart recovery if new unexpected/aliased evidence
        // appeared. Preserve what is on disk and request a fresh review.
        self.workspace.verify()?;
        inventory(&self.fixture, &lock, &AtomicBool::new(false))?;
        Ok(restored)
    }
}

pub(super) mod durable;
#[cfg(test)]
mod tests;
