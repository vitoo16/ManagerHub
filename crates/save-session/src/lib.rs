use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{Read, Seek, SeekFrom},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use managerhub_fm_save::{Archive, DecodeError, MAX_SAVE_BYTES, SaveSummary, parse_summary};
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionError {
    Busy,
    Cancelled,
    InvalidPath,
    SourceChanged,
    StaleSelection,
    IdExhausted,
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
        Self::Decode(error)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSummary {
    pub path: String,
    pub file_name: String,
    pub size: u64,
    pub sha256: String,
    pub compressed: bool,
    pub member_count: usize,
    pub summary: Option<SaveSummary>,
    write_capability: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    pub id: String,
    pub source: SourceSummary,
}

#[derive(Default)]
pub struct SelectionSession {
    next_id: u64,
    selected: Option<Selection>,
}

impl SelectionSession {
    pub fn selected(&self) -> Option<&Selection> {
        self.selected.as_ref()
    }

    pub fn select(&mut self, source: SourceSummary) -> Result<&Selection, SessionError> {
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(SessionError::IdExhausted)?;
        Ok(self.selected.insert(Selection {
            id: self.next_id.to_string(),
            source,
        }))
    }

    pub fn close(&mut self, id: &str) -> Result<(), SessionError> {
        if self
            .selected
            .as_ref()
            .is_none_or(|selection| selection.id != id)
        {
            return Err(SessionError::StaleSelection);
        }
        self.selected = None;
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
fn validate_path(path: &Path) -> Result<PathBuf, SessionError> {
    if !path.is_absolute()
        || !path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("fm"))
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
    for ancestor in path.ancestors().filter(|path| !path.as_os_str().is_empty()) {
        if is_link(&fs::symlink_metadata(ancestor)?) {
            return Err(SessionError::InvalidPath);
        }
    }
    let canonical = fs::canonicalize(path)?;
    if !fs::metadata(&canonical)?.is_file() {
        return Err(SessionError::InvalidPath);
    }
    Ok(canonical)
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

/// The selection is a bounded read-only inspection. It is not yet a decoded game session.
pub fn inspect_selected_path(
    path: &Path,
    cancel: &AtomicBool,
) -> Result<SourceSummary, SessionError> {
    check_cancel(cancel)?;
    let canonical = validate_path(path)?;
    let mut file = open_readonly(&canonical)?;
    let initial = file.metadata()?;
    let size = initial.len();
    if size == 0 || size > MAX_SAVE_BYTES {
        return Err(DecodeError::SizeLimitExceeded.into());
    }
    let sha256 = fingerprint(&mut file, size, cancel)?;
    let archive = Archive::read(&mut file, size)?;
    check_cancel(cancel)?;
    let summary = archive
        .read_member(&mut file, "save_game_summary.dat", 1024 * 1024)?
        .map(|bytes| parse_summary(&bytes))
        .transpose()?;
    let final_metadata = file.metadata()?;
    let opened_identity = same_file::Handle::from_file(file.try_clone()?)?;
    let current_identity = same_file::Handle::from_path(&canonical)?;
    if opened_identity != current_identity
        || final_metadata.len() != size
        || final_metadata.modified()? != initial.modified()?
        || validate_path(path)? != canonical
    {
        return Err(SessionError::SourceChanged);
    }
    check_cancel(cancel)?;
    Ok(SourceSummary {
        path: path.to_str().ok_or(SessionError::InvalidPath)?.to_owned(),
        file_name: path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(SessionError::InvalidPath)?
            .to_owned(),
        size,
        sha256,
        compressed: archive.compressed(),
        member_count: archive.members().len(),
        summary,
        write_capability: false,
    })
}
