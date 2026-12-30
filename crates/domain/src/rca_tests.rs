//! Admission and draft-eligibility unit tests for FM2013 advisory RCA (`crate::rca`).

use super::*;

#[test]
fn complete_inputs_are_necessary_but_do_not_certify_the_profile() {
    let profile = profile(Some("FM2013")).unwrap();
    let mut player = RcaPlayerInput {
        attributes: model().archetypes["Striker"]
            .attribute_weights
            .keys()
            .map(|k| (k.clone(), 12.0))
            .collect(),
        positions: profile
            .positions_supported
            .iter()
            .map(|p| (p.clone(), if p == "ST" { 20.0 } else { 0.0 }))
            .collect(),
        actual_ca: Some(80.0),
        potential_ability: Some(200.0),
        left_foot: Some(10.0),
        right_foot: Some(20.0),
    };
    let evaluate = |p: &RcaPlayerInput, target| {
        evaluate_player_rca(p, Some("FM2013"), Some("13.3.3f359652"), target)
    };
    let result = evaluate(&player, None);
    assert!(eligible_draft(&player, profile, &result));
    let (ability, choice) = inspect_fm2013_draft(&player, "13.3.3f359652");
    let estimate = result.advisory_rca.unwrap();
    assert_eq!(choice, DraftCa::Estimate(estimate));
    assert!(!ability.auto_match_available && ability.recommended_ca.is_none());
    let mut what_if = player.clone();
    what_if.actual_ca = Some(estimate.into());
    assert_eq!(
        inspect_fm2013_draft(&what_if, "13.3.3f359652").1,
        DraftCa::AlreadyMatched
    );
    what_if.actual_ca = Some(1.0);
    what_if.potential_ability = Some(2.0);
    let (over, reason) = inspect_fm2013_draft(&what_if, "13.3.3f359652");
    assert_eq!(reason, DraftCa::OutsidePotential);
    assert_eq!(
        (over.ca, over.pa, over.advisory_rca),
        (Some(1), Some(2), Some(estimate))
    );
    assert_eq!(
        inspect_fm2013_draft(&player, "other").1,
        DraftCa::Unavailable
    );
    assert_eq!(
        fm2013_ca_draft_estimate(&player, "13.3.3f359652"),
        result.advisory_rca
    );
    assert_eq!(fm2013_ca_draft_estimate(&player, "other"), None);
    let mut dynamic = player.clone();
    dynamic.potential_ability = Some(-7.0);
    assert_eq!(fm2013_ca_draft_estimate(&dynamic, "13.3.3f359652"), None);
    let mut sweeper = player.clone();
    sweeper.positions.insert("ST".into(), 0.0);
    sweeper.positions.insert("SW".into(), 20.0);
    sweeper.attributes.extend(
        model().archetypes["DefenderCentral"]
            .attribute_weights
            .keys()
            .map(|k| (k.clone(), 12.0)),
    );
    let fallback = evaluate(&sweeper, None);
    assert_eq!(fallback.selected_position, Some("SW"));
    assert_eq!(fallback.observed_weight_coverage, 1.0);
    assert!(fallback.advisory_rca.is_some_and(|ca| ca != 80));
    assert!(!eligible_draft(&sweeper, profile, &fallback));
    assert_eq!(fm2013_ca_draft_estimate(&sweeper, "13.3.3f359652"), None);
    assert!(!result.auto_match_decision.allowed);
    assert_eq!(result.auto_match_decision.next_ca, None);
    assert!(!eligible_draft(
        &player,
        profile,
        &evaluate(&player, Some("ST"))
    ));
    for pa in [None, Some(-9.0), Some(80.0), Some(79.0), Some(201.0)] {
        player.potential_ability = pa;
        assert!(!eligible_draft(&player, profile, &evaluate(&player, None)));
    }
    player.potential_ability = Some(200.0);
    for pos in [15.0, 20.0, 21.0] {
        player.positions.insert("MC".into(), pos);
        assert!(!eligible_draft(&player, profile, &evaluate(&player, None)));
    }
    player.positions.insert("MC".into(), 15.0);
    assert_eq!(
        inspect_fm2013_draft(&player, "13.3.3f359652").1,
        DraftCa::MultiplePositions
    );
    player.positions.remove("MC");
    assert_eq!(
        inspect_fm2013_draft(&player, "13.3.3f359652").1,
        DraftCa::Incomplete
    );
    assert!(!eligible_draft(&player, profile, &evaluate(&player, None)));
    player.positions.insert("MC".into(), 0.0);
    player.left_foot = None;
    assert!(!eligible_draft(&player, profile, &evaluate(&player, None)));
}
