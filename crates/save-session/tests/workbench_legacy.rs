//! Independent Browser v1 codec oracle over actual synthetic FM2013 career files.
use managerhub_fm_save::ReadMode;
use managerhub_save_session::{
    DraftAction, DraftInput, SelectionSession, SessionError, WorkbenchChange, WorkbenchRequest,
    open_selected_path,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command, sync::atomic::AtomicBool};

fn hash(raw: &[u8]) -> String {
    format!("{:x}", Sha256::digest(raw))
}
fn string(value: &Value) -> &str {
    value.as_str().unwrap()
}
fn archive_from(library: &Value, kind: &str, store: &str) -> String {
    let schema = "managerhub.football-workbench-archive.v1";
    let raw = library.to_string();
    json!({"schema":schema,"storage":store,"kind":kind,"raw":raw,
        "sha256":hash(&serde_json::to_vec(&json!([schema,store,kind,raw])).unwrap())})
    .to_string()
}
fn request(case: &Value, kind: &str) -> WorkbenchRequest {
    serde_json::from_value(json!({"kind":kind,"active":case["active"],"plan":case["plan"]}))
        .unwrap()
}
#[test]
fn browser_v1_revision_and_all_five_migrations_match_exact_oracle() {
    let dir = tempfile::tempdir().unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/generate-workbench-legacy-fixtures.mjs")
            .arg(dir.path())
            .status()
            .unwrap()
            .success()
    );
    let cases: Value =
        serde_json::from_slice(&fs::read(dir.path().join("legacy.json")).unwrap()).unwrap();
    let mut imports = 0;
    for (i, case) in cases.as_array().unwrap().iter().enumerate() {
        let path = dir.path().join(string(&case["file"]));
        let original = hash(&fs::read(&path).unwrap());
        let mut session = SelectionSession::default();
        let initial = session
            .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
            .unwrap()
            .id
            .clone();
        let mut id = session
            .set_context(
                &initial,
                ReadMode::Realism,
                Some(case["club"].as_i64().unwrap() as i32),
            )
            .unwrap()
            .id
            .clone();
        let root = dir.path().join(format!("artifacts-{i}"));
        let training = request(case, "training");
        let proof = |session: &SelectionSession, id: &str| {
            json!(
                session
                    .workbench_legacy_binding(id, &training, &root)
                    .unwrap()
            )
        };
        if let Some(changes) = case.get("changes") {
            id = session
                .set_context(
                    &id,
                    ReadMode::Editor,
                    Some(case["club"].as_i64().unwrap() as i32),
                )
                .unwrap()
                .id
                .clone();
            let before = proof(&session, &id);
            let changes: Vec<DraftInput> = serde_json::from_value(changes.clone()).unwrap();
            let preview = session.preview_draft(&id, changes).unwrap();
            id = session.apply_draft(&id, &preview.token).unwrap().id.clone();
            assert_ne!(
                proof(&session, &id)["legacyRevision"],
                before["legacyRevision"]
            );
        }
        let current = proof(&session, &id);
        assert_eq!(current["legacyScope"], case["scope"], "case {i} scope");
        assert_eq!(
            current["legacyRevision"], case["revision"],
            "case {i} exact revision"
        );
        assert!(!root.exists(), "preview must not write");
        for (kind, item) in case["archives"].as_object().unwrap() {
            let req = request(case, kind);
            let snapshot = json!(session.read_workbench(&id, &req, &root).unwrap());
            let archive = string(&item["archive"]);
            let import = |raw: String, expected: &Value, legacy: &str| {
                session.change_workbench(
                    &id,
                    &req,
                    &root,
                    string(&expected["revision"]),
                    expected["token"].as_str(),
                    WorkbenchChange::ImportLegacy {
                        archive: raw,
                        expected_legacy_revision: legacy.to_owned(),
                    },
                )
            };
            assert!(matches!(
                import(archive.into(), &snapshot, &"a".repeat(64)),
                Err(SessionError::StorageConflict)
            ));
            let legacy = string(&current["legacyRevision"]);
            let envelope: Value = serde_json::from_str(archive).unwrap();
            let original_library: Value = serde_json::from_str(string(&envelope["raw"])).unwrap();
            let mut malformed = envelope.clone();
            malformed["sha256"] = json!("0".repeat(64));
            assert!(matches!(
                import(malformed.to_string(), &snapshot, legacy),
                Err(SessionError::InvalidQuery)
            ));
            let mut wrong_scope = original_library.clone();
            wrong_scope["scope"] = json!("0".repeat(64));
            assert!(matches!(
                import(
                    archive_from(&wrong_scope, kind, "browser"),
                    &snapshot,
                    legacy
                ),
                Err(SessionError::InvalidQuery)
            ));
            assert!(matches!(
                import(
                    archive_from(&original_library, kind, "native"),
                    &snapshot,
                    legacy
                ),
                Err(SessionError::InvalidQuery)
            ));
            let mut stale_only = original_library.clone();
            for record in stale_only["records"].as_array_mut().unwrap() {
                record["revision"] = json!("f".repeat(64));
            }
            assert_eq!(
                json!(
                    import(
                        archive_from(&stale_only, kind, "browser"),
                        &snapshot,
                        legacy
                    )
                    .unwrap()
                ),
                snapshot
            );
            if kind == "contingency" || kind == "leadership" {
                let mut foreign = original_library.clone();
                for record in foreign["records"].as_array_mut().unwrap() {
                    if record["revision"] == legacy {
                        if kind == "contingency" {
                            record["value"]["absentIds"] = json!(["foreign:1"]);
                        } else {
                            record["value"]["captainId"] = json!("foreign:1");
                        }
                    }
                }
                assert!(matches!(
                    import(archive_from(&foreign, kind, "browser"), &snapshot, legacy),
                    Err(SessionError::InvalidQuery)
                ));
            }
            assert_eq!(
                json!(session.read_workbench(&id, &req, &root).unwrap()),
                snapshot
            );
            let result = json!(
                import(
                    archive.into(),
                    &snapshot,
                    string(&current["legacyRevision"])
                )
                .unwrap()
            );
            let library: Value = serde_json::from_str(string(&result["raw"])).unwrap();
            let mut record = item["record"].clone();
            record["revision"] = result["revision"].clone();
            assert_eq!(library["records"], json!([record]), "case {i} {kind}");
            assert_eq!(library["scope"], result["scope"]);
            assert_eq!(result["token"], hash(string(&result["raw"]).as_bytes()));
            assert_eq!(
                json!(import(archive.into(), &result, string(&current["legacyRevision"])).unwrap()),
                result
            );
            assert!(matches!(
                import(
                    archive.into(),
                    &snapshot,
                    string(&current["legacyRevision"])
                ),
                Err(SessionError::StorageConflict)
            ));
            let mut conflict = original_library.clone();
            for record in conflict["records"].as_array_mut().unwrap() {
                if record["revision"] == legacy {
                    record["savedAt"] = json!("2026-12-02T00:00:00.000Z");
                }
            }
            assert!(matches!(
                import(archive_from(&conflict, kind, "browser"), &result, legacy),
                Err(SessionError::StorageConflict)
            ));
            assert_eq!(
                json!(session.read_workbench(&id, &req, &root).unwrap()),
                result
            );
            imports += 1;
        }
        if i == 0 {
            let editor = session
                .set_context(
                    &id,
                    ReadMode::Editor,
                    Some(case["club"].as_i64().unwrap() as i32),
                )
                .unwrap()
                .id
                .clone();
            let in_editor = proof(&session, &editor);
            assert_eq!(in_editor["legacyRevision"], current["legacyRevision"]);
            let uid = string(&case["plan"]["lockedSlots"]["gk"])
                .split(':')
                .next_back()
                .unwrap()
                .parse::<i32>()
                .unwrap();
            let private: Vec<DraftInput> = serde_json::from_value(
                json!([{"kind":"player","uid":uid,"field":"actualCa","value":131}]),
            )
            .unwrap();
            let preview = session.preview_draft(&editor, private).unwrap();
            let edited = session
                .apply_draft(&editor, &preview.token)
                .unwrap()
                .id
                .clone();
            let after = proof(&session, &edited);
            assert_eq!(after["legacyRevision"], in_editor["legacyRevision"]);
            assert_eq!(after["revision"], in_editor["revision"]);
        }
        if case.get("changes").is_some() {
            let undone = session
                .draft_action(&id, DraftAction::Undo)
                .unwrap()
                .id
                .clone();
            assert_ne!(
                proof(&session, &undone)["legacyRevision"],
                current["legacyRevision"]
            );
        }
        assert_eq!(hash(&fs::read(path).unwrap()), original);
    }
    assert_eq!(imports, 61);
    eprintln!("{imports} exact Browser-to-native snapshot migrations");
}
