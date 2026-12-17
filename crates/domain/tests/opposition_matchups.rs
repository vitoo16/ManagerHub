use managerhub_domain::{
    opposition::{Lane, compare_lineups},
    squad::{Formation, Optimizer, Plan, Solution, slots},
};
use std::collections::BTreeSet;

fn solve(prefix: &str, formation: Formation) -> Solution {
    let plan = Plan {
        formation,
        locked_slots: Default::default(),
        excluded_player_ids: vec![],
    };
    let mut optimizer = Optimizer::new(&plan);
    for (i, slot) in slots(formation).iter().enumerate() {
        optimizer.add(
            format!("{prefix}-{i}"),
            "Player",
            &BTreeSet::from([slot.position.as_str()]),
            |_| Some(15),
        );
    }
    optimizer.finish()
}

#[test]
fn mirrored_lanes_and_mixed_formations_compare_only_identical_attributes() {
    let formations = [Formation::FourThreeThree, Formation::FourTwoThreeOne];
    for own_formation in formations {
        for other_formation in formations {
            let own = solve("own", own_formation);
            let opponent = solve("other", other_formation);
            let lanes = compare_lineups(
                &own,
                &opponent,
                |a, _| Some(if a.slot.id == "lcb" { 12 } else { 18 }),
                |a, _| Some(if a.slot.id == "rcb" { 10 } else { 14 }),
            )
            .unwrap();
            assert_eq!(lanes.len(), 7);
            let expected = [
                (Lane::OwnLeftAttack, vec!["lw"], vec!["rb"]),
                (Lane::OwnRightAttack, vec!["rw"], vec!["lb"]),
                (Lane::OwnCentralAttack, vec!["st"], vec!["lcb", "rcb"]),
                (
                    Lane::Midfield,
                    if own_formation == Formation::FourThreeThree {
                        vec!["lcm", "cm", "rcm"]
                    } else {
                        vec!["ldm", "rdm", "am"]
                    },
                    if other_formation == Formation::FourThreeThree {
                        vec!["lcm", "cm", "rcm"]
                    } else {
                        vec!["ldm", "rdm", "am"]
                    },
                ),
                (Lane::OpponentLeftAttack, vec!["rb"], vec!["lw"]),
                (Lane::OpponentRightAttack, vec!["lb"], vec!["rw"]),
                (Lane::OpponentCentralAttack, vec!["lcb", "rcb"], vec!["st"]),
            ];
            for (row, (lane, ours, theirs)) in lanes.iter().zip(expected) {
                assert_eq!(row.lane, lane);
                assert_eq!(row.own_slots, ours);
                assert_eq!(row.opponent_slots, theirs);
                assert_eq!(row.attributes.len(), 5);
                assert!(
                    row.attributes
                        .iter()
                        .all(|a| a.own.len() == ours.len() && a.opponent.len() == theirs.len())
                );
            }
            assert_eq!(lanes[2].attributes[0].opponent, [Some(14), Some(10)]);
            assert_eq!(lanes[2].attributes[0].opponent_mean, Some(12.0));
            assert_eq!(lanes[2].attributes[0].difference, Some(6.0));
            assert_eq!(lanes[6].attributes[0].own, [Some(12), Some(18)]);
            assert_eq!(lanes[6].attributes[0].difference, Some(1.0));
            assert_eq!(lanes[3].attributes[0].key, "passing");
        }
    }
}

#[test]
fn missing_invalid_or_partial_observations_never_produce_mean_difference() {
    let own = solve("own", Formation::FourThreeThree);
    let other = solve("other", Formation::FourThreeThree);
    let lanes = compare_lineups(
        &own,
        &other,
        |a, key| match (a.slot.id.as_str(), key) {
            ("lcb", "heading") => None,
            ("rcb", "positioning") => Some(0),
            (_, "anticipation") => Some(21),
            _ => Some(14),
        },
        |_, _| Some(12),
    )
    .unwrap();
    for key in ["heading", "positioning", "anticipation"] {
        let attr = lanes[6].attributes.iter().find(|a| a.key == key).unwrap();
        assert!(attr.own.iter().any(Option::is_none));
        assert_eq!(attr.own_mean, None);
        assert_eq!(attr.opponent_mean, Some(12.0));
        assert_eq!(attr.difference, None);
    }
    assert_eq!(
        lanes[6]
            .attributes
            .iter()
            .find(|a| a.key == "strength")
            .unwrap()
            .difference,
        Some(2.0)
    );
}

#[test]
fn incomplete_forged_or_mixed_identity_baselines_fail_before_attribute_reads() {
    let own = solve("own", Formation::FourThreeThree);
    let mut other = solve("other", Formation::FourThreeThree);
    let rejected = |a: &Solution, b: &Solution| {
        compare_lineups(a, b, |_, _| panic!("no reads"), |_, _| panic!("no reads")).is_none()
    };
    assert!(rejected(&own, &own));
    other.complete = false;
    assert!(rejected(&own, &other));
    other.complete = true;
    let duplicate = other.lineup[0].clone();
    other.lineup[1] = duplicate;
    assert!(rejected(&own, &other));
    let mut other = solve("other", Formation::FourTwoThreeOne);
    other.formation = Formation::FourThreeThree;
    assert!(rejected(&own, &other));
}
