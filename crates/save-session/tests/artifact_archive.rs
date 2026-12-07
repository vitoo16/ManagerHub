//! Portable backup regression exclusively using the generated synthetic FM2013 fixture.
use managerhub_domain::squad::Plan;
use managerhub_fm_save::ReadMode;
use managerhub_save_session::{
    ArtifactArchiveStatus::{Available, Conflict, Identical},
    ArtifactKind::{ScoutShortlist, SquadPlans, TacticalScenarios},
    SelectionSession, SessionError, open_selected_path,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command, sync::atomic::AtomicBool};

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn native_artifact_file_backups_match_browser_and_are_frozen_add_only() {
    let temp = tempfile::tempdir().unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/generate-fixtures.mjs")
            .arg(temp.path())
            .status()
            .unwrap()
            .success()
    );
    let path = temp
        .path()
        .join("13.3.3f359652-plain.fm")
        .canonicalize()
        .unwrap();
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let selected = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let id = session
        .set_context(&selected, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    let selection = session.selected().unwrap().clone();
    let digest = hash(
        format!(
            r#"{{"source":"native-save","sourceSha256":"{}","clubUid":null}}"#,
            original
        )
        .as_bytes(),
    );
    let plans: [Plan; 2] = serde_json::from_value(json!([
        {"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":[]},
        {"formation":"4-2-3-1","lockedSlots":{},"excludedPlayerIds":[]}
    ]))
    .unwrap();
    let solved = session.squad(&id, plans).unwrap();
    let gk = &solved.solutions()[0].lineup[0].player_id;
    let outfield = &solved.solutions()[0].lineup[1].player_id;
    let timestamp = "2026-12-01T12:34:56.789Z";
    let plan = json!({"schema":"managerhub.squad-plans.v1","datasetSha256":digest,"savedAt":timestamp,"active":"B",
        "plans":{"A":{"formation":"4-3-3","lockedSlots":{"gk":gk},"excludedPlayerIds":[outfield]},
            "B":{"formation":"4-2-3-1","lockedSlots":{},"excludedPlayerIds":[]}}});
    let scenario = |formation| {
        json!({"formation":formation,"placements":{"possession":{"gk":{"x":10,"y":2}},"defending":{}},
        "instructions":{"width":"balanced","tempo":"balanced","pressing":"low","defensiveLine":"high"}})
    };
    let tactical = json!({"schema":"managerhub.tactical-scenarios.v1","datasetSha256":digest,"savedAt":timestamp,
        "scenarios":{"A":scenario("4-3-3"),"B":scenario("4-2-3-1")}});
    let scout = json!({"schema":"managerhub.scout-shortlist.v1","rosterSha256":original,"savedAt":timestamp,"playerIds":[gk,outfield]});
    let records = [
        (SquadPlans, plan.clone()),
        (TacticalScenarios, tactical),
        (ScoutShortlist, scout),
    ];
    let root = temp.path().join("artifacts");
    for (kind, record) in &records {
        session
            .write_artifact(&id, *kind, &root, &record.to_string(), true)
            .unwrap();
    }
    let archive = |kind, record: &Value| {
        let raw = record.to_string();
        let sha = hash(raw.as_bytes());
        (json!({"schema":"managerhub.user-artifact-archive.v1","kind":kind,"raw":raw,"sha256":sha}).to_string(),sha)
    };
    let mut exports = serde_json::Map::new();
    for (kind, _) in &records {
        let expected = session.read_artifact(&id, *kind, &root).unwrap().unwrap();
        assert!(matches!(
            session.export_artifact_archive(&id, *kind, &root, "stale"),
            Err(SessionError::StorageConflict)
        ));
        let key = serde_json::to_value(kind)
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned();
        exports.insert(
            key,
            json!(
                session
                    .export_artifact_archive(&id, *kind, &root, &expected)
                    .unwrap()
            ),
        );
    }
    let wire = json!({"selection":selection,"squad":session.read_artifact(&id,SquadPlans,&root).unwrap().unwrap(),
        "tactical":session.read_artifact(&id,TacticalScenarios,&root).unwrap().unwrap(),
        "scout":session.read_artifact(&id,ScoutShortlist,&root).unwrap().unwrap(),"archives":exports});
    let wire_path = temp.path().join("artifact-wire.json");
    fs::write(&wire_path, wire.to_string()).unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/validate-artifact-archive-ipc.mjs")
            .arg(&wire_path)
            .arg(temp.path())
            .status()
            .unwrap()
            .success()
    );
    // File picker path: true Browser codec output, read-only preview and frozen import.
    let migration = temp.path().join("migration");
    let stale_root = temp.path().join("stale");
    for (kind, record) in &records {
        let key = serde_json::to_value(kind)
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned();
        let browser = temp.path().join(format!("browser-{key}.json"));
        let encoded = fs::read_to_string(&browser).unwrap();
        let review = session
            .review_artifact_file(&id, *kind, &migration, None, &browser)
            .unwrap();
        assert_eq!(review.kind(), *kind);
        assert_eq!(review.status(), Available);
        assert_eq!(review.content().saved_at(), timestamp);
        assert!(
            session
                .read_artifact(&id, *kind, &migration)
                .unwrap()
                .is_none()
        );
        if *kind == SquadPlans {
            assert!(!migration.exists());
        }
        let alternate = session
            .review_artifact_file(&id, *kind, &stale_root, None, &browser)
            .unwrap();
        assert!(matches!(
            session.confirm_artifact_file(&id, *kind, &migration, alternate),
            Err(SessionError::StaleSelection)
        ));
        assert!(!stale_root.exists());
        fs::write(&browser, "changed after review").unwrap();
        session
            .confirm_artifact_file(&id, *kind, &migration, review)
            .unwrap();
        let stored = session
            .read_artifact(&id, *kind, &migration)
            .unwrap()
            .unwrap();
        assert_eq!(serde_json::from_str::<Value>(&stored).unwrap(), *record);
        fs::write(&browser, &encoded).unwrap();
        let identical = session
            .review_artifact_file(&id, *kind, &migration, Some(&stored), &browser)
            .unwrap();
        assert_eq!(identical.status(), Identical);
        assert!(matches!(
            session.confirm_artifact_file(&id, *kind, &migration, identical),
            Err(SessionError::StorageConflict)
        ));
        let mut different = record.clone();
        different["savedAt"] = json!("2026-12-03T00:00:00.000Z");
        let (conflicting, _) = archive(kind, &different);
        let bad = temp.path().join("bad-artifact.json");
        fs::write(&bad, &conflicting).unwrap();
        let conflict = session
            .review_artifact_file(&id, *kind, &migration, Some(&stored), &bad)
            .unwrap();
        assert_eq!(conflict.status(), Conflict);
        assert!(matches!(
            session.confirm_artifact_file(&id, *kind, &migration, conflict),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            session.review_artifact_file(&id, *kind, &migration, None, &browser),
            Err(SessionError::StorageConflict)
        ));
        let race_root = temp.path().join(format!("race-{key}"));
        let race = session
            .review_artifact_file(&id, *kind, &race_root, None, &browser)
            .unwrap();
        session
            .write_artifact(&id, *kind, &race_root, &different.to_string(), true)
            .unwrap();
        let changed = session
            .read_artifact(&id, *kind, &race_root)
            .unwrap()
            .unwrap();
        assert!(matches!(
            session.confirm_artifact_file(&id, *kind, &race_root, race),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            session.forget_reviewed_artifact(&id, *kind, &race_root, &stored),
            Err(SessionError::StorageConflict)
        ));
        assert_eq!(
            session
                .read_artifact(&id, *kind, &race_root)
                .unwrap()
                .as_deref(),
            Some(changed.as_str())
        );
        // A participating host cannot write or delete during a competing lock.
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(race_root.join("artifact.lock"))
            .unwrap();
        lock.try_lock().unwrap();
        assert!(matches!(
            session.write_artifact(&id, *kind, &race_root, &stored, false),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            session.forget_reviewed_artifact(&id, *kind, &race_root, &changed),
            Err(SessionError::StorageConflict)
        ));
        lock.unlock().unwrap();
        session
            .forget_reviewed_artifact(&id, *kind, &race_root, &changed)
            .unwrap();
        assert!(
            session
                .read_artifact(&id, *kind, &race_root)
                .unwrap()
                .is_none()
        );
        let mut damaged: Value = serde_json::from_str(&encoded).unwrap();
        damaged["sha256"] = json!("0".repeat(64));
        let mut wrong_scope = record.clone();
        let scope_key = if *kind == ScoutShortlist {
            "rosterSha256"
        } else {
            "datasetSha256"
        };
        wrong_scope[scope_key] = json!("0".repeat(64));
        let mut wrong_kind: Value = serde_json::from_str(&encoded).unwrap();
        wrong_kind["kind"] = json!(if *kind == ScoutShortlist {
            "squad_plans"
        } else {
            "scout_shortlist"
        });
        for invalid in [
            damaged.to_string(),
            archive(kind, &wrong_scope).0,
            wrong_kind.to_string(),
            " ".repeat(24513),
        ] {
            fs::write(&bad, invalid).unwrap();
            assert!(
                session
                    .review_artifact_file(&id, *kind, &stale_root, None, &bad)
                    .is_err()
            );
            assert!(!stale_root.exists());
        }
        assert_eq!(
            session
                .read_artifact(&id, *kind, &migration)
                .unwrap()
                .as_deref(),
            Some(stored.as_str())
        );
    }
    // Nested duplicate keys hidden behind a valid checksum must not collapse.
    let raw = plan
        .to_string()
        .replace("\"gk\":", "\"gk\":\"forged\",\"gk\":");
    assert_ne!(raw, plan.to_string());
    let malformed = json!({"schema":"managerhub.user-artifact-archive.v1","kind":"squad_plans","sha256":hash(raw.as_bytes()),"raw":raw});
    let bad = temp.path().join("bad-artifact.json");
    fs::write(&bad, malformed.to_string()).unwrap();
    assert!(matches!(
        session.review_artifact_file(&id, SquadPlans, &stale_root, None, &bad),
        Err(SessionError::InvalidQuery)
    ));
    assert!(!stale_root.exists());
    let stale = session
        .review_artifact_file(
            &id,
            SquadPlans,
            &stale_root,
            None,
            &temp.path().join("browser-squad_plans.json"),
        )
        .unwrap();
    let editor = session
        .set_context(&id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.confirm_artifact_file(&editor, SquadPlans, &stale_root, stale),
        Err(SessionError::StaleSelection)
    ));
    assert!(!stale_root.exists());
    assert_eq!(hash(&fs::read(path).unwrap()), original);
    assert!(!session.has_pending_drafts());
}
