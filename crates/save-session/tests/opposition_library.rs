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
    let other = Plan {
        formation: Formation::FourTwoThreeOne,
        locked_slots: Default::default(),
        excluded_player_ids: vec![player(50020)],
    };
    let pair = [request.plan.clone(), other.clone()];
    assert!(session.selected().is_some());
    let adoption = || trial.opponent_trial_adoption().unwrap();
    assert_eq!(adoption().plan_index(), 0);
    let mut changed = pair.clone();
    changed[0].locked_slots.clear();
    assert!(matches!(
        session.adopt_opponent_trial(adoption(), changed),
        Err(SessionError::InvalidQuery)
    ));
    let mut invalid_other = pair.clone();
    invalid_other[1].excluded_player_ids.push(player(50026));
    assert!(matches!(
        session.adopt_opponent_trial(adoption(), invalid_other),
        Err(SessionError::InvalidQuery)
    ));
    let (adopted, solved) = session
        .adopt_opponent_trial(adoption(), pair.clone())
        .unwrap();
    assert_eq!(adopted[1], other);
    assert_eq!(adopted[0].formation, pair[0].formation);
    assert_eq!(adopted[0].excluded_player_ids, pair[0].excluded_player_ids);
    assert_eq!(adopted[0].locked_slots.len(), 11);
    assert_eq!(adopted[0].locked_slots["gk"], player(50000));
    let alternative = &report.trial.as_ref().unwrap().alternative;
    let lineup = |s: &managerhub_domain::squad::Solution| {
        s.lineup
            .iter()
            .map(|a| (a.slot.id.clone(), a.player_id.clone()))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    assert_eq!(lineup(alternative), adopted[0].locked_slots);
    assert_eq!(lineup(&solved.solutions()[0]), adopted[0].locked_slots);
    assert_eq!(
        lineup(&solved.solutions()[1]),
        lineup(&session.squad(&id, pair.clone()).unwrap().solutions()[1])
    );
    assert!(matches!(
        session.adopt_opponent_trial(adoption(), adopted.clone()),
        Err(SessionError::InvalidQuery)
    ));
    let mut pinned_request = opp_request.clone();
    if let MatchdayRequest::OpponentTrial { plan, .. } = &mut pinned_request {
        *plan = adopted[0].clone();
    }
    assert!(
        session
            .matchday(&id, pinned_request)
            .unwrap()
            .opponent_trial_adoption()
            .is_none()
    );
    assert!(!root.exists());
    assert!(!session.has_pending_drafts());
    assert_eq!(fs::read(&path).unwrap(), original);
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
    assert!(incomplete.opponent_trial_adoption().is_none());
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
    let adopted_request = WorkbenchRequest {
        plan: adopted[0].clone(),
        ..request.clone()
    };
    let prior_adopted = session
        .read_workbench(&id, &adopted_request, &root)
        .unwrap();
    assert!(!prior_adopted.records().unwrap()[0].current);
    assert!(matches!(
        restore(&session, &id, &adopted_request, &prior_adopted, "trial-one"),
        Err(SessionError::InvalidQuery)
    ));
    let restored = restore(&session, &id, &request, &saved, "trial-one").unwrap();
    let (from_saved, _) = session
        .adopt_opponent_trial(restored.opponent_trial_adoption().unwrap(), pair.clone())
        .unwrap();
    assert_eq!(from_saved, adopted);
    assert_eq!(
        session
            .read_workbench(&id, &request, &root)
            .unwrap()
            .token(),
        saved.token()
    );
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
    // Unreviewed generic import and Browser migration are unsupported for this native kind.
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
    assert!(matches!(
        session.adopt_opponent_trial(adoption(), pair.clone()),
        Err(SessionError::StaleSelection)
    ));
    let editor_trial = session.matchday(&editor, opp_request.clone()).unwrap();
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
    assert!(matches!(
        session.adopt_opponent_trial(
            editor_trial.opponent_trial_adoption().unwrap(),
            pair.clone()
        ),
        Err(SessionError::StaleSelection)
    ));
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

#[test]
fn saved_opposition_comparison_is_bounded_like_for_like_and_read_only() {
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
    let root = dir.path().join("artifacts");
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
    let plan = Plan {
        formation: Formation::FourThreeThree,
        locked_slots: Default::default(),
        excluded_player_ids: vec![],
    };
    let request = WorkbenchRequest {
        kind: WorkbenchKind::Opposition,
        active: MatchdayPlanKey::B,
        plan,
    };
    let mut snapshot = session.read_workbench(&id, &request, &root).unwrap();
    assert!(!root.exists());
    let compare = |session: &SelectionSession,
                   id: &str,
                   req: &WorkbenchRequest,
                   snap: &WorkbenchSnapshot,
                   ids: &[&str]| {
        session.compare_opponent_trials(
            id,
            req,
            &root,
            snap.revision(),
            snap.token().unwrap_or(""),
            &ids.iter().map(|v| v.to_string()).collect::<Vec<_>>(),
        )
    };
    let variants = [
        ("passing", Lane::Midfield, Formation::FourTwoThreeOne),
        ("technique", Lane::Midfield, Formation::FourTwoThreeOne),
        ("pace", Lane::OwnLeftAttack, Formation::FourTwoThreeOne),
        ("passing", Lane::Midfield, Formation::FourThreeThree),
    ];
    for (n, (attribute, lane, formation)) in variants.into_iter().enumerate() {
        let individual = session
            .matchday(
                &id,
                MatchdayRequest::OpponentTrial {
                    uid: 9029,
                    formation,
                    plan: request.plan.clone(),
                    active: request.active,
                    priority: Priority {
                        lane,
                        attribute: attribute.into(),
                    },
                },
            )
            .unwrap();
        let MatchdayData::OpponentTrial(report) = individual.data() else {
            panic!("trial expected")
        };
        let value =
            WorkbenchValue::Opposition(OpponentTrialAssumption::from_report(report).unwrap())
                .into_json()
                .unwrap();
        snapshot = save(
            &session,
            &id,
            &request,
            &root,
            &snapshot,
            &format!("variant-{n}"),
            value,
        )
        .unwrap();
    }
    let ids = ["variant-2", "variant-0", "variant-1"];
    let before = json!(snapshot);
    let compared = compare(&session, &id, &request, &snapshot, &ids).unwrap();
    assert_eq!(compared.id(), id);
    assert_eq!(compared.baseline.active, MatchdayPlanKey::B);
    assert_eq!(
        compared
            .trials
            .iter()
            .map(|r| r.record_id.as_str())
            .collect::<Vec<_>>(),
        ids
    );
    assert!(compared.baseline.own.complete && compared.baseline.opposition.solution.complete);
    for row in &compared.trials {
        let restored = session
            .restore_opponent_trial(
                &id,
                &request,
                &root,
                snapshot.revision(),
                snapshot.token().unwrap(),
                &row.record_id,
            )
            .unwrap();
        let MatchdayData::OpponentTrial(report) = restored.data() else {
            panic!("trial expected")
        };
        let result = report.trial.as_ref().unwrap();
        assert_eq!(json!(report.baseline), json!(compared.baseline));
        assert_eq!(json!(row.evaluation.alternative), json!(result.alternative));
        assert_eq!(json!(row.evaluation.comparison), json!(result.comparison));
        assert_eq!(
            json!(
                row.evaluation
                    .lanes
                    .iter()
                    .find(|lane| lane.lane == row.scenario.priority.lane)
                    .unwrap()
            ),
            json!(result.lane)
        );
        // Full public lane evidence (not just each variant's optimized attribute) is canonical.
        let pinned = Plan {
            locked_slots: row
                .evaluation
                .alternative
                .lineup
                .iter()
                .map(|a| (a.slot.id.clone(), a.player_id.clone()))
                .collect(),
            ..request.plan.clone()
        };
        let check = session
            .matchday(
                &id,
                MatchdayRequest::OpponentMatchups {
                    uid: row.scenario.opponent_uid,
                    formation: row.scenario.formation,
                    plan: pinned,
                    active: request.active,
                },
            )
            .unwrap();
        let MatchdayData::OpponentMatchups(check) = check.data() else {
            panic!("lane evidence expected")
        };
        assert_eq!(json!(row.evaluation.lanes), json!(check.lanes));
    }
    assert_eq!(
        compare(&session, &id, &request, &snapshot, &ids[..2])
            .unwrap()
            .trials
            .len(),
        2
    );
    for invalid in [
        vec![],
        vec!["variant-0"],
        vec!["variant-0", "variant-0"],
        vec!["variant-0", "missing"],
        vec!["variant-0", "variant-3"],
        vec!["variant-0", "invalid/key"],
        vec!["variant-0", "variant-1", "variant-2", "variant-3"],
    ] {
        assert!(matches!(
            compare(&session, &id, &request, &snapshot, &invalid),
            Err(SessionError::InvalidQuery)
        ));
    }
    let a = WorkbenchRequest {
        active: MatchdayPlanKey::A,
        ..request.clone()
    };
    assert!(matches!(
        compare(&session, &id, &a, &snapshot, &ids),
        Err(SessionError::StorageConflict)
    ));
    let changed = WorkbenchRequest {
        plan: Plan {
            locked_slots: compared
                .baseline
                .own
                .lineup
                .iter()
                .map(|a| (a.slot.id.clone(), a.player_id.clone()))
                .collect(),
            ..request.plan.clone()
        },
        ..request.clone()
    };
    let prior = session.read_workbench(&id, &changed, &root).unwrap();
    assert!(matches!(
        compare(&session, &id, &changed, &prior, &ids),
        Err(SessionError::InvalidQuery)
    ));
    assert_eq!(
        json!(session.read_workbench(&id, &request, &root).unwrap()),
        before
    );
    assert!(!session.has_pending_drafts());
    assert_eq!(fs::read(&path).unwrap(), original);

    // A changed selection revision is rejected, and opponent-only Editor values are not visible.
    let editor = session
        .set_context(&id, ReadMode::Editor, Some(9030))
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        compare(&session, &id, &request, &snapshot, &ids),
        Err(SessionError::StaleSelection)
    ));
    let preview = session
        .preview_draft(
            &editor,
            vec![DraftInput {
                kind: DraftEntity::Player,
                uid: 50026,
                field: "attributes.pace".into(),
                value: DraftValue::Number(1),
            }],
        )
        .unwrap();
    let staged = session
        .apply_draft(&editor, &preview.token)
        .unwrap()
        .id
        .clone();
    let current = session.read_workbench(&staged, &request, &root).unwrap();
    assert_eq!(current.revision(), snapshot.revision());
    let editor_report = compare(&session, &staged, &request, &current, &ids).unwrap();
    assert_eq!(json!(editor_report.baseline), json!(compared.baseline));
    for (a, b) in editor_report.trials.iter().zip(&compared.trials) {
        assert_eq!(json!(a.evaluation.lanes), json!(b.evaluation.lanes));
        assert_eq!(
            json!(a.evaluation.alternative),
            json!(b.evaluation.alternative)
        );
    }
    let removed = session
        .change_workbench(
            &staged,
            &request,
            &root,
            current.revision(),
            current.token(),
            WorkbenchChange::Remove {
                record_id: "variant-1".into(),
            },
        )
        .unwrap();
    assert!(matches!(
        compare(&session, &staged, &request, &current, &ids),
        Err(SessionError::StorageConflict)
    ));
    assert!(matches!(
        compare(&session, &staged, &request, &removed, &ids),
        Err(SessionError::InvalidQuery)
    ));
    assert_eq!(fs::read(&path).unwrap(), original);
}

#[test]
fn native_opposition_archive_review_is_add_only_scoped_and_frozen() {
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
    let request = WorkbenchRequest {
        kind: WorkbenchKind::Opposition,
        active: MatchdayPlanKey::A,
        plan: Plan {
            formation: Formation::FourThreeThree,
            locked_slots: [("gk".into(), format!("{}:50000", &hash[..12]))].into(),
            excluded_player_ids: Vec::new(),
        },
    };
    let mut prior_request = request.clone();
    prior_request.plan.locked_slots.clear();
    let trial = session
        .matchday(
            &id,
            MatchdayRequest::OpponentTrial {
                uid: 9029,
                formation: Formation::FourTwoThreeOne,
                plan: request.plan.clone(),
                active: request.active,
                priority: Priority {
                    lane: Lane::Midfield,
                    attribute: "passing".into(),
                },
            },
        )
        .unwrap();
    let MatchdayData::OpponentTrial(report) = trial.data() else {
        panic!("trial expected")
    };
    let payload = WorkbenchValue::Opposition(OpponentTrialAssumption::from_report(report).unwrap())
        .into_json()
        .unwrap();
    let source = dir.path().join("source");
    let local = dir.path().join("local");
    let empty = session
        .read_workbench(&id, &prior_request, &source)
        .unwrap();
    let older = save(
        &session,
        &id,
        &prior_request,
        &source,
        &empty,
        "older",
        payload.clone(),
    )
    .unwrap();
    let current = session.read_workbench(&id, &request, &source).unwrap();
    assert_ne!(current.revision(), older.revision());
    let saved = save(
        &session,
        &id,
        &request,
        &source,
        &current,
        "current",
        payload.clone(),
    )
    .unwrap();
    let (archive, export_snapshot) = session
        .export_workbench_archive(
            &id,
            &request,
            &source,
            saved.revision(),
            saved.token().unwrap(),
        )
        .unwrap();
    assert_eq!(export_snapshot.token(), saved.token());
    assert!(!archive.contains("lineup"));
    assert!(!archive.contains("currentAbility"));
    assert!(!archive.contains("roleFit"));
    assert!(!archive.contains("matchday-boundaries.fm"));
    let envelope: Value = serde_json::from_str(&archive).unwrap();
    assert_eq!(
        envelope["schema"],
        "managerhub.football-workbench-archive.v1"
    );
    assert_eq!(envelope["storage"], "native");
    assert_eq!(envelope["kind"], "opposition");
    let archive_path = dir.path().join("trial.json");
    fs::write(&archive_path, &archive).unwrap();
    let empty = session.read_workbench(&id, &request, &local).unwrap();
    let preview = |session: &SelectionSession,
                   req: &WorkbenchRequest,
                   snap: &WorkbenchSnapshot,
                   root: &Path| {
        session.review_workbench_archive(
            &id,
            req,
            root,
            snap.revision(),
            snap.token(),
            &archive_path,
        )
    };
    let (review, unchanged) = preview(&session, &request, &empty, &local).unwrap();
    assert_eq!(unchanged.token(), None);
    assert_eq!(review.duplicates(), 0);
    assert_eq!(review.added().len(), 2);
    assert!(review.added()[0].current);
    assert!(!review.added()[1].current);
    assert!(!local.exists());
    // Cancel by dropping the single-use review; no catalogue or lock created.
    drop(review);
    assert!(!local.exists());

    // Frozen input: changing the chosen file after preview cannot replace the
    // reviewed candidate or silently import a different payload.
    let (review, _) = preview(&session, &request, &empty, &local).unwrap();
    fs::write(&archive_path, "{}").unwrap();
    let imported = session
        .confirm_workbench_archive(&id, &request, &local, review)
        .unwrap();
    assert_eq!(imported.token(), saved.token());
    assert_eq!(imported.records().unwrap().len(), 2);
    assert_eq!(
        json!(
            session
                .restore_opponent_trial(
                    &id,
                    &request,
                    &local,
                    imported.revision(),
                    imported.token().unwrap(),
                    "current"
                )
                .unwrap()
        )["data"],
        json!(trial)["data"]
    );
    assert!(matches!(
        session.restore_opponent_trial(
            &id,
            &request,
            &local,
            imported.revision(),
            imported.token().unwrap(),
            "older"
        ),
        Err(SessionError::InvalidQuery)
    ));
    fs::write(&archive_path, &archive).unwrap();
    let (duplicates, _) = preview(&session, &request, &imported, &local).unwrap();
    assert_eq!(duplicates.duplicates(), 2);
    assert!(duplicates.added().is_empty());
    let unchanged = session
        .confirm_workbench_archive(&id, &request, &local, duplicates)
        .unwrap();
    assert_eq!(unchanged.token(), imported.token());
    assert!(matches!(
        preview(&session, &request, &empty, &local),
        Err(SessionError::StorageConflict)
    ));

    // Stale review cannot overwrite a competing addition, or be rebound to
    // another A/B scope or revision even with an empty target.
    let race = dir.path().join("race");
    let empty = session.read_workbench(&id, &request, &race).unwrap();
    let (review, _) = preview(&session, &request, &empty, &race).unwrap();
    let concurrent = save(
        &session,
        &id,
        &request,
        &race,
        &empty,
        "concurrent",
        payload.clone(),
    )
    .unwrap();
    assert!(matches!(
        session.confirm_workbench_archive(&id, &request, &race, review),
        Err(SessionError::StorageConflict)
    ));
    assert_eq!(
        session
            .read_workbench(&id, &request, &race)
            .unwrap()
            .token(),
        concurrent.token()
    );
    let (review, _) = preview(&session, &request, &concurrent, &race).unwrap();
    assert!(matches!(
        session.confirm_workbench_archive(&id, &prior_request, &race, review),
        Err(SessionError::StorageConflict)
    ));
    let mut other = request.clone();
    other.active = MatchdayPlanKey::B;
    let foreign = session.read_workbench(&id, &other, &local).unwrap();
    assert!(matches!(
        preview(&session, &other, &foreign, &local),
        Err(SessionError::InvalidQuery)
    ));
    let (review, _) = preview(&session, &request, &concurrent, &race).unwrap();
    assert!(matches!(
        session.confirm_workbench_archive(&id, &other, &race, review),
        Err(SessionError::StorageConflict)
    ));

    // Construct adversarial archives with correctly recomputed checksums:
    // digest integrity alone cannot authorize schema, identity, model or XI.
    let raw = envelope["raw"].as_str().unwrap();
    let write_raw = |replacement: String| {
        let mut altered = envelope.clone();
        altered["sha256"] = json!(format!(
            "{:x}",
            Sha256::digest(
                serde_json::to_vec(&(
                    "managerhub.football-workbench-archive.v1",
                    "native",
                    WorkbenchKind::Opposition,
                    &replacement
                ))
                .unwrap()
            )
        ));
        altered["raw"] = json!(replacement);
        fs::write(&archive_path, serde_json::to_vec(&altered).unwrap()).unwrap();
    };
    let invalid = dir.path().join("invalid");
    let empty = session.read_workbench(&id, &request, &invalid).unwrap();
    for bad in [
        raw.replace("\"passing\"", "\"currentAbility\""),
        raw.replace("\"opponentUid\":9029", "\"opponentUid\":9030"),
        raw.replace(
            "\"opponentUid\":9029",
            "\"opponentUid\":9030,\"opponentUid\":9029",
        ),
        raw.replace("\"id\":\"older\"", "\"id\":\"current\""),
        raw.replace(PRIORITY_MODEL, "unknown-model"),
    ] {
        assert_ne!(bad, raw);
        write_raw(bad);
        assert!(matches!(
            preview(&session, &request, &empty, &invalid),
            Err(SessionError::InvalidQuery)
        ));
        assert!(!invalid.exists());
    }
    let incomplete = session
        .matchday(
            &id,
            MatchdayRequest::OpponentTrial {
                uid: 9028,
                formation: Formation::FourTwoThreeOne,
                plan: request.plan.clone(),
                active: request.active,
                priority: Priority {
                    lane: Lane::Midfield,
                    attribute: "passing".into(),
                },
            },
        )
        .unwrap();
    let MatchdayData::OpponentTrial(incomplete) = incomplete.data() else {
        panic!("trial expected")
    };
    assert!(incomplete.trial.is_none());
    let old_name = serde_json::to_string(&report.baseline.opposition.club.full_name).unwrap();
    let new_name = serde_json::to_string(&incomplete.baseline.opposition.club.full_name).unwrap();
    write_raw(
        raw.replace("\"opponentUid\":9029", "\"opponentUid\":9028")
            .replace(&old_name, &new_name),
    );
    assert!(matches!(
        preview(&session, &request, &empty, &invalid),
        Err(SessionError::InvalidQuery)
    ));
    let mut tampered = envelope.clone();
    tampered["sha256"] = json!("0".repeat(64));
    fs::write(&archive_path, serde_json::to_vec(&tampered).unwrap()).unwrap();
    assert!(matches!(
        preview(&session, &request, &empty, &invalid),
        Err(SessionError::InvalidQuery)
    ));
    fs::write(&archive_path, "x".repeat(600_001)).unwrap();
    assert!(matches!(
        preview(&session, &request, &empty, &invalid),
        Err(SessionError::StorageLimit)
    ));
    fs::write(&archive_path, &archive).unwrap();
    let collision = dir.path().join("collision");
    let empty = session.read_workbench(&id, &request, &collision).unwrap();
    let mut competing = payload.clone();
    competing["priority"]["attribute"] = json!("decisions");
    let existing = save(
        &session, &id, &request, &collision, &empty, "current", competing,
    )
    .unwrap();
    assert!(matches!(
        preview(&session, &request, &existing, &collision),
        Err(SessionError::StorageConflict)
    ));
    assert_eq!(
        session
            .read_workbench(&id, &request, &collision)
            .unwrap()
            .token(),
        existing.token()
    );
    let mut full = concurrent;
    for n in 0..11 {
        full = save(
            &session,
            &id,
            &request,
            &race,
            &full,
            &format!("full-{n}"),
            payload.clone(),
        )
        .unwrap();
    }
    assert!(matches!(
        preview(&session, &request, &full, &race),
        Err(SessionError::StorageLimit)
    ));
    assert_eq!(
        session
            .read_workbench(&id, &request, &race)
            .unwrap()
            .token(),
        full.token()
    );
    assert!(!invalid.exists());
    assert!(!session.has_pending_drafts());
    assert_eq!(fs::read(&path).unwrap(), original);
}
