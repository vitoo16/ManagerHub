use managerhub_domain::squad::{Formation, Optimizer, Plan, ReserveDepthBuilder, Solution, slots};
use std::collections::BTreeSet;

fn plan(formation: Formation) -> Plan {
    Plan {
        formation,
        locked_slots: Default::default(),
        excluded_player_ids: vec!["excluded".into()],
    }
}

fn baseline(plan: &Plan) -> Solution {
    let mut optimizer = Optimizer::new(plan);
    for (i, slot) in slots(plan.formation).iter().enumerate() {
        optimizer.add(
            format!("starter-{i}"),
            "Starter",
            &BTreeSet::from([slot.position.as_str()]),
            |_| Some(20),
        );
    }
    let result = optimizer.finish();
    assert!(result.complete);
    result
}

#[test]
fn versatile_reserve_is_not_counted_as_eleven_people_and_missingness_is_visible() {
    for formation in [Formation::FourThreeThree, Formation::FourTwoThreeOne] {
        let plan = plan(formation);
        let solution = baseline(&plan);
        let all = slots(formation)
            .iter()
            .map(|s| s.position.as_str())
            .collect::<BTreeSet<_>>();
        let mut builder = ReserveDepthBuilder::new(&plan, &solution).unwrap();
        builder.add("universal", "Versatile reserve", &all, |_| Some(14));
        builder.add("sparse", "Sparse evidence", &all, |_| None);
        builder.add("excluded", "Unavailable", &all, |_| Some(20));
        builder.add(&solution.lineup[0].player_id, "Starter", &all, |_| Some(20));
        builder.add("unknown", "Unknown position", &BTreeSet::new(), |_| {
            Some(20)
        });
        let report = builder.finish();
        assert_eq!(report.distinct_eligible, 2);
        assert_eq!(report.distinct_scored, 1);
        assert_eq!(report.covered_slots, 11);
        assert_eq!(report.simultaneous_slots, 1);
        assert_eq!(report.rows.len(), 11);
        for row in report.rows {
            assert_eq!(row.eligible, 2);
            assert_eq!(row.scored, 1);
            assert_eq!(row.candidates.len(), 1);
            assert_eq!(row.candidates[0].player_id, "universal");
        }
    }
}

#[test]
fn top_three_projection_does_not_reduce_simultaneous_cover() {
    let plan = plan(Formation::FourThreeThree);
    let solution = baseline(&plan);
    let all = slots(plan.formation)
        .iter()
        .map(|s| s.position.as_str())
        .collect::<BTreeSet<_>>();
    let mut builder = ReserveDepthBuilder::new(&plan, &solution).unwrap();
    for i in (0..20_000).rev() {
        builder.add(&format!("reserve-{i:05}"), "Same name", &all, |_| Some(10));
    }
    let report = builder.finish();
    assert_eq!(report.distinct_scored, 20_000);
    assert_eq!(report.simultaneous_slots, 11);
    assert_eq!(report.covered_slots, 11);
    for row in &report.rows {
        assert_eq!(row.eligible, 20_000);
        assert_eq!(row.scored, 20_000);
        assert_eq!(
            row.candidates
                .iter()
                .map(|p| p.player_id.as_str())
                .collect::<Vec<_>>(),
            ["reserve-00000", "reserve-00001", "reserve-00002"]
        );
    }
    assert!(serde_json::to_vec(&report).unwrap().len() < 16 * 1024);
}

#[test]
fn matching_reassigns_multi_position_cover_and_rejects_incomplete_or_mismatched_baseline() {
    let plan = plan(Formation::FourThreeThree);
    let mut solution = baseline(&plan);
    let mut builder = ReserveDepthBuilder::new(&plan, &solution).unwrap();
    // A higher-scored shared player is preferred for GK but also the only RB.
    // Exact matching moves the shared player to RB and uses the lower GK.
    builder.add("versatile", "Shared", &BTreeSet::from(["GK", "RB"]), |_| {
        Some(18)
    });
    builder.add("keeper", "Keeper", &BTreeSet::from(["GK"]), |_| Some(10));
    let result = builder.finish();
    assert_eq!(result.covered_slots, 2);
    assert_eq!(result.simultaneous_slots, 2);
    assert_eq!(result.rows[0].candidates[0].player_id, "versatile");
    let mut changed = plan.clone();
    changed.formation = Formation::FourTwoThreeOne;
    assert!(ReserveDepthBuilder::new(&changed, &solution).is_none());
    changed = plan.clone();
    changed
        .locked_slots
        .insert("gk".into(), "someone-else".into());
    assert!(ReserveDepthBuilder::new(&changed, &solution).is_none());
    solution.lineup[1] = solution.lineup[0].clone();
    assert!(ReserveDepthBuilder::new(&plan, &solution).is_none());
    solution.complete = false;
    assert!(ReserveDepthBuilder::new(&plan, &solution).is_none());
}

#[test]
fn exact_cardinality_matches_exhaustive_small_graphs_independent_of_score_order() {
    let plan = plan(Formation::FourTwoThreeOne);
    let solution = baseline(&plan);
    let positions = ["GK", "LB", "RB", "CB", "DM", "CM", "LW", "RW", "AM", "ST"];
    let mut seed = 57_u64;
    for _ in 0..64 {
        let mut builder = ReserveDepthBuilder::new(&plan, &solution).unwrap();
        // Independent DP: for each player, extend every reachable slot-mask
        // by at most one of that player's eligible slots.
        let mut masks = vec![false; 1 << 11];
        masks[0] = true;
        for i in 0..16 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let selected: BTreeSet<_> = positions
                .iter()
                .enumerate()
                .filter(|(n, _)| seed >> (n + 16) & 1 == 1)
                .map(|(_, p)| *p)
                .collect();
            builder.add(&format!("p{i}"), "P", &selected, |_| {
                Some(10 + (i % 9) as u8)
            });
            let mut next = masks.clone();
            for (mask, reachable) in masks.iter().enumerate().filter(|(_, r)| **r) {
                assert!(*reachable);
                for (slot, row) in slots(plan.formation).iter().enumerate() {
                    if selected.contains(row.position.as_str()) && mask & (1 << slot) == 0 {
                        next[mask | 1 << slot] = true;
                    }
                }
            }
            masks = next;
        }
        let exact = masks
            .iter()
            .enumerate()
            .filter(|(_, r)| **r)
            .map(|(i, _)| i.count_ones() as usize)
            .max()
            .unwrap();
        let report = builder.finish();
        assert_eq!(report.simultaneous_slots, exact);
    }
}
