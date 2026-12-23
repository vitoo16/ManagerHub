use super::scoring::{
    build_rca_input, concrete_role_duties, concrete_role_duties_for_position, inspect_live_ability,
    position_strengths_weaknesses, strengths_and_weaknesses,
};
use super::state::{DevAction, FeasibilityWarning, LiveAnalysisState, LiveDevState};
use crate::live_review::ALL_POSITIONS;
use managerhub_domain::rca;
use managerhub_domain::roles::{self, RoleTarget};
use managerhub_fm_live::{
    AbilitySummary, CandidateKind, ObservationMode, RosterObservation, SyntheticPlayerFixture,
};

const BUILD: &str = "13.3.3f359652";

/// Cross-sectional diagnostic only. Stored CA is not the engine's target RCA.
#[cfg(windows)]
#[test]
#[ignore = "requires a disposable FM2013 career in a local Windows QA session"]
fn live_rca_diagnostic() {
    use managerhub_fm_live::{Admission, PlayerFields, discover_with_mode};
    use std::sync::atomic::AtomicBool;
    let cancel = AtomicBool::new(false);
    let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected one supported QA career");
    };
    assert_eq!(obs.build(), BUILD);
    let roster = obs.roster();
    let mut ids: Vec<_> = roster.players().iter().map(|p| p.uid()).collect();
    ids.sort_unstable();
    let fields = PlayerFields::RATINGS.with(PlayerFields::ABILITY);
    // A difference from stored CA measures the impact of replacing it,
    // not error against an independent recommended-ability label.
    #[derive(Default)]
    struct Impact {
        same: usize,
        increased: usize,
        decreased: usize,
        gaps: Vec<u16>,
    }
    let (mut errors, above_pa, mut impact) = obs
        .fold_player_projections(
            &ids,
            fields,
            (Vec::new(), 0usize, Impact::default()),
            &cancel,
            |(errors, above, impact), batch| {
                for player in batch.rows() {
                    let Some(mut input) = build_rca_input(roster, player) else {
                        continue;
                    };
                    let (result, choice) = rca::inspect_fm2013_draft(&input, BUILD);
                    match choice {
                        rca::DraftCa::AlreadyMatched => impact.same += 1,
                        rca::DraftCa::Estimate(next) => {
                            let ca = result.ca.expect("fixed CA required for estimate");
                            assert!(result.pa.is_some_and(|pa| next <= pa));
                            assert_eq!(Some(next), result.advisory_rca);
                            assert_ne!(next, ca);
                            impact.increased += usize::from(next > ca);
                            impact.decreased += usize::from(next < ca);
                            impact.gaps.push(ca.abs_diff(next));
                        }
                        _ => {}
                    }
                    assert!(!result.auto_match_available && result.recommended_ca.is_none());
                    input.actual_ca = None;
                    input.potential_ability = None;
                    let blind = rca::inspect_ability(&input, Some("FM2013"), Some(BUILD));
                    assert_eq!(result.advisory_rca, blind.advisory_rca);
                    if let (Some(ca), Some(prediction)) = (result.ca, blind.advisory_rca) {
                        errors.push(ca.abs_diff(prediction));
                        *above += usize::from(result.pa.is_some_and(|pa| prediction > pa));
                    }
                }
                Ok(())
            },
        )
        .expect("stable live data throughout the fold");
    errors.sort_unstable();
    let n = errors.len();
    assert!(n > 0);
    let exact = errors.partition_point(|e| *e == 0);
    let within_one = errors.partition_point(|e| *e <= 1);
    let mae = errors.iter().map(|e| usize::from(*e)).sum::<usize>() as f64 / n as f64;
    println!(
        "date={} roster={} compared={n} exact={exact} within_one={within_one} mae={mae:.3} p95={} max={} above_known_pa={above_pa}",
        obs.candidate_game_date(),
        ids.len(),
        errors[(95 * n).div_ceil(100) - 1],
        errors[n - 1]
    );
    impact.gaps.sort_unstable();
    let changed = impact.gaps.len();
    assert_eq!(changed, impact.increased + impact.decreased);
    assert!(impact.same + changed <= n);
    println!(
        "estimated draft impact eligible={} unchanged={} increases={} decreases={} gap_ge_5={} gap_ge_10={} largest_gap={:?}",
        impact.same + changed,
        impact.same,
        impact.increased,
        impact.decreased,
        changed - impact.gaps.partition_point(|v| *v < 5),
        changed - impact.gaps.partition_point(|v| *v < 10),
        impact.gaps.last()
    );
}

fn outfield_ratings(base: u8, left_foot: u8, right_foot: u8) -> Vec<(&'static str, u8)> {
    vec![
        ("corners", base),
        ("crossing", base),
        ("dribbling", base),
        ("finishing", base),
        ("firstTouch", base),
        ("freekicks", base),
        ("heading", base),
        ("longShots", base),
        ("longthrows", base),
        ("marking", base),
        ("passing", base),
        ("penaltyTaking", base),
        ("tackling", base),
        ("technique", base),
        ("aggression", base),
        ("anticipation", base),
        ("bravery", base),
        ("composure", base),
        ("concentration", base),
        ("creativity", base),
        ("decisions", base),
        ("determination", base),
        ("flair", base),
        ("influence", base),
        ("offTheBall", base),
        ("positioning", base),
        ("teamwork", base),
        ("workrate", base),
        ("acceleration", base),
        ("agility", base),
        ("balance", base),
        ("jumping", base),
        ("naturalFitness", base),
        ("pace", base),
        ("stamina", base),
        ("strength", base),
        ("leftFoot", left_foot),
        ("rightFoot", right_foot),
    ]
}

fn gk_ratings(base: u8) -> Vec<(&'static str, u8)> {
    vec![
        ("aerialAbility", base),
        ("commandOfArea", base),
        ("communication", base),
        ("eccentricity", base),
        ("handling", base),
        ("kicking", base),
        ("oneOnOnes", base),
        ("reflexes", base),
        ("rushingOut", base),
        ("tendencyToPunch", base),
        ("throwing", base),
        ("aggression", base),
        ("anticipation", base),
        ("bravery", base),
        ("composure", base),
        ("concentration", base),
        ("creativity", base),
        ("decisions", base),
        ("determination", base),
        ("flair", base),
        ("influence", base),
        ("offTheBall", base),
        ("positioning", base),
        ("teamwork", base),
        ("workrate", base),
        ("acceleration", base),
        ("agility", base),
        ("balance", base),
        ("jumping", base),
        ("naturalFitness", base),
        ("pace", base),
        ("stamina", base),
        ("strength", base),
        ("firstTouch", base),
        ("passing", base),
        ("freekicks", base),
        ("penaltyTaking", base),
        ("leftFoot", 8),
        ("rightFoot", 20),
    ]
}

fn synthetic_roster(mode: ObservationMode) -> RosterObservation {
    RosterObservation::synthetic_player_fixture(
        mode,
        vec![
            SyntheticPlayerFixture {
                uid: 1001,
                name: "Midfielder One".into(),
                kind: CandidateKind::Player,
                ratings: outfield_ratings(14, 12, 20),
                positions: vec![("MC", 20), ("AMC", 15), ("GK", 1)],
                ability: Some(AbilitySummary {
                    current_ability: 140,
                    potential_ability: 175,
                }),
                ..Default::default()
            },
            SyntheticPlayerFixture {
                uid: 1002,
                name: "Keeper One".into(),
                kind: CandidateKind::Player,
                ratings: gk_ratings(15),
                positions: vec![("GK", 20)],
                ability: Some(AbilitySummary {
                    current_ability: 150,
                    potential_ability: 165,
                }),
                ..Default::default()
            },
            SyntheticPlayerFixture {
                uid: 1003,
                name: "Dynamic Youth".into(),
                kind: CandidateKind::Player,
                ratings: outfield_ratings(11, 10, 18),
                positions: vec![("AMC", 18)],
                ability: Some(AbilitySummary {
                    current_ability: 110,
                    potential_ability: -9,
                }),
                ..Default::default()
            },
            SyntheticPlayerFixture {
                uid: 1004,
                name: "Sparse Missing".into(),
                kind: CandidateKind::Player,
                ratings: vec![("passing", 15), ("leftFoot", 12), ("rightFoot", 20)],
                positions: vec![("MC", 20)],
                ability: None,
                ..Default::default()
            },
        ],
    )
}

#[test]
fn adapter_maps_native_attributes_positions_feet_and_ca_pa_from_roster_fixture() {
    let roster = synthetic_roster(ObservationMode::EditorPreview);

    // 1. Outfield adapter mapping
    let mid = roster.player(1001).expect("midfielder present");
    let input = build_rca_input(&roster, mid).expect("editor preview builds RcaPlayerInput");
    assert_eq!(input.left_foot, Some(12.0));
    assert_eq!(input.right_foot, Some(20.0));
    assert!(!input.attributes.contains_key("leftFoot"));
    assert!(!input.attributes.contains_key("rightFoot"));
    assert_eq!(input.attributes.get("passing"), Some(&14.0));
    for key in ["vision", "workRate", "leadership", "jumpingReach"] {
        assert_eq!(input.attributes.get(key), Some(&14.0));
    }
    assert_eq!(input.positions.get("MC"), Some(&20.0));
    assert_eq!(input.positions.get("AMC"), Some(&15.0));
    assert_eq!(input.actual_ca, Some(140.0));
    assert_eq!(input.potential_ability, Some(175.0));

    let snap = inspect_live_ability(&roster, mid, BUILD).expect("ability snapshot");
    assert!(!snap.auto_match_available);
    assert_eq!(snap.ca, Some(140));
    assert_eq!(snap.pa, Some(175));
    assert_eq!(snap.remaining_potential, Some(35));
    assert!(snap.advisory_rca.is_some());
    assert_eq!(snap.rca_diagnostics.selected_position, Some("MC"));

    // 2. Goalkeeper adapter mapping
    let gk = roster.player(1002).expect("keeper present");
    let gk_snap = inspect_live_ability(&roster, gk, BUILD).expect("gk ability snapshot");
    assert_eq!(gk_snap.rca_diagnostics.selected_position, Some("GK"));
    assert!(gk_snap.advisory_rca.is_some());
    assert!(!gk_snap.auto_match_available);

    // 3. Dynamic negative PA (-9) stays None for fixed PA & remaining potential
    let youth = roster.player(1003).expect("youth present");
    let youth_snap = inspect_live_ability(&roster, youth, BUILD).expect("youth snapshot");
    assert_eq!(youth_snap.ca, Some(110));
    assert_eq!(youth_snap.pa, None);
    assert_eq!(youth_snap.remaining_potential, None);

    // 4. Missing attributes & absent ability yield insufficient coverage
    let sparse = roster.player(1004).expect("sparse present");
    let sparse_input = build_rca_input(&roster, sparse).expect("sparse input");
    assert_eq!(sparse_input.attributes.len(), 1);
    assert_eq!(sparse_input.actual_ca, None);
    assert_eq!(sparse_input.potential_ability, None);
    let sparse_snap = inspect_live_ability(&roster, sparse, BUILD).expect("sparse snapshot");
    assert_eq!(sparse_snap.advisory_rca, None);
    assert!(sparse_snap.rca_diagnostics.observed_weight_coverage < 0.85);
}

#[test]
fn adapter_enforces_public_mode_isolation_and_revision_source_rejection() {
    let public_roster = synthetic_roster(ObservationMode::Public);
    let editor_roster = synthetic_roster(ObservationMode::EditorPreview);

    let pub_player = public_roster.player(1001).expect("public player");
    assert!(build_rca_input(&public_roster, pub_player).is_none());
    assert!(inspect_live_ability(&public_roster, pub_player, BUILD).is_none());
    assert!(strengths_and_weaknesses(&public_roster, pub_player).is_none());

    let mut state = LiveAnalysisState::default();
    let rev1_editor = (1, 4242, ObservationMode::EditorPreview);
    let rev2_editor = (2, 4242, ObservationMode::EditorPreview);
    let rev1_public = (1, 4242, ObservationMode::Public);

    // Public mode cannot pin or resolve comparison
    state.sync_observation(rev1_public);
    assert!(!state.pin_compare(rev1_public, &public_roster, 1001));
    assert!(
        state
            .resolve_compare(rev1_public, &public_roster, 1002)
            .is_none()
    );

    // EditorPreview pins cleanly for its exact revision
    state.sync_observation(rev1_editor);
    assert!(state.pin_compare(rev1_editor, &editor_roster, 1001));
    assert_eq!(
        state
            .resolve_compare(rev1_editor, &editor_roster, 1002)
            .map(|p| p.uid()),
        Some(1001)
    );
    // Same player cannot compare against itself
    assert!(
        state
            .resolve_compare(rev1_editor, &editor_roster, 1001)
            .is_none()
    );
    // Mixed revision or mixed mode rejects comparison
    assert!(
        state
            .resolve_compare(rev2_editor, &editor_roster, 1002)
            .is_none()
    );
    assert!(
        state
            .resolve_compare(rev1_public, &editor_roster, 1002)
            .is_none()
    );
    assert!(
        state
            .resolve_compare(rev1_editor, &public_roster, 1002)
            .is_none()
    );

    // Mode switch to Public clears pinned comparison & dev scenario
    state.dev.overrides.insert("passing".into(), 17);
    state.sync_observation(rev1_public);
    assert_eq!(state.compare_uid, None);
    assert!(state.dev.overrides.is_empty());

    // Invalidation clears everything
    state.sync_observation(rev2_editor);
    assert!(state.pin_compare(rev2_editor, &editor_roster, 1001));
    state.invalidate();
    assert_eq!(state.compare_uid, None);
    assert!(
        state
            .resolve_compare(rev2_editor, &editor_roster, 1002)
            .is_none()
    );
}

#[test]
fn development_simulator_supports_retraining_locks_targets_budget_warnings_and_reset() {
    let roster = synthetic_roster(ObservationMode::EditorPreview);
    let mid = roster.player(1001).expect("midfielder");
    let input = build_rca_input(&roster, mid).expect("input");

    // Concrete role duties evaluate directly without cloning
    let duties = concrete_role_duties(&input);
    assert!(!duties.is_empty());
    assert!(duties.iter().all(|d| d.familiarity.unwrap_or(0) >= 10));

    // 1. Default initializes to natural MC
    let mut dev = LiveDevState::default();
    dev.ensure_player_defaults(&input, 1001);
    assert_eq!(dev.position, "MC");

    // 2. Retraining hypothesis to unfamiliar ST triggers PositionalRetraining warning
    dev.select_position("ST");
    assert_eq!(dev.position, "ST");
    let (retrain_res, retrain_warnings) = dev.evaluate(&input, BUILD).expect("ST eval");
    // The live fixture supplies a complete position array, including known zeroes.
    assert_eq!(retrain_res.familiarity, Some(0));
    let mut missing_st = input.clone();
    assert_eq!(missing_st.positions.remove("ST"), Some(0.0));
    let (unknown, warnings) = dev.evaluate(&missing_st, BUILD).expect("missing ST eval");
    assert_eq!(unknown.familiarity, None);
    assert!(warnings.iter().any(|w| matches!(
        w,
        FeasibilityWarning::PositionalRetraining { position, familiarity: None } if position == "ST"
    )));
    assert!(retrain_warnings.iter().any(|w| matches!(
        w,
        FeasibilityWarning::PositionalRetraining { position, .. } if position == "ST"
    )));

    // 3. Switch back to MC, lock the top demanded attribute, allocate 15 points
    dev.select_position("MC");
    let (base_res, _) = dev.evaluate(&input, BUILD).expect("MC base eval");
    let locked_key = base_res.rows[0].key;
    dev.toggle_lock(locked_key);
    dev.step_override(locked_key, 14, 2);
    assert!(!dev.overrides.contains_key(locked_key));

    dev.set_benchmark(18);
    dev.set_budget(15);
    let alloc = dev
        .apply_budget_allocation(&input, BUILD)
        .expect("budget allocation");
    assert!(alloc.used > 0);
    assert!(!dev.overrides.contains_key(locked_key));

    let (after_res, _) = dev.evaluate(&input, BUILD).expect("MC after eval");
    assert!(after_res.after.score >= after_res.before.score);
    assert!(after_res.editor.is_some());

    // 4. Exceeds PA warning fires when projected RCA exceeds a tight PA cap
    let mut tight_input = input.clone();
    tight_input.potential_ability = Some(130.0);
    let (_, tight_warnings) = dev.evaluate(&tight_input, BUILD).expect("tight PA eval");
    assert!(
        tight_warnings
            .iter()
            .any(|w| matches!(w, FeasibilityWarning::ExceedsPotentialAbility { .. }))
    );

    // 5. Reset clears overrides, locks, and budget tracking
    dev.reset_scenario();
    assert!(dev.overrides.is_empty());
    assert!(dev.locked.is_empty());
    assert_eq!(dev.last_alloc_used, None);
    assert_eq!(dev.player_uid, None);
}

#[test]
fn pitch_and_planner_share_all_concrete_positions_and_selected_duty() {
    let roster = synthetic_roster(ObservationMode::EditorPreview);
    let player = roster.player(1001).unwrap();
    let input = build_rca_input(&roster, player).unwrap();
    let mut view = LiveDevState::default();
    for &position in ALL_POSITIONS {
        view.select_best(&input, position);
        let choices = concrete_role_duties_for_position(&input, position);
        assert_eq!(view.position, position);
        assert_eq!(view.role_id, choices[0].role_id);
        assert_eq!(view.duty, choices[0].duty);
        assert!(choices.iter().all(|row| row.position == position));
    }
    view.select_role("deep-lying-forward");
    view.select_duty("support");
    let (strong, weak) = position_strengths_weaknesses(&roster, player, &view);
    assert!(strong.iter().all(|(_, v)| *v >= view.benchmark));
    assert!(weak.iter().all(|(_, v)| *v < view.benchmark));
    assert!(strong.iter().chain(&weak).all(|(k, _)| k != "finishing"));
}

#[test]
fn recruitment_restores_the_exact_duty_without_replacing_other_plans() {
    let mut state = LiveAnalysisState::default();
    let target = |duty| RoleTarget::new("ST", "deep-lying-forward", duty).unwrap();
    state.focus_recruit(7, target("support"));
    state.dev.set_budget(20);
    state.focus_recruit(8, target("attack"));
    assert_eq!(state.dev.player_uid, Some(8));
    assert!(state.plans.get(&8).is_none_or(Vec::is_empty));
    state.focus_recruit(7, target("attack"));
    assert_eq!(state.dev.duty, "attack");
    assert_eq!(state.dev.budget, 10);
    state.focus_recruit(7, target("support"));
    assert_eq!(state.dev.budget, 20);
}

#[test]
fn player_and_duty_plans_survive_navigation_until_closed_or_invalidated() {
    let roster = synthetic_roster(ObservationMode::EditorPreview);
    let key = (1, 9001, ObservationMode::EditorPreview);
    let mut state = LiveAnalysisState::default();
    state.sync_observation(key);
    assert!(state.sync_dev_player(key, &roster, 1001));
    let target = |duty| RoleTarget::new("ST", "deep-lying-forward", duty).unwrap();
    state.switch_target(1001, target("support"));
    state.dev.set_budget(15);
    state.dev.toggle_lock("passing");
    let saved = state.dev.clone();
    state.switch_target(1001, target("attack"));
    assert_eq!(
        state.recent_target(1001, "ST", None),
        Some(target("support"))
    );
    assert!(state.dev.locked.is_empty());
    state.switch_target(1001, target("support"));
    assert_eq!(state.dev, saved);
    assert!(state.sync_dev_player(key, &roster, 1002));
    assert!(state.sync_dev_player(key, &roster, 1001));
    assert_eq!(state.dev, saved);
    state.forget_player(1001);
    assert!(!state.plans.contains_key(&1001));
    assert!(state.sync_dev_player(key, &roster, 1001));
    assert_eq!(state.dev.position, "MC");
    state.invalidate();
    assert!(state.plans.is_empty());
}

#[test]
fn dev_action_ownership_covers_first_open_role_duty_before_position_switching_and_stale_rejection()
{
    let editor_roster = synthetic_roster(ObservationMode::EditorPreview);
    let public_roster = synthetic_roster(ObservationMode::Public);
    let rev1 = (1, 9001, ObservationMode::EditorPreview);
    let rev2 = (2, 9001, ObservationMode::EditorPreview);
    let rev_reconnected = (3, 9999, ObservationMode::EditorPreview);
    let rev1_pub = (1, 9001, ObservationMode::Public);

    let mut state = LiveAnalysisState::default();
    state.sync_observation(rev1);

    // 1. First opening of Development for GK (uid 1002): selecting Role BEFORE Position
    // must initialize persistent state to GK (not default "MC") first!
    let gk_roles: Vec<_> = roles::role_choices()
        .filter(|c| c.positions.iter().any(|p| p == "GK"))
        .collect();
    assert!(gk_roles.len() >= 2);
    let second_gk_role = gk_roles[1].id;
    assert!(state.apply_dev_action(
        rev1,
        rev1,
        &editor_roster,
        Some(1002),
        1002,
        BUILD,
        DevAction::SelectRole(second_gk_role.to_owned()),
    ));
    assert_eq!(state.dev.player_uid, Some(1002));
    assert_eq!(state.dev.position, "GK");
    assert_eq!(state.dev.role_id, second_gk_role);

    // 2. Fresh state for AMC youth (uid 1003): selecting Duty BEFORE Position initializes AMC
    state.dev.reset_scenario();
    let youth = editor_roster.player(1003).expect("youth");
    let input = build_rca_input(&editor_roster, youth).expect("youth ratings");
    let selected = state.dev_view_for_player(&input, 1003);
    let amc_first = roles::role_choices()
        .find(|c| c.id == selected.role_id)
        .expect("AMC role");
    let amc_duty = amc_first
        .duties
        .iter()
        .rev()
        .find(|d| d.as_str() != "automatic")
        .expect("AMC duty")
        .clone();
    assert!(state.apply_dev_action(
        rev1,
        rev1,
        &editor_roster,
        Some(1003),
        1003,
        BUILD,
        DevAction::SelectDuty(amc_duty.clone()),
    ));
    assert_eq!(state.dev.position, "AMC");
    assert_eq!(state.dev.duty, amc_duty);

    // 3. Benchmark & budget changes before other actions on fresh state
    state.dev.reset_scenario();
    assert!(state.apply_dev_action(
        rev1,
        rev1,
        &editor_roster,
        Some(1002),
        1002,
        BUILD,
        DevAction::SetBenchmark(19),
    ));
    assert_eq!(state.dev.position, "GK");
    assert_eq!(state.dev.benchmark, 19);
    assert!(state.apply_dev_action(
        rev1,
        rev1,
        &editor_roster,
        Some(1002),
        1002,
        BUILD,
        DevAction::SetBudget(20),
    ));
    assert_eq!(state.dev.budget, 20);

    // 4. First attribute adjustment & first attribute lock on fresh state (GK -> reflexes)
    state.dev.reset_scenario();
    assert!(state.apply_dev_action(
        rev1,
        rev1,
        &editor_roster,
        Some(1002),
        1002,
        BUILD,
        DevAction::StepOverride {
            key: "reflexes".into(),
            delta: 1,
        },
    ));
    assert_eq!(state.dev.position, "GK");
    assert_eq!(state.dev.overrides.get("reflexes"), Some(&16));

    // Locking reflexes removes its override and blocks further step/allocation
    assert!(state.apply_dev_action(
        rev1,
        rev1,
        &editor_roster,
        Some(1002),
        1002,
        BUILD,
        DevAction::ToggleLock("reflexes".into()),
    ));
    assert!(!state.dev.overrides.contains_key("reflexes"));
    assert!(state.dev.locked.iter().any(|k| k == "reflexes"));
    assert!(state.apply_dev_action(
        rev1,
        rev1,
        &editor_roster,
        Some(1002),
        1002,
        BUILD,
        DevAction::AllocateBudget,
    ));
    assert!(!state.dev.overrides.contains_key("reflexes"));

    // 5. Switching from GK (1002) to outfield MC (1001) resets GK state cleanly
    assert!(state.sync_dev_player(rev1, &editor_roster, 1001));
    assert_eq!(state.dev.player_uid, Some(1001));
    assert_eq!(state.dev.position, "MC");
    assert!(state.dev.overrides.is_empty());
    assert!(state.dev.locked.is_empty());

    // Switching to AMC (1003) and back to MC (1001)
    assert!(state.sync_dev_player(rev1, &editor_roster, 1003));
    assert_eq!(state.dev.position, "AMC");
    assert!(state.sync_dev_player(rev1, &editor_roster, 1001));
    assert_eq!(state.dev.position, "MC");

    // 6. Scenario reset restores clean defaults for current player
    assert!(state.apply_dev_action(
        rev1,
        rev1,
        &editor_roster,
        Some(1001),
        1001,
        BUILD,
        DevAction::SelectPosition("ST".into()),
    ));
    assert_eq!(state.dev.position, "ST");
    assert!(state.apply_dev_action(
        rev1,
        rev1,
        &editor_roster,
        Some(1001),
        1001,
        BUILD,
        DevAction::ResetScenario,
    ));
    assert_eq!(state.dev.position, "MC");
    assert!(state.dev.overrides.is_empty());

    // 7. Stale callback rejection: wrong selected player, refresh (rev2), invalidation, reconnect
    assert!(!state.apply_dev_action(
        rev1,
        rev1,
        &editor_roster,
        Some(1002), // user switched to 1002
        1001,       // stale callback from 1001
        BUILD,
        DevAction::SetBudget(30),
    ));
    state.sync_observation(rev2); // refresh
    assert!(!state.apply_dev_action(
        rev1, // stale callback from rev1
        rev2,
        &editor_roster,
        Some(1001),
        1001,
        BUILD,
        DevAction::SetBudget(30),
    ));
    state.invalidate(); // disconnect
    assert!(!state.apply_dev_action(
        rev2,
        rev2,
        &editor_roster,
        Some(1001),
        1001,
        BUILD,
        DevAction::SetBudget(30),
    ));
    state.sync_observation(rev_reconnected); // reconnect
    assert!(state.apply_dev_action(
        rev_reconnected,
        rev_reconnected,
        &editor_roster,
        Some(1001),
        1001,
        BUILD,
        DevAction::SetBudget(15),
    ));
    assert_eq!(state.dev.budget, 15);

    // 8. EditorPreview -> Public switching clears state and rejects actions
    state.sync_observation(rev1_pub);
    assert!(state.dev.overrides.is_empty());
    assert_eq!(state.compare_uid, None);
    assert!(!state.apply_dev_action(
        rev1_pub,
        rev1_pub,
        &public_roster,
        Some(1001),
        1001,
        BUILD,
        DevAction::SetBudget(20),
    ));
}
