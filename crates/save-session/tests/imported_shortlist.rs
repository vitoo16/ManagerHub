use managerhub_save_session::{
    ArtifactArchiveStatus, SessionError,
    player_library::{self as library, Control, ImportedShortlistAction as A},
};
use std::{fs, path::Path, process::Command};
const DATE: &str = "2026-12-05T08:00:00.000Z";

fn oracle(root: &Path, action: &str) {
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .args(["tests/native/player-shortlist-oracle.mjs", action])
            .arg(root)
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn imported_shortlist_roundtrip_and_conflicts_match_browser() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    oracle(root, "generate");
    let private = root.join("private");
    let roster_root = private.join("player-library-v1");
    let artifact_root = private.join("artifacts-v1");
    let archive_path = root.join("roster.json");
    let original = fs::read(&archive_path).unwrap();
    let archive = library::read_archive_path(&archive_path).unwrap();
    let snapshot = archive.import(&roster_root, None).unwrap();
    let token = snapshot.token.clone();
    let mut roster = library::open_roster(&roster_root, "roster", &token).unwrap();
    let ids: Vec<String> =
        serde_json::from_slice(&fs::read(root.join("ids.json")).unwrap()).unwrap();
    let mut run = |a| roster.imported_shortlist(&roster_root, &artifact_root, &token, a);
    let empty = run(A::Read).unwrap();
    assert!(empty.rows.is_empty() && empty.can_persist && empty.saved.is_none());
    for i in [1, 0, 2] {
        run(A::Add(ids[i].clone())).unwrap();
    }
    assert!(matches!(
        run(A::Add(ids[0].clone())),
        Err(SessionError::InvalidQuery)
    ));
    assert!(matches!(
        run(A::Add("unknown".into())),
        Err(SessionError::InvalidQuery)
    ));
    let comp = run(A::Compare {
        role: "advanced-forward".into(),
        reference: Some(ids[3].clone()),
    })
    .unwrap()
    .comparison
    .unwrap();
    let result = serde_json::json!({"rows":comp.rows.iter().map(|row|serde_json::json!({"id":row.player.id,"fit":row.fit})).collect::<Vec<_>>(),
        "reference":comp.reference.map(|row|serde_json::json!({"id":row.player.id,"fit":row.fit}))});
    fs::write(
        root.join("comparison.json"),
        serde_json::to_vec(&result).unwrap(),
    )
    .unwrap();
    let saved = run(A::Save {
        expected: None,
        saved_at: DATE.into(),
    })
    .unwrap()
    .saved
    .unwrap();
    let raw = saved.raw.clone();
    fs::write(root.join("native-saved.json"), &raw).unwrap();
    assert!(matches!(
        run(A::Save {
            expected: None,
            saved_at: DATE.into()
        }),
        Err(SessionError::StorageConflict)
    ));
    assert!(matches!(
        run(A::Forget {
            expected: "wrong".into()
        }),
        Err(SessionError::StorageConflict)
    ));
    let csv = root.join("native.csv");
    run(A::ExportCsv { path: csv.clone() }).unwrap();
    assert!(run(A::ExportCsv { path: csv }).is_err());
    let backup = root.join("native-backup.json");
    run(A::ExportBackup {
        path: backup,
        expected: raw.clone(),
    })
    .unwrap();
    oracle(root, "verify");
    let browser = root.join("browser-backup.json");
    let preview = run(A::ReviewBackup {
        path: browser.clone(),
    })
    .unwrap()
    .preview
    .unwrap();
    assert_eq!(preview.status, ArtifactArchiveStatus::Identical);
    run(A::Remove(ids[1].clone())).unwrap();
    let replacement = run(A::Save {
        expected: Some(raw.clone()),
        saved_at: DATE.into(),
    })
    .unwrap()
    .saved
    .unwrap();
    let preview = run(A::ReviewBackup {
        path: browser.clone(),
    })
    .unwrap()
    .preview
    .unwrap();
    assert_eq!(preview.status, ArtifactArchiveStatus::Conflict);
    assert!(
        run(A::ConfirmBackup {
            sha256: preview.sha256
        })
        .is_err()
    );
    assert_eq!(run(A::Read).unwrap().saved.unwrap().raw, replacement.raw);
    run(A::Forget {
        expected: replacement.raw,
    })
    .unwrap();
    let tampered = root.join("tampered.json");
    let mut envelope: serde_json::Value =
        serde_json::from_slice(&fs::read(&browser).unwrap()).unwrap();
    envelope["sha256"] = "0".repeat(64).into();
    fs::write(&tampered, serde_json::to_vec(&envelope).unwrap()).unwrap();
    assert!(run(A::ReviewBackup { path: tampered }).is_err());
    let pending = run(A::ReviewBackup {
        path: browser.clone(),
    })
    .unwrap()
    .preview
    .unwrap();
    assert_eq!(pending.status, ArtifactArchiveStatus::Available);
    run(A::CancelBackup).unwrap();
    assert!(
        run(A::ConfirmBackup {
            sha256: pending.sha256.clone()
        })
        .is_err()
    );
    run(A::ReviewBackup {
        path: browser.clone(),
    })
    .unwrap();
    assert!(
        run(A::ConfirmBackup {
            sha256: "wrong".into()
        })
        .is_err()
    );
    run(A::ReviewBackup {
        path: browser.clone(),
    })
    .unwrap();
    let mut concurrent = library::open_roster(&roster_root, "roster", &token).unwrap();
    let saved_elsewhere = concurrent
        .imported_shortlist(
            &roster_root,
            &artifact_root,
            &token,
            A::Save {
                expected: None,
                saved_at: DATE.into(),
            },
        )
        .unwrap()
        .saved
        .unwrap();
    assert!(matches!(
        run(A::ConfirmBackup {
            sha256: pending.sha256.clone()
        }),
        Err(SessionError::StorageConflict)
    ));
    assert_eq!(
        run(A::Read).unwrap().saved.unwrap().raw,
        saved_elsewhere.raw
    );
    run(A::Forget {
        expected: saved_elsewhere.raw,
    })
    .unwrap();
    run(A::ReviewBackup {
        path: browser.clone(),
    })
    .unwrap();
    let confirmed = run(A::ConfirmBackup {
        sha256: pending.sha256,
    })
    .unwrap();
    assert_eq!(confirmed.saved.unwrap().raw, raw);
    assert_eq!(
        confirmed.rows.len(),
        2,
        "backup import does not silently restore current selection"
    );
    // Reload deliberately starts with empty transient state.
    let mut roster = library::open_roster(&roster_root, "roster", &token).unwrap();
    let mut run = |a| roster.imported_shortlist(&roster_root, &artifact_root, &token, a);
    assert!(run(A::Read).unwrap().rows.is_empty());
    assert_eq!(
        run(A::Restore {
            expected: raw.clone()
        })
        .unwrap()
        .rows
        .len(),
        3
    );
    for id in ids.iter().skip(3).take(47) {
        run(A::Add(id.clone())).unwrap();
    }
    assert_eq!(run(A::Read).unwrap().rows.len(), 50);
    assert!(run(A::Add(ids[50].clone())).is_err());
    let path = fs::read_dir(&artifact_root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "json"))
        .unwrap();
    fs::write(&path, "broken").unwrap();
    assert!(run(A::Read).unwrap().storage_blocked);
    assert!(
        run(A::Save {
            expected: None,
            saved_at: DATE.into()
        })
        .is_err()
    );
    assert_eq!(fs::read_to_string(path).unwrap(), "broken");
    let other = library::read_archive_path(&root.join("other.json")).unwrap();
    let newer = other.import(&roster_root, Some(&token)).unwrap();
    assert!(
        roster
            .imported_shortlist(&roster_root, &artifact_root, &token, A::Read)
            .is_err()
    );
    assert!(
        roster
            .imported_shortlist(&roster_root, &artifact_root, &newer.token, A::Read)
            .is_err()
    );
    let mut other = library::open_roster(&roster_root, "other", &newer.token).unwrap();
    assert!(
        other
            .imported_shortlist(
                &roster_root,
                &artifact_root,
                &newer.token,
                A::ReviewBackup { path: browser }
            )
            .is_err()
    );
    assert_eq!(fs::read(&archive_path).unwrap(), original);
    assert!(
        library::control(
            &roster_root,
            Some(&newer.token),
            Control::Remove { id: "other".into() }
        )
        .is_ok()
    );
}

#[test]
fn direct_csv_hash_matches_browser() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    oracle(root, "generate");
    let source = root.join("shortlist.csv");
    let original = fs::read(&source).unwrap();
    let roster_root = root.join("private/player-library-v1");
    let artifacts = root.join("private/artifacts-v1");
    let archive = library::read_export_path(&source, DATE).unwrap();
    let id = archive.summary.id.clone();
    let snapshot = archive.import(&roster_root, None).unwrap();
    let token = snapshot.token;
    let mut roster = library::open_roster(&roster_root, &id, &token).unwrap();
    let ids: Vec<String> =
        serde_json::from_slice(&fs::read(root.join("ids.json")).unwrap()).unwrap();
    for i in [1, 0, 2] {
        roster
            .imported_shortlist(&roster_root, &artifacts, &token, A::Add(ids[i].clone()))
            .unwrap();
    }
    let saved = roster
        .imported_shortlist(
            &roster_root,
            &artifacts,
            &token,
            A::Save {
                expected: None,
                saved_at: DATE.into(),
            },
        )
        .unwrap()
        .saved
        .unwrap();
    assert_eq!(
        saved.raw,
        fs::read_to_string(root.join("expected.json")).unwrap()
    );
    assert_eq!(fs::read(source).unwrap(), original);
}

#[test]
fn noncompact_legacy_roster_can_scout_but_cannot_guess_a_fingerprint() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    oracle(root, "generate");
    let archive = library::read_archive_path(&root.join("roster.json")).unwrap();
    let envelope: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("roster.json")).unwrap()).unwrap();
    let raw = serde_json::to_string_pretty(&envelope["record"]).unwrap();
    let roster_root = root.join("private/player-library-v1");
    let artifacts = root.join("private/artifacts-v1");
    let begun = library::control(
        &roster_root,
        None,
        Control::Begin {
            summaries: vec![archive.summary],
        },
    )
    .unwrap();
    let token = library::save(&roster_root, Some(&begun.token), &raw, true)
        .unwrap()
        .token;
    let mut roster = library::open_roster(&roster_root, "roster", &token).unwrap();
    let id = roster.page("", 0).unwrap().rows[0].id.clone();
    let mut run = |a| roster.imported_shortlist(&roster_root, &artifacts, &token, a);
    let result = run(A::Add(id)).unwrap();
    assert!(!result.can_persist && result.rows.len() == 1);
    assert!(
        run(A::Save {
            expected: None,
            saved_at: DATE.into()
        })
        .is_err()
    );
    run(A::ExportCsv {
        path: root.join("legacy.csv"),
    })
    .unwrap();
    assert!(!artifacts.exists());
}
