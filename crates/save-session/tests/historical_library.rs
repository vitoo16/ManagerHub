use managerhub_save_session::{
    SessionError,
    historical_library::{self as history, Mode, SaveResult, Summary},
};
use serde_json::Value;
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
fn saved(result: SaveResult) -> Summary {
    match result {
        SaveResult::Saved { summary } => summary,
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
    let t = token(&store, Mode::Realism);
    assert!(!history::read(&store, Mode::Editor).unwrap().exists);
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
        history::commit(&store, &t, Mode::Editor, &e, None),
        Err(SessionError::InvalidQuery)
    ));
    let r = stage(&store, &t, Mode::Realism, &realism);
    let wrong = stage(&store, &t, Mode::Editor, &raw(root, "changed"));
    assert!(matches!(
        history::commit(&store, &t, Mode::Editor, &wrong, Some(&r)),
        Err(SessionError::StorageConflict)
    ));
    let e = stage(&store, &t, Mode::Editor, &editor);
    let summary = saved(history::commit(&store, &t, Mode::Editor, &e, Some(&r)).unwrap());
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
    saved(history::commit(&store, &t, Mode::Realism, &r, None).unwrap());
    assert!(
        history::open(&store, Mode::Editor, "snapshot-test")
            .unwrap()
            .is_none()
    );
    let t = token(&store, Mode::Editor);
    let wrong = stage(&store, &t, Mode::Editor, &raw(root, "changed"));
    assert!(matches!(
        history::commit(&store, &t, Mode::Editor, &wrong, None),
        Err(SessionError::StorageConflict)
    ));
    let e = stage(&store, &t, Mode::Editor, &raw(root, "aligned"));
    saved(history::commit(&store, &t, Mode::Editor, &e, None).unwrap());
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
        matches!(history::commit(&store,&t,Mode::Editor,&e,None).unwrap(),SaveResult::Duplicate{summary} if summary.id=="snapshot-test")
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
            saved(history::commit(&store, &t, Mode::Realism, &r, None).unwrap());
        } else {
            assert!(matches!(
                history::commit(&store, &t, Mode::Realism, &r, None),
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
    let summary = saved(history::commit(&store, &t, Mode::Realism, &r, None).unwrap());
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
