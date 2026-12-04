//! Read-only discovery of retained recovery evidence in the native app namespace.
//! No entry is interpreted as a valid transaction or authority to restore.
use crate::is_link;
use same_file::Handle;
use serde::Serialize;
use std::{
    ffi::OsString,
    fs::{self, Metadata},
    io,
    path::{Component, Path},
    sync::{Arc, Mutex},
    time::SystemTime,
};

const ROOT_NAME: &str = "save-recovery-v1";
pub const MAX_RECOVERY_ENTRIES: usize = 32;
const MAX_ANCESTORS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockReason {
    InvalidNamespace,
    UnsupportedEntry,
    EntryLimit,
    Changed,
    Unavailable,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RecoveryStatus {
    NotChecked,
    Scanning,
    NotInitialized,
    Empty,
    AttentionRequired { entries: usize },
    Blocked { reason: BlockReason },
}

impl From<io::Error> for BlockReason {
    fn from(_: io::Error) -> Self {
        Self::Unavailable
    }
}

/// A native-only single-flight observation, independent of the selected save.
/// Dropping an unfinished job publishes an explicit failure, not an old result.
pub struct RecoveryInventory(Mutex<RecoveryStatus>);

impl Default for RecoveryInventory {
    fn default() -> Self {
        Self(Mutex::new(RecoveryStatus::NotChecked))
    }
}

impl RecoveryInventory {
    pub fn status(&self) -> RecoveryStatus {
        self.0.lock().map_or(
            RecoveryStatus::Blocked {
                reason: BlockReason::Unavailable,
            },
            |status| *status,
        )
    }

    pub fn begin(self: &Arc<Self>) -> Option<InventoryJob> {
        let mut status = self.0.lock().ok()?;
        if *status == RecoveryStatus::Scanning {
            return None;
        }
        *status = RecoveryStatus::Scanning;
        Some(InventoryJob {
            inventory: self.clone(),
            finished: false,
        })
    }
}

pub struct InventoryJob {
    inventory: Arc<RecoveryInventory>,
    finished: bool,
}

impl InventoryJob {
    /// The caller supplies the *native-resolved* app local data directory;
    /// the renderer has no parameter for either this path or the reserved child.
    pub fn observe(mut self, app_data: Option<&Path>) -> RecoveryStatus {
        let result = app_data
            .ok_or(BlockReason::Unavailable)
            .and_then(inspect)
            .unwrap_or_else(|reason| RecoveryStatus::Blocked { reason });
        if let Ok(mut status) = self.inventory.0.lock() {
            *status = result;
            // Set while the lock is held, so Drop cannot overwrite a newer job.
            self.finished = true;
            result
        } else {
            RecoveryStatus::Blocked {
                reason: BlockReason::Unavailable,
            }
        }
    }
}

impl Drop for InventoryJob {
    fn drop(&mut self) {
        if !self.finished
            && let Ok(mut status) = self.inventory.0.lock()
        {
            *status = RecoveryStatus::Blocked {
                reason: BlockReason::Interrupted,
            };
        }
    }
}

fn safe_directory(path: &Path) -> Result<bool, BlockReason> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(BlockReason::InvalidNamespace);
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        if !matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
            || path.components().any(|c| matches!(c, Component::Normal(name) if name.to_str().is_none_or(|s| s.contains(':'))))
        {
            return Err(BlockReason::InvalidNamespace);
        }
    }
    // Walk existing ancestors from the filesystem root, never descend through
    // an observed symlink/reparse point, and never create missing directories.
    let ancestors: Vec<_> = path
        .ancestors()
        .filter(|p| p.has_root())
        .take(MAX_ANCESTORS + 1)
        .collect();
    if ancestors.len() > MAX_ANCESTORS {
        return Err(BlockReason::InvalidNamespace);
    }
    for ancestor in ancestors.into_iter().rev() {
        match fs::symlink_metadata(ancestor) {
            Ok(meta) if meta.is_dir() && !is_link(&meta) => {}
            Ok(_) => return Err(BlockReason::InvalidNamespace),
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(err) => return Err(err.into()),
        }
    }
    Ok(true)
}

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    name: OsString,
    directory: bool,
    len: u64,
    modified: SystemTime,
}

impl Entry {
    fn new(name: OsString, meta: Metadata) -> Result<Self, BlockReason> {
        if is_link(&meta) || !(meta.is_dir() || meta.is_file()) {
            return Err(BlockReason::UnsupportedEntry);
        }
        Ok(Self {
            name,
            directory: meta.is_dir(),
            len: meta.len(),
            modified: meta.modified()?,
        })
    }
}

fn snapshot(root: &Path) -> Result<Vec<Entry>, BlockReason> {
    if !safe_directory(root)? {
        return Err(BlockReason::Changed);
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(root)? {
        if entries.len() == MAX_RECOVERY_ENTRIES {
            return Err(BlockReason::EntryLimit);
        }
        let entry = entry?;
        let metadata = fs::symlink_metadata(entry.path())?;
        entries.push(Entry::new(entry.file_name(), metadata)?);
    }
    entries.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

fn directory_identity(root: &Path) -> Result<Handle, BlockReason> {
    #[cfg(windows)]
    let file = {
        use std::os::windows::fs::OpenOptionsExt;
        // Open directories without following a final reparse point. This is
        // still a best-effort observation, not an adversarial ACL/path proof.
        fs::OpenOptions::new()
            .read(true)
            .custom_flags(0x0200_0000 | 0x0020_0000)
            .open(root)?
    };
    #[cfg(not(windows))]
    let file = fs::File::open(root)?;
    let meta = file.metadata()?;
    if is_link(&meta) || !meta.is_dir() {
        return Err(BlockReason::InvalidNamespace);
    }
    Ok(Handle::from_file(file)?)
}

fn confirm_observation(
    root: &Path,
    identity: &Handle,
    first: &[Entry],
) -> Result<RecoveryStatus, BlockReason> {
    let second = snapshot(root)?;
    if !safe_directory(root)? || *identity != directory_identity(root)? || first != second {
        return Err(BlockReason::Changed);
    }
    Ok(if first.is_empty() {
        RecoveryStatus::Empty
    } else {
        RecoveryStatus::AttentionRequired {
            entries: first.len(),
        }
    })
}

fn inspect(app_data: &Path) -> Result<RecoveryStatus, BlockReason> {
    let root = app_data.join(ROOT_NAME);
    if !safe_directory(&root)? {
        // Missing inventory is not evidence that the selected career is safe.
        return Ok(RecoveryStatus::NotInitialized);
    }
    let identity = directory_identity(&root)?;
    let first = snapshot(&root)?;
    confirm_observation(&root, &identity, &first)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observe(path: &Path) -> RecoveryStatus {
        Arc::new(RecoveryInventory::default())
            .begin()
            .unwrap()
            .observe(Some(path))
    }

    #[test]
    fn missing_namespace_is_not_created() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("missing");
        assert_eq!(observe(&path), RecoveryStatus::NotInitialized);
        assert!(!path.exists());
        assert_eq!(observe(temp.path()), RecoveryStatus::NotInitialized);
        assert!(!temp.path().join(ROOT_NAME).exists());
    }

    #[test]
    fn empty_and_retained_evidence_are_distinct_without_reading_payloads() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join(ROOT_NAME);
        fs::create_dir(&root).unwrap();
        assert_eq!(observe(temp.path()), RecoveryStatus::Empty);
        let file = root.join("unknown-fixture-marker");
        fs::write(&file, b"not a production record").unwrap();
        let nested = root.join("unknown-directory");
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("private.fm"), b"must not inspect").unwrap();
        assert_eq!(
            observe(temp.path()),
            RecoveryStatus::AttentionRequired { entries: 2 }
        );
        assert_eq!(fs::read(file).unwrap(), b"not a production record");
        assert_eq!(
            fs::read(nested.join("private.fm")).unwrap(),
            b"must not inspect"
        );
    }

    #[test]
    fn limit_is_fail_closed_and_never_removes_entries() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join(ROOT_NAME);
        fs::create_dir(&root).unwrap();
        for i in 0..MAX_RECOVERY_ENTRIES {
            fs::write(root.join(i.to_string()), []).unwrap();
        }
        assert_eq!(
            observe(temp.path()),
            RecoveryStatus::AttentionRequired {
                entries: MAX_RECOVERY_ENTRIES
            }
        );
        fs::write(root.join("extra"), []).unwrap();
        assert_eq!(
            observe(temp.path()),
            RecoveryStatus::Blocked {
                reason: BlockReason::EntryLimit
            }
        );
        assert_eq!(
            fs::read_dir(root).unwrap().count(),
            MAX_RECOVERY_ENTRIES + 1
        );
    }

    #[test]
    fn invalid_namespace_and_root_file_are_blocked() {
        assert_eq!(
            observe(Path::new("relative")),
            RecoveryStatus::Blocked {
                reason: BlockReason::InvalidNamespace
            }
        );
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join(ROOT_NAME), b"retained").unwrap();
        assert_eq!(
            observe(temp.path()),
            RecoveryStatus::Blocked {
                reason: BlockReason::InvalidNamespace
            }
        );
        assert_eq!(fs::read(temp.path().join(ROOT_NAME)).unwrap(), b"retained");
        assert_eq!(
            observe(&temp.path().join("..")),
            RecoveryStatus::Blocked {
                reason: BlockReason::InvalidNamespace
            }
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_in_ancestors_root_and_entries_are_blocked() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let alias = temp.path().join("alias");
        let root = temp.path().join(ROOT_NAME);
        symlink(outside.path(), &alias).unwrap();
        assert_eq!(
            observe(&alias),
            RecoveryStatus::Blocked {
                reason: BlockReason::InvalidNamespace
            }
        );
        symlink(outside.path(), &root).unwrap();
        assert_eq!(
            observe(temp.path()),
            RecoveryStatus::Blocked {
                reason: BlockReason::InvalidNamespace
            }
        );
        fs::remove_file(&root).unwrap();
        fs::create_dir(&root).unwrap();
        symlink(outside.path(), root.join("unknown")).unwrap();
        assert_eq!(
            observe(temp.path()),
            RecoveryStatus::Blocked {
                reason: BlockReason::UnsupportedEntry
            }
        );
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }

    #[test]
    fn changed_inventory_and_replaced_root_are_not_reported_as_stable() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join(ROOT_NAME);
        fs::create_dir(&root).unwrap();
        let identity = directory_identity(&root).unwrap();
        let first = snapshot(&root).unwrap();
        fs::write(root.join("new-evidence"), b"retained").unwrap();
        assert_eq!(
            confirm_observation(&root, &identity, &first),
            Err(BlockReason::Changed)
        );
        let first = snapshot(&root).unwrap();
        fs::write(root.join("new-evidence"), b"retained and changed").unwrap();
        assert_eq!(
            confirm_observation(&root, &identity, &first),
            Err(BlockReason::Changed)
        );
        fs::remove_file(root.join("new-evidence")).unwrap();
        let first = snapshot(&root).unwrap();
        fs::rename(&root, temp.path().join("old-root")).unwrap();
        fs::create_dir(&root).unwrap();
        assert_eq!(
            confirm_observation(&root, &identity, &first),
            Err(BlockReason::Changed)
        );
    }

    #[cfg(unix)]
    #[test]
    fn special_entries_are_blocked_without_opening_them() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join(ROOT_NAME);
        fs::create_dir(&root).unwrap();
        rustix::fs::mkfifoat(
            rustix::fs::CWD,
            root.join("unknown"),
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        )
        .unwrap();
        assert_eq!(
            observe(temp.path()),
            RecoveryStatus::Blocked {
                reason: BlockReason::UnsupportedEntry
            }
        );
    }

    #[test]
    fn refresh_is_single_flight_and_abandoned_job_invalidates_old_result() {
        let temp = tempfile::tempdir().unwrap();
        let monitor = Arc::new(RecoveryInventory::default());
        assert_eq!(monitor.status(), RecoveryStatus::NotChecked);
        let job = monitor.begin().unwrap();
        assert_eq!(monitor.status(), RecoveryStatus::Scanning);
        let other = monitor.clone();
        assert!(
            std::thread::spawn(move || other.begin().is_none())
                .join()
                .unwrap()
        );
        assert_eq!(
            job.observe(Some(temp.path())),
            RecoveryStatus::NotInitialized
        );
        let job = monitor.begin().unwrap();
        assert_eq!(monitor.status(), RecoveryStatus::Scanning);
        drop(job);
        assert_eq!(
            monitor.status(),
            RecoveryStatus::Blocked {
                reason: BlockReason::Interrupted
            }
        );
        assert_eq!(
            monitor.begin().unwrap().observe(None),
            RecoveryStatus::Blocked {
                reason: BlockReason::Unavailable
            }
        );
    }

    #[test]
    fn ipc_serialization_is_bounded_and_has_no_path_or_authority() {
        assert_eq!(
            serde_json::to_value(RecoveryStatus::AttentionRequired { entries: 2 }).unwrap(),
            serde_json::json!({"state":"attention_required","entries":2})
        );
        assert_eq!(
            serde_json::to_value(RecoveryStatus::Blocked {
                reason: BlockReason::Changed
            })
            .unwrap(),
            serde_json::json!({"state":"blocked","reason":"changed"})
        );
    }
}
