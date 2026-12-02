use managerhub_domain::{
    development::{Scenario, allocate, evaluate},
    rca::RcaPlayerInput,
};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn compare(actual: &Value, expected: &Value, path: &str) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-10,
            "{path}: {a} != {b}"
        ),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{path}");
            for (key, value) in b {
                compare(
                    a.get(key)
                        .unwrap_or_else(|| panic!("{path}: missing {key}")),
                    value,
                    &format!("{path}.{key}"),
                );
            }
        }
        _ => assert_eq!(actual, expected, "{path}"),
    }
}

#[test]
fn all_concrete_development_roles_and_allocations_match_browser() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("development.json");
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/generate-development-fixtures.mjs")
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    let fixture: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() > 200);
    for (i, case) in cases.iter().enumerate() {
        let player: RcaPlayerInput = serde_json::from_value(case["player"].clone()).unwrap();
        let scenario: Scenario = serde_json::from_value(case["scenario"].clone()).unwrap();
        let build = case["build"].as_str();
        let editor = case["mode"] == "editor";
        compare(
            &json!(evaluate(&player, Some("FM2013"), build, &scenario, editor)),
            &case["result"],
            &format!("case {i} result"),
        );
        compare(
            &json!(allocate(
                &player,
                Some("FM2013"),
                build,
                &scenario,
                case["points"].as_u64().unwrap() as u8
            )),
            &case["allocation"],
            &format!("case {i} allocation"),
        );
    }
    eprintln!(
        "Development evaluation and allocation pairs: {}",
        cases.len()
    );
}

#[test]
fn invalid_scenarios_do_not_create_allocation() {
    let player: RcaPlayerInput =
        serde_json::from_value(json!({"attributes":{"passing":10}})).unwrap();
    let mut scenario:Scenario=serde_json::from_value(json!({"target":{"roleId":"central-midfielder","position":"MC","duty":"support"},"benchmark":16,"overrides":{"passing":9},"locked":[]})).unwrap();
    assert_eq!(
        evaluate(&player, Some("FM2013"), None, &scenario, false)
            .unwrap()
            .rejected,
        ["passing"]
    );
    assert!(allocate(&player, Some("FM2013"), None, &scenario, 5).is_none());
    scenario.overrides.clear();
    assert!(allocate(&player, Some("FM2013"), None, &scenario, 0).is_none());
    assert!(allocate(&player, Some("FM2013"), None, &scenario, 41).is_none());
    assert!(evaluate(&player, Some("FM2026"), None, &scenario, false).is_none());
    scenario.locked = vec!["passing".into(), "passing".into()];
    assert!(evaluate(&player, Some("FM2013"), None, &scenario, false).is_none());
}
