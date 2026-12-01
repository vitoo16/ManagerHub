use managerhub_domain::set_piece::plan;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path, process::Command};

#[derive(Deserialize)]
struct Player {
    id: String,
    name: String,
    attributes: BTreeMap<String, u8>,
}

#[test]
fn set_piece_routines_match_browser_specialists_and_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let fixture = dir.path().join("set-pieces.json");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        Command::new("node")
            .current_dir(root)
            .arg("tests/native/generate-set-piece-fixtures.mjs")
            .arg(&fixture)
            .status()
            .unwrap()
            .success()
    );
    let cases: Vec<Value> = serde_json::from_slice(&fs::read(fixture).unwrap()).unwrap();
    let mut incomplete = 0;
    for case in &cases {
        let routine = case["routine"].as_str().unwrap();
        let preferences = serde_json::from_value(case["preferences"].clone()).unwrap();
        let players: Vec<Player> = serde_json::from_value(case["players"].clone()).unwrap();
        let facts: Vec<_> = players
            .iter()
            .map(|p| {
                (p.id.as_str(), p.name.as_str(), |key: &str| {
                    p.attributes.get(key).copied()
                })
            })
            .collect();
        let actual = json!(plan(routine, &preferences, &facts).unwrap());
        assert_eq!(actual, case["expected"], "{routine}, {preferences:?}");
        if actual["complete"] == false {
            incomplete += 1;
        }
    }
    assert_eq!(cases.len(), 864);
    assert!(incomplete > 0);
    eprintln!(
        "{} exact set piece plans including {incomplete} incomplete assignments",
        cases.len()
    );
}
