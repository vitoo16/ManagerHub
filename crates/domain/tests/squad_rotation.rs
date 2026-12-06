//! Explicit scenario generation uses only verified solver identities and constraints.
use managerhub_domain::squad::{
    Formation, MAX_EXCLUSIONS, Optimizer, Plan, RotationBlocked, Solution, compare,
    rotation_exclusions, slots,
};
use std::collections::BTreeSet;

fn plan(formation: Formation) -> Plan {
    Plan {
        formation,
        locked_slots: Default::default(),
        excluded_player_ids: Vec::new(),
    }
}

fn solve(plan: &Plan, copies: usize) -> Solution {
    let mut optimizer = Optimizer::new(plan);
    for (index, slot) in slots(Formation::FourThreeThree).iter().enumerate() {
        for copy in 0..copies {
            let id = format!("player-{index}-{copy}");
            let positions = BTreeSet::from([slot.position.as_str()]);
            optimizer.add(id.clone(), &id, &positions, |_| {
                Some(if copy == 0 { 18 } else { 12 })
            });
        }
    }
    optimizer.finish()
}

#[test]
fn whole_xi_rest_yields_disjoint_alternative_without_changing_a_or_b_pins() {
    let a = plan(Formation::FourThreeThree);
    let first = solve(&a, 2);
    assert!(first.complete);
    let mut b = plan(Formation::FourThreeThree);
    // Keep a pre-existing exclusion and a compatible lock.
    b.excluded_player_ids
        .push(first.lineup[0].player_id.clone());
    b.locked_slots.insert("gk".into(), "player-0-1".into());
    let pinned = b.locked_slots.clone();
    let additions = rotation_exclusions(&first, &b).unwrap();
    assert_eq!(additions.len(), 10);
    b.excluded_player_ids
        .extend(additions.into_iter().map(|p| p.player_id.clone()));
    assert_eq!(b.locked_slots, pinned);
    assert_eq!(b.excluded_player_ids.len(), 11);
    assert!(a.excluded_player_ids.is_empty());
    assert!(rotation_exclusions(&first, &b).unwrap().is_empty());
    let second = solve(&b, 2);
    assert!(second.complete);
    assert!(
        second
            .lineup
            .iter()
            .all(|r| !b.excluded_player_ids.contains(&r.player_id))
    );
    assert_eq!(compare(&first, &second).changed_players, Some(11));
}

#[test]
fn insufficient_depth_stays_incomplete_and_constraints_are_never_relaxed() {
    let a = plan(Formation::FourThreeThree);
    let source = solve(&a, 1);
    assert!(source.complete);
    let mut b = plan(Formation::FourThreeThree);
    b.excluded_player_ids.extend(
        rotation_exclusions(&source, &b)
            .unwrap()
            .into_iter()
            .map(|r| r.player_id.clone()),
    );
    let alternative = solve(&b, 1);
    assert!(!alternative.complete);
    assert!(alternative.lineup.is_empty());
    assert!(compare(&source, &alternative).role_fit_delta.is_none());
    assert!(matches!(
        rotation_exclusions(&alternative, &b),
        Err(RotationBlocked::IncompleteSource)
    ));
}

#[test]
fn conflicting_pins_incomplete_or_duplicate_source_and_exclusion_overflow_fail_closed() {
    let source = solve(&plan(Formation::FourThreeThree), 2);
    let mut b = plan(Formation::FourTwoThreeOne);
    b.locked_slots
        .insert("gk".into(), source.lineup[0].player_id.clone());
    assert!(matches!(
        rotation_exclusions(&source, &b),
        Err(RotationBlocked::ConflictingPins)
    ));
    assert!(b.excluded_player_ids.is_empty());
    b.locked_slots.clear();
    let mut duplicate = source.clone();
    duplicate.lineup[1] = duplicate.lineup[0].clone();
    assert!(matches!(
        rotation_exclusions(&duplicate, &b),
        Err(RotationBlocked::IncompleteSource)
    ));
    b.excluded_player_ids = (0..(MAX_EXCLUSIONS - 10))
        .map(|i| format!("other-{i}"))
        .collect();
    assert!(matches!(
        rotation_exclusions(&source, &b),
        Err(RotationBlocked::ExclusionLimit)
    ));
    b.excluded_player_ids.pop();
    assert_eq!(rotation_exclusions(&source, &b).unwrap().len(), 11);
    assert_eq!(b.formation, Formation::FourTwoThreeOne);
}
