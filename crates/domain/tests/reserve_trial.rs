use managerhub_domain::{
    matchday::{contingency_report, reserve_trial_plan},
    squad::{Formation, MAX_EXCLUSIONS, Optimizer, Plan, Solution, slots},
};
use std::collections::BTreeSet;

fn solve(plan: &Plan) -> Solution {
    let mut optimizer = Optimizer::new(plan);
    for (i, slot) in slots(plan.formation).iter().enumerate() {
        let positions = BTreeSet::from([slot.position.as_str()]);
        optimizer.add(format!("starter-{i:02}"), "Starter", &positions, |_| {
            Some(18)
        });
        optimizer.add(format!("reserve-{i:02}"), "Reserve", &positions, |_| {
            Some(10)
        });
    }
    optimizer.finish()
}

#[test]
fn direct_trial_retains_ten_starters_and_original_plan_in_both_formations() {
    for formation in [Formation::FourThreeThree, Formation::FourTwoThreeOne] {
        let plan = Plan {
            formation,
            locked_slots: [("gk".into(), "starter-00".into())].into(),
            excluded_player_ids: vec!["excluded".into()],
        };
        let original = plan.clone();
        let baseline = solve(&plan);
        assert!(baseline.complete);
        let (trial, outgoing) = reserve_trial_plan(&plan, &baseline, "gk", "reserve-00").unwrap();
        assert_eq!(outgoing, "starter-00");
        assert_eq!(trial.locked_slots.len(), 11);
        assert_eq!(trial.locked_slots["gk"], "reserve-00");
        assert_eq!(trial.excluded_player_ids, ["excluded", "starter-00"]);
        let report = contingency_report(&plan, &baseline, &[outgoing], solve(&trial));
        assert!(report.solution.complete);
        assert_eq!(report.comparison.changed_slots, Some(1));
        assert_eq!(report.incoming.len(), 1);
        assert_eq!(report.incoming[0].player_id, "reserve-00");
        assert_eq!(report.absent.len(), 1);
        assert_eq!(report.released_pins, ["gk"]);
        for old in baseline.lineup.iter().filter(|row| row.slot.id != "gk") {
            assert!(
                report
                    .solution
                    .lineup
                    .iter()
                    .any(|row| row.slot.id == old.slot.id && row.player_id == old.player_id)
            );
        }
        assert_eq!(plan, original);
    }
}

#[test]
fn direct_trial_rejects_invalid_id_scope_and_baseline_and_exclusion_overflow() {
    let mut plan = Plan {
        formation: Formation::FourThreeThree,
        locked_slots: Default::default(),
        excluded_player_ids: vec!["excluded".into()],
    };
    let baseline = solve(&plan);
    for (slot, id) in [
        ("gk", ""),
        ("gk", "excluded"),
        ("gk", "starter-00"),
        ("gk", "starter-01"),
        ("bad-slot", "reserve-00"),
    ] {
        assert!(reserve_trial_plan(&plan, &baseline, slot, id).is_none());
    }
    let mut malformed = baseline.clone();
    malformed.lineup[1] = malformed.lineup[0].clone();
    assert!(reserve_trial_plan(&plan, &malformed, "gk", "reserve-00").is_none());
    let mut malformed = baseline.clone();
    malformed.complete = false;
    assert!(reserve_trial_plan(&plan, &malformed, "gk", "reserve-00").is_none());
    plan.formation = Formation::FourTwoThreeOne;
    assert!(reserve_trial_plan(&plan, &baseline, "gk", "reserve-00").is_none());
    plan.formation = Formation::FourThreeThree;
    plan.locked_slots.insert("gk".into(), "reserve-00".into());
    assert!(reserve_trial_plan(&plan, &baseline, "gk", "reserve-01").is_none());
    plan.locked_slots.clear();
    plan.excluded_player_ids = vec!["starter-01".into()];
    assert!(reserve_trial_plan(&plan, &baseline, "gk", "reserve-00").is_none());
    plan.excluded_player_ids = (0..MAX_EXCLUSIONS)
        .map(|i| format!("unavailable-{i:05}"))
        .collect();
    assert!(reserve_trial_plan(&plan, &baseline, "gk", "reserve-00").is_none());
}
