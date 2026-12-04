//! Cross-process, add-only catalogue for the disposable recovery harness.
//! A persisted record binds disk evidence; it is never user consent or writer authority.
use super::*;
use serde::de::DeserializeOwned;
use std::collections::BTreeSet;

const NAMESPACE: &str = "namespace.json";
const RECORDS: &str = "records";
const TRANSACTIONS: &str = "transactions";
const CATALOGUE_LOCK: &str = "catalogue.lock";
const VERSION: u8 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "platform", deny_unknown_fields)]
enum StableId {
    Unix { device: u64, inode: u64 },
    Windows { volume: u64, file: [u8; 16] },
}

fn identity_of(file: &File) -> Result<StableId> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let meta = file.metadata()?;
        Ok(StableId::Unix {
            device: meta.dev(),
            inode: meta.ino(),
        })
    }
    #[cfg(windows)]
    {
        let (volume, file) = managerhub_windows_fixture_ops::file_identity(file)?.parts();
        Ok(StableId::Windows { volume, file })
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = file;
        Err(SessionError::InvalidPath)
    }
}

fn path_id(path: &Path, directory: bool) -> Result<StableId> {
    reject_link_ancestors(path)?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Read metadata from a directory handle; never follow a final reparse point.
        options.custom_flags(0x0020_0000 | if directory { 0x0200_0000 } else { 0 });
    }
    let file = options.open(path)?;
    let meta = file.metadata()?;
    if is_link(&meta) || (directory && !meta.is_dir()) || (!directory && !meta.is_file()) {
        return Err(SessionError::InvalidPath);
    }
    identity_of(&file)
}

#[derive(Debug, PartialEq, Eq)]
struct Stored<T> {
    id: StableId,
    raw: String,
    value: T,
}

fn read_stored<T: DeserializeOwned>(root: &Path, name: &str) -> Result<Option<Stored<T>>> {
    let path = root.join(name);
    if regular_file(&path)?.is_none() {
        return Ok(None);
    }
    let id = path_id(&path, false)?;
    let raw = read_record(root, &path, JOURNAL_LIMIT)?.ok_or(SessionError::StorageConflict)?;
    if path_id(&path, false)? != id {
        return Err(SessionError::StorageConflict);
    }
    let value = serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
    Ok(Some(Stored { id, raw, value }))
}

fn publish_record<T: Serialize>(root: &Path, name: &str, value: &T) -> Result<()> {
    let raw = serde_json::to_string(value).map_err(|_| SessionError::InvalidQuery)?;
    if raw.len() > JOURNAL_LIMIT {
        return Err(SessionError::StorageLimit);
    }
    persist_record(root, &root.join(name), &raw, true)
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Namespace {
    version: u8,
    root: StableId,
    records: StableId,
    transactions: StableId,
    lock: StableId,
}

impl Namespace {
    fn observe(root: &Path) -> Result<Self> {
        Ok(Self {
            version: VERSION,
            root: path_id(root, true)?,
            records: path_id(&root.join(RECORDS), true)?,
            transactions: path_id(&root.join(TRANSACTIONS), true)?,
            lock: path_id(&root.join(CATALOGUE_LOCK), false)?,
        })
    }
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Registration {
    version: u8,
    namespace: StableId,
    name: String,
    directory: StableId,
    lock: StableId,
    journal: StableId,
    original_file: StableId,
    candidate_file: StableId,
    intent: Intent,
}

impl Registration {
    fn valid_for(&self, catalogue: &Catalogue, name: &str) -> bool {
        self.version == VERSION
            && self.namespace == catalogue.namespace.value.root
            && self.name == name
            && transaction_name(OsStr::new(name))
            && self.intent.valid()
            && self.original_file != self.candidate_file
    }

    fn verify_anchor(&self, fixture: &Fixture) -> Reviewed<()> {
        fixture.verify_root()?;
        if path_id(&fixture.root, true)? != self.directory
            || path_id(&fixture.path(LOCK), false)? != self.lock
            || path_id(&fixture.path(JOURNAL), false)? != self.journal
        {
            return Err(Block::RegistrationMismatch);
        }
        Ok(())
    }

    fn verify(&self, fixture: &Fixture, snapshot: &Inspection) -> Reviewed<()> {
        self.verify_anchor(fixture)?;
        if snapshot.intent.as_ref() != Some(&self.intent) {
            return Err(Block::RegistrationMismatch);
        }
        // A candidate or displacement that still exists must be the registered
        // file object, not merely equivalent bytes under a new identity.
        for (name, stamp, expected) in [
            (CANDIDATE, &snapshot.candidate, &self.candidate_file),
            (
                DISPLACED_SOURCE,
                &snapshot.displaced_source,
                &self.original_file,
            ),
            (
                DISPLACED_CANDIDATE,
                &snapshot.displaced_candidate,
                &self.candidate_file,
            ),
        ] {
            if stamp.is_some() && path_id(&fixture.path(name), false)? != *expected {
                return Err(Block::RegistrationMismatch);
            }
        }
        if let Some(source) = &snapshot.source {
            let expected = if source.digest == self.intent.replacement {
                Some(&self.candidate_file)
            } else if snapshot.state() == Recovery::Prepared {
                Some(&self.original_file)
            } else {
                // A restore is a new file object; original bytes plus independently
                // verified backup can be reported but never resume a prior commit.
                None
            };
            if let Some(id) = expected
                && path_id(&fixture.path(SOURCE), false)? != *id
            {
                return Err(Block::RegistrationMismatch);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(in crate::writer_candidate) enum CatalogueCut {
    Prepared,
    Sealed,
    Transaction(Cut),
}

/// In-memory admission anchor for an unregistered, pristine fixture. The
/// transaction lock object must remain the same across open/preview/confirm.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::writer_candidate) struct Unregistered {
    pub(in crate::writer_candidate) source: Stamp,
    lock: StableId,
}

pub(in crate::writer_candidate) struct Catalogue {
    root: PathBuf,
    namespace: Stored<Namespace>,
    workspace: Workspace,
}

impl Catalogue {
    /// The parent belongs to an isolated test. Initialize only a vacant namespace;
    /// never repair an existing/malformed marker or create an implicit replacement.
    pub(in crate::writer_candidate) fn create(root: &Path, cancel: &AtomicBool) -> Reviewed<Self> {
        reject_link_ancestors(root)?;
        if !names(root, 1, cancel)?.is_empty() {
            return Err(Block::Invalid(SessionError::StorageConflict));
        }
        fs::create_dir(root.join(RECORDS))?;
        fs::create_dir(root.join(TRANSACTIONS))?;
        let lock = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(root.join(CATALOGUE_LOCK))?;
        lock.sync_all()?;
        drop(lock);
        let namespace = Namespace::observe(root)?;
        publish_record(root, NAMESPACE, &namespace)?;
        Self::open(root, cancel)
    }

    /// A fresh process can reconstruct the fixture namespace from a bounded marker.
    /// No root/lock/record is created on open.
    pub(in crate::writer_candidate) fn open(root: &Path, cancel: &AtomicBool) -> Reviewed<Self> {
        check_cancel(cancel)?;
        reject_link_ancestors(root)?;
        let root = root.canonicalize()?;
        let namespace =
            read_stored::<Namespace>(&root, NAMESPACE)?.ok_or(Block::MissingRegistration)?;
        let workspace = Workspace::attach(root.join(TRANSACTIONS))?;
        let catalogue = Self {
            root,
            namespace,
            workspace,
        };
        catalogue.verify(cancel)?;
        Ok(catalogue)
    }

    fn records(&self) -> PathBuf {
        self.root.join(RECORDS)
    }

    fn verify(&self, cancel: &AtomicBool) -> Reviewed<()> {
        check_cancel(cancel)?;
        let entries = names(&self.root, 4, cancel)?;
        let expected: Vec<OsString> = [CATALOGUE_LOCK, NAMESPACE, RECORDS, TRANSACTIONS]
            .into_iter()
            .map(OsString::from)
            .collect();
        if entries != expected
            || read_stored::<Namespace>(&self.root, NAMESPACE)?.as_ref() != Some(&self.namespace)
            || Namespace::observe(&self.root)? != self.namespace.value
        {
            return Err(Block::RegistrationMismatch);
        }
        self.workspace.verify()?;
        Ok(())
    }

    fn lock(&self, cancel: &AtomicBool) -> Reviewed<TransactionLock> {
        self.verify(cancel)?;
        let lock = open_existing_lock(&self.root.join(CATALOGUE_LOCK))?;
        if identity_of(&lock.0)? != self.namespace.value.lock {
            return Err(Block::RegistrationMismatch);
        }
        self.verify(cancel)?;
        Ok(lock)
    }

    /// Union registered records and direct transaction names, bounded before reads.
    fn entries(&self, cancel: &AtomicBool) -> Reviewed<BTreeSet<OsString>> {
        let mut entries: BTreeSet<_> = names(self.workspace.path(), MAX_TRANSACTIONS, cancel)?
            .into_iter()
            .collect();
        let record_names = names(&self.records(), MAX_TRANSACTIONS, cancel)?;
        let unexpected: Vec<_> = record_names
            .iter()
            .filter(|name| {
                name.to_str()
                    .and_then(|s| s.strip_suffix(".json"))
                    .is_none_or(|s| !transaction_name(OsStr::new(s)))
            })
            .cloned()
            .collect();
        if !unexpected.is_empty() {
            return Err(Block::UnreviewedArtifacts(unexpected));
        }
        for record in record_names {
            let name = record
                .to_str()
                .and_then(|s| s.strip_suffix(".json"))
                .ok_or(SessionError::InvalidQuery)?;
            entries.insert(OsString::from(name));
            if entries.len() > MAX_TRANSACTIONS {
                return Err(Block::Invalid(SessionError::StorageLimit));
            }
        }
        Ok(entries)
    }

    pub(in crate::writer_candidate) fn new_fixture(
        &self,
        input: impl Read,
        cancel: &AtomicBool,
    ) -> Reviewed<Fixture> {
        let _lock = self.lock(cancel)?;
        if self.entries(cancel)?.len() == MAX_TRANSACTIONS {
            return Err(Block::Invalid(SessionError::StorageLimit));
        }
        let mut fixture = Workspace::new_fixture(self.workspace.path(), input, cancel)?;
        // Durable fixture evidence survives ordinary owner/handler drop.
        let directory = fixture
            ._directory
            .take()
            .ok_or(SessionError::StorageConflict)?;
        let _retained = directory.keep();
        {
            let lock = fixture.lock()?;
            lock.0.sync_all()?;
        }
        sync_directory(&fixture.root)?;
        sync_directory(self.workspace.path())?;
        Ok(fixture)
    }

    fn record(&self, name: &str) -> Reviewed<Stored<Registration>> {
        if !transaction_name(OsStr::new(name)) {
            return Err(Block::UnknownEntry);
        }
        let stored = read_stored::<Registration>(&self.records(), &format!("{name}.json"))?
            .ok_or(Block::MissingRegistration)?;
        if !stored.value.valid_for(self, name) {
            return Err(Block::RegistrationMismatch);
        }
        Ok(stored)
    }

    /// A named direct member without any existing registration (including an
    /// invalid record) is the only destination for a new confirmation.
    fn unregistered_name<'a>(
        &self,
        fixture: &'a Fixture,
        cancel: &AtomicBool,
    ) -> Reviewed<&'a str> {
        self.verify(cancel)?;
        let entries = self.entries(cancel)?;
        fixture.verify_root()?;
        let name = fixture
            .root
            .file_name()
            .and_then(OsStr::to_str)
            .ok_or(SessionError::InvalidPath)?;
        if fixture.root.parent() != Some(self.workspace.path())
            || !entries.contains(OsStr::new(name))
            || !transaction_name(OsStr::new(name))
            || regular_file(&self.records().join(format!("{name}.json")))?.is_some()
        {
            return Err(Block::RegistrationMismatch);
        }
        Ok(name)
    }

    pub(in crate::writer_candidate) fn inspect_unregistered(
        &self,
        fixture: &Fixture,
        cancel: &AtomicBool,
    ) -> Reviewed<Unregistered> {
        let _catalogue_lock = self.lock(cancel)?;
        self.unregistered_name(fixture, cancel)?;
        let lock = existing_lock(fixture)?;
        let before = inventory(fixture, &lock, cancel)?;
        let snapshot = fixture.inspect_locked(cancel)?;
        self.unregistered_name(fixture, cancel)?;
        if inventory(fixture, &lock, cancel)? != before {
            return Err(Block::RegistrationMismatch);
        }
        if snapshot.state() != Recovery::Unprepared {
            return Err(Block::Invalid(SessionError::SourceChanged));
        }
        Ok(Unregistered {
            source: snapshot.source.ok_or(SessionError::SourceChanged)?,
            lock: identity_of(&lock.0)?,
        })
    }

    /// Keep the catalogue and existing transaction locks across preparation,
    /// exact semantic verification, registration and replacement. No staged
    /// artifact can be created by confirmation in a foreign/busy catalogue.
    pub(in crate::writer_candidate) fn commit_bytes<
        V: Fn(&mut File, &mut File, &AtomicBool) -> Result<()>,
    >(
        &self,
        fixture: &Fixture,
        opened: &Unregistered,
        bytes: &[u8],
        verify: V,
        cancel: &AtomicBool,
        mut checkpoint: impl FnMut(CatalogueCut) -> Result<()>,
    ) -> Reviewed<Inspection> {
        let _catalogue_lock = self.lock(cancel)?;
        self.unregistered_name(fixture, cancel)?;
        let lock = existing_lock(fixture)?;
        if identity_of(&lock.0)? != opened.lock {
            return Err(Block::RegistrationMismatch);
        }
        inventory(fixture, &lock, cancel)?;
        let prepared = fixture.prepare_bounded_locked(
            &opened.source,
            bytes,
            bytes.len() as u64,
            verify,
            cancel,
        )?;
        checkpoint(CatalogueCut::Prepared)?;
        self.commit_locked(prepared, &lock, cancel, checkpoint)
    }

    /// Generic transaction fault harness; session-bound confirmation instead
    /// uses commit_bytes so both locks cover preparation as well.
    fn commit<V: Fn(&mut File, &mut File, &AtomicBool) -> Result<()>>(
        &self,
        prepared: Prepared<'_, V>,
        cancel: &AtomicBool,
        checkpoint: impl FnMut(CatalogueCut) -> Result<()>,
    ) -> Reviewed<Inspection> {
        let _catalogue_lock = self.lock(cancel)?;
        self.unregistered_name(prepared.fixture, cancel)?;
        let lock = existing_lock(prepared.fixture)?;
        self.commit_locked(prepared, &lock, cancel, checkpoint)
    }

    /// Flush immutable registration before backup, reusing the transaction kernel.
    fn commit_locked<V: Fn(&mut File, &mut File, &AtomicBool) -> Result<()>>(
        &self,
        prepared: Prepared<'_, V>,
        lock: &TransactionLock,
        cancel: &AtomicBool,
        mut checkpoint: impl FnMut(CatalogueCut) -> Result<()>,
    ) -> Reviewed<Inspection> {
        let fixture = prepared.fixture;
        let name = self.unregistered_name(fixture, cancel)?;
        let before = inventory(fixture, lock, cancel)?;
        let snapshot = fixture.inspect_locked(cancel)?;
        if snapshot != prepared.snapshot || snapshot.state() != Recovery::Prepared {
            return Err(Block::Invalid(SessionError::SourceChanged));
        }
        let registration = Registration {
            version: VERSION,
            namespace: self.namespace.value.root.clone(),
            name: name.to_owned(),
            directory: path_id(&fixture.root, true)?,
            lock: identity_of(&lock.0)?,
            journal: path_id(&fixture.path(JOURNAL), false)?,
            original_file: path_id(&fixture.path(SOURCE), false)?,
            candidate_file: path_id(&fixture.path(CANDIDATE), false)?,
            intent: snapshot.intent.ok_or(SessionError::InvalidQuery)?,
        };
        publish_record(&self.records(), &format!("{name}.json"), &registration)?;
        let stored = self.record(name)?;
        if stored.value != registration || inventory(fixture, lock, cancel)? != before {
            return Err(Block::RegistrationMismatch);
        }
        checkpoint(CatalogueCut::Sealed)?;
        check_cancel(cancel)?;
        self.verify(cancel)?;
        if self.record(name)? != stored || inventory(fixture, lock, cancel)? != before {
            return Err(Block::RegistrationMismatch);
        }
        let verify_seal = |cancel: &AtomicBool| -> Reviewed<()> {
            self.verify(cancel)?;
            if self.record(name)? != stored {
                return Err(Block::RegistrationMismatch);
            }
            stored.value.verify_anchor(fixture)?;
            inventory(fixture, lock, cancel)?;
            Ok(())
        };
        let installed = prepared.commit_locked(
            cancel,
            |cut| {
                checkpoint(CatalogueCut::Transaction(cut))?;
                // The existing kernel rehashes payloads after backup. Revalidate
                // the catalogue, journal and lock as well, before replacement.
                if matches!(cut, Cut::IntentDurable | Cut::BackupDurable) {
                    verify_seal(cancel).map_err(|block| match block {
                        Block::Invalid(error) => error,
                        _ => SessionError::StorageConflict,
                    })?;
                }
                Ok(())
            },
            replace_file,
        )?;
        // After replacement, verification is not cancellable. A missing seal
        // cannot turn a mutation into reported success; preserve the backup.
        verify_seal(&AtomicBool::new(false))?;
        stored.value.verify(fixture, &installed)?;
        Ok(installed)
    }

    pub(in crate::writer_candidate) fn scan(
        &self,
        cancel: &AtomicBool,
    ) -> Reviewed<Vec<CatalogueEntry<'_>>> {
        let _lock = self.lock(cancel)?;
        let entries = self.entries(cancel)?;
        let mut remaining = MAX_HASH_BYTES;
        let mut results = Vec::with_capacity(entries.len());
        for name in &entries {
            check_cancel(cancel)?;
            let result = self.review(name, &mut remaining, cancel);
            if matches!(result, Err(Block::Invalid(SessionError::Cancelled))) {
                return Err(Block::Invalid(SessionError::Cancelled));
            }
            results.push(CatalogueEntry {
                name: name.clone(),
                result,
            });
        }
        self.verify(cancel)?;
        if self.entries(cancel)? != entries {
            return Err(Block::Invalid(SessionError::StorageConflict));
        }
        Ok(results)
    }

    fn review<'a>(
        &'a self,
        name: &OsStr,
        remaining: &mut u64,
        cancel: &AtomicBool,
    ) -> Reviewed<CatalogueReview<'a>> {
        let stored = self.record(name.to_str().ok_or(Block::UnknownEntry)?)?;
        let path = self.workspace.path().join(name);
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(Block::MissingTransaction);
            }
            Err(error) => return Err(error.into()),
            Ok(meta) if !meta.is_dir() || is_link(&meta) => {
                return Err(Block::Invalid(SessionError::InvalidPath));
            }
            Ok(_) => (),
        }
        // Reject a substituted directory before opening its transaction lock/data.
        if path_id(&path, true)? != stored.value.directory {
            return Err(Block::RegistrationMismatch);
        }
        let review = self.workspace.review(name, remaining, cancel)?;
        stored.value.verify(&review.fixture, &review.snapshot)?;
        if self.record(&stored.value.name)? != stored {
            return Err(Block::RegistrationMismatch);
        }
        Ok(CatalogueReview {
            catalogue: self,
            stored,
            review,
        })
    }
}

pub(in crate::writer_candidate) struct CatalogueEntry<'a> {
    pub(in crate::writer_candidate) name: OsString,
    pub(in crate::writer_candidate) result: Reviewed<CatalogueReview<'a>>,
}

pub(in crate::writer_candidate) struct CatalogueReview<'a> {
    catalogue: &'a Catalogue,
    stored: Stored<Registration>,
    review: Review<'a>,
}

impl CatalogueReview<'_> {
    pub(in crate::writer_candidate) fn state(&self) -> Recovery {
        self.review.state()
    }

    pub(in crate::writer_candidate) fn restore(self, cancel: &AtomicBool) -> Reviewed<Inspection> {
        let _lock = self.catalogue.lock(cancel)?;
        self.catalogue.entries(cancel)?;
        if self.catalogue.record(&self.stored.value.name)? != self.stored {
            return Err(Block::RegistrationMismatch);
        }
        self.stored
            .value
            .verify(&self.review.fixture, &self.review.snapshot)?;
        let restored = self.review.restore(cancel)?;
        self.catalogue.verify(&AtomicBool::new(false))?;
        if self.catalogue.record(&self.stored.value.name)? != self.stored {
            return Err(Block::RegistrationMismatch);
        }
        Ok(restored)
    }
}

#[cfg(test)]
mod tests;
mod worker;
