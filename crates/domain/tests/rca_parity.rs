use managerhub_domain::rca::{
    RcaPlayerInput, attribute_weight, evaluate_player_rca, remaining_potential,
};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn compare(actual: &Value, expected: &Value, path: &str) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-10,
            "{path}: {actual} != {expected}"
        ),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}");
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{index}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{path}");
            for (key, expected) in b {
                compare(
                    a.get(key)
                        .unwrap_or_else(|| panic!("{path}: missing {key}")),
                    expected,
                    &format!("{path}.{key}"),
                );
            }
        }
        _ => assert_eq!(actual, expected, "{path}"),
    }
}

#[test]
fn advisory_rca_reports_match_browser_oracle() {
    let dir = tempfile::tempdir().unwrap();
    let fixture = dir.path().join("rca.json");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        Command::new("node")
            .current_dir(root)
            .arg("tests/native/generate-rca-fixtures.mjs")
            .arg(&fixture)
            .status()
            .unwrap()
            .success()
    );
    let manifest: Value = serde_json::from_slice(&fs::read(fixture).unwrap()).unwrap();
    let cases = manifest["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 462);
    for (index, case) in cases.iter().enumerate() {
        let player: RcaPlayerInput = serde_json::from_value(case["player"].clone()).unwrap();
        let options = &case["options"];
        let actual = evaluate_player_rca(
            &player,
            options["edition"].as_str(),
            options["build"].as_str(),
            options["targetPositionOverride"].as_str(),
        );
        compare(&json!(actual), &case["expected"], &format!("case {index}"));
        assert_eq!(json!(remaining_potential(&player)), case["remaining"]);
    }
    let weights = manifest["weights"].as_array().unwrap();
    for case in weights {
        compare(
            &json!(attribute_weight(
                case["position"].as_str().unwrap(),
                case["attribute"].as_str().unwrap(),
                Some("FM2013"),
                Some("13.3.3")
            )),
            &case["expected"],
            "weight",
        );
    }
    assert_eq!(
        attribute_weight("SW", "passing", Some("FM2026"), Some("26.3.2")),
        None
    );
    assert_eq!(
        attribute_weight("ST", "passing", Some("FM2013"), None),
        None
    );
    eprintln!(
        "RCA report comparisons: {}, reference weight comparisons: {}",
        cases.len(),
        weights.len()
    );
}
