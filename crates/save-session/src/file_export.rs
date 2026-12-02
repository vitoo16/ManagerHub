//! Dialog-selected, add-only export of user-visible report/archive bytes.
//! No renderer-supplied path and no game-save writer.
use crate::{SessionError, reject_link_ancestors, validate_path_shape};
use same_file::Handle;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

pub const MAX_EXPORT_BYTES: usize = 192 * 1024 * 1024 + 256;
pub const MAX_EXPORT_CHUNK: usize = 1024 * 1024;
const LEASE: Duration = Duration::from_secs(120);

pub fn export_extension(name: &str) -> Result<&'static str, SessionError> {
    if name.is_empty()
        || name.len() > 240
        || name.ends_with([' ', '.'])
        || name
            .chars()
            .any(|c| c.is_control() || "<>:\\/\"|?*".contains(c))
    {
        return Err(SessionError::InvalidPath);
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if stem.is_empty()
        || matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|tail| {
                matches!(
                    tail,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
    {
        return Err(SessionError::InvalidPath);
    }
    match Path::new(name).extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("csv") => Ok("csv"),
        Some(ext) if ext.eq_ignore_ascii_case("json") => Ok("json"),
        _ => Err(SessionError::InvalidPath),
    }
}

fn vacant(path: &Path) -> Result<(), SessionError> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Ok(_) => Err(SessionError::StorageConflict),
        Err(error) => Err(error.into()),
    }
}

fn destination(path: &Path, extension: &str, private_root: &Path) -> Result<PathBuf, SessionError> {
    validate_path_shape(path, extension)?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(SessionError::InvalidPath)?;
    if export_extension(name)? != extension {
        return Err(SessionError::InvalidPath);
    }
    let parent = path.parent().ok_or(SessionError::InvalidPath)?;
    reject_link_ancestors(parent)?;
    let parent = fs::canonicalize(parent)?;
    if !parent.is_dir() {
        return Err(SessionError::InvalidPath);
    }
    match fs::canonicalize(private_root) {
        Ok(root) if parent.starts_with(&root) => return Err(SessionError::InvalidPath),
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let path = parent.join(name);
    vacant(&path)?;
    Ok(path)
}

struct Transfer {
    id: String,
    target: PathBuf,
    parent: Handle,
    staged: NamedTempFile,
    expected: usize,
    written: usize,
    digest: Sha256,
    touched: Instant,
}

impl Transfer {
    fn append(&mut self, bytes: &[u8]) -> Result<usize, SessionError> {
        if bytes.is_empty()
            || bytes.len() > MAX_EXPORT_CHUNK
            || bytes.len() > self.expected - self.written
        {
            return Err(SessionError::StorageLimit);
        }
        self.staged.write_all(bytes)?;
        self.digest.update(bytes);
        self.written += bytes.len();
        self.touched = Instant::now();
        Ok(self.written)
    }

    fn finish(mut self) -> Result<usize, SessionError> {
        if self.written != self.expected {
            return Err(SessionError::InvalidQuery);
        }
        let parent = self.target.parent().ok_or(SessionError::InvalidPath)?;
        self.staged.as_file().sync_all()?;
        self.staged.as_file_mut().rewind()?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        let mut length = 0;
        loop {
            let read = self.staged.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            length += read;
            if length > self.expected {
                return Err(SessionError::StorageConflict);
            }
            hasher.update(&buffer[..read]);
        }
        if length != self.expected || hasher.finalize() != self.digest.finalize() {
            return Err(SessionError::StorageConflict);
        }
        // Check the directory and temp file again after the potentially long transfer.
        reject_link_ancestors(parent)?;
        if Handle::from_path(parent)? != self.parent
            || crate::is_link(&fs::symlink_metadata(self.staged.path())?)
            || Handle::from_path(self.staged.path())?
                != Handle::from_file(self.staged.as_file().try_clone()?)?
        {
            return Err(SessionError::StorageConflict);
        }
        vacant(&self.target)?;
        let published = self
            .staged
            .persist_noclobber(&self.target)
            .map_err(|error| {
                if error.error.kind() == io::ErrorKind::AlreadyExists {
                    SessionError::StorageConflict
                } else {
                    SessionError::Io
                }
            })?;
        if crate::is_link(&fs::symlink_metadata(&self.target)?)
            || published.metadata()?.len() != self.expected as u64
            || Handle::from_file(published)? != Handle::from_path(&self.target)?
        {
            return Err(SessionError::StorageConflict);
        }
        #[cfg(unix)]
        fs::File::open(parent)?.sync_all()?;
        Ok(self.written)
    }
}

/// Owns at most one expiring staged export per host. Dropping it discards an
/// unpublished temp file, never a user's selected destination.
#[derive(Default)]
pub struct ExportSlot {
    next_id: u64,
    active: Option<Transfer>,
}

impl ExportSlot {
    fn expire(&mut self) {
        if self
            .active
            .as_ref()
            .is_some_and(|job| job.touched.elapsed() >= LEASE)
        {
            self.active = None;
        }
    }

    pub fn ready(&mut self, expected: usize) -> Result<(), SessionError> {
        self.expire();
        if self.active.is_some() {
            return Err(SessionError::Busy);
        }
        if expected == 0 || expected > MAX_EXPORT_BYTES {
            return Err(SessionError::StorageLimit);
        }
        Ok(())
    }

    /// The host supplies the path obtained from its native save dialog.
    pub fn begin(
        &mut self,
        path: &Path,
        extension: &str,
        expected: usize,
        private_root: &Path,
    ) -> Result<String, SessionError> {
        self.ready(expected)?;
        let target = destination(path, extension, private_root)?;
        let parent = target.parent().ok_or(SessionError::InvalidPath)?;
        let parent_handle = Handle::from_path(parent)?;
        let staged = tempfile::Builder::new()
            .prefix(".managerhub-export-")
            .tempfile_in(parent)?;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(SessionError::IdExhausted)?;
        let id = self.next_id.to_string();
        self.active = Some(Transfer {
            id: id.clone(),
            target,
            parent: parent_handle,
            staged,
            expected,
            written: 0,
            digest: Sha256::new(),
            touched: Instant::now(),
        });
        Ok(id)
    }

    fn current(&mut self, id: &str) -> Result<&mut Transfer, SessionError> {
        self.expire();
        self.active
            .as_mut()
            .filter(|job| job.id == id)
            .ok_or(SessionError::StaleSelection)
    }

    pub fn append(&mut self, id: &str, bytes: &[u8]) -> Result<usize, SessionError> {
        let result = self.current(id)?.append(bytes);
        if result.is_err() {
            self.active = None;
        }
        result
    }

    pub fn finish(&mut self, id: &str) -> Result<usize, SessionError> {
        self.current(id)?;
        self.active
            .take()
            .ok_or(SessionError::StaleSelection)?
            .finish()
    }

    pub fn abort(&mut self, id: &str) {
        if self.current(id).is_ok() {
            self.active = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn add_only_export_checks_size_identity_and_order() {
        let root = tempfile::tempdir().unwrap();
        let private = root.path().join("private");
        fs::create_dir(&private).unwrap();
        let target = root.path().join("actual.json");
        let mut slot = ExportSlot::default();
        let data = "cầu thủ ⚽".as_bytes();
        let id = slot.begin(&target, "json", data.len(), &private).unwrap();
        assert_eq!(slot.ready(1), Err(SessionError::Busy));
        assert_eq!(
            slot.append("other", data),
            Err(SessionError::StaleSelection)
        );
        assert_eq!(slot.append(&id, &data[..2]).unwrap(), 2);
        assert!(!target.exists());
        assert_eq!(slot.append(&id, &data[2..]).unwrap(), data.len());
        assert_eq!(slot.finish(&id).unwrap(), data.len());
        assert_eq!(fs::read(&target).unwrap(), data);
        assert_eq!(
            slot.begin(&target, "json", 1, &private),
            Err(SessionError::StorageConflict)
        );
        assert_eq!(
            slot.begin(&private.join("new.json"), "json", 1, &private),
            Err(SessionError::InvalidPath)
        );
        assert_eq!(
            slot.begin(&root.path().join("original.fm"), "json", 1, &private),
            Err(SessionError::InvalidPath)
        );
        assert_eq!(
            slot.ready(MAX_EXPORT_BYTES + 1),
            Err(SessionError::StorageLimit)
        );
    }

    #[test]
    fn cancellation_partial_and_external_collision_do_not_publish() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("report.csv");
        let private = root.path().join("private");
        let mut slot = ExportSlot::default();
        let id = slot.begin(&target, "csv", 3, &private).unwrap();
        slot.append(&id, b"x").unwrap();
        assert_eq!(slot.finish(&id), Err(SessionError::InvalidQuery));
        assert!(!target.exists());
        let id = slot.begin(&target, "csv", 3, &private).unwrap();
        slot.abort(&id);
        assert_eq!(slot.append(&id, b"xyz"), Err(SessionError::StaleSelection));
        let id = slot.begin(&target, "csv", 3, &private).unwrap();
        assert_eq!(
            slot.append(&id, b"oversize"),
            Err(SessionError::StorageLimit)
        );
        let id = slot.begin(&target, "csv", 3, &private).unwrap();
        slot.append(&id, b"xyz").unwrap();
        fs::write(&target, b"external").unwrap();
        assert_eq!(slot.finish(&id), Err(SessionError::StorageConflict));
        assert_eq!(fs::read(&target).unwrap(), b"external");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    fn bounded_multichunk_export_and_expired_lease() {
        let root = tempfile::tempdir().unwrap();
        let private = root.path().join("private");
        let target = root.path().join("large.json");
        let mut slot = ExportSlot::default();
        let id = slot.begin(&target, "json", 1, &private).unwrap();
        slot.active.as_mut().unwrap().touched = Instant::now() - LEASE;
        assert_eq!(slot.append(&id, b"x"), Err(SessionError::StaleSelection));
        assert!(!target.exists());
        // Exercise the largest allowed staged transfer with a fixed-size input buffer.
        let id = slot
            .begin(&target, "json", MAX_EXPORT_BYTES, &private)
            .unwrap();
        let block = vec![b'x'; MAX_EXPORT_CHUNK];
        let mut remaining = MAX_EXPORT_BYTES;
        while remaining > 0 {
            let length = remaining.min(block.len());
            remaining -= length;
            assert_eq!(
                slot.append(&id, &block[..length]).unwrap(),
                MAX_EXPORT_BYTES - remaining
            );
            assert!(!target.exists());
        }
        assert_eq!(slot.finish(&id).unwrap(), MAX_EXPORT_BYTES);
        assert_eq!(
            fs::metadata(&target).unwrap().len(),
            MAX_EXPORT_BYTES as u64
        );
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    fn filename_is_not_a_path_or_device() {
        for name in [
            "../test.json",
            "x.fm",
            "a.json:save",
            "nul.json",
            "COM1.csv",
            "AUX.txt.json",
            "x.json ",
            "pretty.json.",
            "a/b.csv",
        ] {
            assert_eq!(
                export_extension(name),
                Err(SessionError::InvalidPath),
                "{name}"
            );
        }
        assert_eq!(export_extension("Báo cáo.CSV"), Ok("csv"));
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlinked_parent_and_existing_link() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let private = root.path().join("private");
        let folder = root.path().join("actual");
        fs::create_dir(&folder).unwrap();
        let link = root.path().join("alias");
        symlink(&folder, &link).unwrap();
        let mut slot = ExportSlot::default();
        assert_eq!(
            slot.begin(&link.join("data.json"), "json", 1, &private),
            Err(SessionError::InvalidPath)
        );
        let target = folder.join("data.json");
        symlink(folder.join("missing"), &target).unwrap();
        assert_eq!(
            slot.begin(&target, "json", 1, &private),
            Err(SessionError::StorageConflict)
        );
    }
}
