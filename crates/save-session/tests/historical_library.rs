use managerhub_save_session::{
    SessionError,
    historical_library::{self as history, ArchiveBinding, Control, Mode, SaveResult, Summary},
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

fn fixtures(root: &Path) {
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/generate-historical-library-fixtures.mjs")
            .arg(root)
            .status()
            .unwrap()
            .success()
    );
}
fn raw(root: &Path, name: &str) -> String {
    fs::read_to_string(root.join(format!("{name}.json"))).unwrap()
}
fn token(root: &Path, mode: Mode) -> String {
    history::read(root, mode).unwrap().token
}
fn stage(root: &Path, t: &str, mode: Mode, raw: &str) -> String {
    history::stage(root, t, mode, raw).unwrap()
}
fn initialize(root: &Path) {
    for mode in [Mode::Realism, Mode::Editor] {
        let t = token(root, mode);
        history::control(root, &t, mode, Control::Begin { summaries: vec![] }).unwrap();
    }
}
fn saved(result: SaveResult) -> Summary {
    match result {
        SaveResult::Saved { summary } | SaveResult::Upgraded { summary } => summary,
        _ => panic!("not saved"),
    }
}

#[test]
fn pair_roundtrip_privacy_integrity_atomicity_and_upgrade() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fixtures(root);
    let store = root.join("native");
    let editor = raw(root, "editor");
    let realism = raw(root, "realism");
    assert!(!history::read(&store, Mode::Editor).unwrap().exists);
    initialize(&store);
    let t = token(&store, Mode::Realism);
    assert_eq!(
        history::stage(&store, &t, Mode::Realism, &editor),
        Err(SessionError::InvalidQuery)
    );
    for i in 0..16 {
        assert_eq!(
            history::stage(
                &store,
                &t,
                Mode::Realism,
                &raw(root, &format!("invalid-{i}"))
            ),
            Err(SessionError::InvalidQuery),
            "mutation {i}"
        );
    }
    let duplicate_key = realism.replacen("\"value\":null", "\"value\":15,\"value\":null", 1);
    assert_eq!(
        history::stage(&store, &t, Mode::Realism, &duplicate_key),
        Err(SessionError::InvalidQuery)
    );
    let e = stage(&store, &t, Mode::Editor, &editor);
    assert!(
        history::read(&store, Mode::Editor)
            .unwrap()
            .items
            .is_empty()
    );
    assert!(
        history::open(&store, Mode::Editor, "snapshot-test")
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        history::commit(&store, &t, Mode::Editor, &e, None, None),
        Err(SessionError::InvalidQuery)
    ));
    let r = stage(&store, &t, Mode::Realism, &realism);
    let wrong = stage(&store, &t, Mode::Editor, &raw(root, "changed"));
    assert!(matches!(
        history::commit(&store, &t, Mode::Editor, &wrong, Some(&r), None),
        Err(SessionError::StorageConflict)
    ));
    let e = stage(&store, &t, Mode::Editor, &editor);
    let summary = saved(history::commit(&store, &t, Mode::Editor, &e, Some(&r), None).unwrap());
    let expected: Summary = serde_json::from_str(&raw(root, "editor-summary")).unwrap();
    assert_eq!(summary, expected);
    assert_eq!(
        history::read(&store, Mode::Editor).unwrap().items,
        vec![expected]
    );
    let expected: Summary = serde_json::from_str(&raw(root, "realism-summary")).unwrap();
    assert_eq!(
        history::read(&store, Mode::Realism).unwrap().items,
        vec![expected]
    );
    assert_eq!(
        history::open(&store, Mode::Realism, "snapshot-test")
            .unwrap()
            .unwrap(),
        realism
    );
    assert_eq!(
        history::open(&store, Mode::Editor, "snapshot-test")
            .unwrap()
            .unwrap(),
        editor
    );
    assert!(!store.join("stage-editor.json").exists());
    assert!(!store.join("stage-realism.json").exists());
    assert_eq!(
        history::remove(&store, &t, Mode::Realism, "snapshot-test"),
        Err(SessionError::StorageConflict)
    );
    let t = token(&store, Mode::Realism);
    history::remove(&store, &t, Mode::Realism, "snapshot-test").unwrap();
    assert!(
        history::read(&store, Mode::Editor)
            .unwrap()
            .items
            .is_empty()
    );
    assert!(
        history::open(&store, Mode::Realism, "snapshot-test")
            .unwrap()
            .is_none()
    );
    let t = token(&store, Mode::Realism);
    let r = stage(&store, &t, Mode::Realism, &realism);
    saved(history::commit(&store, &t, Mode::Realism, &r, None, None).unwrap());
    assert!(
        history::open(&store, Mode::Editor, "snapshot-test")
            .unwrap()
            .is_none()
    );
    let t = token(&store, Mode::Editor);
    let wrong = stage(&store, &t, Mode::Editor, &raw(root, "changed"));
    assert!(matches!(
        history::commit(&store, &t, Mode::Editor, &wrong, None, None),
        Err(SessionError::StorageConflict)
    ));
    let e = stage(&store, &t, Mode::Editor, &raw(root, "aligned"));
    saved(history::commit(&store, &t, Mode::Editor, &e, None, None).unwrap());
    assert_eq!(
        history::open(&store, Mode::Realism, "snapshot-test")
            .unwrap()
            .unwrap(),
        realism
    );
    assert_eq!(
        history::open(&store, Mode::Editor, "snapshot-test")
            .unwrap()
            .unwrap(),
        editor
    );
    let t = token(&store, Mode::Editor);
    let e = stage(&store, &t, Mode::Editor, &raw(root, "changed"));
    assert!(
        matches!(history::commit(&store,&t,Mode::Editor,&e,None,None).unwrap(),SaveResult::Duplicate{summary} if summary.id=="snapshot-test")
    );
    assert_eq!(token(&store, Mode::Editor), t);
    // Missing manifest must not cause the next write to erase published records.
    fs::rename(store.join("catalogue.json"), root.join("backup.json")).unwrap();
    assert!(history::read(&store, Mode::Realism).is_err());
    assert!(history::stage(&store, &t, Mode::Realism, &realism).is_err());
    fs::rename(root.join("backup.json"), store.join("catalogue.json")).unwrap();
    let path = fs::read_dir(&store)
        .unwrap()
        .map(|x| x.unwrap().path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("record-realism-")
        })
        .unwrap();
    fs::write(path, editor).unwrap();
    assert!(history::open(&store, Mode::Realism, "snapshot-test").is_err());
}

#[test]
fn bounded_capacity_and_aborted_stage_preserve_committed_records() {
    let dir = tempfile::tempdir().unwrap();
    fixtures(dir.path());
    let store = dir.path().join("native");
    initialize(&store);
    let mut original: Value = serde_json::from_str(&raw(dir.path(), "realism")).unwrap();
    for i in 0..=10 {
        let id = format!("snapshot-{i}");
        original["id"] = id.clone().into();
        original["snapshot"]["id"] = id.clone().into();
        original["sourceSha256"] = format!("{i:064x}").into();
        for p in original["snapshot"]["players"].as_array_mut().unwrap() {
            p["id"] = format!("{id}:{}", p["nativeId"]).into();
        }
        let raw = original.to_string();
        let t = token(&store, Mode::Realism);
        let r = stage(&store, &t, Mode::Realism, &raw);
        if i < 10 {
            saved(history::commit(&store, &t, Mode::Realism, &r, None, None).unwrap());
        } else {
            assert!(matches!(
                history::commit(&store, &t, Mode::Realism, &r, None, None),
                Err(SessionError::StorageLimit)
            ));
            history::abort(&store, &t, Mode::Realism, &r).unwrap();
            assert!(!store.join("stage-realism.json").exists());
        }
    }
    assert_eq!(
        history::read(&store, Mode::Realism).unwrap().items.len(),
        10
    );
    assert!(
        history::read(&store, Mode::Editor)
            .unwrap()
            .items
            .is_empty()
    );
}

#[test]
fn maximum_projection_is_staged_and_reopened_without_loading_a_pair() {
    let dir = tempfile::tempdir().unwrap();
    fixtures(dir.path());
    let store = dir.path().join("native");
    initialize(&store);
    let mut record: Value = serde_json::from_str(&raw(dir.path(), "realism")).unwrap();
    let players = record["snapshot"]["players"].as_array().unwrap().clone();
    record["snapshot"]["players"] = Value::Array(Vec::new());
    for coverage in record["snapshot"]["captureCoverage"]
        .as_array_mut()
        .unwrap()
    {
        coverage["observedRecordCount"] = 5_000.into();
        coverage["matches"] = 5_000.into();
    }
    let header = record.to_string();
    let (prefix, suffix) = header.split_once("\"players\":[]").unwrap();
    let mut projection = String::with_capacity(history::MAX_PROJECTION_BYTES);
    projection.push_str(prefix);
    projection.push_str("\"players\":[");
    for i in 1..=10_000 {
        let mut player = players[usize::from(i > 5_000)].clone();
        player["nativeId"] = i.into();
        player["id"] = format!("snapshot-test:{i}").into();
        if i > 1 {
            projection.push(',');
        }
        projection.push_str(&player.to_string());
    }
    projection.push(']');
    projection.push_str(suffix);
    assert!(projection.len() <= history::MAX_PROJECTION_BYTES);
    let t = token(&store, Mode::Realism);
    let r = stage(&store, &t, Mode::Realism, &projection);
    let binding = ArchiveBinding {
        sha256: format!("{:x}", Sha256::digest(projection.as_bytes())),
        realism_sha256: None,
    };
    let summary = saved(history::commit_archive(&store, &t, Mode::Realism, &r, &binding).unwrap());
    assert_eq!(summary.player_count, 10_000);
    assert_eq!(
        history::open(&store, Mode::Realism, "snapshot-test")
            .unwrap()
            .unwrap(),
        projection
    );
    assert!(
        serde_json::to_vec(&history::read(&store, Mode::Realism).unwrap())
            .unwrap()
            .len()
            < 1024
    );
    println!("validated and reopened {} bytes", projection.len());
}

#[test]
fn mode_specific_consent_resume_and_atomic_migration() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fixtures(root);
    let store = root.join("native");
    let editor = raw(root, "editor");
    let realism = raw(root, "realism");
    let es: Summary = serde_json::from_str(&raw(root, "editor-summary")).unwrap();
    let rs: Summary = serde_json::from_str(&raw(root, "realism-summary")).unwrap();
    let t = token(&store, Mode::Editor);
    assert!(
        history::control(
            &store,
            &t,
            Mode::Realism,
            Control::Begin {
                summaries: vec![es.clone()]
            }
        )
        .is_err()
    );
    let e = stage(&store, &t, Mode::Editor, &editor);
    let r = stage(&store, &t, Mode::Realism, &realism);
    assert!(matches!(
        history::commit(&store, &t, Mode::Editor, &e, Some(&r), None),
        Err(SessionError::StorageConflict)
    ));
    let begun = history::control(
        &store,
        &t,
        Mode::Editor,
        Control::Begin {
            summaries: vec![es.clone()],
        },
    )
    .unwrap();
    assert_eq!(begun.pending, vec![es.clone()]);
    let realism_state = history::read(&store, Mode::Realism).unwrap();
    assert!(!realism_state.initialized);
    assert!(realism_state.pending.is_empty());
    let t = begun.token;
    let e = stage(&store, &t, Mode::Editor, &editor);
    let r = stage(&store, &t, Mode::Realism, &realism);
    assert!(matches!(
        history::commit(&store, &t, Mode::Editor, &e, Some(&r), None),
        Err(SessionError::StorageConflict)
    ));
    let mut wrong = es.clone();
    wrong.file_name = "Changed.json".into();
    assert!(matches!(
        history::commit(&store, &t, Mode::Editor, &e, Some(&r), Some(&wrong)),
        Err(SessionError::StorageConflict)
    ));
    saved(history::commit(&store, &t, Mode::Editor, &e, Some(&r), Some(&es)).unwrap());
    assert!(
        history::read(&store, Mode::Editor)
            .unwrap()
            .pending
            .is_empty()
    );
    let realism_state = history::read(&store, Mode::Realism).unwrap();
    assert!(!realism_state.initialized);
    assert_eq!(realism_state.items, vec![rs.clone()]);
    // The later Realism consent may deduplicate a sibling copied by Editor.
    let t = history::control(
        &store,
        &realism_state.token,
        Mode::Realism,
        Control::Begin {
            summaries: vec![rs.clone()],
        },
    )
    .unwrap()
    .token;
    let r = stage(&store, &t, Mode::Realism, &realism);
    assert!(
        matches!(history::commit(&store,&t,Mode::Realism,&r,None,Some(&rs)).unwrap(),SaveResult::Duplicate{summary} if summary==rs)
    );
    assert!(
        history::read(&store, Mode::Realism)
            .unwrap()
            .pending
            .is_empty()
    );
    assert_eq!(
        history::open(&store, Mode::Realism, "snapshot-test")
            .unwrap()
            .unwrap(),
        realism
    );
    assert_eq!(
        history::open(&store, Mode::Editor, "snapshot-test")
            .unwrap()
            .unwrap(),
        editor
    );
    assert_ne!(token(&store, Mode::Realism), t);

    // The explicit finish-partial decision is durable; existing native rows stay.
    let other = root.join("another");
    let t = token(&other, Mode::Realism);
    let s = history::control(
        &other,
        &t,
        Mode::Realism,
        Control::Begin {
            summaries: vec![rs],
        },
    )
    .unwrap();
    assert_eq!(
        history::read(&other, Mode::Realism).unwrap().pending.len(),
        1
    );
    let result = history::control(&other, &s.token, Mode::Realism, Control::FinishPartial).unwrap();
    assert!(result.initialized && result.pending.is_empty());
    assert!(!history::read(&other, Mode::Editor).unwrap().initialized);

    // A legacy Editor record with different caller declarations may add the
    // missing projection only after verified alignment to saved Realism.
    let upgrade = root.join("upgrade");
    let t = token(&upgrade, Mode::Realism);
    let t = history::control(
        &upgrade,
        &t,
        Mode::Realism,
        Control::Begin { summaries: vec![] },
    )
    .unwrap()
    .token;
    let r = stage(&upgrade, &t, Mode::Realism, &realism);
    saved(history::commit(&upgrade, &t, Mode::Realism, &r, None, None).unwrap());
    let legacy: Summary = serde_json::from_str(&raw(root, "changed-summary")).unwrap();
    let t = token(&upgrade, Mode::Editor);
    let t = history::control(
        &upgrade,
        &t,
        Mode::Editor,
        Control::Begin {
            summaries: vec![legacy.clone()],
        },
    )
    .unwrap()
    .token;
    let wrong = stage(&upgrade, &t, Mode::Editor, &raw(root, "changed"));
    assert!(matches!(
        history::commit(&upgrade, &t, Mode::Editor, &wrong, None, Some(&legacy)),
        Err(SessionError::StorageConflict)
    ));
    let aligned = stage(&upgrade, &t, Mode::Editor, &raw(root, "aligned"));
    assert!(
        matches!(history::commit(&upgrade, &t, Mode::Editor, &aligned, None, Some(&legacy)).unwrap(), SaveResult::Upgraded { summary } if summary.id == "snapshot-test")
    );
    assert!(
        history::read(&upgrade, Mode::Editor)
            .unwrap()
            .pending
            .is_empty()
    );
    assert_eq!(
        history::open(&upgrade, Mode::Realism, "snapshot-test")
            .unwrap()
            .unwrap(),
        realism
    );
}

#[test]
fn portable_mode_archives_are_exact_add_only_and_require_matching_realism() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fixtures(root);
    let store = root.join("native");
    initialize(&store);
    let editor = raw(root, "editor");
    let realism = raw(root, "realism");
    let e_binding: ArchiveBinding = serde_json::from_str(&raw(root, "editor-binding")).unwrap();
    let r_binding: ArchiveBinding = serde_json::from_str(&raw(root, "realism-binding")).unwrap();
    let t = token(&store, Mode::Editor);
    let e = stage(&store, &t, Mode::Editor, &editor);
    assert!(matches!(
        history::commit_archive(&store, &t, Mode::Editor, &e, &e_binding),
        Err(SessionError::StorageConflict)
    ));
    assert!(
        history::read(&store, Mode::Editor)
            .unwrap()
            .items
            .is_empty()
    );
    assert!(
        history::read(&store, Mode::Realism)
            .unwrap()
            .items
            .is_empty()
    );
    history::abort(&store, &t, Mode::Editor, &e).unwrap();
    let r = stage(&store, &t, Mode::Realism, &realism);
    assert!(matches!(
        history::commit_archive(&store, &t, Mode::Realism, &r, &e_binding),
        Err(SessionError::InvalidQuery)
    ));
    let mut bad = ArchiveBinding {
        sha256: "0".repeat(64),
        realism_sha256: None,
    };
    assert!(matches!(
        history::commit_archive(&store, &t, Mode::Realism, &r, &bad),
        Err(SessionError::InvalidQuery)
    ));
    let request = serde_json::json!({
        "mode": "realism", "expected": t, "primaryToken": r, "realismToken": null, "legacy": null,
        "archive": {"sha256": r_binding.sha256, "realismSha256": null}
    });
    let mut forged = request.clone();
    forged["realismToken"] = serde_json::json!("0".repeat(64));
    assert!(matches!(
        history::commit_request(&store, serde_json::from_value(forged).unwrap()),
        Err(SessionError::InvalidQuery)
    ));
    let mut unknown = request.clone();
    unknown["extra"] = serde_json::json!(true);
    assert!(serde_json::from_value::<history::CommitRequest>(unknown).is_err());
    saved(history::commit_request(&store, serde_json::from_value(request).unwrap()).unwrap());
    let t2 = token(&store, Mode::Editor);
    assert_ne!(t, t2);
    let e = stage(&store, &t2, Mode::Editor, &editor);
    assert!(matches!(
        history::commit_archive(&store, &t, Mode::Editor, &e, &e_binding),
        Err(SessionError::StorageConflict)
    ));
    bad.sha256 = e_binding.sha256.clone();
    bad.realism_sha256 = Some("0".repeat(64));
    assert!(matches!(
        history::commit_archive(&store, &t2, Mode::Editor, &e, &bad),
        Err(SessionError::StorageConflict)
    ));
    let wrong = stage(&store, &t2, Mode::Editor, &raw(root, "changed"));
    let wrong_binding = ArchiveBinding {
        sha256: format!("{:x}", Sha256::digest(raw(root, "changed").as_bytes())),
        realism_sha256: e_binding.realism_sha256.clone(),
    };
    assert!(matches!(
        history::commit_archive(&store, &t2, Mode::Editor, &wrong, &wrong_binding),
        Err(SessionError::StorageConflict)
    ));
    let e = stage(&store, &t2, Mode::Editor, &editor);
    saved(history::commit_archive(&store, &t2, Mode::Editor, &e, &e_binding).unwrap());
    let final_token = token(&store, Mode::Editor);
    let e = stage(&store, &final_token, Mode::Editor, &editor);
    assert!(matches!(
        history::commit_archive(&store, &final_token, Mode::Editor, &e, &e_binding),
        Err(SessionError::StorageConflict)
    ));
    let r = stage(&store, &final_token, Mode::Realism, &realism);
    assert!(matches!(
        history::commit_archive(&store, &final_token, Mode::Realism, &r, &r_binding),
        Err(SessionError::StorageConflict)
    ));
    assert_eq!(token(&store, Mode::Editor), final_token);
    for (mode, name, original) in [
        (Mode::Realism, "realism", realism),
        (Mode::Editor, "editor", editor),
    ] {
        let restored = history::open(&store, mode, "snapshot-test")
            .unwrap()
            .unwrap();
        assert_eq!(restored, original);
        fs::write(root.join(format!("{name}-restored.json")), restored).unwrap();
    }
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/generate-historical-library-fixtures.mjs")
            .arg(root)
            .arg("verify")
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn native_archive_path_index_and_export_preserve_exact_mode() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fixtures(root);
    let store = root.join("native");
    initialize(&store);
    let t = token(&store, Mode::Realism);
    let editor_path = root.join("editor-archive.json");
    let realism_path = root.join("realism-archive.json");
    assert!(matches!(
        history::read_archive_path(&editor_path, Mode::Realism),
        Err(SessionError::InvalidQuery)
    ));
    let editor = history::read_archive_path(&editor_path, Mode::Editor).unwrap();
    assert_eq!(
        editor.review(&store, &t),
        Err(SessionError::StorageConflict)
    );
    let r = history::read_archive_path(&realism_path, Mode::Realism).unwrap();
    r.review(&store, &t).unwrap();
    let id = saved(r.import(&store, &t).unwrap()).id;
    let new_token = token(&store, Mode::Realism);
    assert!(matches!(
        history::open_indexed(&store, Mode::Realism, &t, &id),
        Err(SessionError::StorageConflict)
    ));
    let open = history::open_indexed(&store, Mode::Realism, &new_token, &id).unwrap();
    assert_eq!(open.page("", 0).unwrap().total, 2);
    assert_eq!(open.page("synthetic club", 0).unwrap().total, 2);
    assert_eq!(open.page("43", 0).unwrap().rows[0].native_id, 43);
    assert_eq!(open.page("does not exist", 0).unwrap().total, 0);
    assert!(open.page("", 50).is_err());
    assert!(open.detail(99).is_err());
    let detail = open.detail(42).unwrap();
    assert_eq!(detail.row.name.as_deref(), Some("Synthetic Player 42"));
    assert_eq!(detail.attributes["passing"], None);
    assert_eq!(detail.age, None);
    assert_eq!(detail.nation, None);
    assert!(detail.positions.values().all(Option::is_none));
    let exported = history::export_archive(&store, Mode::Realism, &new_token, &id).unwrap();
    assert_eq!(
        format!("{}{}}}", exported.prefix, exported.raw),
        raw(root, "realism-archive")
    );
    assert!(matches!(
        history::read_archive_path(&realism_path, Mode::Realism)
            .unwrap()
            .review(&store, &new_token),
        Err(SessionError::StorageConflict)
    ));
    editor.review(&store, &new_token).unwrap();
    editor.import(&store, &new_token).unwrap();
    let t = token(&store, Mode::Editor);
    let open = history::open_indexed(&store, Mode::Editor, &t, &id).unwrap();
    let detail = open.detail(42).unwrap();
    assert_eq!(detail.attributes["passing"], Some(15));
    assert_eq!(detail.nation.as_deref(), Some("Synthetic Nation"));
    assert_eq!(detail.age, Some(1));
    let exported = history::export_archive(&store, Mode::Editor, &t, &id).unwrap();
    assert_eq!(
        format!("{}{}}}", exported.prefix, exported.raw),
        raw(root, "editor-archive")
    );
    assert_eq!(
        history::open(&store, Mode::Realism, &id).unwrap().unwrap(),
        raw(root, "realism")
    );
    // Rehashed, valid JSON with noncanonical number/whitespace cannot be restored by the browser.
    let source = raw(root, "realism");
    for noncanonical in [
        source.replacen("\"schemaVersion\":1", "\"schemaVersion\":1.0", 1),
        format!(" {source}"),
    ] {
        let tamper = root.join("tamper.json");
        let old_hash = format!("{:x}", Sha256::digest(source.as_bytes()));
        let new_hash = format!("{:x}", Sha256::digest(noncanonical.as_bytes()));
        let envelope = raw(root, "realism-archive")
            .replace(&old_hash, &new_hash)
            .replace(&source, &noncanonical);
        fs::write(&tamper, envelope).unwrap();
        assert!(matches!(
            history::read_archive_path(&tamper, Mode::Realism),
            Err(SessionError::InvalidQuery)
        ));
    }
    history::remove(&store, &t, Mode::Realism, &id).unwrap();
    for mode in [Mode::Realism, Mode::Editor] {
        assert!(history::read(&store, mode).unwrap().items.is_empty());
    }
}

#[test]
fn explicit_observation_pairs_match_typescript_and_keep_nulls() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fixtures(root);
    let store = root.join("native");
    initialize(&store);
    let mut observations = Vec::new();
    for mode in [Mode::Realism, Mode::Editor] {
        for suffix in ["archive", "second-archive"] {
            let archive = history::read_archive_path(
                &root.join(format!(
                    "{}-{suffix}.json",
                    if mode == Mode::Realism {
                        "realism"
                    } else {
                        "editor"
                    }
                )),
                mode,
            )
            .unwrap();
            archive.import(&store, &token(&store, mode)).unwrap();
        }
        let t = token(&store, mode);
        let first = history::open_indexed(&store, mode, &t, "snapshot-test")
            .unwrap()
            .observation(42)
            .unwrap();
        assert!(history::compare_observations(&first, &first).is_err());
        let second = history::open_indexed(&store, mode, &t, "snapshot-second").unwrap();
        assert_ne!(first.summary().career_label, second.summary().career_label);
        for uid in [42, 43] {
            let other = second.observation(uid).unwrap();
            let result = history::compare_observations(&first, &other).unwrap();
            let name = if mode == Mode::Realism {
                "realism"
            } else {
                "editor"
            };
            let mut expected: Value =
                serde_json::from_str(&raw(root, &format!("{name}-comparison-{uid}"))).unwrap();
            let mut actual = serde_json::to_value(result).unwrap();
            for field in ["attributes", "positions"] {
                for item in [&mut actual, &mut expected] {
                    item[field]
                        .as_array_mut()
                        .unwrap()
                        .sort_by_key(|x| x["key"].as_str().unwrap().to_owned());
                }
            }
            assert_eq!(actual, expected);
            if mode == Mode::Realism {
                assert!(
                    actual["attributes"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .chain(actual["positions"].as_array().unwrap())
                        .all(|f| f["difference"].is_null())
                );
            } else if uid == 43 {
                assert!(
                    actual["attributes"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|f| f["difference"] == 3)
                );
                assert!(
                    actual["attributes"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|f| f["difference"] == -11)
                );
                assert!(
                    actual["positions"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|f| f["difference"] == 17)
                );
            } else {
                assert!(
                    actual["positions"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|f| f["difference"].is_null())
                );
            }
        }
        observations.push(first);
    }
    assert!(history::compare_observations(&observations[0], &observations[1]).is_err());
}
