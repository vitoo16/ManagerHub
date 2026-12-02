use managerhub_domain::tactical::{Scenario, analyze};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

#[test]
fn tactical_diagnostics_adjustments_and_advisor_match_browser_oracle() {
    let dir = tempfile::tempdir().unwrap();
    let fixture = dir.path().join("tactical.json");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        Command::new("node")
            .current_dir(root)
            .arg("tests/native/generate-tactical-fixtures.mjs")
            .arg(&fixture)
            .status()
            .unwrap()
            .success()
    );
    let cases: Vec<Value> = serde_json::from_slice(&fs::read(fixture).unwrap()).unwrap();
    let mut adjustments = 0;
    for case in &cases {
        let scenario: Scenario = serde_json::from_value(case["scenario"].clone()).unwrap();
        let report = analyze(&scenario, case["complete"].as_bool().unwrap()).unwrap();
        adjustments += report.alternatives.len();
        assert_eq!(
            json!(report),
            case["report"],
            "scenario {}",
            case["scenario"]
        );
    }
    assert_eq!(cases.len(), 492);
    assert!(adjustments > 100);
    eprintln!(
        "{} tactical reports and {adjustments} alternatives",
        cases.len()
    );
}

#[test]
fn malformed_scenario_is_rejected_even_with_incomplete_xi() {
    let scenario = json!({"formation":"4-3-3","placements":{"possession":{"unknown":{"x":1,"y":1}},"defending":{}},"instructions":{"width":"balanced","tempo":"balanced","pressing":"balanced","defensiveLine":"balanced"}});
    let decoded: Scenario = serde_json::from_value(scenario.clone()).unwrap();
    assert!(analyze(&decoded, true).is_none());
    assert!(analyze(&decoded, false).is_none());
    let mut invalid = scenario;
    invalid["placements"]["possession"] = json!({"gk":{"x":20,"y":19}});
    assert!(analyze(&serde_json::from_value(invalid).unwrap(), true).is_none());
}
