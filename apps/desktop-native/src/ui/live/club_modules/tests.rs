use super::super::{contract_date_text, season_stat_text};
use super::squad::{
    ClubSquadInput, apply_club_formation_change, club_best_xi, club_set_piece_summary,
    club_youth_cohort, plan_for,
};
use super::summary::{
    ClubContractSummary, ClubSeasonLeaders, ContractClassification, classify_club_contract,
    club_contract_summary, contract_summary_rows, linked_players_season_leaders,
    season_leaders_rows,
};
use chrono::NaiveDate;
use managerhub_domain::squad::Formation;
use managerhub_fm_live::{
    AbilitySummary, CandidateKind, ClubRelation, ContractObservation, ObservationMode,
    ObservedClub, ObservedContract, PlayerSeasonStats, RosterObservation, SeasonStatLine,
    SyntheticPlayerFixture,
};
use std::collections::BTreeSet;

const BUILD: &str = "13.3.3f359652";

fn full_ratings(base: u8) -> Vec<(&'static str, u8)> {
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
        ("leftFoot", 12),
        ("rightFoot", 20),
    ]
}

fn full_11_fixtures(club_uid: u32) -> Vec<SyntheticPlayerFixture> {
    let slots: [(&str, &str, ClubRelation); 11] = [
        ("GK1", "GK", ClubRelation::PlayerTeam),
        ("DL1", "DL", ClubRelation::PlayerTeam),
        ("DC1", "DC", ClubRelation::PlayerTeam),
        ("DC2", "DC", ClubRelation::FirstContractTeam),
        ("DR1", "DR", ClubRelation::PlayerTeam),
        ("MC3", "MC", ClubRelation::PlayerTeam),
        ("MC1", "MC", ClubRelation::PlayerTeam),
        ("MC2", "MC", ClubRelation::FirstContractTeam),
        ("AML1", "AML", ClubRelation::PlayerTeam),
        ("AMR1", "AMR", ClubRelation::PlayerTeam),
        ("ST1", "ST", ClubRelation::PlayerTeam),
    ];
    slots
        .into_iter()
        .enumerate()
        .map(|(i, (name, pos, rel))| SyntheticPlayerFixture {
            uid: (i + 1) as u32,
            name: name.into(),
            kind: CandidateKind::Player,
            ratings: full_ratings(14),
            positions: vec![(pos, 20)],
            ability: Some(AbilitySummary {
                current_ability: 140,
                potential_ability: 165,
            }),
            club: Some((club_uid, "Club A".into(), rel)),
            ..Default::default()
        })
        .collect()
}

#[test]
fn club_squad_and_set_pieces_verify_complete_incomplete_unique_gk_threshold_and_links() {
    let club_uid = 100;
    let fixtures = full_11_fixtures(club_uid);
    let uids: Vec<u32> = (1..=11).collect();
    let club = ObservedClub::synthetic_for_tests(club_uid, "Club A", uids);

    // 1. Complete 4-3-3 XI with mixed direct/contract-only cohort + Set-Piece specialists
    let roster =
        RosterObservation::synthetic_player_fixture(ObservationMode::EditorPreview, fixtures);
    let summary = club_best_xi(&roster, &club, Formation::FourThreeThree).expect("XI summary");
    assert_eq!(summary.direct_team_links, 9);
    assert_eq!(summary.contract_only_links, 2);
    assert!(summary.solution.complete);
    assert_eq!(summary.solution.lineup.len(), 11);
    let unique_ids: BTreeSet<&str> = summary
        .solution
        .lineup
        .iter()
        .map(|a| a.player_id.as_str())
        .collect();
    assert_eq!(unique_ids.len(), 11);
    // GK assigned strictly to GK slot
    assert!(
        summary
            .solution
            .lineup
            .iter()
            .any(|a| a.slot.position == "GK" && a.player_id == "1")
    );

    let sp = club_set_piece_summary(&roster, &summary.solution);
    assert!(!sp.is_empty());

    // 2. Incomplete XI when familiarity is below 15 threshold (e.g. GK has familiarity 14)
    let mut low_fam = full_11_fixtures(club_uid);
    low_fam[0].positions = vec![("GK", 14)];
    let low_roster =
        RosterObservation::synthetic_player_fixture(ObservationMode::EditorPreview, low_fam);
    let low_sum =
        club_best_xi(&low_roster, &club, Formation::FourThreeThree).expect("low fam summary");
    assert!(!low_sum.solution.complete);
    assert!(club_set_piece_summary(&low_roster, &low_sum.solution).is_empty());

    // 2b. Adjacent positions (WBL/WBR/SW/ML/MR) are NOT silently equated with exact LB/RB/CB/LW/RW
    let mut adapted = full_11_fixtures(club_uid);
    adapted[1].positions = vec![("WBL", 20)]; // WBL only, no DL familiarity
    let adapted_roster =
        RosterObservation::synthetic_player_fixture(ObservationMode::EditorPreview, adapted);
    let adapted_sum =
        club_best_xi(&adapted_roster, &club, Formation::FourThreeThree).expect("adapted summary");
    assert!(!adapted_sum.solution.complete);

    // 3. Public Realism mode denies Squad & Set-Piece projections
    let pub_roster = RosterObservation::synthetic_player_fixture(
        ObservationMode::Public,
        full_11_fixtures(club_uid),
    );
    assert!(club_best_xi(&pub_roster, &club, Formation::FourThreeThree).is_none());
}

#[test]
fn club_contracts_enforce_strict_matching_calendar_horizons_zero_vs_unknown_and_loan_ambiguity() {
    let as_of = NaiveDate::from_ymd_opt(2012, 11, 14).unwrap();
    let club_uid = 100;
    let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day);

    let fixtures = vec![
        // 1. Current unambiguous contract, positive wage, expiring within 12 calendar months
        SyntheticPlayerFixture {
            uid: 1,
            name: "Current Positive".into(),
            contracts: ContractObservation::Observed(vec![ObservedContract::synthetic_for_tests(
                Some((club_uid, "Club A")),
                d(2011, 7, 1),
                d(2013, 6, 30),
                Some(10_000),
            )]),
            ..Default::default()
        },
        // 2. Current unambiguous contract, observed zero wage, expiring 12-24m
        SyntheticPlayerFixture {
            uid: 2,
            name: "Current Zero Wage".into(),
            contracts: ContractObservation::Observed(vec![ObservedContract::synthetic_for_tests(
                Some((club_uid, "Club A")),
                d(2011, 7, 1),
                d(2014, 6, 30),
                Some(0),
            )]),
            ..Default::default()
        },
        // 3. Current unambiguous contract, unknown wage, > 24m
        SyntheticPlayerFixture {
            uid: 3,
            name: "Current Unknown Wage".into(),
            contracts: ContractObservation::Observed(vec![ObservedContract::synthetic_for_tests(
                Some((club_uid, "Club A")),
                d(2012, 7, 1),
                d(2016, 6, 30),
                None,
            )]),
            ..Default::default()
        },
        // 4. Expired contract
        SyntheticPlayerFixture {
            uid: 4,
            name: "Expired".into(),
            contracts: ContractObservation::Observed(vec![ObservedContract::synthetic_for_tests(
                Some((club_uid, "Club A")),
                d(2010, 7, 1),
                d(2012, 6, 30),
                Some(5_000),
            )]),
            ..Default::default()
        },
        // 5. Future contract
        SyntheticPlayerFixture {
            uid: 5,
            name: "Future".into(),
            contracts: ContractObservation::Observed(vec![ObservedContract::synthetic_for_tests(
                Some((club_uid, "Club A")),
                d(2013, 1, 1),
                d(2016, 6, 30),
                Some(15_000),
            )]),
            ..Default::default()
        },
        // 6. Ambiguous loan / multi-club contract (must NOT add wage to selected club!)
        SyntheticPlayerFixture {
            uid: 6,
            name: "Loaned Dual Club".into(),
            contracts: ContractObservation::Observed(vec![
                ObservedContract::synthetic_for_tests(
                    Some((club_uid, "Club A")),
                    d(2012, 8, 1),
                    d(2013, 6, 30),
                    Some(50_000),
                ),
                ObservedContract::synthetic_for_tests(
                    Some((200, "Parent Club B")),
                    d(2010, 7, 1),
                    d(2015, 6, 30),
                    Some(50_000),
                ),
            ]),
            ..Default::default()
        },
        // 7. Cross-club contract only (must NOT fall back to rows.first()!)
        SyntheticPlayerFixture {
            uid: 7,
            name: "Other Club Only".into(),
            contracts: ContractObservation::Observed(vec![ObservedContract::synthetic_for_tests(
                Some((999, "Other FC")),
                d(2011, 7, 1),
                d(2014, 6, 30),
                Some(99_000),
            )]),
            ..Default::default()
        },
        // 8. Contradictory dates (expiry < start) -> InvalidDates, excluded from wage sum
        SyntheticPlayerFixture {
            uid: 8,
            name: "Contradictory Dates".into(),
            contracts: ContractObservation::Observed(vec![ObservedContract::synthetic_for_tests(
                Some((club_uid, "Club A")),
                d(2015, 7, 1),
                d(2013, 6, 30),
                Some(40_000),
            )]),
            ..Default::default()
        },
        // 9. Unknown start/expiry validity -> UnverifiedValidity, excluded from wage sum
        SyntheticPlayerFixture {
            uid: 9,
            name: "Missing Expiry".into(),
            contracts: ContractObservation::Observed(vec![ObservedContract::synthetic_for_tests(
                Some((club_uid, "Club A")),
                d(2011, 7, 1),
                None,
                Some(30_000),
            )]),
            ..Default::default()
        },
        // 10. Unresolved additional contract row (club == None alongside matching row) -> AmbiguousOrLoan
        SyntheticPlayerFixture {
            uid: 10,
            name: "Unresolved Extra Row".into(),
            contracts: ContractObservation::Observed(vec![
                ObservedContract::synthetic_for_tests(
                    Some((club_uid, "Club A")),
                    d(2011, 7, 1),
                    d(2014, 6, 30),
                    Some(25_000),
                ),
                ObservedContract::synthetic_for_tests(
                    None,
                    d(2012, 8, 1),
                    d(2013, 6, 30),
                    Some(25_000),
                ),
            ]),
            ..Default::default()
        },
    ];
    let club = ObservedClub::synthetic_for_tests(club_uid, "Club A", (1..=10).collect());
    let roster =
        RosterObservation::synthetic_player_fixture(ObservationMode::EditorPreview, fixtures);
    let sum = club_contract_summary(&roster, &club, as_of).expect("contract summary");
    assert_eq!(sum.current_contracts, 3);
    assert_eq!(sum.expired_contracts, 1);
    assert_eq!(sum.future_contracts, 1);
    assert_eq!(sum.unverified_validity_contracts, 1);
    assert_eq!(sum.invalid_date_contracts, 1);
    assert_eq!(sum.missing_contracts, 1);
    assert_eq!(sum.unavailable_contracts, 0);
    assert_eq!(sum.ambiguous_or_loan_contracts, 2);
    assert_eq!(sum.with_positive_wage, 1);
    assert_eq!(sum.unverified_zero_wage, 1);
    assert_eq!(sum.wage_unknown, 1);
    assert_eq!(sum.provisional_weekly_wage_gbp, Some(10_000));
    assert_eq!(sum.expiring_12m, 1);
    assert_eq!(sum.expiring_24m, 1);
    assert_eq!(sum.longer_term, 1);

    // When NO wages are observed on current contracts, provisional_weekly_wage_gbp MUST be None (never Some(0))
    let no_wage_club = ObservedClub::synthetic_for_tests(club_uid, "Club A", vec![3]);
    let no_wage_sum = club_contract_summary(&roster, &no_wage_club, as_of).expect("no wage sum");
    assert_eq!(no_wage_sum.provisional_weekly_wage_gbp, None);
    assert_eq!(no_wage_sum.wage_unknown, 1);

    // A date-current trial slot can report raw zero while FM shows no wage.
    let zero_wage_club = ObservedClub::synthetic_for_tests(club_uid, "Club A", vec![2]);
    let zero_wage_sum =
        club_contract_summary(&roster, &zero_wage_club, as_of).expect("zero wage sum");
    assert_eq!(zero_wage_sum.provisional_weekly_wage_gbp, None);
    assert_eq!(zero_wage_sum.unverified_zero_wage, 1);
    assert_eq!(zero_wage_sum.wage_unknown, 0);
}

#[test]
fn empty_stat_line_preserves_zero_appearances_without_inventing_match_metrics() {
    let penalties_label = "Penalties (scored/taken)";
    assert_eq!(
        season_stat_text(SeasonStatLine::default(), penalties_label),
        "Apps 0"
    );
    let substitute = SeasonStatLine {
        subs: 1,
        minutes: 10,
        ..SeasonStatLine::default()
    };
    assert!(
        season_stat_text(substitute, penalties_label)
            .starts_with("Apps 0 (1) · G 0 · A 0 · Min 10 · Avg —")
    );
    assert!(
        season_stat_text(substitute, penalties_label).ends_with("Penalties (scored/taken) 0/0")
    );
    let bench_booking = SeasonStatLine {
        yellow_cards: 1,
        ..SeasonStatLine::default()
    };
    assert!(season_stat_text(bench_booking, penalties_label).contains("YC 1"));
}

#[test]
fn season_stat_line_prints_penalties_scored_before_attempts() {
    let line = SeasonStatLine {
        starts: 1,
        penalties_scored: 1,
        penalties_taken: 2,
        ..SeasonStatLine::default()
    };
    assert!(
        season_stat_text(line, "Phạt đền (ghi bàn/lượt sút)")
            .ends_with("Phạt đền (ghi bàn/lượt sút) 1/2")
    );
}

#[test]
fn unset_contract_dates_are_unavailable_and_excluded_from_payroll() {
    let unset = NaiveDate::from_ymd_opt(1900, 1, 2);
    let start = NaiveDate::from_ymd_opt(2012, 7, 1);
    let expiry = NaiveDate::from_ymd_opt(2013, 1, 2);
    let as_of = NaiveDate::from_ymd_opt(2012, 7, 17).unwrap();
    assert_eq!(contract_date_text(unset, "Unavailable"), "Unavailable");
    assert_eq!(contract_date_text(None, "Unavailable"), "Unavailable");
    assert_eq!(contract_date_text(expiry, "Unavailable"), "2013-01-02");

    let club_uid = 732;
    for (start, expiry) in [(start, unset), (None, unset), (unset, expiry)] {
        let contracts = ContractObservation::Observed(vec![ObservedContract::synthetic_for_tests(
            Some((club_uid, "Watford")),
            start,
            expiry,
            Some(55),
        )]);
        let (classification, eligible) = classify_club_contract(&contracts, club_uid, as_of);
        assert_eq!(classification, ContractClassification::InvalidDates);
        assert!(eligible.is_none());
    }
}

#[test]
fn streaming_club_reducers_include_last_batch_and_preserve_unavailable_contracts() {
    let as_of = NaiveDate::from_ymd_opt(2012, 11, 14).unwrap();
    let club_uid = 100;
    for count in [255u32, 256, 257, 1_000] {
        let fixtures = (1..=count)
            .map(|uid| SyntheticPlayerFixture {
                uid,
                name: format!("Player {uid}"),
                contracts: if uid == 1 {
                    ContractObservation::Unavailable
                } else {
                    ContractObservation::Observed(vec![ObservedContract::synthetic_for_tests(
                        Some((club_uid, "Club A")),
                        NaiveDate::from_ymd_opt(2012, 7, 1),
                        NaiveDate::from_ymd_opt(2013, 6, 30),
                        Some(100),
                    )])
                },
                season_stats: Some(PlayerSeasonStats {
                    competitive: Some(SeasonStatLine {
                        goals: uid as u16,
                        starts: 10,
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .collect();
        let roster =
            RosterObservation::synthetic_player_fixture(ObservationMode::EditorPreview, fixtures);
        let mut contracts = ClubContractSummary::default();
        let mut leaders = ClubSeasonLeaders::default();
        for batch in roster
            .players()
            .chunks(managerhub_fm_live::MAX_PLAYER_PROJECTIONS)
        {
            contracts.merge(contract_summary_rows(
                batch.iter().map(|p| (p.uid(), Some(p))),
                club_uid,
                as_of,
            ));
            leaders.merge(season_leaders_rows(
                batch.iter().map(|p| (p.uid(), Some(p))),
            ));
        }
        assert_eq!(contracts.observed_players, count as usize);
        assert_eq!(contracts.unavailable_contracts, 1);
        assert_eq!(contracts.missing_contracts, 0);
        assert_eq!(
            contracts.provisional_weekly_wage_gbp,
            Some(i64::from(count - 1) * 100)
        );
        assert_eq!(contracts.soonest_expiring.len(), 8);
        assert_eq!(leaders.observed_players, count as usize);
        assert_eq!(leaders.top_scorers.len(), 5);
        assert_eq!(leaders.top_scorers[0].0, count);
    }
}

#[test]
fn squad_youth_and_selected_xi_set_pieces_span_multiple_batches() {
    let club_uid = 100;
    let as_of = NaiveDate::from_ymd_opt(2012, 11, 14).unwrap();
    for size in [255, 256, 257, 1_000] {
        let mut fixtures = full_11_fixtures(club_uid);
        let mut keeper = fixtures.remove(0);
        keeper.uid = size;
        keeper.birth_date = NaiveDate::from_ymd_opt(1993, 1, 1);
        keeper.ability = Some(AbilitySummary {
            current_ability: 140,
            potential_ability: 199,
        });
        fixtures.extend((12..size).map(|uid| SyntheticPlayerFixture {
            uid,
            name: format!("Reserve {uid}"),
            birth_date: NaiveDate::from_ymd_opt(1988, 1, 1),
            positions: vec![("ST", 14)],
            ratings: full_ratings(8),
            ..Default::default()
        }));
        fixtures.push(keeper);
        let roster =
            RosterObservation::synthetic_player_fixture(ObservationMode::EditorPreview, fixtures);
        let plan = plan_for(Formation::FourThreeThree);
        let mut input = ClubSquadInput::new(&plan);
        let start = std::time::Instant::now();
        for batch in roster
            .players()
            .chunks(managerhub_fm_live::MAX_PLAYER_PROJECTIONS)
        {
            for player in batch {
                input.add(&roster, player);
                input.youth.add(&roster, player, as_of, BUILD);
            }
        }
        let summary = input.finish();
        eprintln!("squad and youth: {size} identities, {:?}", start.elapsed());
        assert_eq!(summary.unavailable_players, 0);
        assert!(summary.solution.complete);
        assert!(
            summary
                .solution
                .lineup
                .iter()
                .any(|row| row.slot.position == "GK" && row.player_id == size.to_string())
        );
        assert_eq!(summary.youth.leaders[0].uid, size);
        assert!(!club_set_piece_summary(&roster, &summary.solution).is_empty());
    }
}

#[test]
fn club_youth_season_leaders_and_stale_callbacks_enforce_boundaries() {
    let as_of = NaiveDate::from_ymd_opt(2012, 11, 14).unwrap();
    let club_uid = 100;
    let fixtures = vec![
        // Age 21 exactly (included), fixed PA, nonzero season stats
        SyntheticPlayerFixture {
            uid: 1,
            name: "Youth 21".into(),
            ratings: full_ratings(14),
            positions: vec![("ST", 20)],
            ability: Some(AbilitySummary {
                current_ability: 130,
                potential_ability: 170,
            }),
            birth_date: NaiveDate::from_ymd_opt(1991, 11, 14),
            season_stats: Some(PlayerSeasonStats {
                competitive: Some(SeasonStatLine {
                    starts: 10,
                    subs: 2,
                    goals: 9,
                    assists: 4,
                    rating_sum_x10: 760,
                    rated_appearances: 10,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        },
        // Age 19, dynamic PA (-9 -> None fixed PA), verified 0 appearances
        SyntheticPlayerFixture {
            uid: 2,
            name: "Youth 19 Dyn".into(),
            ratings: full_ratings(12),
            positions: vec![("MC", 20)],
            ability: Some(AbilitySummary {
                current_ability: 105,
                potential_ability: -9,
            }),
            birth_date: NaiveDate::from_ymd_opt(1993, 5, 1),
            season_stats: Some(PlayerSeasonStats::default()),
            ..Default::default()
        },
        // Age 22 (excluded from youth), unavailable stats (None)
        SyntheticPlayerFixture {
            uid: 3,
            name: "Senior 22".into(),
            birth_date: NaiveDate::from_ymd_opt(1990, 11, 14),
            season_stats: None,
            ..Default::default()
        },
        // Missing birth date (excluded from youth)
        SyntheticPlayerFixture {
            uid: 4,
            name: "No DOB".into(),
            birth_date: None,
            season_stats: None,
            ..Default::default()
        },
    ];
    let club = ObservedClub::synthetic_for_tests(club_uid, "Club A", vec![1, 2, 3, 4]);
    let editor_roster = RosterObservation::synthetic_player_fixture(
        ObservationMode::EditorPreview,
        fixtures.clone(),
    );
    let pub_roster = RosterObservation::synthetic_player_fixture(ObservationMode::Public, fixtures);

    // Youth cohort boundaries & dynamic PA
    let youth = club_youth_cohort(&editor_roster, &club, as_of, BUILD).expect("youth");
    assert_eq!(youth.len(), 2);
    assert_eq!(youth[0].uid, 1);
    assert_eq!(youth[0].pa, Some(170));
    assert_eq!(youth[0].remaining, Some(40));
    assert_eq!(youth[1].uid, 2);
    assert_eq!(youth[1].pa, None);
    assert_eq!(youth[1].remaining, None);
    assert!(club_youth_cohort(&pub_roster, &club, as_of, BUILD).is_none());

    // Public Season Leaders works in Public mode, distinguishes 0-app vs unavailable
    let leaders = linked_players_season_leaders(&pub_roster, &club);
    assert_eq!(leaders.with_stats_container, 2);
    assert_eq!(leaders.zero_appearance_players, 1);
    assert_eq!(leaders.unavailable_stats_players, 2);
    assert_eq!(leaders.top_scorers[0].0, 1);
    assert_eq!(leaders.top_scorers[0].2, 9);
    assert_eq!(leaders.top_assisters[0].2, 4);
    assert!((leaders.top_rated[0].2 - 7.6).abs() < 0.01);

    // Stale formation callback rejection (wrong revision, wrong club, Public mode)
    let mut form = Formation::FourThreeThree;
    let rev1 = (1, 1000, ObservationMode::EditorPreview);
    let rev2 = (2, 1000, ObservationMode::EditorPreview);
    let rev1_pub = (1, 1000, ObservationMode::Public);
    assert!(!apply_club_formation_change(
        rev1,
        rev2,
        Some(club_uid),
        club_uid,
        &mut form,
        Formation::FourTwoThreeOne
    ));
    assert!(!apply_club_formation_change(
        rev1,
        rev1,
        Some(200),
        club_uid,
        &mut form,
        Formation::FourTwoThreeOne
    ));
    assert!(!apply_club_formation_change(
        rev1_pub,
        rev1_pub,
        Some(club_uid),
        club_uid,
        &mut form,
        Formation::FourTwoThreeOne
    ));
    assert!(apply_club_formation_change(
        rev1,
        rev1,
        Some(club_uid),
        club_uid,
        &mut form,
        Formation::FourTwoThreeOne
    ));
    assert_eq!(form, Formation::FourTwoThreeOne);
}
