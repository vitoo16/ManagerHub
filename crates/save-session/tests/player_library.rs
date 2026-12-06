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
    let archive = player_library::read_archive_path(&root.join("archive.json")).unwrap();
    let store = root.join("native");
    assert!(!archive.review(&store, None).unwrap().duplicate);
    let saved = archive.import(&store, None).unwrap();
    let exported = player_library::export_archive(&store, "legacy-uuid", &saved.token).unwrap();
    assert_eq!(
        exported,
        fs::read_to_string(root.join("archive.json")).unwrap()
    );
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

#[test]
fn imported_role_analysis_and_rankings_match_typescript() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    oracle(root, "generate");
    let archive = player_library::read_archive_path(&root.join("archive.json")).unwrap();
    let store = root.join("native");
    let id = archive.summary.id.clone();
    let saved = archive.import(&store, None).unwrap();
    let mut roster = player_library::open_roster(&store, &id, &saved.token).unwrap();
    let details: Vec<_> = roster
        .page("", 0)
        .unwrap()
        .rows
        .iter()
        .map(|row| {
            let detail = roster.detail(&row.id).unwrap();
            serde_json::json!({"id": row.id, "roles":detail.roles})
        })
        .collect();
    let rankings: Vec<_> = managerhub_domain::roles::role_choices()
        .filter(|r| r.baseline)
        .map(|role| {
            let page = roster.ranked_page("", 0, role.id).unwrap();
            let rows: Vec<_> = page
                .rows
                .iter()
                .map(|row| {
                    let fit = row.role_fit.unwrap();
                    serde_json::json!({"id":row.id, "score":fit.score, "coverage":fit.coverage})
                })
                .collect();
            serde_json::json!({"role":role.id,"rows":rows})
        })
        .collect();
    fs::write(
        root.join("role-analysis.json"),
        serde_json::to_vec(&serde_json::json!({"details":details,"rankings":rankings})).unwrap(),
    )
    .unwrap();
    oracle(root, "verify-role-analysis");
}

#[test]
fn native_direct_player_files_match_typescript_and_export_portable_archives() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let run = |action| {
        assert!(
            Command::new("node")
                .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .args(["tests/native/player-file-import-oracle.mjs", action])
                .arg(root)
                .status()
                .unwrap()
                .success()
        );
    };
    run("generate");
    let store = root.join("native");
    let mut token = None;
    for file in [
        "all.csv",
        "simple.tsv",
        "table.html",
        "omitted.htm",
        "names.csv",
    ] {
        let path = root.join(file);
        let original = fs::read(&path).unwrap();
        let archive = player_library::read_export_path(&path, "2026-12-05T08:00:00.000Z").unwrap();
        let id = archive.summary.id.clone();
        let review = archive.review(&store, token.as_deref()).unwrap();
        assert!(!review.duplicate);
        let saved = archive.import(&store, token.as_deref()).unwrap();
        let raw = player_library::open(&store, &id).unwrap();
        let data: Value = serde_json::from_str(&raw).unwrap();
        let dataset: Value =
            serde_json::from_slice(&fs::read(root.join(format!("{file}.expected.json"))).unwrap())
                .unwrap();
        assert_eq!(data["dataset"], dataset, "{file}");
        assert_eq!(
            serde_json::to_value(review.warnings).unwrap(),
            dataset["warnings"]
        );
        let exported = player_library::export_archive(&store, &id, &saved.token).unwrap();
        fs::write(root.join(format!("{file}.archive.json")), exported).unwrap();
        token = Some(saved.token);
        assert_eq!(fs::read(&path).unwrap(), original);
        let duplicate =
            player_library::read_export_path(&path, "2026-12-05T08:00:00.000Z").unwrap();
        assert!(
            duplicate
                .review(&store, token.as_deref())
                .unwrap()
                .duplicate
        );
    }
    run("verify");
    if std::env::var_os("MH_TEST_HTML_BROWSER").is_some() {
        run("verify-html-browser");
    }
}

#[test]
fn direct_player_files_reject_malformed_limits_and_hidden_data() {
    use managerhub_save_session::SessionError;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let ts = "2026-12-05T08:00:00.000Z";
    let path = root.join("bad.csv");
    for bad in [
        "Name,Pas\n\"open,15",
        "Name,Pas\n\"A\"x,15",
        "Name,Pas\n—,15",
        "No Name Here,Pas\nA,15",
        "Name,Pas\nA,\0",
    ] {
        fs::write(&path, bad).unwrap();
        assert!(
            player_library::read_export_path(&path, ts).is_err(),
            "{bad:?}"
        );
    }
    fs::write(&path, [0xff, 0xff]).unwrap();
    assert!(player_library::read_export_path(&path, ts).is_err());
    fs::write(&path, format!("Name,{}\nA,15", vec!["Pas"; 160].join(","))).unwrap();
    assert!(matches!(
        player_library::read_export_path(&path, ts),
        Err(SessionError::StorageLimit)
    ));
    fs::write(&path, format!("Name,Pas\n{}", "A,15\n".repeat(20_001))).unwrap();
    assert!(matches!(
        player_library::read_export_path(&path, ts),
        Err(SessionError::StorageLimit)
    ));
    fs::write(&path, format!("Name,Pas\n{}", "A,15\n".repeat(20_000))).unwrap();
    let maximum = player_library::read_export_path(&path, ts).unwrap();
    assert_eq!(maximum.summary.player_count, 20_000);
    let store = root.join("native");
    let id = maximum.summary.id.clone();
    let saved = maximum.import(&store, None).unwrap();
    let mut opened = player_library::open_roster(&store, &id, &saved.token).unwrap();
    assert_eq!(opened.page("", 19_950).unwrap().rows.len(), 50);
    let first = opened.ranked_page("", 0, "advanced-forward").unwrap();
    let last = opened.ranked_page("", 19_950, "advanced-forward").unwrap();
    assert_eq!(first.total, 20_000);
    assert_eq!(last.total, 20_000);
    assert_eq!(last.rows.len(), 50);
    assert_eq!(last.rows.last().unwrap().id, "export-row-20000");
    assert!(
        first
            .rows
            .iter()
            .chain(&last.rows)
            .all(|r| r.role_fit.unwrap().score.is_none())
    );
    let html = root.join("nested.html");
    fs::write(&html,"<table><tr><td>Name</td><td>Pas</td></tr><tr><td>A<table><tr><td>fake</td></tr></table></td><td>15</td></tr></table>").unwrap();
    assert!(player_library::read_export_path(&html, ts).is_err());
    let html = root.join("active.html");
    fs::write(&html,"<script>const fake='<table><tr><td>Name</td><td>PA</td></tr><tr><td>Fake</td><td>200</td></tr></table>';</script><iframe><table><tr><td>Name</td><td>PA</td></tr></table></iframe>").unwrap();
    assert!(player_library::read_export_path(&html, ts).is_err());
    let fm = root.join("not-an-export.fm");
    fs::write(&fm, "Name,Pas\nA,15").unwrap();
    assert!(matches!(
        player_library::read_export_path(&fm, ts),
        Err(SessionError::InvalidPath)
    ));
    let oversized = root.join("huge.csv");
    fs::File::create(&oversized)
        .unwrap()
        .set_len(36_000_001)
        .unwrap();
    assert!(matches!(
        player_library::read_export_path(&oversized, ts),
        Err(SessionError::StorageLimit)
    ));
}

#[test]
fn imported_planning_uses_canonical_squad_and_recruitment_oracles() {
    use managerhub_domain::squad::Formation;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let run = |action| {
        assert!(
            Command::new("node")
                .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .args(["tests/native/player-planning-oracle.mjs", action])
                .arg(root)
                .status()
                .unwrap()
                .success()
        );
    };
    run("generate");
    let cases: Vec<Value> =
        serde_json::from_slice(&fs::read(root.join("planning-cases.json")).unwrap()).unwrap();
    let store = root.join("native");
    let mut token = None;
    for key in ["mixed", "limited", "sparse", "formula"] {
        let archive =
            player_library::read_archive_path(&root.join(format!("{key}.archive.json"))).unwrap();
        let snapshot = archive.import(&store, token.as_deref()).unwrap();
        token = Some(snapshot.token);
    }
    let token = token.unwrap();
    let mut actual = Vec::new();
    // Open at most one decoded roster at a time, exercising the real archive path.
    for case in cases {
        let key = case["key"].as_str().unwrap();
        let id = case["id"].as_str().unwrap();
        let formation: Formation = serde_json::from_value(case["formation"].clone()).unwrap();
        let club = case["club"].as_str();
        let roster = player_library::open_roster(&store, key, &token).unwrap();
        let result = roster.analyze_planning(id, formation, club).unwrap();
        actual.push(result);
    }
    fs::write(
        root.join("planning-actual.json"),
        serde_json::to_vec(&actual).unwrap(),
    )
    .unwrap();
    use managerhub_domain::squad::Plan;
    use managerhub_save_session::SessionError;
    let cases: Vec<Value> =
        serde_json::from_slice(&fs::read(root.join("squad-cases.json")).unwrap()).unwrap();
    let mut actual = Vec::new();
    for case in cases {
        let roster =
            player_library::open_roster(&store, case["key"].as_str().unwrap(), &token).unwrap();
        let plans: [Plan; 2] = serde_json::from_value(case["plans"].clone()).unwrap();
        actual.push(
            roster
                .evaluate_imported_squad(&store, &token, &plans, case["club"].as_str())
                .unwrap(),
        );
    }
    fs::write(
        root.join("squad-actual.json"),
        serde_json::to_vec(&actual).unwrap(),
    )
    .unwrap();
    // Every existing A/B scenario gets a separate, source-bound reserve report.
    let reserve_cases: Vec<Value> =
        serde_json::from_slice(&fs::read(root.join("squad-cases.json")).unwrap()).unwrap();
    let mut reserve_results = Vec::new();
    let mut trial_results = Vec::new();
    for case in reserve_cases {
        let roster =
            player_library::open_roster(&store, case["key"].as_str().unwrap(), &token).unwrap();
        let plans: [Plan; 2] = serde_json::from_value(case["plans"].clone()).unwrap();
        for (index, plan) in plans.iter().enumerate() {
            let active = if index == 0 {
                MatchdayPlanKey::A
            } else {
                MatchdayPlanKey::B
            };
            let club = case["club"].as_str();
            let reserves = roster
                .imported_reserves(&store, &token, plan, club, active)
                .unwrap();
            if let Some(depth) = &reserves.depth {
                for row in &depth.rows {
                    for candidate in &row.candidates {
                        let slot_id = &row.starter.slot.id;
                        let reserve_id = &candidate.player_id;
                        let result = roster
                            .imported_reserve_trial(
                                &store,
                                &token,
                                player_library::ReserveTrialRequest {
                                    plan,
                                    club,
                                    active,
                                    slot_id,
                                    reserve_id,
                                },
                            )
                            .unwrap();
                        let report = result.report.as_ref().unwrap();
                        assert!(report.solution.complete);
                        assert_eq!(report.comparison.changed_slots, Some(1));
                        assert_eq!(report.incoming.len(), 1);
                        assert_eq!(&report.incoming[0].player_id, reserve_id);
                        assert_eq!(&report.incoming[0].slot.id, slot_id);
                        trial_results.push(serde_json::json!({"caseIndex":reserve_results.len(),"slotId":slot_id,"reserveId":reserve_id,"result":result}));
                    }
                }
            }
            reserve_results.push(reserves);
        }
    }
    assert!(!trial_results.is_empty());
    fs::write(
        root.join("reserve-actual.json"),
        serde_json::to_vec(&reserve_results).unwrap(),
    )
    .unwrap();
    fs::write(
        root.join("reserve-trial-actual.json"),
        serde_json::to_vec(&trial_results).unwrap(),
    )
    .unwrap();
    let candidate_cases: Vec<(String, String, String, String, Option<String>)> =
        serde_json::from_slice(&fs::read(root.join("candidate-cases.json")).unwrap()).unwrap();
    let mut results = Vec::new();
    for (key, formation, slot, query, club) in candidate_cases {
        let roster = player_library::open_roster(&store, &key, &token).unwrap();
        let formation: Formation = serde_json::from_value(Value::String(formation)).unwrap();
        results.push(
            roster
                .imported_squad_candidates(
                    &store,
                    &token,
                    formation,
                    &slot,
                    &query,
                    club.as_deref(),
                )
                .unwrap(),
        );
    }
    fs::write(
        root.join("candidate-actual.json"),
        serde_json::to_vec(&results).unwrap(),
    )
    .unwrap();
    use managerhub_save_session::player_library::ImportedSquadStorageAction as Storage;
    let mut formula = player_library::open_roster(&store, "formula", &token).unwrap();
    let csv_plans: [Plan; 2] =
        serde_json::from_slice(&fs::read(root.join("csv-plans.json")).unwrap()).unwrap();
    let output = tempfile::tempdir().unwrap();
    let csv = output.path().join("plans.csv");
    let artifact_root = root.join("artifacts");
    assert!(
        formula
            .imported_squad_storage(
                &store,
                &artifact_root,
                &token,
                Storage::ExportCsv {
                    club: None,
                    plans: Box::new(csv_plans.clone()),
                    path: csv.clone()
                }
            )
            .unwrap()
            .exported
    );
    let bytes = fs::read(&csv).unwrap();
    fs::write(root.join("squad-report.csv"), &bytes).unwrap();
    assert!(
        formula
            .imported_squad_storage(
                &store,
                &artifact_root,
                &token,
                Storage::ExportCsv {
                    club: None,
                    plans: Box::new(csv_plans.clone()),
                    path: csv.clone()
                }
            )
            .is_err()
    );
    assert_eq!(fs::read(&csv).unwrap(), bytes);
    assert!(
        formula
            .imported_squad_storage(
                &store,
                &artifact_root,
                &token,
                Storage::ExportCsv {
                    club: None,
                    plans: Box::new(csv_plans.clone()),
                    path: root.join("blocked.csv")
                }
            )
            .is_err()
    );
    assert!(!root.join("blocked.csv").exists());
    let club_csv = output.path().join("club.csv");
    assert!(
        formula
            .imported_squad_storage(
                &store,
                &artifact_root,
                &token,
                Storage::ExportCsv {
                    plans: Box::new(csv_plans),
                    club: Some("Home".into()),
                    path: club_csv.clone()
                }
            )
            .unwrap()
            .exported
    );
    fs::copy(&club_csv, root.join("club-squad-report.csv")).unwrap();
    run("verify");
    let mut roster = player_library::open_roster(&store, "mixed", &token).unwrap();
    let empty = Plan {
        formation: Formation::FourThreeThree,
        locked_slots: Default::default(),
        excluded_player_ids: vec![],
    };
    let evaluate =
        |plan| roster.evaluate_imported_squad(&store, &token, &[empty.clone(), plan], None);
    let baseline = evaluate(empty.clone()).unwrap();
    // Generate the explicit rotation from the actual source-bound plan result;
    // all subsequent evaluation still goes through the canonical native solver.
    use managerhub_domain::squad::{
        rotation_exclusions, rotation_selected_exclusions, rotation_usage,
    };
    let mut rotation = empty.clone();
    rotation.excluded_player_ids.extend(
        rotation_exclusions(&baseline.solutions[0], &rotation)
            .unwrap()
            .into_iter()
            .map(|row| row.player_id.clone()),
    );
    let rotated = evaluate(rotation.clone()).unwrap();
    assert!(rotated.solutions[0].complete);
    assert!(rotated.solutions[1].complete);
    assert_eq!(rotated.comparison.changed_players, Some(11));
    let group = roster
        .evaluate_imported_squad(
            &store,
            &token,
            &[empty.clone(), empty.clone()],
            Some("Hải Phòng"),
        )
        .unwrap();
    // Selective rest uses the exact same source/club as the displayed XI.
    let chosen: Vec<_> = baseline.solutions[0].lineup[..3]
        .iter()
        .map(|a| a.player_id.clone())
        .collect();
    let mut selective = empty.clone();
    let pin = &baseline.solutions[0].lineup[3];
    selective
        .locked_slots
        .insert(pin.slot.id.clone(), pin.player_id.clone());
    selective.excluded_player_ids.push(chosen[0].clone());
    selective.excluded_player_ids.extend(
        rotation_selected_exclusions(&baseline.solutions[0], &selective, &chosen)
            .unwrap()
            .into_iter()
            .map(|a| a.player_id.clone()),
    );
    let selected = evaluate(selective.clone()).unwrap();
    assert!(selected.solutions[0].complete && selected.solutions[1].complete);
    assert!(
        selected.solutions[1]
            .lineup
            .iter()
            .all(|a| !chosen.contains(&a.player_id))
    );
    assert!(
        selected.solutions[1]
            .lineup
            .iter()
            .any(|a| a.slot.id == pin.slot.id && a.player_id == pin.player_id)
    );
    assert!(
        rotation_usage(&selected.solutions[0], &selected.solutions[1])
            .unwrap()
            .two_starts
            .len()
            <= 8
    );
    let mut selected_group = empty.clone();
    let rest = vec![group.solutions[0].lineup[0].player_id.clone()];
    selected_group.excluded_player_ids.extend(
        rotation_selected_exclusions(&group.solutions[0], &selected_group, &rest)
            .unwrap()
            .into_iter()
            .map(|a| a.player_id.clone()),
    );
    let group_trial = roster
        .evaluate_imported_squad(
            &store,
            &token,
            &[empty.clone(), selected_group],
            Some("Hải Phòng"),
        )
        .unwrap();
    assert!(group_trial.solutions[0].complete && !group_trial.solutions[1].complete);
    assert!(rotation_usage(&group_trial.solutions[0], &group_trial.solutions[1]).is_none());
    let mut club_rotation = empty.clone();
    club_rotation.excluded_player_ids.extend(
        rotation_exclusions(&group.solutions[0], &club_rotation)
            .unwrap()
            .into_iter()
            .map(|row| row.player_id.clone()),
    );
    let rotated_group = roster
        .evaluate_imported_squad(
            &store,
            &token,
            &[empty.clone(), club_rotation],
            Some("Hải Phòng"),
        )
        .unwrap();
    assert!(rotated_group.solutions[0].complete);
    assert!(!rotated_group.solutions[1].complete);
    assert!(rotated_group.solutions[1].lineup.is_empty());
    assert!(rotated_group.comparison.role_fit_delta.is_none());
    let id = baseline.solutions[0].lineup[0].player_id.clone();
    let scope = |plan, club| {
        roster.evaluate_imported_squad(&store, &token, &[empty.clone(), plan], Some(club))
    };
    for club in ["", "hải phòng", "nonexistent"] {
        assert!(matches!(
            scope(empty.clone(), club),
            Err(SessionError::InvalidQuery)
        ));
        assert!(matches!(
            roster.imported_squad_candidates(
                &store,
                &token,
                Formation::FourThreeThree,
                "st",
                "",
                Some(club)
            ),
            Err(SessionError::InvalidQuery)
        ));
    }
    for club in ["", "hải phòng", "nonexistent"] {
        assert!(matches!(
            roster.imported_reserves(&store, &token, &empty, Some(club), MatchdayPlanKey::A),
            Err(SessionError::InvalidQuery)
        ));
    }
    assert!(matches!(
        roster.imported_reserves(&store, "stale-token", &empty, None, MatchdayPlanKey::A),
        Err(SessionError::StorageConflict)
    ));
    let outsider = roster
        .imported_squad_candidates(
            &store,
            &token,
            Formation::FourThreeThree,
            "st",
            "strong",
            None,
        )
        .unwrap()
        .records[0]
        .candidate
        .player_id
        .clone();
    let try_reserve =
        |plan: &Plan, club: Option<&str>, slot_id: &str, reserve_id: &str, expected: &str| {
            roster.imported_reserve_trial(
                &store,
                expected,
                player_library::ReserveTrialRequest {
                    plan,
                    club,
                    active: MatchdayPlanKey::A,
                    slot_id,
                    reserve_id,
                },
            )
        };
    let depth = roster
        .imported_reserves(&store, &token, &empty, None, MatchdayPlanKey::A)
        .unwrap()
        .depth
        .unwrap();
    let row = depth
        .rows
        .iter()
        .find(|row| !row.candidates.is_empty())
        .unwrap();
    let reserve_id = &row.candidates[0].player_id;
    let slot_id = &row.starter.slot.id;
    for (club, slot, candidate) in [
        (None, slot_id.as_str(), "not-present"),
        (None, "bad-slot", reserve_id.as_str()),
        (None, slot_id.as_str(), row.starter.player_id.as_str()),
        (Some("Hải Phòng"), "st", outsider.as_str()),
        (Some("hải phòng"), slot_id.as_str(), reserve_id.as_str()),
    ] {
        assert!(matches!(
            try_reserve(&empty, club, slot, candidate, &token),
            Err(SessionError::InvalidQuery)
        ));
    }
    let mut excluded = empty.clone();
    excluded.excluded_player_ids.push(reserve_id.clone());
    assert!(matches!(
        try_reserve(&excluded, None, slot_id, reserve_id, &token),
        Err(SessionError::InvalidQuery)
    ));
    assert!(matches!(
        try_reserve(&empty, None, slot_id, reserve_id, "stale"),
        Err(SessionError::StorageConflict)
    ));
    let mut foreign = empty.clone();
    foreign.locked_slots.insert("st".into(), outsider.clone());
    assert!(matches!(
        scope(foreign, "Hải Phòng"),
        Err(SessionError::InvalidQuery)
    ));
    let mut foreign = empty.clone();
    foreign.excluded_player_ids.push(outsider);
    assert!(matches!(
        scope(foreign, "Hải Phòng"),
        Err(SessionError::InvalidQuery)
    ));
    let mut invalid = empty.clone();
    invalid
        .locked_slots
        .insert("invalid-slot".into(), id.clone());
    assert!(matches!(evaluate(invalid), Err(SessionError::InvalidQuery)));
    let mut invalid = empty.clone();
    invalid.excluded_player_ids = vec![id.clone(), id.clone()];
    assert!(matches!(evaluate(invalid), Err(SessionError::InvalidQuery)));
    let mut invalid = empty.clone();
    invalid.excluded_player_ids = vec!["not-present".into()];
    assert!(matches!(evaluate(invalid), Err(SessionError::InvalidQuery)));
    let mut invalid = empty.clone();
    invalid.locked_slots.insert("gk".into(), id.clone());
    invalid.locked_slots.insert("st".into(), id.clone());
    assert!(matches!(evaluate(invalid), Err(SessionError::InvalidQuery)));
    let mut invalid = empty.clone();
    invalid.locked_slots.insert("gk".into(), id.clone());
    invalid.excluded_player_ids.push(id);
    assert!(matches!(evaluate(invalid), Err(SessionError::InvalidQuery)));
    assert!(matches!(
        roster.evaluate_imported_squad(&store, "stale", &[empty.clone(), empty], None),
        Err(SessionError::StorageConflict)
    ));
    assert!(
        roster
            .analyze_planning("", Formation::FourThreeThree, None)
            .is_err()
    );
    assert!(
        roster
            .analyze_planning(
                "export-row-1",
                Formation::FourThreeThree,
                Some(&"x".repeat(4097))
            )
            .is_err()
    );
    use managerhub_save_session::{
        MatchdayPlanKey, SquadPlanInput, player_library::ImportedSquadStorageAction as A,
    };
    let artifacts = root.join("artifacts");
    let mut storage = |action| roster.imported_squad_storage(&store, &artifacts, &token, action);
    let first = storage(A::Read).unwrap();
    assert!(first.can_persist && !first.storage_blocked && first.saved.is_none());
    let base = Plan {
        formation: Formation::FourThreeThree,
        locked_slots: Default::default(),
        excluded_player_ids: vec![],
    };
    let mut constrained = base.clone();
    let a = &baseline.solutions[0].lineup[0];
    constrained
        .locked_slots
        .insert(a.slot.id.clone(), a.player_id.clone());
    constrained
        .excluded_player_ids
        .push(baseline.solutions[0].lineup[1].player_id.clone());
    let plans = [base.clone(), constrained.clone()];
    let input = |plans| {
        Box::new(SquadPlanInput {
            plans,
            active: MatchdayPlanKey::B,
            saved_at: "2026-12-05T08:00:00.000Z".into(),
        })
    };
    let mut invalid = base.clone();
    invalid
        .locked_slots
        .insert("st".into(), a.player_id.clone());
    assert!(matches!(
        storage(A::Save {
            input: input([base.clone(), invalid]),
            expected: None
        }),
        Err(SessionError::InvalidQuery)
    ));
    let saved = storage(A::Save {
        input: input(plans.clone()),
        expected: None,
    })
    .unwrap()
    .saved
    .unwrap();
    assert_eq!(saved.plans, plans);
    assert_eq!(saved.active, MatchdayPlanKey::B);
    fs::write(root.join("squad-saved.json"), &saved.raw).unwrap();
    run("verify-storage");
    let raw = saved.raw.clone();
    use managerhub_save_session::ArtifactArchiveStatus as Status;
    let backup = output.path().join("plans.json");
    assert!(
        storage(A::ExportBackup {
            path: backup.clone(),
            expected: raw.clone()
        })
        .unwrap()
        .exported
    );
    fs::copy(&backup, root.join("native-squad-backup.json")).unwrap();
    run("verify-backup");
    let preview = storage(A::ReviewBackup {
        path: backup.clone(),
    })
    .unwrap()
    .preview
    .unwrap();
    assert_eq!(preview.status, Status::Identical);
    assert!(matches!(
        storage(A::ConfirmBackup {
            sha256: preview.sha256
        }),
        Err(SessionError::StorageConflict)
    ));
    let browser = root.join("browser-squad-backup.json");
    let invalid = output.path().join("invalid.json");
    let mut bad: Value = serde_json::from_slice(&fs::read(&backup).unwrap()).unwrap();
    bad["sha256"] = Value::String("0".repeat(64));
    fs::write(&invalid, serde_json::to_vec(&bad).unwrap()).unwrap();
    assert!(storage(A::ReviewBackup { path: invalid }).is_err());
    let mut fresh = player_library::open_roster(&store, "mixed", &token).unwrap();
    let read = fresh
        .imported_squad_storage(&store, &artifacts, &token, A::Read)
        .unwrap();
    assert_eq!(read.saved.unwrap().raw, raw);
    assert!(read.restored_names.is_none());
    let restored = fresh
        .imported_squad_storage(
            &store,
            &artifacts,
            &token,
            A::Restore {
                expected: raw.clone(),
            },
        )
        .unwrap();
    assert_eq!(restored.saved.unwrap().plans, plans);
    assert_eq!(
        restored.restored_names.unwrap().get(&a.player_id),
        Some(&a.name)
    );
    let mut other = player_library::open_roster(&store, "limited", &token).unwrap();
    assert!(
        other
            .imported_squad_storage(
                &store,
                &artifacts,
                &token,
                A::ReviewBackup {
                    path: backup.clone()
                }
            )
            .is_err()
    );
    assert!(
        other
            .imported_squad_storage(&store, &artifacts, &token, A::Read)
            .unwrap()
            .saved
            .is_none()
    );
    assert!(matches!(
        storage(A::Save {
            input: input(plans.clone()),
            expected: None
        }),
        Err(SessionError::StorageConflict)
    ));
    let updated = storage(A::Save {
        input: input([base.clone(), base]),
        expected: Some(raw.clone()),
    })
    .unwrap()
    .saved
    .unwrap();
    assert_ne!(updated.raw, raw);
    let conflict = storage(A::ReviewBackup {
        path: backup.clone(),
    })
    .unwrap();
    assert_eq!(conflict.preview.unwrap().status, Status::Conflict);
    assert_eq!(conflict.saved.unwrap().raw, updated.raw);
    assert!(matches!(
        storage(A::Restore {
            expected: raw.clone()
        }),
        Err(SessionError::StorageConflict)
    ));
    assert!(matches!(
        storage(A::Forget { expected: raw }),
        Err(SessionError::StorageConflict)
    ));
    let saved_path = fs::read_dir(&artifacts)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("squad-export-")
        })
        .unwrap();
    fs::write(&saved_path, "corrupt").unwrap();
    assert!(storage(A::Read).unwrap().storage_blocked);
    assert!(
        storage(A::Forget {
            expected: updated.raw.clone()
        })
        .is_err()
    );
    assert!(
        storage(A::Save {
            input: input(plans),
            expected: Some(updated.raw.clone())
        })
        .is_err()
    );
    assert_eq!(fs::read_to_string(&saved_path).unwrap(), "corrupt");
    fs::write(&saved_path, &updated.raw).unwrap();
    assert!(
        storage(A::Forget {
            expected: updated.raw
        })
        .unwrap()
        .saved
        .is_none()
    );
    assert!(!saved_path.exists());
    let review = storage(A::ReviewBackup {
        path: browser.clone(),
    })
    .unwrap()
    .preview
    .unwrap();
    assert_eq!(review.status, Status::Available);
    assert_eq!(review.active, MatchdayPlanKey::B);
    assert_eq!(review.pins, [0, 1]);
    assert_eq!(review.exclusions, [0, 1]);
    assert!(!saved_path.exists());
    fs::write(&saved_path, &saved.raw).unwrap();
    assert!(matches!(
        storage(A::ConfirmBackup {
            sha256: review.sha256
        }),
        Err(SessionError::StorageConflict)
    ));
    assert_eq!(fs::read_to_string(&saved_path).unwrap(), saved.raw);
    storage(A::Forget {
        expected: saved.raw.clone(),
    })
    .unwrap();
    let review = storage(A::ReviewBackup {
        path: browser.clone(),
    })
    .unwrap()
    .preview
    .unwrap();
    storage(A::CancelBackup).unwrap();
    assert!(
        storage(A::ConfirmBackup {
            sha256: review.sha256.clone()
        })
        .is_err()
    );
    let review = storage(A::ReviewBackup {
        path: browser.clone(),
    })
    .unwrap()
    .preview
    .unwrap();
    assert!(
        storage(A::ConfirmBackup {
            sha256: "wrong".into()
        })
        .is_err()
    );
    assert!(
        storage(A::ConfirmBackup {
            sha256: review.sha256
        })
        .is_err()
    );
    let review = storage(A::ReviewBackup { path: browser })
        .unwrap()
        .preview
        .unwrap();
    let imported = storage(A::ConfirmBackup {
        sha256: review.sha256,
    })
    .unwrap();
    assert_eq!(imported.preview.unwrap().status, Status::Restored);
    assert!(imported.restored_names.is_none());
    let imported = imported.saved.unwrap();
    assert_eq!(imported.raw, saved.raw);
    assert!(
        storage(A::ExportBackup {
            path: backup.clone(),
            expected: imported.raw.clone()
        })
        .is_err()
    );
    assert!(
        storage(A::Forget {
            expected: imported.raw
        })
        .unwrap()
        .saved
        .is_none()
    );
    assert!(!saved_path.exists());
    for key in ["mixed", "limited", "sparse", "formula"] {
        assert_eq!(
            player_library::export_archive(&store, key, &token).unwrap(),
            fs::read_to_string(root.join(format!("{key}.archive.json"))).unwrap()
        );
    }
}

#[test]
fn imported_planning_maximum_roster_has_bounded_results_and_unique_xi() {
    use managerhub_domain::squad::Formation;
    use managerhub_save_session::player_library::RosterAnalysis;
    use std::fmt::Write;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("full.csv");
    let mut csv = String::from(
        "Name,Position,Club,Corners,Crossing,Dribbling,Finishing,First Touch,Free Kick Taking,Heading,Long Shots,Long Throws,Marking,Passing,Penalty Taking,Tackling,Technique,Aggression,Anticipation,Bravery,Composure,Concentration,Decisions,Determination,Flair,Leadership,Off The Ball,Positioning,Teamwork,Vision,Work Rate,Acceleration,Agility,Balance,Jumping Reach,Natural Fitness,Pace,Stamina,Strength,Aerial Reach,Command Of Area,Communication,Eccentricity,Handling,Kicking,One On Ones,Reflexes,Rushing Out,Throwing,Punching,Tendency To Punch\n",
    );
    let positions = ["GK", "LB", "CB", "RB", "CM/DM", "AM (C)", "LW", "RW", "ST"];
    let baseline = std::iter::repeat_n("14", 48).collect::<Vec<_>>().join(",");
    let strong = std::iter::repeat_n("20", 48).collect::<Vec<_>>().join(",");
    for n in 0..20_000 {
        let (club, values) = if n == 19_999 {
            ("Away", &strong)
        } else {
            ("Home", &baseline)
        };
        writeln!(
            csv,
            "Player{n},{},{club},{values}",
            positions[n % positions.len()]
        )
        .unwrap();
    }
    fs::write(&path, csv.as_bytes()).unwrap();
    let archive = player_library::read_export_path(&path, "2026-12-05T08:00:00.000Z").unwrap();
    assert_eq!(archive.summary.player_count, 20_000);
    assert_eq!(archive.summary.attribute_count, 48);
    let id = archive.summary.id.clone();
    let store = root.join("native");
    let snapshot = archive.import(&store, None).unwrap();
    let mut roster = player_library::open_roster(&store, &id, &snapshot.token).unwrap();
    let page = roster.page("", 19_950).unwrap();
    let player = &page.rows.last().unwrap().id;
    let result = roster
        .analyze_planning(player, Formation::FourThreeThree, Some("Home"))
        .unwrap();
    let RosterAnalysis::ClubTrial(result) = result else {
        panic!("expected club trial");
    };
    assert_eq!(result.club_player_count, 19_999);
    for solution in [
        result.before.as_ref().unwrap(),
        result.after.as_ref().unwrap(),
    ] {
        assert!(solution.complete);
        assert_eq!(solution.lineup.len(), 11);
        assert_eq!(solution.diagnostics.len(), 11);
        assert_eq!(
            solution
                .lineup
                .iter()
                .map(|row| &row.player_id)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            11
        );
    }
    assert!(serde_json::to_vec(&result).unwrap().len() < 16 * 1024);
    use managerhub_domain::squad::Plan;
    let empty = Plan {
        formation: Formation::FourThreeThree,
        locked_slots: Default::default(),
        excluded_player_ids: vec![],
    };
    let mut constrained = empty.clone();
    constrained.excluded_player_ids.push(player.clone());
    let a = result.before.as_ref().unwrap().lineup.first().unwrap();
    constrained
        .locked_slots
        .insert(a.slot.id.clone(), a.player_id.clone());
    let squad = roster
        .evaluate_imported_squad(
            &store,
            &snapshot.token,
            &[empty.clone(), constrained.clone()],
            None,
        )
        .unwrap();
    assert_eq!(squad.player_count, 20_000);
    assert!(matches!(
        roster.evaluate_imported_squad(
            &store,
            &snapshot.token,
            &[empty.clone(), constrained.clone()],
            Some("Home")
        ),
        Err(managerhub_save_session::SessionError::InvalidQuery)
    ));
    constrained.excluded_player_ids.clear();
    let home = page
        .rows
        .iter()
        .find(|p| p.club.as_deref() == Some("Home") && p.id != a.player_id)
        .unwrap();
    constrained.excluded_player_ids.push(home.id.clone());
    let report = roster
        .imported_reserves(
            &store,
            &snapshot.token,
            &empty,
            Some("Home"),
            managerhub_save_session::MatchdayPlanKey::A,
        )
        .unwrap();
    let depth = report.depth.unwrap();
    assert_eq!(report.club.as_deref(), Some("Home"));
    // The 4-3-3 has no AM(C) slot; do not count those players as role-eligible.
    let applicable = (0..19_999)
        .filter(|n| positions[n % positions.len()] != "AM (C)")
        .count();
    assert_eq!(depth.distinct_eligible, applicable - 11);
    assert_eq!(depth.distinct_scored, applicable - 11);
    assert_eq!(depth.simultaneous_slots, 11);
    assert!(depth.rows.iter().all(|r| r.candidates.len() == 3));
    assert!(serde_json::to_vec(&depth).unwrap().len() < 16 * 1024);
    let club = roster
        .evaluate_imported_squad(&store, &snapshot.token, &[empty, constrained], Some("Home"))
        .unwrap();
    assert_eq!(club.player_count, 19_999);
    assert_eq!(club.club.as_deref(), Some("Home"));
    assert!(
        club.solutions
            .iter()
            .all(|s| s.complete && s.lineup.len() == 11)
    );
    let club_choices = roster
        .imported_squad_candidates(
            &store,
            &snapshot.token,
            Formation::FourThreeThree,
            "st",
            "",
            Some("Home"),
        )
        .unwrap();
    assert!(
        club_choices
            .records
            .iter()
            .all(|r| r.club.as_deref() == Some("Home"))
    );
    let candidates = roster
        .imported_squad_candidates(
            &store,
            &snapshot.token,
            Formation::FourThreeThree,
            "st",
            "",
            None,
        )
        .unwrap();
    assert!(candidates.total > 60);
    assert_eq!(candidates.records.len(), 60);
    assert_eq!(candidates.total, candidates.declared);
    assert!(
        candidates
            .records
            .windows(2)
            .all(|w| w[0].candidate.score >= w[1].candidate.score)
    );
    assert!(serde_json::to_vec(&candidates).unwrap().len() < 32 * 1024);
    assert!(
        roster
            .imported_squad_candidates(
                &store,
                &snapshot.token,
                Formation::FourThreeThree,
                "bad-slot",
                "",
                None
            )
            .is_err()
    );
    assert!(
        roster
            .imported_squad_candidates(&store, "stale", Formation::FourThreeThree, "st", "", None)
            .is_err()
    );
    assert!(
        roster
            .imported_squad_candidates(
                &store,
                &snapshot.token,
                Formation::FourThreeThree,
                "st",
                &"x".repeat(121),
                None
            )
            .is_err()
    );

    assert!(
        squad
            .solutions
            .iter()
            .all(|s| s.complete && s.lineup.len() == 11)
    );
    assert_eq!(squad.solutions[1].lineup[0].player_id, a.player_id);
    assert!(
        squad.solutions[1]
            .lineup
            .iter()
            .all(|a| a.player_id != *player)
    );
    assert!(serde_json::to_vec(&squad).unwrap().len() < 16 * 1024);
    let mut huge = Plan {
        formation: Formation::FourThreeThree,
        locked_slots: Default::default(),
        excluded_player_ids: vec![],
    };
    for offset in (0..20_000).step_by(50) {
        huge.excluded_player_ids.extend(
            roster
                .page("", offset)
                .unwrap()
                .rows
                .into_iter()
                .map(|p| p.id),
        );
    }
    let all_excluded = roster
        .evaluate_imported_squad(&store, &snapshot.token, &[huge.clone(), huge], None)
        .unwrap();
    assert!(
        all_excluded
            .solutions
            .iter()
            .all(|s| !s.complete && s.lineup.is_empty())
    );
    assert!(serde_json::to_vec(&all_excluded).unwrap().len() < 16 * 1024);

    use managerhub_save_session::player_library::ImportedShortlistAction as A;
    let artifacts = root.join("artifacts");
    roster
        .imported_shortlist(&store, &artifacts, &snapshot.token, A::Add(player.clone()))
        .unwrap();
    let slot = roster
        .imported_shortlist(
            &store,
            &artifacts,
            &snapshot.token,
            A::SlotDepth {
                club: "Home".into(),
                formation: Formation::FourThreeThree,
                slot_id: "lb".into(),
                trial_id: Some(player.clone()),
            },
        )
        .unwrap()
        .slot_need
        .unwrap();
    assert_eq!(slot.club_player_count, 19_999);
    assert_eq!(slot.candidates.len(), 1);
    let incumbent = slot.incumbent.as_ref().unwrap();
    let internal = &slot.internal_depth.as_ref().unwrap().without_incumbent;
    let trial = &slot.candidate_depth_trial.as_ref().unwrap().with_candidate;
    for solution in [slot.baseline.as_ref().unwrap(), internal, trial] {
        assert!(solution.complete);
        assert_eq!(
            solution
                .lineup
                .iter()
                .map(|row| &row.player_id)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            11
        );
    }
    assert!(
        internal
            .lineup
            .iter()
            .all(|p| p.player_id != incumbent.player_id)
    );
    assert!(
        trial
            .lineup
            .iter()
            .all(|p| p.player_id != incumbent.player_id)
    );
    assert!(serde_json::to_vec(&slot).unwrap().len() < 24 * 1024);
    assert!(!artifacts.exists());

    assert_eq!(fs::read(&path).unwrap(), csv.as_bytes());
}
