//! Browser/Tauri-compatible, app-global appearance backup. No save context.
use super::{DEFAULT, Preferences, read, write};
use crate::SessionError;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const SCHEMA: &str = "managerhub.appearance-backup.v1";
const MAX_BYTES: usize = 1024;

#[derive(Serialize)]
struct Archive {
    schema: &'static str,
    preferences: Preferences,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EncodedArchive<'a> {
    schema: &'a str,
    #[serde(borrow)]
    preferences: &'a RawValue,
    sha256: &'a str,
}

fn digest(raw: &str) -> String {
    format!("{:x}", Sha256::digest(raw.as_bytes()))
}

fn decode(raw: &str) -> Result<Preferences, SessionError> {
    // TextDecoder in the web reader strips a leading UTF-8 BOM.
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    // All allowed scalar values are fixed ASCII literals or a hex digest.
    // Match the web reader's compact JSON.stringify requirement without
    // imposing a key order: the digest binds the original nested key order.
    if raw
        .bytes()
        .any(|byte| byte.is_ascii_whitespace() || byte == b'\\')
    {
        return Err(SessionError::InvalidQuery);
    }
    let archive: EncodedArchive<'_> =
        serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?;
    if archive.schema != SCHEMA || archive.sha256 != digest(archive.preferences.get()) {
        return Err(SessionError::InvalidQuery);
    }
    serde_json::from_str(archive.preferences.get()).map_err(|_| SessionError::InvalidQuery)
}

pub fn export(root: &Path, expected: Option<Preferences>) -> Result<String, SessionError> {
    if read(root)? != expected {
        return Err(SessionError::StorageConflict);
    }
    let preferences = expected.unwrap_or(DEFAULT);
    let inner = serde_json::to_string(&preferences).map_err(|_| SessionError::InvalidQuery)?;
    let raw = serde_json::to_string(&Archive {
        schema: SCHEMA,
        preferences,
        sha256: digest(&inner),
    })
    .map_err(|_| SessionError::InvalidQuery)?;
    if raw.len() > MAX_BYTES {
        return Err(SessionError::StorageLimit);
    }
    Ok(raw)
}

/// Private fields prevent callers from substituting an unreviewed value.
/// The selected file is read exactly once; confirmation uses this frozen copy.
#[derive(Debug)]
pub struct ReviewedAppearance {
    root: PathBuf,
    expected: Option<Preferences>,
    incoming: Preferences,
}

impl ReviewedAppearance {
    pub fn current(&self) -> Preferences {
        self.expected.unwrap_or(DEFAULT)
    }

    pub fn incoming(&self) -> Preferences {
        self.incoming
    }
}

pub fn review(
    root: &Path,
    expected: Option<Preferences>,
    path: &Path,
) -> Result<ReviewedAppearance, SessionError> {
    if read(root)? != expected {
        return Err(SessionError::StorageConflict);
    }
    let raw = crate::read_bounded_json_path(path, MAX_BYTES)?;
    let incoming = decode(&raw)?;
    Ok(ReviewedAppearance {
        root: root.to_owned(),
        expected,
        incoming,
    })
}

pub fn confirm(root: &Path, reviewed: ReviewedAppearance) -> Result<Preferences, SessionError> {
    if root != reviewed.root {
        return Err(SessionError::StorageConflict);
    }
    write(root, reviewed.expected, reviewed.incoming)
}
