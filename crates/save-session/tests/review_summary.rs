use managerhub_save_session::{ManualMatchReview, summarize_manual_reviews};
use serde::Deserialize;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[derive(Deserialize)]
struct Case {
    inputs: Vec<ManualMatchReview>,
    expected: Value,
}

#[test]
fn manual_review_summary_matches_browser_unicode_and_missingness_contract() {
    let dir = tempfile::tempdir().unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/validate-review-summary.mjs")
            .arg(dir.path())
            .status()
            .unwrap()
            .success()
    );
    let cases: Vec<Case> =
        serde_json::from_slice(&fs::read(dir.path().join("summary-cases.json")).unwrap()).unwrap();
    for case in cases {
        assert_eq!(
            serde_json::to_value(summarize_manual_reviews(&case.inputs)).unwrap(),
            case.expected
        );
    }
}
