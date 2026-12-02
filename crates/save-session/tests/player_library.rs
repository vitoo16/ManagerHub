use managerhub_save_session::player_library::{self, Control, Summary};
use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn oracle(root: &Path, action: &str) {
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .args(["tests/native/validate-player-library-ipc.mjs", action])
            .arg(root)
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn native_roster_roundtrip_preserves_browser_parser_and_fingerprint() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    oracle(root, "generate");
    let original = fs::read_to_string(root.join("original.json")).unwrap();
    let summary: Summary =
        serde_json::from_slice(&fs::read(root.join("summary.json")).unwrap()).unwrap();
    let store = root.join("native");
    let begun = player_library::control(
        &store,
        None,
        Control::Begin {
            summaries: vec![summary],
        },
    )
    .unwrap();
    let wire = serde_json::to_value(begun).unwrap();
    let saved = player_library::save(&store, wire["token"].as_str(), &original, true).unwrap();
    let opened = player_library::open(&store, "legacy-uuid").unwrap();
    fs::write(root.join("restored.json"), opened).unwrap();
    fs::write(
        root.join("snapshot.json"),
        serde_json::to_vec(&saved).unwrap(),
    )
    .unwrap();
    let snapshot: Value =
        serde_json::to_value(player_library::read(&store).unwrap().unwrap()).unwrap();
    assert_eq!(snapshot, serde_json::to_value(saved).unwrap());
    oracle(root, "verify");
}

#[test]
fn portable_archive_roundtrip_preserves_browser_parser_and_fingerprint() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    oracle(root, "generate");
    let original = fs::read_to_string(root.join("original.json")).unwrap();
    let sha = fs::read_to_string(root.join("archive-sha.txt")).unwrap();
    let store = root.join("native");
    let saved = player_library::import_archive(&store, None, &original, &sha).unwrap();
    fs::write(
        root.join("restored.json"),
        player_library::open(&store, "legacy-uuid").unwrap(),
    )
    .unwrap();
    fs::write(
        root.join("snapshot.json"),
        serde_json::to_vec(&saved).unwrap(),
    )
    .unwrap();
    oracle(root, "verify");
}
