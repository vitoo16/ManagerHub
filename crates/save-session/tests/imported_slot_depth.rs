use managerhub_domain::squad::Formation;
use managerhub_save_session::{
    SessionError,
    player_library::{self as library, ImportedShortlistAction as A},
};
use serde::Deserialize;
use std::{fs, path::Path, process::Command};

#[derive(Deserialize)]
struct Case {
    club: String,
    formation: Formation,
    slot: String,
    trial: Option<String>,
    ids: Vec<String>,
}
fn oracle(root: &Path, action: &str) {
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .args(["tests/native/player-slot-depth-oracle.mjs", action])
            .arg(root)
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn imported_slot_depth_matches_browser_and_is_source_scoped() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    oracle(root, "generate");
    let roster_root = root.join("private/player-library-v1");
    let artifacts = root.join("private/artifacts-v1");
    let path = root.join("roster.json");
    let original = fs::read_to_string(&path).unwrap();
    let archive = library::read_archive_path(&path).unwrap();
    let snapshot = archive.import(&roster_root, None).unwrap();
    let token = &snapshot.token;
    let cases: Vec<Case> =
        serde_json::from_slice(&fs::read(root.join("cases.json")).unwrap()).unwrap();
    let mut actual = Vec::new();
    for case in cases {
        let mut roster = library::open_roster(&roster_root, "depth", token).unwrap();
        let mut run = |action| roster.imported_shortlist(&roster_root, &artifacts, token, action);
        for id in case.ids {
            run(A::Add(id)).unwrap();
        }
        let result = run(A::SlotDepth {
            club: case.club,
            formation: case.formation,
            slot_id: case.slot,
            trial_id: case.trial,
        })
        .unwrap();
        assert!(result.comparison.is_none() && result.preview.is_none() && result.saved.is_none());
        actual.push(result.slot_need.unwrap());
        assert!(run(A::Read).unwrap().slot_need.is_none());
    }
    fs::write(
        root.join("actual.json"),
        serde_json::to_vec(&actual).unwrap(),
    )
    .unwrap();
    oracle(root, "verify");
    let mut roster = library::open_roster(&roster_root, "depth", token).unwrap();
    let mut depth = |club: &str, slot: &str, trial: Option<String>| {
        roster.imported_shortlist(
            &roster_root,
            &artifacts,
            token,
            A::SlotDepth {
                club: club.into(),
                formation: Formation::FourThreeThree,
                slot_id: slot.into(),
                trial_id: trial,
            },
        )
    };
    assert!(matches!(
        depth("", "st", None),
        Err(SessionError::InvalidQuery)
    ));
    assert!(matches!(
        depth("Hải Phòng", "am", None),
        Err(SessionError::InvalidQuery)
    ));
    assert!(matches!(
        depth("Hải Phòng", "st", Some("export-row-1".into())),
        Err(SessionError::InvalidQuery)
    ));
    // Read-only analysis cannot create artifact storage or change the portable roster.
    assert!(!artifacts.exists());
    assert_eq!(
        library::export_archive(&roster_root, "depth", token).unwrap(),
        original
    );
    let next = library::control(
        &roster_root,
        Some(token),
        library::Control::Remove { id: "depth".into() },
    )
    .unwrap();
    for stale in [token, &next.token] {
        assert!(matches!(
            roster.imported_shortlist(
                &roster_root,
                &artifacts,
                stale,
                A::SlotDepth {
                    club: "Hải Phòng".into(),
                    formation: Formation::FourThreeThree,
                    slot_id: "st".into(),
                    trial_id: None
                }
            ),
            Err(SessionError::StorageConflict)
        ));
    }
    assert_eq!(fs::read_to_string(path).unwrap(), original);
}
