use managerhub_save_session::{
    SessionError,
    preferences::{DEFAULT, Glass, Locale, Preferences, Theme, backup, read, write},
};
use sha2::{Digest, Sha256};
use std::fs;

const CHANGED: Preferences = Preferences {
    theme: Theme::Light,
    locale: Locale::Vi,
    glass: Glass::Off,
    ..DEFAULT
};

#[test]
fn appearance_backup_is_read_only_until_confirm_and_frozen() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("settings");
    let incoming_root = dir.path().join("incoming");
    write(&incoming_root, None, CHANGED).unwrap();
    let path = dir.path().join("backup.json");
    fs::write(
        &path,
        backup::export(&incoming_root, Some(CHANGED)).unwrap(),
    )
    .unwrap();
    let reviewed = backup::review(&root, None, &path).unwrap();
    assert_eq!(reviewed.current(), DEFAULT);
    assert_eq!(reviewed.incoming(), CHANGED);
    assert!(!root.exists());
    fs::write(&path, b"replaced").unwrap();
    assert_eq!(backup::confirm(&root, reviewed).unwrap(), CHANGED);
    assert_eq!(read(&root).unwrap(), Some(CHANGED));
    assert_eq!(fs::read(&path).unwrap(), b"replaced");
}

#[test]
fn appearance_backup_rejects_stale_or_foreign_reviews_and_malformed_storage() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("settings");
    let foreign = dir.path().join("other");
    let path = dir.path().join("backup.json");
    fs::write(&path, backup::export(&root, None).unwrap()).unwrap();
    let review = backup::review(&root, None, &path).unwrap();
    assert_eq!(
        backup::confirm(&foreign, review),
        Err(SessionError::StorageConflict)
    );
    assert!(!foreign.exists());
    let review = backup::review(&root, None, &path).unwrap();
    write(&root, None, CHANGED).unwrap();
    assert_eq!(
        backup::confirm(&root, review),
        Err(SessionError::StorageConflict)
    );
    assert_eq!(read(&root).unwrap(), Some(CHANGED));
    assert_eq!(
        backup::export(&root, None),
        Err(SessionError::StorageConflict)
    );
    assert_eq!(
        backup::review(&root, None, &path).unwrap_err(),
        SessionError::StorageConflict
    );
    let record = root.join("preferences.json");
    fs::write(&record, b"invalid").unwrap();
    assert!(backup::export(&root, Some(CHANGED)).is_err());
    assert!(backup::review(&root, Some(CHANGED), &path).is_err());
    assert_eq!(fs::read(&record).unwrap(), b"invalid");
}

#[test]
fn appearance_backup_codec_checks_size_shape_and_exact_digest() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("settings");
    let path = dir.path().join("backup.json");
    let raw = backup::export(&root, None).unwrap();
    let inner =
        r#"{"locale":"vi","glass":"off","theme":"light","schema":"managerhub.preferences.v1"}"#;
    let alternate = format!(
        r#"{{"preferences":{inner},"sha256":"{:x}","schema":"managerhub.appearance-backup.v1"}}"#,
        Sha256::digest(inner.as_bytes())
    );
    for valid in [&alternate, &format!("\u{feff}{alternate}")] {
        fs::write(&path, valid).unwrap();
        assert_eq!(
            backup::review(&root, None, &path).unwrap().incoming(),
            CHANGED
        );
    }
    for invalid in [
        raw.replace("\"theme\":\"dark\"", "\"theme\":\"light\""),
        raw.replace("appearance-backup.v1", "appearance-backup.v2"),
        raw.replace("\"theme\":", "\"unknown\":"),
        raw.replace(
            "\"theme\":\"dark\"",
            "\"theme\":\"dark\",\"theme\":\"dark\"",
        ),
        format!(" {raw}"),
        format!("{} ", raw),
        raw.replace(
            "managerhub.preferences.v1",
            "managerhub.preferences.v\\u0031",
        ),
        raw.replace(
            "\"schema\":\"managerhub.appearance-backup.v1\"",
            "\"schema\":\"managerhub.appearance-backup.v1\",\"extra\":1",
        ),
    ] {
        fs::write(&path, invalid).unwrap();
        assert_eq!(
            backup::review(&root, None, &path).unwrap_err(),
            SessionError::InvalidQuery
        );
    }
    // Correct hashes do not authorize unknown, duplicate or invalid typed fields.
    for invalid_inner in [
        inner.replace("\"locale\":\"vi\"", "\"locale\":\"fr\""),
        inner.replace("\"glass\":", "\"unknown\":"),
        inner.replace(
            "\"theme\":\"light\"",
            "\"theme\":\"light\",\"theme\":\"dark\"",
        ),
    ] {
        let raw = format!(
            r#"{{"schema":"managerhub.appearance-backup.v1","preferences":{invalid_inner},"sha256":"{:x}"}}"#,
            Sha256::digest(invalid_inner.as_bytes())
        );
        fs::write(&path, raw).unwrap();
        assert_eq!(
            backup::review(&root, None, &path).unwrap_err(),
            SessionError::InvalidQuery
        );
    }
    fs::write(&path, vec![b'x'; 1025]).unwrap();
    assert_eq!(
        backup::review(&root, None, &path).unwrap_err(),
        SessionError::StorageLimit
    );
    assert!(!root.exists());
}
