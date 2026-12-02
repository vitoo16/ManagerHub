use managerhub_save_session::inspection_library;
use std::{fs, path::Path, process::Command};

#[test]
fn browser_archive_is_accepted_by_native_store_and_roundtrips() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let run = |action: &str| {
        assert!(
            Command::new("node")
                .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .args(["tests/native/validate-inspection-archive.mjs", action])
                .arg(root)
                .status()
                .unwrap()
                .success()
        );
    };
    run("generate");
    let archive = fs::read_to_string(root.join("archive.json")).unwrap();
    let store = root.join("native");
    let raw = format!(r#"{{"kind":"import","archive":{archive}}}"#);
    let saved = inspection_library::change(&store, None, &raw).unwrap();
    let reopened = inspection_library::read(&store).unwrap().unwrap();
    assert_eq!(reopened.token, saved.token);
    fs::write(
        root.join("snapshot.json"),
        serde_json::to_vec(&reopened).unwrap(),
    )
    .unwrap();
    run("verify");
}
