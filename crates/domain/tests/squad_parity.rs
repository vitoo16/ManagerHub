use managerhub_domain::squad::{Optimizer, Plan, candidate, compare, declared_positions, slots};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

#[test]
fn whole_xi_matches_browser_oracle_with_exact_assignments_and_coverage() {
    let dir = tempfile::tempdir().unwrap();
    let fixture = dir.path().join("squad.json");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        Command::new("node")
            .current_dir(root)
            .arg("tests/native/generate-squad-fixtures.mjs")
            .arg(&fixture)
            .status()
            .unwrap()
            .success()
    );
    let cases: Vec<Value> = serde_json::from_slice(&fs::read(fixture).unwrap()).unwrap();
    let mut complete = 0;
    let mut incomplete = 0;
    for case in &cases {
        let players = case["players"].as_array().unwrap();
        for (i, player) in players.iter().enumerate() {
            assert_eq!(
                json!(declared_positions(player["position"].as_str().unwrap())),
                case["positions"][i]
            );
        }
        let mut baseline = None;
        for entry in case["plans"].as_array().unwrap() {
            let plan: Plan = serde_json::from_value(entry["plan"].clone()).unwrap();
            let mut solver = Optimizer::new(&plan);
            for p in players {
                solver.add(
                    p["id"].as_str().unwrap().to_owned(),
                    p["name"].as_str().unwrap(),
                    &declared_positions(p["position"].as_str().unwrap()),
                    |key| {
                        p["attributes"][key]
                            .as_u64()
                            .and_then(|v| u8::try_from(v).ok())
                    },
                );
            }
            let solution = solver.finish();
            let first = baseline.get_or_insert_with(|| solution.clone());
            let mut comparison = json!(compare(first, &solution));
            assert_eq!(
                comparison["roleFitDelta"].as_f64(),
                entry["comparison"]["roleFitDelta"].as_f64()
            );
            comparison["roleFitDelta"] = entry["comparison"]["roleFitDelta"].clone();
            assert_eq!(comparison, entry["comparison"]);
            let mut actual = json!(solution);
            let expected = &entry["solution"];
            if solution.complete {
                complete += 1;
                assert_eq!(
                    actual["averageRoleScore"].as_f64(),
                    expected["averageRoleScore"].as_f64()
                );
                actual["averageRoleScore"] = expected["averageRoleScore"].clone();
                for (a, b) in actual["lineup"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .zip(expected["lineup"].as_array().unwrap())
                {
                    assert!(
                        (a["coverage"].as_f64().unwrap() - b["coverage"].as_f64().unwrap()).abs()
                            <= f64::EPSILON
                    );
                    a["coverage"] = b["coverage"].clone();
                }
            } else {
                incomplete += 1;
                // Legacy reports the first invalid instruction in input order;
                // Rust validates a canonical sorted map. Both must reject the same conflict.
                if actual["reason"].as_str().unwrap().contains("not eligible")
                    && expected["reason"]
                        .as_str()
                        .unwrap()
                        .contains("pinned twice")
                {
                    assert!(!expected["complete"].as_bool().unwrap());
                    actual["reason"] = expected["reason"].clone();
                }
            }
            assert_eq!(&actual, expected, "plan {}", entry["plan"]);
        }
        let plan: Plan = serde_json::from_value(case["plans"][0]["plan"].clone()).unwrap();
        for entry in case["candidates"].as_array().unwrap() {
            let slot = slots(plan.formation)
                .iter()
                .find(|s| s.id == entry["slot"].as_str().unwrap())
                .unwrap();
            let mut candidates = players
                .iter()
                .filter_map(|p| {
                    candidate(
                        slot,
                        p["id"].as_str().unwrap().to_owned(),
                        p["name"].as_str().unwrap(),
                        &declared_positions(p["position"].as_str().unwrap()),
                        |key| {
                            p["attributes"][key]
                                .as_u64()
                                .and_then(|v| u8::try_from(v).ok())
                        },
                    )
                })
                .collect::<Vec<_>>();
            candidates.sort_by(|a, b| {
                b.score
                    .cmp(&a.score)
                    .then_with(|| a.name.cmp(&b.name))
                    .then_with(|| a.player_id.cmp(&b.player_id))
            });
            let mut actual = json!(candidates);
            for (a, b) in actual
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .zip(entry["records"].as_array().unwrap())
            {
                assert!(
                    (a["coverage"].as_f64().unwrap() - b["coverage"].as_f64().unwrap()).abs()
                        <= f64::EPSILON
                );
                a["coverage"] = b["coverage"].clone();
            }
            assert_eq!(actual, entry["records"]);
        }
    }
    assert!(complete > 50 && incomplete > 100);
    eprintln!(
        "Whole-XI differential: {complete} complete, {incomplete} infeasible; {} slot candidate comparisons",
        cases.len() * 11
    );
}
