//! Synthetic source fixtures: reviewed native archive isolation for every
//! non-opposition workbench kind. Opposition's complete solve is tested separately.
use managerhub_domain::{
    club_strategy::ContinuityCriteria,
    matchday::Strategy,
    squad::{Formation, Plan},
};
use managerhub_fm_save::ReadMode;
use managerhub_save_session::{
    ManualMatchReview, MatchdayPlanKey, SelectionSession, SessionError, WorkbenchChange,
    WorkbenchKind, WorkbenchRequest, WorkbenchSnapshot, WorkbenchValue, open_selected_path,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command, sync::atomic::AtomicBool};

fn save(
    session: &SelectionSession,
    id: &str,
    request: &WorkbenchRequest,
    root: &Path,
    snapshot: &WorkbenchSnapshot,
    record_id: &str,
    value: Value,
) -> WorkbenchSnapshot {
    session
        .change_workbench(
            id,
            request,
            root,
            snapshot.revision(),
            snapshot.token(),
            WorkbenchChange::Save {
                record_id: record_id.into(),
                saved_at: "2026-12-07T12:00:00.000Z".into(),
                value,
            },
        )
        .unwrap()
}

#[test]
fn all_five_native_archives_are_reviewed_add_only_and_bound_to_kind_and_path() {
    let dir = tempfile::tempdir().unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/generate-fixtures.mjs")
            .arg(dir.path())
            .status()
            .unwrap()
            .success()
    );
    let path = dir.path().join("matchday-boundaries.fm");
    let original = fs::read(&path).unwrap();
    let mut session = SelectionSession::default();
    let initial = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let id = session
        .set_context(&initial, ReadMode::Realism, Some(9030))
        .unwrap()
        .id
        .clone();
    let hash = format!("{:x}", Sha256::digest(&original));
    let player = format!("{}:50000", &hash[..12]);
    let plan = Plan {
        formation: Formation::FourThreeThree,
        locked_slots: [("gk".into(), player.clone())].into(),
        excluded_player_ids: vec![],
    };
    // Derive a real eligible synthetic leader rather than assuming the GK's attributes.
    let training = WorkbenchRequest {
        kind: WorkbenchKind::Training,
        active: MatchdayPlanKey::A,
        plan: plan.clone(),
    };
    let base = session
        .read_workbench(&id, &training, &dir.path().join("base"))
        .unwrap();
    let captain = json!(base)["leaderIds"][0].as_str().unwrap().to_owned();
    let values = [
        WorkbenchValue::Contingency {
            absent_ids: vec![player],
            strategy: Strategy::Reorganize,
        },
        WorkbenchValue::Leadership {
            captain_id: captain,
            vice_id: String::new(),
        },
        WorkbenchValue::Training(17),
        WorkbenchValue::Continuity(ContinuityCriteria {
            years: 3,
            max_age: 34,
            maximum_weekly_wage_gbp: Some(12000),
            minimum_average_fit: 70,
        }),
        WorkbenchValue::Review(ManualMatchReview {
            opponent: "Synthetic FC".into(),
            match_date: "2013-02-03".into(),
            goals_for: Some(1),
            goals_against: Some(0),
            shots_for: Some(8),
            shots_against: Some(5),
            possession: Some(54),
            intention: "Press".into(),
            observation: "Ghi chú thử nghiệm".into(),
            next_adjustment: "Rotate".into(),
        }),
    ];
    for (n, value) in values.into_iter().enumerate() {
        let request = WorkbenchRequest {
            kind: value.kind(),
            ..training.clone()
        };
        let mut older_request = request.clone();
        older_request.plan.locked_slots.clear();
        let source = dir.path().join(format!("source-{n}"));
        let target = dir.path().join(format!("target-{n}"));
        let foreign_path = dir.path().join(format!("foreign-{n}"));
        let archive_path = dir.path().join(format!("archive-{n}.json"));
        let payload = value.into_json().unwrap();
        // Save in the current plan; preview from a different current revision
        // preserves the original record as historical rather than rebinding it.
        let empty = session.read_workbench(&id, &request, &source).unwrap();
        let saved = save(
            &session,
            &id,
            &request,
            &source,
            &empty,
            "synthetic",
            payload.clone(),
        );
        let (archive, snapshot) = session
            .export_workbench_archive(
                &id,
                &request,
                &source,
                saved.revision(),
                saved.token().unwrap(),
            )
            .unwrap();
        assert_eq!(snapshot.token(), saved.token());
        assert!(!archive.contains("lineup"));
        assert!(!archive.contains("matchday-boundaries.fm"));
        fs::write(&archive_path, &archive).unwrap();
        let empty = session.read_workbench(&id, &request, &target).unwrap();
        let preview = |req: &WorkbenchRequest, root: &Path, snap: &WorkbenchSnapshot| {
            session.review_workbench_archive(
                &id,
                req,
                root,
                snap.revision(),
                snap.token(),
                &archive_path,
            )
        };
        let (review, unchanged) = preview(&request, &target, &empty).unwrap();
        assert_eq!(unchanged.token(), None);
        assert_eq!(review.duplicates(), 0);
        assert_eq!(review.added().len(), 1);
        assert!(review.added()[0].current);
        assert_eq!(
            review.added()[0].value.clone().into_json().unwrap(),
            payload
        );
        drop(review);
        assert!(!target.exists());
        let (review, _) = preview(&request, &target, &empty).unwrap();
        assert!(matches!(
            session.confirm_workbench_archive(&id, &request, &foreign_path, review),
            Err(SessionError::StorageConflict)
        ));
        assert!(!foreign_path.exists());
        let mut wrong = request.clone();
        wrong.kind = if request.kind == WorkbenchKind::Training {
            WorkbenchKind::Leadership
        } else {
            WorkbenchKind::Training
        };
        let (review, _) = preview(&request, &target, &empty).unwrap();
        assert!(matches!(
            session.confirm_workbench_archive(&id, &wrong, &target, review),
            Err(SessionError::InvalidQuery)
        ));
        let wrong_empty = session.read_workbench(&id, &wrong, &target).unwrap();
        assert!(matches!(
            preview(&wrong, &target, &wrong_empty),
            Err(SessionError::InvalidQuery)
        ));
        assert!(!target.exists());
        let (review, _) = preview(&request, &target, &empty).unwrap();
        fs::write(&archive_path, "{}").unwrap();
        let imported = session
            .confirm_workbench_archive(&id, &request, &target, review)
            .unwrap();
        assert_eq!(imported.token(), saved.token());
        fs::write(&archive_path, &archive).unwrap();
        let (review, _) = preview(&request, &target, &imported).unwrap();
        assert!(review.added().is_empty());
        assert_eq!(review.duplicates(), 1);
        let unchanged = session
            .confirm_workbench_archive(&id, &request, &target, review)
            .unwrap();
        assert_eq!(unchanged.token(), imported.token());
        let historical = session
            .read_workbench(&id, &older_request, &foreign_path)
            .unwrap();
        assert_ne!(historical.revision(), empty.revision());
        let (review, _) = preview(&older_request, &foreign_path, &historical).unwrap();
        assert!(!review.added()[0].current);
        let imported_prior = session
            .confirm_workbench_archive(&id, &older_request, &foreign_path, review)
            .unwrap();
        assert!(!imported_prior.records().unwrap()[0].current);
        assert_eq!(imported_prior.token(), saved.token());

        // Checksummed but ambiguous raw JSON must not enter the typed path.
        // All kinds have record objects; use a nested payload duplicate when possible.
        let mut envelope: Value = serde_json::from_str(&archive).unwrap();
        let raw = envelope["raw"].as_str().unwrap();
        let ambiguous = if request.kind == WorkbenchKind::Training {
            raw.replace("\"value\":17", "\"value\":4,\"value\":17")
        } else {
            let key = payload.as_object().unwrap().keys().next().unwrap();
            let serialized = serde_json::to_string(&payload[key]).unwrap();
            raw.replace(
                &format!("\"{key}\":{serialized}"),
                &format!("\"{key}\":null,\"{key}\":{serialized}"),
            )
        };
        assert_ne!(raw, ambiguous);
        envelope["sha256"] = json!(format!(
            "{:x}",
            Sha256::digest(
                serde_json::to_vec(&(
                    "managerhub.football-workbench-archive.v1",
                    "native",
                    request.kind,
                    &ambiguous
                ))
                .unwrap()
            )
        ));
        envelope["raw"] = json!(ambiguous);
        fs::write(&archive_path, serde_json::to_vec(&envelope).unwrap()).unwrap();
        assert!(matches!(
            preview(&request, &target, &imported),
            Err(SessionError::InvalidQuery)
        ));
        assert_eq!(
            session
                .read_workbench(&id, &request, &target)
                .unwrap()
                .token(),
            imported.token()
        );
    }
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(!session.has_pending_drafts());
}
