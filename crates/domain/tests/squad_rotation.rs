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

#[test]
fn selected_rest_preserves_unselected_pins_and_deduplicates_existing_exclusions() {
    use managerhub_domain::squad::{rotation_selected_exclusions, rotation_usage};
    let a = plan(Formation::FourThreeThree);
    let first = solve(&a, 2);
    let mut b = a.clone();
    let ids: Vec<_> = [0, 3, 8]
        .into_iter()
        .map(|i| first.lineup[i].player_id.clone())
        .collect();
    let pin = &first.lineup[1];
    b.locked_slots
        .insert(pin.slot.id.clone(), pin.player_id.clone());
    b.excluded_player_ids.push(ids[0].clone());
    let original = b.clone();
    let additions = rotation_selected_exclusions(&first, &b, &ids).unwrap();
    assert_eq!(
        additions
            .iter()
            .map(|a| a.player_id.as_str())
            .collect::<Vec<_>>(),
        [ids[1].as_str(), ids[2].as_str()]
    );
    assert_eq!(b, original);
    b.excluded_player_ids
        .extend(additions.iter().map(|a| a.player_id.clone()));
    let second = solve(&b, 2);
    assert!(second.complete);
    assert!(second.lineup.iter().all(|r| !ids.contains(&r.player_id)));
    assert!(
        second
            .lineup
            .iter()
            .any(|r| r.slot.id == pin.slot.id && r.player_id == pin.player_id)
    );
    assert_eq!(b.locked_slots, original.locked_slots);
    assert!(a.excluded_player_ids.is_empty());
    assert!(
        rotation_selected_exclusions(&first, &b, &ids)
            .unwrap()
            .is_empty()
    );
    let usage = rotation_usage(&first, &second).unwrap();
    assert_eq!(usage.two_starts.len(), 8);
    assert_eq!(usage.only_a, 3);
    assert_eq!(usage.only_b, 3);
    assert_eq!(usage.distinct, 14);
}

#[test]
fn selective_rest_rejects_forged_duplicate_empty_and_conflicting_selections() {
    use managerhub_domain::squad::rotation_selected_exclusions;
    let source = solve(&plan(Formation::FourThreeThree), 2);
    let mut b = plan(Formation::FourTwoThreeOne);
    let selected = source.lineup[0].player_id.clone();
    for bad in [
        vec![],
        vec!["forged".into()],
        vec![selected.clone(), selected.clone()],
        vec!["player-0-1".into()],
    ] {
        assert!(matches!(
            rotation_selected_exclusions(&source, &b, &bad),
            Err(RotationBlocked::InvalidSelection)
        ));
    }
    b.locked_slots.insert("gk".into(), selected.clone());
    assert!(matches!(
        rotation_selected_exclusions(&source, &b, std::slice::from_ref(&selected)),
        Err(RotationBlocked::ConflictingPins)
    ));
    b.locked_slots.clear();
    b.excluded_player_ids = (0..MAX_EXCLUSIONS).map(|i| format!("other-{i}")).collect();
    assert!(matches!(
        rotation_selected_exclusions(&source, &b, std::slice::from_ref(&selected)),
        Err(RotationBlocked::ExclusionLimit)
    ));
    b.excluded_player_ids.pop();
    assert_eq!(
        rotation_selected_exclusions(&source, &b, std::slice::from_ref(&selected))
            .unwrap()
            .len(),
        1
    );
    let mut malformed = source.clone();
    malformed.formation = Formation::FourTwoThreeOne;
    assert!(matches!(
        rotation_selected_exclusions(&malformed, &b, std::slice::from_ref(&selected)),
        Err(RotationBlocked::IncompleteSource)
    ));
}

#[test]
fn planned_starts_use_identity_overlap_across_formation_changes_and_reject_incomplete_xi() {
    use managerhub_domain::squad::rotation_usage;
    let solve_versatile = |plan: &Plan| {
        let mut solver = Optimizer::new(plan);
        let positions: BTreeSet<_> = ["GK", "LB", "CB", "RB", "CM", "DM", "AM", "LW", "RW", "ST"]
            .into_iter()
            .collect();
        for i in 0..22 {
            solver.add(format!("universal-{i:02}"), "Player", &positions, |_| {
                Some(15)
            });
        }
        solver.finish()
    };
    let first = solve_versatile(&plan(Formation::FourThreeThree));
    let mut b = plan(Formation::FourTwoThreeOne);
    let equal = solve_versatile(&b);
    let same = rotation_usage(&first, &equal).unwrap();
    assert_eq!(same.two_starts.len(), 11);
    assert_eq!(same.distinct, 11);
    b.excluded_player_ids
        .extend(first.lineup[..4].iter().map(|a| a.player_id.clone()));
    let second = solve_versatile(&b);
    assert!(second.complete);
    let usage = rotation_usage(&first, &second).unwrap();
    assert_eq!(usage.two_starts.len(), 7);
    assert_eq!(usage.distinct, 15);
    assert_eq!(usage.only_a + usage.only_b + 2 * usage.two_starts.len(), 22);
    assert!(compare(&first, &second).role_fit_delta.is_none());
    b.excluded_player_ids = first.lineup.iter().map(|a| a.player_id.clone()).collect();
    let disjoint = solve_versatile(&b);
    assert_eq!(rotation_usage(&first, &disjoint).unwrap().distinct, 22);
    let mut malformed = second.clone();
    malformed.lineup[1] = malformed.lineup[0].clone();
    assert!(rotation_usage(&first, &malformed).is_none());
    malformed.complete = false;
    assert!(rotation_usage(&first, &malformed).is_none());
}
