use managerhub_domain::drafts::DraftValue;
use managerhub_fm_save::{IdentityQuery, IdentitySort};
use managerhub_save_session::{
    BatchRequest, BatchScope, DraftAction, DraftEntity, DraftInput, EntityKind, MassField,
    ReadMode, SelectionSession, SessionError, open_selected_path,
};
use std::{path::PathBuf, sync::atomic::AtomicBool, time::Instant};

fn main() {
    let path = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("Pass a synthetic .fm fixture path"),
    )
    .canonicalize()
    .expect("Fixture path must exist");
    let start = Instant::now();
    let opened = open_selected_path(&path, &AtomicBool::new(false)).expect("Open fixture");
    let open_ms = start.elapsed().as_secs_f64() * 1000.0;
    let size = opened.source().size;
    let count = opened.source().database.counts.players;
    let mut session = SelectionSession::default();
    let id = session.select(opened).expect("Select fixture").id.clone();
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .page(&id, EntityKind::Player, count.saturating_sub(50), 50)
                .expect("Identity page"),
        );
    }
    let page_us = start.elapsed().as_secs_f64() * 1000.0;
    let uid = session
        .page(&id, EntityKind::Player, count.saturating_sub(1), 1)
        .expect("Final page")
        .records
        .first()
        .expect("At least one player")
        .uid;
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .entity_detail(&id, EntityKind::Player, uid)
                .expect("Public profile"),
        );
    }
    let detail_us = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .role_fits(&id, uid, None)
                .expect("Public role ranking"),
        );
    }
    let role_us = start.elapsed().as_secs_f64() * 1000.0;
    let role_bytes = serde_json::to_vec(
        &session
            .role_fits(&id, uid, None)
            .expect("Public role ranking"),
    )
    .expect("Serialize public role ranking")
    .len();
    let club_uid = session
        .page(&id, EntityKind::Club, 0, 1)
        .expect("Club page")
        .records
        .first()
        .expect("At least one club")
        .uid;
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .entity_detail(&id, EntityKind::Club, club_uid)
                .expect("Club profile"),
        );
    }
    let club_detail_us = start.elapsed().as_secs_f64() * 1000.0;
    let name_query = IdentityQuery {
        sort: IdentitySort::NameAsc,
        ..Default::default()
    };
    let start = Instant::now();
    std::hint::black_box(
        session
            .query(&id, EntityKind::Player, name_query.clone(), 0, 50)
            .expect("Cold name page"),
    );
    let cold_name_ms = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .query(
                    &id,
                    EntityKind::Player,
                    name_query.clone(),
                    count.saturating_sub(50),
                    50,
                )
                .expect("Warm name page"),
        );
    }
    let name_page_us = start.elapsed().as_secs_f64() * 1000.0;
    let roster = IdentityQuery {
        club_uid: Some(club_uid),
        sort: IdentitySort::NameAsc,
        ..Default::default()
    };
    let start = Instant::now();
    let roster_count = session
        .query(&id, EntityKind::Player, roster.clone(), 0, 50)
        .expect("Cold roster")
        .total;
    let cold_roster_ms = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .query(
                    &id,
                    EntityKind::Player,
                    roster.clone(),
                    roster_count.saturating_sub(50),
                    50,
                )
                .expect("Warm roster page"),
        );
    }
    let roster_page_us = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .query_people(
                    &id,
                    EntityKind::Player,
                    IdentityQuery::default(),
                    count.saturating_sub(50),
                    50,
                )
                .expect("Public person page"),
        );
    }
    let person_page_us = start.elapsed().as_secs_f64() * 1000.0;
    let person_page_bytes = serde_json::to_vec(
        &session
            .query_people(
                &id,
                EntityKind::Player,
                IdentityQuery::default(),
                count.saturating_sub(50),
                50,
            )
            .expect("Public person page"),
    )
    .expect("Serialize public person page")
    .len();
    let filter = IdentityQuery {
        search: "player42".to_owned(),
        club_uid: Some(1000),
        sort: IdentitySort::NameAsc,
    };
    let start = Instant::now();
    for _ in 0..20 {
        std::hint::black_box(
            session
                .query(&id, EntityKind::Player, filter.clone(), 0, 50)
                .expect("Filtered name page"),
        );
    }
    let filter_ms = start.elapsed().as_secs_f64() * 1000.0 / 20.0;
    let start = Instant::now();
    let mut revision = id;
    for step in 0..1000 {
        let mode = if step % 2 == 0 {
            ReadMode::Editor
        } else {
            ReadMode::Realism
        };
        revision = session
            .set_context(&revision, mode, Some(club_uid))
            .expect("Context update")
            .id
            .clone();
        std::hint::black_box(
            session
                .entity_detail(&revision, EntityKind::Player, uid)
                .expect("Mode-projected profile"),
        );
    }
    let context_profile_us = start.elapsed().as_secs_f64() * 1000.0;
    revision = session
        .set_context(&revision, ReadMode::Editor, Some(club_uid))
        .expect("Editor context")
        .id
        .clone();
    let mut inputs = Vec::new();
    for offset in (0..count.min(1000)).step_by(100) {
        let page = session
            .page(&revision, EntityKind::Player, offset, 100)
            .expect("Draft benchmark page");
        inputs.extend(page.records.into_iter().map(|row| DraftInput {
            kind: DraftEntity::Player,
            uid: row.uid,
            field: "actualCa".into(),
            value: DraftValue::Number(200),
        }));
    }
    let start = Instant::now();
    let prepared = session
        .preview_draft(&revision, inputs)
        .expect("Mass draft preview");
    let draft_preview_ms = start.elapsed().as_secs_f64() * 1000.0;
    let draft_preview_fields = prepared.changes.len();
    let start = Instant::now();
    revision = session
        .apply_draft(&revision, &prepared.token)
        .expect("Apply draft")
        .id
        .clone();
    let draft_apply_ms = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    revision = session
        .draft_action(&revision, DraftAction::Undo)
        .expect("Undo draft")
        .id
        .clone();
    revision = session
        .draft_action(&revision, DraftAction::Redo)
        .expect("Redo draft")
        .id
        .clone();
    let draft_undo_redo_ms = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .draft_fields(&revision, DraftEntity::Player, uid)
                .expect("Editable fields"),
        );
    }
    let draft_fields_us = start.elapsed().as_secs_f64() * 1000.0;
    let draft_fields_bytes = serde_json::to_vec(
        &session
            .draft_fields(&revision, DraftEntity::Player, uid)
            .unwrap(),
    )
    .unwrap()
    .len();
    println!(
        "draft_preview_fields={draft_preview_fields} draft_preview_ms={draft_preview_ms:.2} draft_apply_ms={draft_apply_ms:.2} draft_undo_redo_ms={draft_undo_redo_ms:.2} mean_draft_fields_us={draft_fields_us:.2} draft_fields_bytes={draft_fields_bytes}"
    );
    revision = session
        .draft_action(&revision, DraftAction::Discard)
        .unwrap()
        .id
        .clone();
    let mass = |search: &str, all, value| BatchRequest::Mass {
        kind: DraftEntity::Player,
        scope: BatchScope {
            all,
            search: search.into(),
            club_uid: None,
            maximum_age: None,
        },
        fields: vec![MassField {
            field: "actualCa".into(),
            value,
        }],
    };
    let start = Instant::now();
    let batch = session
        .preview_batch_draft(&revision, mass("", true, 100))
        .expect("All-record no-op");
    assert_eq!(batch.counts.unchanged, count);
    assert!(batch.preview.is_none());
    let batch_noop_ms = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    let result = session.preview_batch_draft(&revision, mass("", true, 200));
    assert!(matches!(
        result,
        Err(SessionError::Draft(
            managerhub_domain::drafts::DraftError::Limit
        ))
    ));
    let batch_limit_ms = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    let batch = session
        .preview_batch_draft(&revision, mass("Synthetic100 ", false, 200))
        .unwrap();
    let batch_search_ms = start.elapsed().as_secs_f64() * 1000.0;
    assert!(batch.counts.changed > 0);
    println!(
        "batch_all_noop_ms={batch_noop_ms:.2} batch_limit_ms={batch_limit_ms:.2} batch_search_ms={batch_search_ms:.2} batch_search_matches={}",
        batch.counts.matched
    );
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .ability_budget(&revision, uid, None)
                .expect("Source ability diagnostics"),
        );
    }
    let ability_us = start.elapsed().as_secs_f64() * 1000.0;
    let ability_bytes = serde_json::to_vec(&session.ability_budget(&revision, uid, None).unwrap())
        .unwrap()
        .len();
    let preview = session
        .preview_draft(
            &revision,
            vec![DraftInput {
                kind: DraftEntity::Player,
                uid,
                field: "actualCa".into(),
                value: DraftValue::Number(180),
            }],
        )
        .unwrap();
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .ability_budget(&revision, uid, Some(&preview.token))
                .expect("Proposed ability diagnostics"),
        );
    }
    let ability_preview_us = start.elapsed().as_secs_f64() * 1000.0;
    let projected = session
        .ability_budget(&revision, uid, Some(&preview.token))
        .unwrap();
    assert!(projected.proposed.is_some());
    let ability_preview_bytes = serde_json::to_vec(&projected).unwrap().len();
    println!(
        "ability_us={ability_us:.2} ability_bytes={ability_bytes} ability_preview_us={ability_preview_us:.2} ability_preview_bytes={ability_preview_bytes}"
    );
    let scenario: managerhub_save_session::DevelopmentScenario =
        serde_json::from_value(serde_json::json!({
            "target":{"roleId":"central-midfielder","position":"MC","duty":"support"},
            "benchmark":16,"overrides":{},"locked":[]
        }))
        .unwrap();
    let dev_source_bytes = serde_json::to_vec(&session.development_source(&revision, uid).unwrap())
        .unwrap()
        .len();
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .development(&revision, uid, [scenario.clone(), scenario.clone()], None)
                .unwrap(),
        );
    }
    let development_us = start.elapsed().as_secs_f64() * 1000.0;
    let dev_bytes = serde_json::to_vec(
        &session
            .development(&revision, uid, [scenario.clone(), scenario.clone()], None)
            .unwrap(),
    )
    .unwrap()
    .len();
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .development(
                    &revision,
                    uid,
                    [scenario.clone(), scenario.clone()],
                    Some(managerhub_save_session::AllocationRequest {
                        scenario: scenario.clone(),
                        points: 40,
                    }),
                )
                .unwrap(),
        );
    }
    let allocation_us = start.elapsed().as_secs_f64() * 1000.0;
    let allocation_bytes = serde_json::to_vec(
        &session
            .development(
                &revision,
                uid,
                [scenario.clone(), scenario.clone()],
                Some(managerhub_save_session::AllocationRequest {
                    scenario,
                    points: 40,
                }),
            )
            .unwrap(),
    )
    .unwrap()
    .len();
    println!(
        "development_pair_us={development_us:.2} development_source_bytes={dev_source_bytes} development_pair_bytes={dev_bytes} development_allocation_us={allocation_us:.2} development_allocation_bytes={allocation_bytes}"
    );
    let plans: [managerhub_save_session::SquadPlan; 2] =
        serde_json::from_value(serde_json::json!([
            {"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":[]},
            {"formation":"4-2-3-1","lockedSlots":{},"excludedPlayerIds":[]}
        ]))
        .unwrap();
    let revision = session
        .set_context(&revision, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    let start = Instant::now();
    for _ in 0..3 {
        std::hint::black_box(session.squad(&revision, plans.clone()).unwrap());
    }
    let squad_ms = start.elapsed().as_secs_f64() * 1000.0 / 3.0;
    let squad_bytes = serde_json::to_vec(&session.squad(&revision, plans.clone()).unwrap())
        .unwrap()
        .len();
    let start = Instant::now();
    for _ in 0..3 {
        std::hint::black_box(
            session
                .squad_candidates(
                    &revision,
                    managerhub_save_session::Formation::FourThreeThree,
                    Some("gk".into()),
                    String::new(),
                )
                .unwrap(),
        );
    }
    let candidates_ms = start.elapsed().as_secs_f64() * 1000.0 / 3.0;
    let candidates_bytes = serde_json::to_vec(
        &session
            .squad_candidates(
                &revision,
                managerhub_save_session::Formation::FourThreeThree,
                Some("gk".into()),
                String::new(),
            )
            .unwrap(),
    )
    .unwrap()
    .len();
    let revision = session
        .set_context(&revision, ReadMode::Realism, Some(club_uid))
        .unwrap()
        .id
        .clone();
    let start = Instant::now();
    for _ in 0..3 {
        std::hint::black_box(session.squad(&revision, plans.clone()).unwrap());
    }
    let club_squad_ms = start.elapsed().as_secs_f64() * 1000.0 / 3.0;
    println!(
        "squad_pair_ms={squad_ms:.2} squad_pair_bytes={squad_bytes} squad_candidates_ms={candidates_ms:.2} squad_candidates_bytes={candidates_bytes} club_squad_pair_ms={club_squad_ms:.2}"
    );
    let squad = serde_json::to_value(session.squad(&revision, plans).unwrap()).unwrap();
    let lineup: std::collections::BTreeMap<String, String> = squad["solutions"][0]["lineup"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["slot"]["id"].as_str().unwrap().to_owned(),
                row["playerId"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(lineup.len(), 11);
    let pinned = managerhub_save_session::SquadPlan {
        formation: managerhub_save_session::Formation::FourThreeThree,
        locked_slots: lineup.clone(),
        excluded_player_ids: Vec::new(),
    };
    let pinned_plans = [pinned.clone(), pinned];
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .validate_squad_plans(&revision, pinned_plans.clone())
                .unwrap(),
        );
    }
    let validate_us = start.elapsed().as_secs_f64() * 1000.0;
    let validate_bytes = serde_json::to_vec(
        &session
            .validate_squad_plans(&revision, pinned_plans)
            .unwrap(),
    )
    .unwrap()
    .len();
    println!(
        "saved_plan_validation_us={validate_us:.2} saved_plan_validation_bytes={validate_bytes}"
    );

    let scenario: managerhub_save_session::TacticalScenario = serde_json::from_value(serde_json::json!({
        "formation":"4-3-3",
        "placements":{"possession":{"lb":{"x":2,"y":5},"rb":{"x":18,"y":5},"lcm":{"x":10,"y":7},"cm":{"x":10,"y":7},"rcm":{"x":10,"y":7}},"defending":{"lcb":{"x":1,"y":15},"rcb":{"x":19,"y":15}}},
        "instructions":{"width":"balanced","tempo":"balanced","pressing":"low","defensiveLine":"high"}
    })).unwrap();
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .tactical(&revision, scenario.clone(), lineup.clone())
                .unwrap(),
        );
    }
    let tactical_us = start.elapsed().as_secs_f64() * 1000.0;
    let tactical_bytes = serde_json::to_vec(
        &session
            .tactical(&revision, scenario, lineup.clone())
            .unwrap(),
    )
    .unwrap()
    .len();
    println!("tactical_mean_us={tactical_us:.2} tactical_bytes={tactical_bytes}");
    let routines = [
        "corner-attack",
        "free-kick-attack",
        "throw-in-attack",
        "corner-defend",
        "free-kick-defend",
        "throw-in-defend",
    ];
    let start = Instant::now();
    for i in 0..1000 {
        std::hint::black_box(
            session
                .set_piece(
                    &revision,
                    managerhub_save_session::Formation::FourThreeThree,
                    lineup.clone(),
                    routines[i % routines.len()].into(),
                    Default::default(),
                )
                .unwrap(),
        );
    }
    let set_piece_us = start.elapsed().as_secs_f64() * 1000.0;
    let set_piece_bytes = routines
        .iter()
        .map(|routine| {
            serde_json::to_vec(
                &session
                    .set_piece(
                        &revision,
                        managerhub_save_session::Formation::FourThreeThree,
                        lineup.clone(),
                        (*routine).into(),
                        Default::default(),
                    )
                    .unwrap(),
            )
            .unwrap()
            .len()
        })
        .max()
        .unwrap();
    println!("set_piece_mean_us={set_piece_us:.2} set_piece_max_bytes={set_piece_bytes}");
    let selection = session.selected().unwrap();
    let source = &selection.source.sha256[..12];
    let ids: Vec<_> = session
        .page(&revision, EntityKind::Player, 0, 50)
        .unwrap()
        .records
        .iter()
        .map(|row| format!("{source}:{}", row.uid))
        .collect();
    let candidate = ids[1].clone();
    use managerhub_save_session::{Formation, ScoutRequest};
    for (label, repeats) in [
        ("shortlist", 100),
        ("roles", 100),
        ("contribution_all", 3),
        ("club_trial", 3),
    ] {
        let request = || match label {
            "shortlist" => ScoutRequest::Shortlist { ids: ids.clone() },
            "roles" => ScoutRequest::Roles {
                ids: ids.clone(),
                role_id: "advanced-forward".into(),
                reference_id: Some(candidate.clone()),
            },
            "contribution_all" => ScoutRequest::Contribution {
                player_id: candidate.clone(),
                club_uid: None,
                formation: Formation::FourThreeThree,
            },
            _ => ScoutRequest::Club {
                ids: ids.clone(),
                club_uid,
                formation: Formation::FourThreeThree,
                slot_id: "gk".into(),
                candidate_id: Some(candidate.clone()),
            },
        };
        let start = Instant::now();
        for _ in 0..repeats {
            std::hint::black_box(session.scout(&revision, request()).unwrap());
        }
        let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(repeats);
        let bytes = serde_json::to_vec(&session.scout(&revision, request()).unwrap())
            .unwrap()
            .len();
        println!("scout_{label}_ms={ms:.3} scout_{label}_bytes={bytes}");
    }
    use managerhub_domain::club_planning::{Assumptions, Decision};
    use managerhub_domain::club_strategy::ContinuityCriteria;
    use managerhub_save_session::ClubPlanningRequest;
    let outside_uid = candidate.split_once(':').unwrap().1.parse().unwrap();
    for (label, request, repeats) in [
        (
            "runway",
            ClubPlanningRequest::Runway {
                offset: 0,
                weeks: 52,
            },
            20,
        ),
        (
            "search",
            ClubPlanningRequest::Search {
                decision: Decision::Buy,
                query: "synthetic".into(),
            },
            20,
        ),
        (
            "search_miss",
            ClubPlanningRequest::Search {
                decision: Decision::Buy,
                query: "not-an-observed-player".into(),
            },
            20,
        ),
        (
            "youth",
            ClubPlanningRequest::Youth {
                formation: Formation::FourThreeThree,
                max_age: 23,
                offset: 0,
            },
            3,
        ),
        (
            "continuity",
            ClubPlanningRequest::Continuity {
                plan: managerhub_save_session::SquadPlan {
                    formation: Formation::FourThreeThree,
                    locked_slots: Default::default(),
                    excluded_player_ids: vec![],
                },
                criteria: ContinuityCriteria {
                    years: 1,
                    max_age: 45,
                    maximum_weekly_wage_gbp: Some(10000),
                    minimum_average_fit: 60,
                },
            },
            3,
        ),
        (
            "buy",
            ClubPlanningRequest::Transfer {
                uid: outside_uid,
                formation: Formation::FourThreeThree,
                assumptions: Assumptions {
                    decision: Decision::Buy,
                    fee_gbp: Some(50_000),
                    weekly_club_wage_gbp: Some(3_000),
                    weeks: 52,
                },
            },
            3,
        ),
    ] {
        let start = Instant::now();
        for _ in 0..repeats {
            std::hint::black_box(session.club_planning(&revision, request.clone()).unwrap());
        }
        let mean_ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(repeats);
        let bytes = serde_json::to_vec(&session.club_planning(&revision, request).unwrap())
            .unwrap()
            .len();
        println!("club_planning_{label}_ms={mean_ms:.3} club_planning_{label}_bytes={bytes}");
    }
    use managerhub_domain::matchday::Strategy;
    use managerhub_save_session::{MatchdayPlanKey, MatchdayRequest};
    let matchday_plan = managerhub_save_session::SquadPlan {
        formation: Formation::FourThreeThree,
        locked_slots: Default::default(),
        excluded_player_ids: vec![],
    };
    let opponent_uid = if club_uid == 1000 { 1001 } else { 1000 };
    for (label, request, repeats) in [
        (
            "contingency",
            MatchdayRequest::Contingency {
                plan: matchday_plan.clone(),
                absent_ids: vec![lineup["gk"].clone()],
                strategy: Strategy::PreserveSlots,
            },
            3,
        ),
        (
            "leadership",
            MatchdayRequest::Leadership {
                plan: matchday_plan.clone(),
            },
            3,
        ),
        (
            "training",
            MatchdayRequest::Training {
                plan: matchday_plan.clone(),
                benchmark: 20,
            },
            3,
        ),
        (
            "review",
            MatchdayRequest::Review {
                plan: matchday_plan.clone(),
                active: MatchdayPlanKey::A,
            },
            3,
        ),
        (
            "briefing",
            MatchdayRequest::Briefing {
                plan: matchday_plan,
                active: MatchdayPlanKey::A,
                scenario: serde_json::from_value(serde_json::json!({
                    "formation": "4-3-3",
                    "placements": {"possession": {}, "defending": {}},
                    "instructions": {"width": "balanced", "tempo": "balanced",
                        "pressing": "balanced", "defensiveLine": "balanced"}
                }))
                .unwrap(),
            },
            3,
        ),
        (
            "search",
            MatchdayRequest::OpponentSearch {
                query: "synthetic".into(),
            },
            100,
        ),
        (
            "opponent",
            MatchdayRequest::Opponent {
                uid: opponent_uid,
                formation: Formation::FourThreeThree,
            },
            3,
        ),
    ] {
        let start = Instant::now();
        for _ in 0..repeats {
            std::hint::black_box(session.matchday(&revision, request.clone()).unwrap());
        }
        let mean_ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(repeats);
        let bytes = serde_json::to_vec(&session.matchday(&revision, request).unwrap())
            .unwrap()
            .len();
        println!("matchday_{label}_ms={mean_ms:.3} matchday_{label}_bytes={bytes}");
    }
    #[cfg(target_os = "linux")]
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status
            .lines()
            .filter(|line| line.starts_with("VmRSS:") || line.starts_with("VmHWM:"))
        {
            println!("{line}");
        }
    }
    println!(
        "open_ms={open_ms:.2} mean_50_record_page_us={page_us:.2} mean_public_profile_us={detail_us:.2} mean_role_ranking_us={role_us:.2} role_ranking_bytes={role_bytes} mean_club_profile_us={club_detail_us:.2} cold_name_ms={cold_name_ms:.2} mean_name_page_us={name_page_us:.2} cold_roster_ms={cold_roster_ms:.2} mean_roster_page_us={roster_page_us:.2} mean_filter_ms={filter_ms:.2} mean_context_profile_us={context_profile_us:.2} mean_person_page_us={person_page_us:.2} person_page_bytes={person_page_bytes} source_bytes={size} players={count}"
    );
}
