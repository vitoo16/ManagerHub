//! App-global appearance preferences, independent of a selected save.
//! The host supplies a fixed private directory; the renderer supplies typed values only.
use crate::{
    SessionError,
    artifacts::{lock_catalogue, persist_record, read_record},
};
use serde::{Deserialize, Serialize};
use std::path::Path;

const FILE: &str = "preferences.json";
const LOCK: &str = "preferences.lock";
const MAX_BYTES: usize = 1024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Schema {
    #[serde(rename = "managerhub.preferences.v1")]
    V1,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Glass {
    On,
    Off,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    En,
    Vi,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub schema: Schema,
    pub theme: Theme,
    pub glass: Glass,
    pub locale: Locale,
}

pub fn read(root: &Path) -> Result<Option<Preferences>, SessionError> {
    read_record(root, &root.join(FILE), MAX_BYTES)?
        .map(|raw| serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery))
        .transpose()
}

/// Compare against the last observed value, including absence, under the shared
/// cross-process lock. Invalid records are not overwritten.
pub fn write(
    root: &Path,
    expected: Option<Preferences>,
    preferences: Preferences,
) -> Result<Preferences, SessionError> {
    let _lock = lock_catalogue(root, LOCK)?;
    if read(root)? != expected {
        return Err(SessionError::StorageConflict);
    }
    if expected == Some(preferences) {
        return Ok(preferences);
    }
    let raw = serde_json::to_string(&preferences).map_err(|_| SessionError::InvalidQuery)?;
    persist_record(root, &root.join(FILE), &raw, expected.is_none())?;
    Ok(preferences)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    const DEFAULT: Preferences = Preferences {
        schema: Schema::V1,
        theme: Theme::Dark,
        glass: Glass::On,
        locale: Locale::En,
    };
    const CHANGED: Preferences = Preferences {
        schema: Schema::V1,
        theme: Theme::Light,
        glass: Glass::Off,
        locale: Locale::Vi,
    };

    #[test]
    fn preferences_roundtrip_conflict_and_isolation() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("settings-v1");
        let sibling = dir.path().join("artifacts-v1");
        fs::create_dir(&sibling).unwrap();
        fs::write(sibling.join("unchanged.json"), b"artifacts").unwrap();
        assert_eq!(read(&root).unwrap(), None);
        assert!(!root.exists());
        assert_eq!(write(&root, None, DEFAULT).unwrap(), DEFAULT);
        assert_eq!(read(&root).unwrap(), Some(DEFAULT));
        assert_eq!(
            write(&root, None, CHANGED),
            Err(SessionError::StorageConflict)
        );
        assert_eq!(write(&root, Some(DEFAULT), CHANGED).unwrap(), CHANGED);
        assert_eq!(read(&root).unwrap(), Some(CHANGED));
        assert_eq!(
            write(&root, Some(DEFAULT), DEFAULT),
            Err(SessionError::StorageConflict)
        );
        assert_eq!(write(&root, Some(CHANGED), CHANGED).unwrap(), CHANGED);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        let lock = lock_catalogue(&root, LOCK).unwrap();
        assert_eq!(
            write(&root, Some(CHANGED), DEFAULT),
            Err(SessionError::StorageConflict)
        );
        drop(lock);
        assert_eq!(read(&root).unwrap(), Some(CHANGED));
        assert_eq!(
            fs::read(sibling.join("unchanged.json")).unwrap(),
            b"artifacts"
        );
    }

    #[test]
    fn malformed_preferences_are_never_replaced() {
        let dir = tempdir().unwrap();
        let path = dir.path().join(FILE);
        for raw in [
            r#"{}"#.to_owned(),
            r#"{"schema":"managerhub.preferences.v2","theme":"dark","glass":"on","locale":"en"}"#.to_owned(),
            r#"{"schema":"managerhub.preferences.v1","theme":"blue","glass":"on","locale":"en"}"#.to_owned(),
            r#"{"schema":"managerhub.preferences.v1","theme":"dark","glass":"on","locale":"fr"}"#.to_owned(),
            r#"{"schema":"managerhub.preferences.v1","theme":"dark","glass":"on","locale":"en","path":"other"}"#.to_owned(),
            r#"{"schema":"managerhub.preferences.v1","theme":"dark","glass":"on","locale":"en","locale":"vi"}"#.to_owned(),
            "x".repeat(MAX_BYTES + 1),
            String::new(),
        ] {
            fs::write(&path, &raw).unwrap();
            assert_eq!(read(dir.path()), Err(SessionError::InvalidQuery));
            assert_eq!(write(dir.path(), None, DEFAULT), Err(SessionError::InvalidQuery));
            assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_linked_record_and_root() {
        use std::os::unix::fs::symlink;
        let dir = tempdir().unwrap();
        let other = dir.path().join("other.json");
        fs::write(&other, b"keep").unwrap();
        symlink(&other, dir.path().join(FILE)).unwrap();
        assert_eq!(read(dir.path()), Err(SessionError::InvalidPath));
        assert_eq!(
            write(dir.path(), None, DEFAULT),
            Err(SessionError::InvalidPath)
        );
        let root = dir.path().join("linked");
        symlink(dir.path(), &root).unwrap();
        assert_eq!(read(&root), Err(SessionError::InvalidPath));
        assert_eq!(write(&root, None, DEFAULT), Err(SessionError::InvalidPath));
        assert_eq!(fs::read(&other).unwrap(), b"keep");
    }
}

/// The effective native appearance when the private record does not yet exist.
pub const DEFAULT: Preferences = Preferences {
    schema: Schema::V1,
    theme: Theme::Dark,
    glass: Glass::On,
    locale: Locale::En,
};

pub mod backup;
