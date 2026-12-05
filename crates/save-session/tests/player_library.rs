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
    for key in ["mixed", "limited", "sparse"] {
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
    run("verify");
    let roster = player_library::open_roster(&store, "mixed", &token).unwrap();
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
    for key in ["mixed", "limited", "sparse"] {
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
