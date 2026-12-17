use managerhub_domain::{
    opposition::{Lane, Priority},
    squad::{Formation, Optimizer, Plan, Solution, candidate, slots},
};
use std::collections::{BTreeMap, BTreeSet};

fn plan(formation: Formation) -> Plan {
    Plan {
        formation,
        locked_slots: BTreeMap::new(),
        excluded_player_ids: vec![],
    }
}

fn test_value(seed: u8, player: usize, key: &str, target: &str) -> Option<u8> {
    if key == target {
        match player {
            0 => return Some(20),
            1 => return Some(3),
            4 => return None,
            _ => {}
        }
    }
    let salt = key.bytes().map(usize::from).sum::<usize>();
    Some(((salt + player * 7 + usize::from(seed) * (player + 1)) % 12 + 8) as u8)
}

fn objective(
    solution: &Solution,
    target_slots: &[&str],
    values: impl Fn(&str) -> Option<u8>,
) -> i32 {
    solution
        .lineup
        .iter()
        .map(|a| {
            let bonus = if target_slots.contains(&a.slot.id.as_str()) {
                20 * (i32::from(values(&a.player_id).unwrap()) - 1)
            } else {
                0
            };
            19 * i32::from(a.role_score) + bonus
        })
        .sum()
}

#[test]
fn weighted_matching_equals_exhaustive_assignment_for_all_lanes_and_formations() {
    let mut changed = 0;
    for formation in [Formation::FourThreeThree, Formation::FourTwoThreeOne] {
        let midfield = if formation == Formation::FourThreeThree {
            vec!["lcm", "cm", "rcm"]
        } else {
            vec!["ldm", "rdm", "am"]
        };
        for (lane, target, key) in [
            (Lane::OwnLeftAttack, vec!["lw"], "pace"),
            (Lane::OwnRightAttack, vec!["rw"], "dribbling"),
            (Lane::OwnCentralAttack, vec!["st"], "heading"),
            (Lane::Midfield, midfield.clone(), "passing"),
            (Lane::OpponentLeftAttack, vec!["rb"], "tackling"),
            (Lane::OpponentRightAttack, vec!["lb"], "acceleration"),
            (Lane::OpponentCentralAttack, vec!["lcb", "rcb"], "strength"),
        ] {
            let priority = Priority {
                lane,
                attribute: key.into(),
            };
            let mut contested = target.clone();
            // Include a non-targeted role to exercise opportunity cost.
            if !contested.contains(&"st") {
                contested.push("st");
            } else {
                contested.push("lw");
            }
            let contested: Vec<_> = contested
                .iter()
                .map(|id| slots(formation).iter().find(|s| &s.id == id).unwrap())
                .collect();
            let positions: BTreeSet<_> = contested.iter().map(|s| s.position.as_str()).collect();
            for seed in 0..12 {
                let mut plan = plan(formation);
                for slot in slots(formation) {
                    if !contested.iter().any(|s| s.id == slot.id) {
                        plan.locked_slots
                            .insert(slot.id.clone(), format!("fixed-{}", slot.id));
                    }
                }
                if seed % 3 == 0 {
                    plan.locked_slots
                        .insert(contested[0].id.clone(), "pool-1".into());
                }
                if seed % 3 == 1 {
                    plan.excluded_player_ids.push("pool-0".into());
                }
                let solve = |weighted: bool, reverse: bool| {
                    let mut optimizer = if weighted {
                        Optimizer::with_priority(&plan, &priority).unwrap()
                    } else {
                        Optimizer::new(&plan)
                    };
                    for slot in slots(formation) {
                        if !contested.iter().any(|s| s.id == slot.id) {
                            let id = format!("fixed-{}", slot.id);
                            optimizer.add(
                                id.clone(),
                                &id,
                                &BTreeSet::from([slot.position.as_str()]),
                                |_| Some(15),
                            );
                        }
                    }
                    let order: Vec<_> = if reverse {
                        (0..5).rev().collect()
                    } else {
                        (0..5).collect()
                    };
                    for i in order {
                        let id = format!("pool-{i}");
                        optimizer.add(id.clone(), &id, &positions, |k| test_value(seed, i, k, key));
                    }
                    // Better attributes cannot bypass position eligibility.
                    optimizer.add(
                        "foreign-position".into(),
                        "Ineligible",
                        &BTreeSet::from(["GK"]),
                        |_| Some(20),
                    );
                    optimizer.finish()
                };
                let result = solve(true, false);
                assert!(result.complete);
                assert_eq!(
                    serde_json::to_value(&result).unwrap(),
                    serde_json::to_value(solve(true, true)).unwrap()
                );
                assert_eq!(
                    result
                        .lineup
                        .iter()
                        .map(|a| &a.player_id)
                        .collect::<BTreeSet<_>>()
                        .len(),
                    11
                );
                for (slot, id) in &plan.locked_slots {
                    assert!(
                        result
                            .lineup
                            .iter()
                            .any(|a| &a.slot.id == slot && &a.player_id == id)
                    );
                }
                assert!(
                    result
                        .lineup
                        .iter()
                        .all(|a| !plan.excluded_player_ids.contains(&a.player_id))
                );
                let selected: Vec<_> = result
                    .lineup
                    .iter()
                    .filter(|a| contested.iter().any(|s| s.id == a.slot.id))
                    .collect();
                for a in &selected {
                    let i = a
                        .player_id
                        .strip_prefix("pool-")
                        .unwrap()
                        .parse::<usize>()
                        .unwrap();
                    let role = candidate(a.slot, a.player_id.clone(), &a.name, &positions, |k| {
                        test_value(seed, i, k, key)
                    })
                    .unwrap();
                    assert_eq!(a.role_score, role.score);
                    assert_eq!(a.coverage, role.coverage);
                }
                // Independent exhaustive search of the at most four contested
                // slots. Fixed pinned slots add the same constant in all XIs.
                let mut best = None;
                for code in 0..5_usize.pow(contested.len() as u32) {
                    let players: Vec<_> = (0..contested.len())
                        .map(|i| code / 5_usize.pow(i as u32) % 5)
                        .collect();
                    if players.iter().collect::<BTreeSet<_>>().len() != contested.len() {
                        continue;
                    }
                    let cost = contested.iter().zip(players).try_fold(0, |sum, (slot, i)| {
                        let id = format!("pool-{i}");
                        if plan.excluded_player_ids.contains(&id)
                            || plan
                                .locked_slots
                                .get(&slot.id)
                                .is_some_and(|pin| pin != &id)
                        {
                            return None;
                        }
                        let role = candidate(slot, id, "Player", &positions, |k| {
                            test_value(seed, i, k, key)
                        })?;
                        let bonus = if target.contains(&slot.id.as_str()) {
                            20 * (i32::from(test_value(seed, i, key, key)?) - 1)
                        } else {
                            0
                        };
                        Some(sum + 19 * i32::from(role.score) + bonus)
                    });
                    if let Some(cost) = cost {
                        best = Some(best.map_or(cost, |prev: i32| prev.max(cost)));
                    }
                }
                let result_score = objective(&result, &target, |id| {
                    id.strip_prefix("pool-")
                        .and_then(|s| test_value(seed, s.parse().unwrap(), key, key))
                });
                let fixed = result
                    .lineup
                    .iter()
                    .filter(|a| a.player_id.starts_with("fixed-"))
                    .map(|a| 19 * i32::from(a.role_score))
                    .sum::<i32>();
                assert_eq!(
                    Some(result_score - fixed),
                    best,
                    "{formation:?} {lane:?} {seed}"
                );
                let baseline = solve(false, false);
                let before: Option<Vec<_>> = baseline
                    .lineup
                    .iter()
                    .filter(|a| target.contains(&a.slot.id.as_str()))
                    .map(|a| {
                        test_value(
                            seed,
                            a.player_id.strip_prefix("pool-").unwrap().parse().unwrap(),
                            key,
                            key,
                        )
                    })
                    .collect();
                let after: Vec<_> = result
                    .lineup
                    .iter()
                    .filter(|a| target.contains(&a.slot.id.as_str()))
                    .map(|a| {
                        test_value(
                            seed,
                            a.player_id.strip_prefix("pool-").unwrap().parse().unwrap(),
                            key,
                            key,
                        )
                        .unwrap()
                    })
                    .collect();
                if let Some(before) = before {
                    assert!(
                        after.iter().map(|&v| u32::from(v)).sum::<u32>()
                            >= before.iter().map(|&v| u32::from(v)).sum()
                    );
                }
                changed += usize::from(
                    result
                        .lineup
                        .iter()
                        .zip(&baseline.lineup)
                        .any(|(a, b)| a.player_id != b.player_id),
                );
            }
        }
    }
    assert!(changed > 0);
}

#[test]
fn unknown_priority_key_or_missing_pinned_attribute_cannot_be_optimized() {
    let mut plan = plan(Formation::FourThreeThree);
    assert!(
        Optimizer::with_priority(
            &plan,
            &Priority {
                lane: Lane::Midfield,
                attribute: "potentialAbility".into()
            }
        )
        .is_none()
    );
    assert!(
        Optimizer::with_priority(
            &plan,
            &Priority {
                lane: Lane::Midfield,
                attribute: "pace".into()
            }
        )
        .is_none()
    );
    plan.locked_slots.insert("lw".into(), "lw".into());
    let priority = Priority {
        lane: Lane::OwnLeftAttack,
        attribute: "tackling".into(),
    };
    let mut weighted = Optimizer::with_priority(&plan, &priority).unwrap();
    let mut baseline = Optimizer::new(&plan);
    for slot in slots(plan.formation) {
        let values = |k: &str| {
            if slot.id == "lw" && k == "tackling" {
                None
            } else {
                Some(15)
            }
        };
        for optimizer in [&mut weighted, &mut baseline] {
            optimizer.add(
                slot.id.clone(),
                &slot.id,
                &BTreeSet::from([slot.position.as_str()]),
                values,
            );
        }
    }
    assert!(baseline.finish().complete);
    let failed = weighted.finish();
    assert!(!failed.complete && failed.lineup.is_empty());
    assert!(failed.reason.unwrap().contains("priority"));
}
