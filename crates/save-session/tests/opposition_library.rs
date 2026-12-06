//! Run real fixture decoding, scoped local records and canonical trial restore.
use managerhub_domain::{
    drafts::DraftValue,
    opposition::{Lane, PRIORITY_MODEL, Priority},
    squad::{Formation, Plan},
};
use managerhub_fm_save::ReadMode;
use managerhub_save_session::{
    DraftAction, DraftEntity, DraftInput, MatchdayData, MatchdayPlanKey, MatchdayRequest,
    OpponentTrialAssumption, SelectionSession, SessionError, WorkbenchChange, WorkbenchKind,
    WorkbenchRequest, WorkbenchSnapshot, WorkbenchValue, open_selected_path,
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
) -> Result<WorkbenchSnapshot, SessionError> {
    session.change_workbench(
        id,
        request,
        root,
        snapshot.revision(),
        snapshot.token(),
        WorkbenchChange::Save {
            record_id: record_id.into(),
            saved_at: "2026-12-06T12:00:00.000Z".into(),
            value,
        },
    )
}

#[test]
fn opposition_trials_save_restore_with_exact_revisions_tokens_and_source_privacy() {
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
    let hash = format!("{:x}", Sha256::digest(&original));
    let player = |uid| format!("{}:{uid}", &hash[..12]);
    let root = dir.path().join("artifacts");
    let open = || {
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
        (session, id)
    };
    let (mut session, id) = open();
    let request = WorkbenchRequest {
        kind: WorkbenchKind::Opposition,
        active: MatchdayPlanKey::A,
        plan: Plan {
            formation: Formation::FourThreeThree,
            locked_slots: [("gk".into(), player(50000))].into(),
            excluded_player_ids: vec![player(50021)],
        },
    };
    let opp_request = MatchdayRequest::OpponentTrial {
        uid: 9029,
        formation: Formation::FourTwoThreeOne,
        plan: request.plan.clone(),
        active: request.active,
        priority: Priority {
            lane: Lane::Midfield,
            attribute: "passing".into(),
        },
    };
    let trial = session.matchday(&id, opp_request.clone()).unwrap();
    let MatchdayData::OpponentTrial(report) = trial.data() else {
        panic!("trial expected")
    };
    let assumption = OpponentTrialAssumption::from_report(report).unwrap();
    let payload = WorkbenchValue::Opposition(assumption.clone())
        .into_json()
        .unwrap();
    assert_eq!(
        payload,
        json!({
            "opponentUid": 9029, "opponentName": report.baseline.opposition.club.full_name,
            "formation":"4-2-3-1","priority":{"lane":"midfield","attribute":"passing"},
            "model":PRIORITY_MODEL,
        })
    );
    let empty = session.read_workbench(&id, &request, &root).unwrap();
    assert!(empty.records().unwrap().is_empty());
    assert!(empty.token().is_none());
    assert!(!root.exists());
    assert!(matches!(
        session.workbench_legacy_binding(&id, &request, &root),
        Err(SessionError::InvalidQuery)
    ));
    let bad = |value, record| save(&session, &id, &request, &root, &empty, record, value);
    let incomplete = session
        .matchday(
            &id,
            MatchdayRequest::OpponentTrial {
                uid: 9028,
                formation: assumption.formation,
                plan: request.plan.clone(),
                active: request.active,
                priority: assumption.priority.clone(),
            },
        )
        .unwrap();
    let MatchdayData::OpponentTrial(incomplete) = incomplete.data() else {
        panic!("trial expected")
    };
    assert!(OpponentTrialAssumption::from_report(incomplete).is_none());
    let mut invalid = Vec::new();
    for (field, value) in [
        ("model", json!("unknown-model")),
        ("opponentUid", json!(9030)),
        ("opponentUid", json!(i32::MAX)),
        ("opponentName", json!("fabricated club")),
        (
            "priority",
            json!({"lane":"midfield","attribute":"currentAbility"}),
        ),
        ("priority", json!({"lane":"midfield","attribute":"pace"})),
        (
            "priority",
            json!({"lane":"midfield","attribute":"passing","hidden":true}),
        ),
        ("lineup", json!([])),
    ] {
        let mut p = payload.clone();
        p[field] = value;
        invalid.push(p);
    }
    let mut missing = payload.clone();
    missing["opponentUid"] = json!(9028);
    missing["opponentName"] = json!(incomplete.baseline.opposition.club.full_name);
    invalid.push(missing);
    for p in invalid {
        assert!(matches!(bad(p, "invalid"), Err(SessionError::InvalidQuery)));
    }
    assert!(
        session
            .read_workbench(&id, &request, &root)
            .unwrap()
            .token()
            .is_none()
    );
    let saved = save(
        &session,
        &id,
        &request,
        &root,
        &empty,
        "trial-one",
        payload.clone(),
    )
    .unwrap();
    let token = saved.token().unwrap();
    assert!(saved.records().unwrap()[0].current);
    assert_eq!(
        saved.records().unwrap()[0]
            .value
            .clone()
            .into_json()
            .unwrap(),
        payload
    );
    let stored = json!(saved);
    let raw: Value = serde_json::from_str(stored["raw"].as_str().unwrap()).unwrap();
    assert_eq!(raw["kind"], "opposition");
    assert_eq!(raw["records"][0]["value"], payload);
    let restore = |session: &SelectionSession,
                   id: &str,
                   req: &WorkbenchRequest,
                   snap: &WorkbenchSnapshot,
                   record: &str| {
        session.restore_opponent_trial(
            id,
            req,
            &root,
            snap.revision(),
            snap.token().unwrap(),
            record,
        )
    };
    assert_eq!(
        json!(restore(&session, &id, &request, &saved, "trial-one").unwrap())["data"],
        json!(trial)["data"]
    );
    assert!(matches!(
        restore(&session, &id, &request, &saved, "missing"),
        Err(SessionError::InvalidQuery)
    ));
    let mut b = request.clone();
    b.active = MatchdayPlanKey::B;
    assert!(
        session
            .read_workbench(&id, &b, &root)
            .unwrap()
            .records()
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        restore(&session, &id, &b, &saved, "trial-one"),
        Err(SessionError::StorageConflict)
    ));
    let mut different = request.clone();
    different.plan.locked_slots.clear();
    let prior = session.read_workbench(&id, &different, &root).unwrap();
    assert!(!prior.records().unwrap()[0].current);
    assert!(matches!(
        restore(&session, &id, &different, &saved, "trial-one"),
        Err(SessionError::StorageConflict)
    ));
    assert!(matches!(
        restore(&session, &id, &different, &prior, "trial-one"),
        Err(SessionError::InvalidQuery)
    ));
    let mut incomplete_plan = request.clone();
    incomplete_plan.plan.excluded_player_ids = (50000..50022).map(player).collect();
    incomplete_plan.plan.locked_slots.clear();
    assert!(matches!(
        session.read_workbench(&id, &incomplete_plan, &root),
        Err(SessionError::InvalidQuery)
    ));
    // Both native archive import and Browser migration are unsupported for this new kind.
    for change in [
        WorkbenchChange::Import {
            archive: "{}".into(),
        },
        WorkbenchChange::ImportLegacy {
            archive: "{}".into(),
            expected_legacy_revision: "0".repeat(64),
        },
    ] {
        assert!(matches!(
            session.change_workbench(&id, &request, &root, saved.revision(), Some(token), change),
            Err(SessionError::InvalidQuery)
        ));
    }
    // An unrelated library write changes the reviewed token, not the plan revision.
    let second = save(
        &session,
        &id,
        &request,
        &root,
        &saved,
        "trial-two",
        payload.clone(),
    )
    .unwrap();
    assert_eq!(second.revision(), saved.revision());
    assert_ne!(second.token(), saved.token());
    assert!(matches!(
        restore(&session, &id, &request, &saved, "trial-one"),
        Err(SessionError::StorageConflict)
    ));
    let (reopened, reopened_id) = open();
    assert_eq!(
        json!(restore(&reopened, &reopened_id, &request, &second, "trial-one").unwrap())["data"],
        json!(trial)["data"]
    );
    // Editor can alter our working attributes, but not the opponent projection or
    // revision through a staged edit outside the managed club.
    let editor = session
        .set_context(&id, ReadMode::Editor, Some(9030))
        .unwrap()
        .id
        .clone();
    let preview = session
        .preview_draft(
            &editor,
            vec![DraftInput {
                kind: DraftEntity::Player,
                uid: 50026,
                field: "attributes.passing".into(),
                value: DraftValue::Number(1),
            }],
        )
        .unwrap();
    let staged_other = session
        .apply_draft(&editor, &preview.token)
        .unwrap()
        .id
        .clone();
    let current = session
        .read_workbench(&staged_other, &request, &root)
        .unwrap();
    assert_eq!(current.revision(), second.revision());
    assert_eq!(
        json!(restore(&session, &staged_other, &request, &current, "trial-one").unwrap())["data"],
        json!(trial)["data"]
    );
    let preview = session
        .preview_draft(
            &staged_other,
            vec![DraftInput {
                kind: DraftEntity::Player,
                uid: 50006,
                field: "attributes.passing".into(),
                value: DraftValue::Number(1),
            }],
        )
        .unwrap();
    // An unapplied preview does not invalidate a current record.
    assert_eq!(
        session
            .read_workbench(&staged_other, &request, &root)
            .unwrap()
            .revision(),
        second.revision()
    );
    let staged_own = session
        .apply_draft(&staged_other, &preview.token)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        restore(&session, &staged_other, &request, &second, "trial-one"),
        Err(SessionError::StaleSelection)
    ));
    let prior = session
        .read_workbench(&staged_own, &request, &root)
        .unwrap();
    assert_ne!(prior.revision(), second.revision());
    assert!(prior.records().unwrap().iter().all(|r| !r.current));
    assert!(matches!(
        restore(&session, &staged_own, &request, &prior, "trial-one"),
        Err(SessionError::InvalidQuery)
    ));
    let realism = session
        .set_context(&staged_own, ReadMode::Realism, Some(9030))
        .unwrap()
        .id
        .clone();
    let current = session.read_workbench(&realism, &request, &root).unwrap();
    assert_eq!(current.revision(), second.revision());
    assert_eq!(
        json!(restore(&session, &realism, &request, &current, "trial-one").unwrap())["data"],
        json!(trial)["data"]
    );
    let editor = session
        .set_context(&realism, ReadMode::Editor, Some(9030))
        .unwrap()
        .id
        .clone();
    let cleared = session
        .draft_action(&editor, DraftAction::Discard)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        session
            .read_workbench(&cleared, &request, &root)
            .unwrap()
            .revision(),
        second.revision()
    );
    assert!(!session.has_pending_drafts());
    let foreign = session
        .set_context(&cleared, ReadMode::Realism, Some(9029))
        .unwrap()
        .id
        .clone();
    let mut foreign_request = request.clone();
    foreign_request.plan.locked_slots.clear();
    foreign_request.plan.excluded_player_ids.clear();
    assert!(
        session
            .read_workbench(&foreign, &foreign_request, &root)
            .unwrap()
            .records()
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        restore(&session, &foreign, &foreign_request, &second, "trial-one"),
        Err(SessionError::StorageConflict)
    ));
    let id = session
        .set_context(&foreign, ReadMode::Realism, Some(9030))
        .unwrap()
        .id
        .clone();
    let mut latest = second;
    for n in 3..=12 {
        latest = save(
            &session,
            &id,
            &request,
            &root,
            &latest,
            &format!("trial-{n}"),
            payload.clone(),
        )
        .unwrap();
    }
    assert_eq!(latest.records().unwrap().len(), 12);
    assert!(matches!(
        save(
            &session,
            &id,
            &request,
            &root,
            &latest,
            "trial-13",
            payload.clone()
        ),
        Err(SessionError::StorageLimit)
    ));
    let removed = session
        .change_workbench(
            &id,
            &request,
            &root,
            latest.revision(),
            latest.token(),
            WorkbenchChange::Remove {
                record_id: "trial-one".into(),
            },
        )
        .unwrap();
    assert_eq!(removed.records().unwrap().len(), 11);
    assert!(matches!(
        restore(&session, &id, &request, &removed, "trial-one"),
        Err(SessionError::InvalidQuery)
    ));
    // Invalid on-disk structural data fails closed rather than being silently repaired.
    let stored_path = fs::read_dir(&root)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-opposition.json")
        })
        .unwrap();
    let mut malformed: Value = serde_json::from_slice(&fs::read(&stored_path).unwrap()).unwrap();
    malformed["records"][0]["value"]["opponentName"] = json!("forged");
    let corrupt = serde_json::to_vec(&malformed).unwrap();
    fs::write(&stored_path, &corrupt).unwrap();
    assert!(matches!(
        session.read_workbench(&id, &request, &root),
        Err(SessionError::InvalidQuery)
    ));
    assert_eq!(fs::read(stored_path).unwrap(), corrupt);
    assert_eq!(fs::read(&path).unwrap(), original);
}
