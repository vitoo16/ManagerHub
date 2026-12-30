//! Unit tests for the Tactical Depth Analysis Engine (`tactical_depth`).

use super::*;

fn player(
    uid: u32,
    name: &str,
    age: u8,
    ca: i16,
    pa: i16,
    fams: &[(&str, u8)],
) -> SquadPlayerInput {
    SquadPlayerInput {
        uid,
        name: name.into(),
        age: Some(age),
        ca: Some(ca),
        pa: Some(pa),
        condition_pct: Some(100),
        market_value_gbp: Some(5_000_000),
        best_role: "Role".into(),
        familiarity: fams.iter().map(|&(k, v)| (k.to_owned(), v)).collect(),
    }
}

fn balanced_433_squad() -> Vec<SquadPlayerInput> {
    vec![
        player(1, "GK1", 27, 150, 155, &[("GK", 20)]),
        player(2, "GK2", 25, 138, 145, &[("GK", 20)]),
        player(3, "DL1", 25, 148, 155, &[("DL", 20)]),
        player(4, "DL2", 23, 136, 148, &[("DL", 18)]),
        player(5, "DC1", 26, 154, 160, &[("DC", 20)]),
        player(6, "DC2", 24, 150, 160, &[("DC", 20)]),
        player(7, "DC3", 23, 142, 155, &[("DC", 19)]),
        player(8, "DC4", 22, 138, 150, &[("DC", 18)]),
        player(9, "DR1", 26, 149, 155, &[("DR", 20)]),
        player(10, "DR2", 23, 137, 145, &[("DR", 18)]),
        player(11, "DM1", 27, 152, 156, &[("DM", 20), ("MC", 15)]),
        player(12, "DM2", 24, 140, 150, &[("DM", 19)]),
        player(13, "MC1", 25, 153, 160, &[("MC", 20)]),
        player(14, "MC2", 26, 150, 156, &[("MC", 20)]),
        player(15, "MC3", 22, 141, 158, &[("MC", 18)]),
        player(16, "MC4", 23, 139, 152, &[("MC", 18)]),
        player(17, "AML1", 24, 155, 165, &[("AML", 20)]),
        player(18, "AML2", 22, 142, 155, &[("AML", 18)]),
        player(19, "AMR1", 25, 154, 162, &[("AMR", 20)]),
        player(20, "AMR2", 23, 141, 155, &[("AMR", 18)]),
        player(21, "ST1", 26, 156, 162, &[("ST", 20)]),
        player(22, "ST2", 23, 144, 158, &[("ST", 19)]),
    ]
}

#[test]
fn balanced_433_is_auto_detected_and_all_slots_meet_criteria() {
    let squad = balanced_433_squad();
    let report = analyze_tactical_depth(
        &squad,
        None,
        &BTreeMap::new(),
        DepthAnalysisOptions::default(),
    );

    assert_eq!(
        report.auto_detected_formation,
        TacticalFormation::FourThreeThree
    );
    assert!(report.is_auto_detected);
    assert_eq!(report.xi_natural_count, 11);
    assert_eq!(report.optimal_slots, 11);
    assert_eq!(report.shortage_slots, 0);
    assert_eq!(report.surplus_slots, 0);

    let starter_uids: BTreeSet<u32> = report
        .slots
        .iter()
        .filter_map(|s| s.starter.as_ref().map(|p| p.uid))
        .collect();
    assert_eq!(starter_uids.len(), 11);
}

#[test]
fn detects_shortage_surplus_and_ignores_u18_academy_bloat() {
    let mut squad = balanced_433_squad();
    squad.retain(|p| p.uid != 4);
    squad.push(player(101, "U18 DC A", 17, 55, 130, &[("DC", 20)]));
    squad.push(player(102, "U18 DC B", 18, 60, 125, &[("DC", 20)]));
    squad.push(player(103, "U18 DC C", 17, 52, 120, &[("DC", 20)]));
    squad.push(player(104, "ST3 Senior", 28, 138, 140, &[("ST", 20)]));
    squad.push(player(105, "ST4 Senior", 29, 132, 135, &[("ST", 19)]));

    let report = analyze_tactical_depth(
        &squad,
        Some(TacticalFormation::FourThreeThree),
        &BTreeMap::new(),
        DepthAnalysisOptions::default(),
    );

    let dl = report
        .slots
        .iter()
        .find(|s| s.spec.slot_id == "DL")
        .expect("DL");
    assert_eq!(dl.status, DepthStatus::Shortage);
    assert_eq!(dl.first_team_count, 1);

    let dc = report
        .slots
        .iter()
        .find(|s| s.spec.slot_id == "DC_L")
        .expect("DC_L");
    assert_eq!(dc.status, DepthStatus::Optimal);
    assert_eq!(dc.first_team_count, 4);
    assert_eq!(dc.youth_count, 3);

    let st = report
        .slots
        .iter()
        .find(|s| s.spec.slot_id == "ST")
        .expect("ST");
    assert_eq!(st.status, DepthStatus::Surplus);
    assert_eq!(st.first_team_count, 4);
    assert_eq!(st.surplus_uids, vec![105]);
}

#[test]
fn multi_position_bench_cover_vs_xi_starter_shift_is_distinguished() {
    let mut squad = balanced_433_squad();
    // Remove pure AML2 -> only 1 dedicated AML (AML1).
    squad.retain(|p| p.uid != 18);
    // Give ST1 ("Cunha") AML 17 (starts at ST -> XI shift cover on AML)
    // Give AMR2 ("Amad") AML 17 (sits on bench -> SharedRotation on AML!)
    for p in &mut squad {
        if matches!(p.uid, 20 | 21) {
            p.familiarity.insert("AML".into(), 17);
        }
    }
    let report = analyze_tactical_depth(
        &squad,
        Some(TacticalFormation::FourThreeThree),
        &BTreeMap::new(),
        DepthAnalysisOptions::default(),
    );
    let aml = report
        .slots
        .iter()
        .find(|s| s.spec.slot_id == "AML")
        .expect("AML");
    // Shared bench rotation prevents red Shortage -> flags amber QualityGap instead!
    assert_eq!(aml.status, DepthStatus::QualityGap);
    assert_eq!(aml.first_team_count, 1);
    assert_eq!(aml.shared_rotation_count, 1);
    assert_eq!(aml.xi_shift_cover_count, 1);
    let amad = aml
        .candidates
        .iter()
        .find(|c| c.uid == 20)
        .expect("Amad on AML");
    assert_eq!(amad.tier, SquadRoleTier::SharedRotation);
    assert_eq!(amad.shared_bench_home, Some("AMR"));
    let cunha = aml
        .candidates
        .iter()
        .find(|c| c.uid == 21)
        .expect("Cunha on AML");
    assert_eq!(cunha.tier, SquadRoleTier::VersatileCover);
    assert_eq!(cunha.starter_slot_label, Some("ST"));
}

#[test]
fn exact_matching_avoids_greedy_suboptimal_versatile_trap() {
    let mut squad = balanced_433_squad();
    for p in &mut squad {
        if p.uid == 21 {
            p.ca = Some(120);
        } else if p.uid == 22 {
            p.ca = Some(150);
        } else if p.uid == 19 {
            p.ca = Some(175);
            p.familiarity.insert("ST".into(), 20);
        } else if p.uid == 20 {
            p.ca = Some(122);
        }
    }
    let report = analyze_tactical_depth(
        &squad,
        Some(TacticalFormation::FourThreeThree),
        &BTreeMap::new(),
        DepthAnalysisOptions::default(),
    );
    let amr = report
        .slots
        .iter()
        .find(|s| s.spec.slot_id == "AMR")
        .expect("AMR");
    let st = report
        .slots
        .iter()
        .find(|s| s.spec.slot_id == "ST")
        .expect("ST");
    assert_eq!(amr.starter.as_ref().map(|p| p.uid), Some(19));
    assert_eq!(st.starter.as_ref().map(|p| p.uid), Some(22));
}

#[test]
fn pinned_starter_override_rebalances_xi_cleanly() {
    let squad = balanced_433_squad();
    let mut pins = BTreeMap::new();
    pins.insert("ST".to_owned(), 22);
    let report = analyze_tactical_depth(
        &squad,
        Some(TacticalFormation::FourThreeThree),
        &pins,
        DepthAnalysisOptions::default(),
    );
    let st = report
        .slots
        .iter()
        .find(|s| s.spec.slot_id == "ST")
        .expect("ST");
    assert_eq!(st.starter.as_ref().map(|p| p.uid), Some(22));
    assert!(st.starter.as_ref().is_some_and(|p| p.is_pinned_starter));
    assert_eq!(st.rotation.as_ref().map(|p| p.uid), Some(21));
}

#[test]
fn detects_quality_gap_when_headcount_ok_but_starter_weak_or_big_dropoff() {
    let mut squad = balanced_433_squad();
    for p in &mut squad {
        if p.uid == 3 {
            p.ca = Some(125);
        } else if p.uid == 4 {
            p.ca = Some(120);
        }
    }
    let report = analyze_tactical_depth(
        &squad,
        Some(TacticalFormation::FourThreeThree),
        &BTreeMap::new(),
        DepthAnalysisOptions::default(),
    );
    let dl = report
        .slots
        .iter()
        .find(|s| s.spec.slot_id == "DL")
        .expect("DL");
    assert_eq!(dl.status, DepthStatus::QualityGap);
}
