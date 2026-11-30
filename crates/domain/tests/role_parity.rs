use managerhub_domain::roles::{RoleTarget, analyze_roles, score_duty};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn assert_score(mut actual: Value, expected: &Value) {
    assert!(
        (actual["coverage"].as_f64().unwrap() - expected["coverage"].as_f64().unwrap()).abs()
            <= f64::EPSILON
    );
    actual["coverage"] = expected["coverage"].clone();
    assert_eq!(&actual, expected);
}

#[test]
fn role_catalogue_and_fits_match_reference_for_all_concrete_targets() {
    let dir = tempfile::tempdir().unwrap();
    let fixture = dir.path().join("roles.json");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        Command::new("node")
            .current_dir(root)
            .arg("tests/native/generate-role-fixtures.mjs")
            .arg(&fixture)
            .status()
            .unwrap()
            .success()
    );
    let cases: Vec<Value> = serde_json::from_slice(&fs::read(fixture).unwrap()).unwrap();
    assert_eq!(cases.len(), 16);
    for case in cases {
        let attributes = &case["attributes"];
        let value = |key: &str| attributes[key].as_u64().and_then(|v| u8::try_from(v).ok());
        let ranking = json!(analyze_roles("FM2013", value));
        let actual = ranking.as_array().unwrap();
        let expected = case["ranking"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len());
        for (actual, expected) in actual.iter().zip(expected) {
            assert_score(actual.clone(), expected);
        }
        for duty in case["duties"].as_array().unwrap() {
            let target: RoleTarget = serde_json::from_value(duty["target"].clone()).unwrap();
            assert_score(json!(score_duty("FM2013", &target, value)), &duty["result"]);
        }
    }
}

#[test]
fn invalid_targets_and_unknown_editions_are_not_scored() {
    let value = |_: &str| Some(20);
    assert!(analyze_roles("FM2014", value).is_empty());
    for target in [
        json!({"roleId":"goalkeeper","position":"DC","duty":"defend"}),
        json!({"roleId":"full-back","position":"DL","duty":"automatic"}),
        json!({"roleId":"unknown","position":"MC","duty":"support"}),
    ] {
        let target: RoleTarget = serde_json::from_value(target).unwrap();
        assert!(score_duty("FM2013", &target, |_| Some(20)).is_none());
    }
    let target: RoleTarget =
        serde_json::from_value(json!({"roleId":"poacher","position":"ST","duty":"attack"}))
            .unwrap();
    assert!(score_duty("FM2014", &target, |_| Some(20)).is_none());
}
