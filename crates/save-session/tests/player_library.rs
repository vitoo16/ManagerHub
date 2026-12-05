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
