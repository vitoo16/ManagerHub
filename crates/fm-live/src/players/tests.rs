use super::decode::*;
use super::roster::contains_ci;
use super::*;
use crate::{ClubIndex, ObservationMode};
use chrono::NaiveDate;
use std::collections::BTreeMap;

fn put(memory: &mut BTreeMap<u32, u8>, address: u32, bytes: &[u8]) {
    for (i, byte) in bytes.iter().enumerate() {
        memory.insert(address + i as u32, *byte);
    }
}

fn put_word(memory: &mut BTreeMap<u32, u8>, address: u32, value: u32) {
    put(memory, address, &value.to_le_bytes());
}

#[test]
fn both_kinds_require_stable_positive_identity_and_attributes() {
    let profile = crate::profile().unwrap();
    for (kind, layout) in [
        (CandidateKind::Player, &profile.native_kinds.player),
        (
            CandidateKind::PlayerStaff,
            &profile.native_kinds.player_staff,
        ),
    ] {
        let mut memory = BTreeMap::new();
        let base = 0x20000;
        let person = base + layout.person_offset;
        let marker = 0x50000;
        for (address, value) in [
            (person, marker),
            (person + 20, 42),
            (person + 24, 0),
            (person + 28, 42),
            (person + 92, 0x30000),
            (person + 96, 0x31000),
            (0x30000 + 40, 0x32000),
            (0x31000 + 40, 0x33000),
            (base + 228, 0x40000),
        ] {
            put_word(&mut memory, address, value);
        }
        put(&mut memory, 0x32000, &[1, 1, 0, 0, b'A', 0]);
        put(&mut memory, 0x33000, &[1, 1, 0, 0, b'B', 0]);
        put(&mut memory, 0x40000 + 32, &[0; 69]);
        put(&mut memory, 0x40000 + 54, &[78]);
        put(&mut memory, 0x40000 + 35, &[20]);
        put(&mut memory, person + 80, &[59, 0, 208, 7]); // 2000-02-29
        put_word(&mut memory, person + 108, 0x61000);
        put_word(&mut memory, 0x61000 + 20, 77);
        put_word(&mut memory, 0x61000 + 32, 0x62000);
        put(&mut memory, 0x62000, &[1, 1, 0, 0, b'N', 0]);
        put_word(&mut memory, 0x63000 + 32, 0x64000);
        put_word(&mut memory, 0x64000 + 20, 99);
        put_word(&mut memory, 0x64000 + 32, 0x65000);
        put(&mut memory, 0x65000, &[1, 1, 0, 0, b'C', 0]);
        let vector_offset = match kind {
            CandidateKind::Player => {
                put_word(&mut memory, base + 664, 0x63000);
                512
            }
            CandidateKind::PlayerStaff => 608,
        };
        put_word(&mut memory, base + vector_offset, 0x66000);
        put_word(&mut memory, base + vector_offset + 4, 0x66008);
        for (slot, address) in [(0x66000, 0x67000), (0x66004, 0x68000)] {
            put_word(&mut memory, slot, address);
            put_word(&mut memory, address + 4, person);
            put_word(&mut memory, address + 8, 0x63000);
            put(&mut memory, address + 32, &[0, 0, 220, 7]); // 2012-01-01
            put(&mut memory, address + 40, &[180, 0, 223, 7]); // 2015-06-30
        }
        put(&mut memory, 0x68000 + 40, &[255, 255, 223, 7]); // invalid
        let observe =
            |memory: &BTreeMap<u32, u8>, change_attributes: bool, mode: ObservationMode| {
                let mut attr_reads = 0;
                candidate(
                    &mut |address, out| {
                        if mode == ObservationMode::Public {
                            assert!(![0x67020, 0x67028, 0x68020, 0x68028].contains(&address));
                        }
                        assert!(
                            mode != ObservationMode::Public
                                || !matches!(address, a if a == person + 80 || a == person + 108),
                            "Public mode must not read restricted biography slots"
                        );
                        for (i, byte) in out.iter_mut().enumerate() {
                            let Some(value) = memory.get(&(address + i as u32)) else {
                                return false;
                            };
                            *byte = *value;
                        }
                        if address == 0x40000 + 32 {
                            attr_reads += 1;
                            if change_attributes && attr_reads == 2 {
                                out[22] = 79;
                            }
                        }
                        true
                    },
                    person,
                    marker,
                    kind,
                    profile,
                    mode,
                )
            };
        let result = observe(&memory, false, ObservationMode::Public).unwrap();
        assert_eq!(
            (result.uid(), result.name(), result.kind()),
            (42, "A B", kind)
        );
        assert!(result.editor_values().is_none());
        assert_eq!(result.club().unwrap().club().uid(), 99);
        assert_eq!(
            result.club().unwrap().relation(),
            match kind {
                CandidateKind::Player => ClubRelation::PlayerTeam,
                CandidateKind::PlayerStaff => ClubRelation::FirstContractTeam,
            }
        );
        let editor = observe(&memory, false, ObservationMode::EditorPreview).unwrap();
        let values = editor.editor_values().unwrap();
        let passing = profile
            .attributes
            .iter()
            .position(|f| f.key() == "passing")
            .unwrap();
        let dc = profile
            .positions
            .iter()
            .position(|f| f.native_code() == "DC")
            .unwrap();
        assert_eq!(values.ratings[passing], 16);
        let mut changed = memory.clone();
        put(&mut changed, 0x40000 + 54, &[79]);
        let again = observe(&memory, false, ObservationMode::EditorPreview).unwrap();
        assert!(values.same_rating_inputs(again.editor_values().unwrap()));
        let newer = observe(&changed, false, ObservationMode::EditorPreview).unwrap();
        let newer = newer.editor_values().unwrap();
        assert_eq!(values.ratings, newer.ratings);
        assert!(!values.same_rating_inputs(newer));
        let mut base = values.clone();
        base.ability = Some(AbilitySummary {
            current_ability: 100,
            potential_ability: 150,
        });
        assert!(base.same_review_inputs(&base));
        let mut changed = base.clone();
        changed.ability.as_mut().unwrap().current_ability += 1;
        assert!(!base.same_review_inputs(&changed));
        changed.ability = None;
        assert!(!changed.same_review_inputs(&changed));
        changed.ability = base.ability;
        changed.ability.as_mut().unwrap().potential_ability += 1;
        assert!(!base.same_review_inputs(&changed));
        assert_eq!(values.positions[dc], 20);
        assert_eq!(values.positions[0], 0);
        assert_eq!(values.primary_nation().unwrap().uid(), 77);
        assert_eq!(values.birth_date().unwrap().to_string(), "2000-02-29");
        assert_eq!(
            values.calendar_age(NaiveDate::from_ymd_opt(2013, 2, 28).unwrap()),
            Some(12)
        );
        assert_eq!(
            values.calendar_age(NaiveDate::from_ymd_opt(2013, 3, 1).unwrap()),
            Some(13)
        );
        assert_eq!(
            values.calendar_age(NaiveDate::from_ymd_opt(1999, 3, 1).unwrap()),
            None
        );
        let ContractObservation::Observed(contracts) = values.contracts() else {
            panic!("expected two slots")
        };
        assert_eq!(contracts.len(), 2);
        assert_eq!(contracts[0].club().unwrap().uid(), 99);
        assert_eq!(
            contracts[0].start_date(),
            NaiveDate::from_ymd_opt(2012, 1, 1)
        );
        assert_eq!(
            contracts[0].expiry_date(),
            NaiveDate::from_ymd_opt(2015, 6, 30)
        );
        assert!(contracts[1].expiry_date().is_none());
        // An unresolved optional link is unknown; identity remains valid.
        put_word(&mut memory, 0x63000 + 32, 0);
        let no_link = observe(&memory, false, ObservationMode::Public).unwrap();
        assert!(no_link.club().is_none());
        if kind == CandidateKind::PlayerStaff {
            put_word(&mut memory, 0x63000 + 32, 0x64000);
            put_word(&mut memory, 0x67000 + 4, person + 4);
            assert!(
                observe(&memory, false, ObservationMode::Public)
                    .unwrap()
                    .club()
                    .is_none()
            );
        }
        put(&mut memory, person + 80, &[255, 255, 208, 7]);
        let bad_bio = observe(&memory, false, ObservationMode::EditorPreview).unwrap();
        assert!(bad_bio.editor_values().unwrap().birth_date().is_none());
        assert!(observe(&memory, true, ObservationMode::Public).is_none());
        put(&mut memory, 0x40000 + 54, &[127]);
        assert!(observe(&memory, false, ObservationMode::Public).is_none());
        put(&mut memory, 0x40000 + 54, &[100]);
        put(&mut memory, 0x40000 + 35, &[21]);
        assert!(observe(&memory, false, ObservationMode::EditorPreview).is_none());
        put(&mut memory, 0x40000 + 35, &[20]);
        put_word(&mut memory, person + 28, 43);
        assert!(observe(&memory, false, ObservationMode::Public).is_none());
    }
}

#[test]
fn roster_search_is_bounded_and_does_not_publish_editor_values_in_public_mode() {
    let roster = RosterObservation {
        mode: ObservationMode::Public,
        projection: None,
        players: (1..=55)
            .map(|uid| CandidatePlayer {
                uid,
                name: format!("Cầu thủ {uid}"),
                kind: CandidateKind::Player,
                club: None,
                team: None,
                world: crate::FootballWorld::Men,
                season_stats: None,
                editor: None,
            })
            .collect(),
        clubs: ClubIndex::default(),
        diagnostics: GraphDiagnostics::default(),
        human_managers: Vec::new(),
        standalone_staff: Vec::new(),
        stadiums: Vec::new(),
        nations: Vec::new(),
        competitions: Vec::new(),
        teams: Vec::new(),
        attributes: Vec::new(),
        positions: Vec::new(),
        attempted_bytes: 0,
        matches: 55,
        rejected: 0,
        duplicate_records: 0,
        read_faults: 0,
        stop: ScanStop::SelectedMappingsExhausted,
    };
    let page = roster.browse("CẦU THỦ", 25, 25).unwrap();
    assert_eq!(page.total, 55);
    assert_eq!(page.rows.first().unwrap().uid(), 26);
    let page = roster.browse("", usize::MAX, 25).unwrap();
    assert_eq!(page.offset, 50);
    assert_eq!(page.rows.len(), 5);
    assert_eq!(roster.browse("42", 0, 25).unwrap().rows[0].uid(), 42);
    assert!(roster.browse("4", 0, 25).unwrap().total > 1);
    let exact = roster.browse("UID:4", 0, 25).unwrap();
    assert_eq!(exact.total, 1);
    assert_eq!(exact.rows[0].uid(), 4);
    assert_eq!(roster.browse("uid:56", 0, 25).unwrap().total, 0);
    assert_eq!(roster.browse("uid:invalid", 0, 25).unwrap().total, 0);
    assert!(roster.browse(&"x".repeat(513), 0, 25).is_none());
    assert!(roster.browse("", 0, 101).is_none());
    assert!(roster.player(56).is_none());
    assert!(roster.ratings(42).is_none());
    assert!(roster.familiarity(42).is_none());
}

#[test]
fn contract_vectors_reject_invalid_members_and_unstable_fields() {
    let base = 0x20000;
    let person = base + 320;
    let mut memory = BTreeMap::new();
    let offset = base + 512;
    put_word(&mut memory, offset, 0);
    put_word(&mut memory, offset + 4, 0);
    let observe = |memory: &BTreeMap<u32, u8>| {
        observed_contracts(
            &mut |address, out| {
                for (i, byte) in out.iter_mut().enumerate() {
                    let Some(value) = memory.get(&(address + i as u32)) else {
                        return false;
                    };
                    *byte = *value;
                }
                true
            },
            base,
            person,
            CandidateKind::Player,
        )
    };
    assert!(matches!(
        observe(&memory),
        Some(ContractObservation::EmptyVector)
    ));
    put_word(&mut memory, offset, 0x66000);
    assert!(observe(&memory).is_none());
    put_word(&mut memory, offset + 4, 0x66014); // exceeds 4 slots
    assert!(observe(&memory).is_none());
    put_word(&mut memory, offset + 4, 0x66008);
    put_word(&mut memory, 0x66000, 0x67000);
    put_word(&mut memory, 0x66004, 0x67000);
    assert!(observe(&memory).is_none()); // duplicate pointer
    put_word(&mut memory, offset + 4, 0x66004);
    put_word(&mut memory, 0x67004, person + 4);
    put_word(&mut memory, 0x67008, 0);
    assert!(observe(&memory).is_none()); // wrong owner
    put_word(&mut memory, 0x67004, person);
    let Some(ContractObservation::Observed(rows)) = observe(&memory) else {
        panic!("valid slot")
    };
    assert!(rows[0].start_date().is_none());
    assert!(rows[0].expiry_date().is_none());
    assert!(rows[0].club().is_none());
    put(&mut memory, 0x67020, &[0, 0, 220, 7]);
    let mut reads = 0;
    let result = observed_contracts(
        &mut |address, out| {
            for (i, byte) in out.iter_mut().enumerate() {
                let Some(value) = memory.get(&(address + i as u32)) else {
                    return false;
                };
                *byte = *value;
            }
            if address == 0x67020 {
                reads += 1;
                if reads == 2 {
                    out[0] = 1;
                }
            }
            true
        },
        base,
        person,
        CandidateKind::Player,
    );
    assert!(result.is_none());
}

#[test]
fn club_index_excludes_conflicts_and_pages_linked_cohort() {
    let roster_players = [
        (1, Some((55, "Club A", ClubRelation::PlayerTeam))),
        (2, Some((99, "Club B", ClubRelation::PlayerTeam))),
        (3, Some((55, "Club A", ClubRelation::FirstContractTeam))),
        (4, Some((99, "Other", ClubRelation::FirstContractTeam))),
        (5, Some((99, "Club B", ClubRelation::PlayerTeam))),
        (6, None),
        (7, Some((77, "Club C", ClubRelation::PlayerTeam))),
    ]
    .into_iter()
    .map(|(uid, link)| CandidatePlayer {
        uid,
        name: format!("Player {uid}"),
        kind: CandidateKind::Player,
        club: link.map(|(uid, name, relation)| ClubLink {
            club: LinkedObject {
                uid,
                name: name.to_owned(),
            },
            relation,
        }),
        team: None,
        world: crate::FootballWorld::Men,
        season_stats: None,
        editor: None,
    })
    .collect::<Vec<_>>();
    let index = ClubIndex::build(&roster_players);
    assert_eq!(index.rows().len(), 2);
    assert_eq!(index.unknown_player_links(), 1);
    assert_eq!(index.conflicted_club_uids(), 1);
    assert_eq!(index.conflicted_player_links(), 3);
    assert!(index.club(99).is_none());
    let club = index.club(55).unwrap();
    assert_eq!(
        (
            club.observed_links(),
            club.direct_team_links(),
            club.first_contract_links()
        ),
        (2, 1, 1)
    );
    assert_eq!(
        index.browse("CLUB A", 0, 25).unwrap().rows[0].club().uid(),
        55
    );
    assert_eq!(
        index.browse("", usize::MAX, 1).unwrap().rows[0]
            .club()
            .uid(),
        77
    );
    assert!(index.browse("", 0, 101).is_none());
    assert!(index.browse(&"a".repeat(513), 0, 1).is_none());
    let roster = RosterObservation {
        mode: ObservationMode::Public,
        projection: None,
        players: roster_players.into(),
        clubs: index,
        diagnostics: GraphDiagnostics::default(),
        human_managers: Vec::new(),
        standalone_staff: Vec::new(),
        stadiums: Vec::new(),
        nations: Vec::new(),
        competitions: Vec::new(),
        teams: Vec::new(),
        attributes: Vec::new(),
        positions: Vec::new(),
        attempted_bytes: 0,
        matches: 7,
        rejected: 0,
        duplicate_records: 0,
        read_faults: 0,
        stop: ScanStop::SelectedMappingsExhausted,
    };
    let page = roster.club_players(55, usize::MAX, 1).unwrap();
    assert_eq!((page.total, page.offset, page.rows[0].uid()), (2, 1, 3));
    assert!(roster.club_players(99, 0, 25).is_none());
}

#[test]
fn staff_facet_is_dual_only_bounded_and_mode_gated() {
    let editor = EditorValues {
        ratings_fingerprint: None,
        ratings: [9; 49],
        positions: [10; 15],
        ability: None,
        hidden: None,
        personality: None,
        vitals: None,
        dynamic: None,
        active_injuries: Vec::new(),
        active_bans: Vec::new(),
        spoken_languages: Vec::new(),
        relations: Vec::new(),
        staff_data: None,
        staff_roles: None,
        birth_date: NaiveDate::from_ymd_opt(1980, 1, 1),
        primary_nation: Some(LinkedObject {
            uid: 123,
            name: "Nation".into(),
        }),
        contracts: ContractObservation::EmptyVector,
    };
    let mut roster = RosterObservation {
        mode: ObservationMode::Public,
        projection: None,
        players: (1..=55)
            .map(|uid| CandidatePlayer {
                uid,
                name: format!("Person {uid}"),
                kind: if uid % 2 == 0 {
                    CandidateKind::Player
                } else {
                    CandidateKind::PlayerStaff
                },
                club: None,
                team: None,
                world: crate::FootballWorld::Men,
                season_stats: None,
                editor: Some(Box::new(editor.clone())),
            })
            .collect(),
        clubs: ClubIndex::default(),
        diagnostics: GraphDiagnostics::default(),
        human_managers: Vec::new(),
        standalone_staff: Vec::new(),
        stadiums: Vec::new(),
        nations: Vec::new(),
        competitions: Vec::new(),
        teams: Vec::new(),
        attributes: Vec::new(),
        positions: Vec::new(),
        attempted_bytes: 0,
        matches: 55,
        rejected: 0,
        duplicate_records: 0,
        read_faults: 0,
        stop: ScanStop::SelectedMappingsExhausted,
    };
    assert!(roster.staff(2).is_none());
    assert!(roster.staff(100).is_none());
    let page = roster.browse_staff("PERSON", usize::MAX, 25).unwrap();
    assert_eq!((page.total, page.offset, page.rows.len()), (28, 25, 3));
    assert_eq!(page.rows[0].uid(), 51);
    assert_eq!(roster.browse_staff("3", 0, 25).unwrap().rows[0].uid(), 3);
    assert!(
        roster
            .browse_staff("2", 0, 25)
            .unwrap()
            .rows
            .iter()
            .all(|row| row.uid() % 2 == 1)
    );
    assert_eq!(roster.browse_staff("Person 20", 0, 25).unwrap().total, 0);
    assert!(roster.browse_staff("", 0, 0).is_none());
    assert!(roster.browse_staff("", 0, 101).is_none());
    assert!(roster.browse_staff(&"x".repeat(513), 0, 25).is_none());
    let public = roster.staff(1).unwrap();
    assert_eq!(public.name(), roster.player(1).unwrap().name());
    // Even an inconsistent internal projection cannot leak editor biography via the facet.
    assert!(public.birth_date().is_none());
    assert!(public.primary_nation().is_none());
    assert!(public.contracts().is_none());
    assert!(
        public
            .calendar_age(NaiveDate::from_ymd_opt(2013, 1, 1).unwrap())
            .is_none()
    );
    roster.mode = ObservationMode::EditorPreview;
    let staff = roster.staff(1).unwrap();
    assert_eq!(staff.birth_date(), editor.birth_date());
    assert_eq!(
        staff.calendar_age(NaiveDate::from_ymd_opt(2013, 1, 1).unwrap()),
        Some(33)
    );
    assert_eq!(staff.primary_nation().unwrap().uid(), 123);
    assert!(matches!(
        staff.contracts(),
        Some(ContractObservation::EmptyVector)
    ));
}

#[test]
fn bad_pointers_are_rejected() {
    for address in [0, 0xffff, 0x10001, u32::MAX] {
        assert!(pointer(address).is_none());
    }
}

#[test]
fn editor_preview_decodes_ca_pa_hidden_personality_and_vitals_with_public_isolation() {
    let profile = crate::profile().unwrap();
    let encode_ca_mode3 = |ca: i16, eff_addr: u32| -> u16 {
        let shift = eff_addr & 15;
        let step1 = (ca as u16).rotate_right(shift) ^ 47_114;
        let step2 = !step1.rotate_left(12);
        step2.rotate_right(shift)
    };
    let encode_pa_mode3 = |pa: i16, eff_addr: u32| -> u16 {
        let shift = eff_addr & 15;
        let step1 = (pa as u16).rotate_right(shift) ^ 20_102;
        let step2 = !step1.rotate_left(14);
        step2 ^ 51_768
    };
    let mut memory = BTreeMap::new();
    let base = 0x20000u32;
    let person = base + profile.native_kinds.player.person_offset;
    let marker = 0x50000u32;
    for (address, value) in [
        (person, marker),
        (person + 20, 777),
        (person + 24, 3),
        (person + 28, 777),
        (person + 92, 0x30000),
        (person + 96, 0x31000),
        (person + 112, 0x70000),
        (0x30000 + 40, 0x32000),
        (0x31000 + 40, 0x33000),
        (base + 228, 0x40000),
    ] {
        put_word(&mut memory, address, value);
    }
    put(&mut memory, 0x32000, &[1, 1, 0, 0, b'A', 0]);
    put(&mut memory, 0x33000, &[1, 1, 0, 0, b'B', 0]);
    put(&mut memory, 0x40000 + 32, &[0; 69]);
    put(&mut memory, 0x40000 + 88, &[45]); // dirtiness -> 9
    put(&mut memory, 0x40000 + 91, &[75]); // consistency -> 15
    put(&mut memory, 0x40000 + 94, &[85]); // important_matches -> 17
    put(&mut memory, 0x40000 + 95, &[30]); // injury_proneness -> 6
    put(&mut memory, 0x40000 + 96, &[65]); // versatility -> 13
    put(&mut memory, 0x70000 + 32, &[11, 16, 14, 15, 18, 12, 13, 5]);
    put(&mut memory, base + 330, &7200i16.to_le_bytes()); // home_rep
    put(&mut memory, base + 332, &7800i16.to_le_bytes()); // current_rep
    put(&mut memory, base + 334, &6900i16.to_le_bytes()); // world_rep
    put(
        &mut memory,
        base + 336,
        &encode_ca_mode3(162, base + 336).to_le_bytes(),
    );
    put(
        &mut memory,
        base + 338,
        &encode_pa_mode3(184, base + 338).to_le_bytes(),
    );
    put(&mut memory, base + 340, &74i16.to_le_bytes()); // weight_kg
    put(&mut memory, base + 342, &181i16.to_le_bytes()); // height_cm
    put(&mut memory, person + 328, &[42, 11, 14, 3]); // caps/goals

    let public = candidate(
        &mut |address, out| {
            assert!(
                address != base + 330 && address != person + 112 && address != person + 328,
                "Public mode must not read restricted ability/personality/vitals slots"
            );
            for (i, byte) in out.iter_mut().enumerate() {
                let Some(value) = memory.get(&(address + i as u32)) else {
                    return false;
                };
                *byte = *value;
            }
            true
        },
        person,
        marker,
        CandidateKind::Player,
        profile,
        ObservationMode::Public,
    )
    .unwrap();
    assert!(public.editor_values().is_none());

    let editor = candidate(
        &mut |address, out| {
            for (i, byte) in out.iter_mut().enumerate() {
                let Some(value) = memory.get(&(address + i as u32)) else {
                    return false;
                };
                *byte = *value;
            }
            true
        },
        person,
        marker,
        CandidateKind::Player,
        profile,
        ObservationMode::EditorPreview,
    )
    .unwrap();
    let values = editor.editor_values().unwrap();
    assert_eq!(
        values.ability(),
        Some(AbilitySummary {
            current_ability: 162,
            potential_ability: 184,
        })
    );
    assert_eq!(
        values.hidden(),
        Some(HiddenAttributes {
            consistency: 15,
            dirtiness: 9,
            important_matches: 17,
            injury_proneness: 6,
            versatility: 13,
        })
    );
    assert_eq!(
        values.personality(),
        Some(PersonalityAttributes {
            adaptability: 11,
            ambition: 16,
            loyalty: 14,
            pressure: 15,
            professionalism: 18,
            sportsmanship: 12,
            temperament: 13,
            controversy: 5,
        })
    );
    assert_eq!(
        values.vitals(),
        Some(PlayerVitals {
            height_cm: 181,
            weight_kg: 74,
            home_reputation: 7200,
            current_reputation: 7800,
            world_reputation: 6900,
            int_caps: 42,
            int_goals: 14,
            u21_caps: 11,
            u21_goals: 3,
            preferred_moves: 0,
        })
    );
}

#[test]
fn standalone_staff_and_stadium_decode_with_mode_isolation() {
    let profile = crate::profile().unwrap();
    let mut memory = BTreeMap::new();
    let base = 0x20000u32;
    let person = base + STAFF_PERSON_OFFSET;
    let staff_marker = 0x51000u32;
    for (address, value) in [
        (person, staff_marker),
        (person + 20, 5001),
        (person + 24, 9),
        (person + 28, 5001),
        (person + 92, 0x30000),
        (person + 96, 0x31000),
        (person + 112, 0x70000),
        (person + 156, 0x66000),
        (person + 160, 0x66004),
        (0x30000 + 40, 0x32000),
        (0x31000 + 40, 0x33000),
        (0x66000, 0x67000),
        (0x67000 + 4, person),
        (0x67000 + 8, 0x63000),
        (0x63000 + 32, 0x64000),
        (0x64000 + 20, 99),
        (0x64000 + 32, 0x65000),
    ] {
        put_word(&mut memory, address, value);
    }
    put(&mut memory, 0x32000, &[1, 1, 0, 0, b'S', 0]);
    put(&mut memory, 0x33000, &[1, 1, 0, 0, b'T', 0]);
    put(&mut memory, 0x65000, &[1, 1, 0, 0, b'C', 0]);
    put(&mut memory, person + 80, &[0, 0, 200, 7]); // 1992-01-01
    put(&mut memory, 0x70000 + 32, &[10, 11, 12, 13, 14, 15, 16, 17]);

    let stadium_addr = 0x80000u32;
    let stadium_marker = 0x52000u32;
    put_word(&mut memory, stadium_addr, stadium_marker);
    put_word(&mut memory, stadium_addr + 20, 888);
    put_word(&mut memory, stadium_addr + 28, 888);
    put_word(&mut memory, stadium_addr + 32, 0x81000);
    put(&mut memory, 0x81000, &[1, 2, 0, 0, b'A', 0, b'R', 0]);

    let read_mem = |memory: &BTreeMap<u32, u8>, addr: u32, out: &mut [u8]| {
        for (i, byte) in out.iter_mut().enumerate() {
            let Some(value) = memory.get(&(addr + i as u32)) else {
                return false;
            };
            *byte = *value;
        }
        true
    };

    let public_staff = standalone_staff(
        &mut |addr, out| {
            assert!(
                addr != person + 80 && addr != person + 112,
                "Public mode must not read restricted staff biography/personality"
            );
            read_mem(&memory, addr, out)
        },
        person,
        staff_marker,
        profile,
        ObservationMode::Public,
    )
    .unwrap();
    assert_eq!(public_staff.uid(), 5001);
    assert_eq!(public_staff.name(), "S T");
    assert_eq!(public_staff.club().unwrap().club().uid(), 99);
    assert!(public_staff.editor.is_none());

    let editor_staff = standalone_staff(
        &mut |addr, out| read_mem(&memory, addr, out),
        person,
        staff_marker,
        profile,
        ObservationMode::EditorPreview,
    )
    .unwrap();
    assert_eq!(
        editor_staff
            .editor
            .as_ref()
            .unwrap()
            .personality
            .unwrap()
            .professionalism,
        14
    );

    let stad = stadium(
        &mut |addr, out| read_mem(&memory, addr, out),
        stadium_addr,
        stadium_marker,
    )
    .unwrap();
    assert_eq!(stad.uid(), 888);
    assert_eq!(stad.name(), "AR");
}

#[test]
fn cross_class_duplicate_attribution_and_remaining_potential_semantics() {
    use std::collections::{BTreeMap, BTreeSet};

    // 1. Cross-class Player / PlayerStaff duplicate attribution.
    let mut records = BTreeMap::new();
    let mut duplicates = BTreeSet::new();
    let mut diag = GraphDiagnostics::default();
    let mut dup_total = 0usize;
    let make = |uid: u32, kind: CandidateKind| CandidatePlayer {
        uid,
        name: format!("P{uid}"),
        kind,
        club: None,
        team: None,
        world: crate::FootballWorld::Men,
        season_stats: None,
        editor: None,
    };
    insert_player_with_dedup(
        &mut records,
        &mut duplicates,
        &mut diag,
        &mut dup_total,
        make(10, CandidateKind::Player),
        (),
    );
    // Second record with same UID but PlayerStaff: 1 duplicate for Player, 1 for PlayerStaff.
    insert_player_with_dedup(
        &mut records,
        &mut duplicates,
        &mut diag,
        &mut dup_total,
        make(10, CandidateKind::PlayerStaff),
        (),
    );
    assert!(records.is_empty());
    assert_eq!(dup_total, 2);
    assert_eq!(diag.player.duplicates, 1);
    assert_eq!(diag.player_staff.duplicates, 1);
    // Third repeated collision as Player: +1 only to Player.
    insert_player_with_dedup(
        &mut records,
        &mut duplicates,
        &mut diag,
        &mut dup_total,
        make(10, CandidateKind::Player),
        (),
    );
    assert_eq!(dup_total, 3);
    assert_eq!(diag.player.duplicates, 2);
    assert_eq!(diag.player_staff.duplicates, 1);

    // 2. Remaining Potential semantics matching crates/domain/src/rca.rs.
    assert_eq!(
        AbilitySummary {
            current_ability: 140,
            potential_ability: 175
        }
        .remaining_potential(),
        Some(35)
    );
    assert_eq!(
        AbilitySummary {
            current_ability: 150,
            potential_ability: 150
        }
        .remaining_potential(),
        Some(0)
    );
    assert_eq!(
        AbilitySummary {
            current_ability: 160,
            potential_ability: 150
        }
        .remaining_potential(),
        Some(-10)
    );
    for invalid in [
        AbilitySummary {
            current_ability: 120,
            potential_ability: 0,
        },
        AbilitySummary {
            current_ability: 120,
            potential_ability: -9,
        },
        AbilitySummary {
            current_ability: 0,
            potential_ability: 150,
        },
        AbilitySummary {
            current_ability: 201,
            potential_ability: 200,
        },
        AbilitySummary {
            current_ability: 150,
            potential_ability: 201,
        },
    ] {
        assert_eq!(invalid.remaining_potential(), None);
    }
}

#[test]
fn unicode_search_and_pagination_match_reference_semantics() {
    let roster = RosterObservation {
        mode: ObservationMode::Public,
        projection: None,
        players: vec![
            CandidatePlayer {
                uid: 1,
                name: "Nguyễn Công Phượng".into(),
                kind: CandidateKind::Player,
                club: None,
                team: None,
                world: crate::FootballWorld::Men,
                season_stats: None,
                editor: None,
            },
            CandidatePlayer {
                uid: 2,
                name: "Łukasz Piszczek".into(),
                kind: CandidateKind::PlayerStaff,
                club: None,
                team: None,
                world: crate::FootballWorld::Men,
                season_stats: None,
                editor: None,
            },
        ]
        .into(),
        human_managers: Vec::new(),
        standalone_staff: vec![ObservedStaff {
            uid: 3,
            name: "Đặng Văn Lâm".into(),
            club: None,
            team: None,
            world: crate::FootballWorld::Men,
            board_role: crate::StaffBoardRole::FootballStaff,
            editor: None,
        }],
        stadiums: vec![
            ObservedStadium {
                uid: 10,
                name: "Allianz Arena München".into(),
                details: None,
            },
            ObservedStadium {
                uid: 20,
                name: "Estádio do Morumbi São Paulo".into(),
                details: None,
            },
        ],
        nations: vec![ObservedNation {
            uid: 100,
            name: "Việt Nam".into(),
            details: None,
        }],
        competitions: vec![ObservedCompetition {
            uid: 200,
            name: "Campeonato Brasileiro".into(),
            short_name: Some("Série A".into()),
            nation_uid: Some(100),
            details: None,
        }],
        teams: vec![
            ObservedTeam {
                uid: 300,
                club_uid: 55,
                team_type: Some(0),
                max_age: Some(100),
            },
            ObservedTeam {
                uid: 301,
                club_uid: 55,
                team_type: Some(12),
                max_age: Some(18),
            },
        ],
        clubs: ClubIndex::default(),
        diagnostics: GraphDiagnostics::default(),
        attributes: Vec::new(),
        positions: Vec::new(),
        attempted_bytes: 0,
        matches: 2,
        rejected: 0,
        duplicate_records: 0,
        read_faults: 0,
        stop: ScanStop::SelectedMappingsExhausted,
    };

    // Unicode case-folding search
    assert_eq!(roster.browse("nguyễn", 0, 25).unwrap().total, 1);
    assert_eq!(roster.browse("łukasz", 0, 25).unwrap().total, 1);
    assert_eq!(roster.browse_staff("đặng", 0, 25).unwrap().total, 1);
    assert_eq!(roster.browse_staff("łukasz", 0, 25).unwrap().total, 1);
    // Merged staff order by UID: 2 (Dual) then 3 (Standalone)
    let staff_all = roster.browse_staff("", 0, 25).unwrap();
    assert_eq!(
        staff_all.rows.iter().map(|s| s.uid()).collect::<Vec<_>>(),
        vec![2, 3]
    );
    assert_eq!(roster.browse_stadiums("münchen", 0, 25).unwrap().total, 1);
    assert_eq!(roster.browse_stadiums("ARENA", 0, 25).unwrap().total, 1);
    assert_eq!(roster.browse_nations("việt", 0, 25).unwrap().total, 1);
    assert_eq!(roster.browse_competitions("série", 0, 25).unwrap().total, 1);
    assert_eq!(roster.browse_teams("301", 0, 25).unwrap().total, 1);

    // Pagination bounds and rejections
    assert!(roster.browse("", 0, 0).is_none());
    assert!(roster.browse("", 0, 101).is_none());
    assert!(roster.browse(&"x".repeat(513), 0, 10).is_none());
    let clamped = roster.browse("", usize::MAX, 1).unwrap();
    assert_eq!(
        (clamped.total, clamped.offset, clamped.rows[0].uid()),
        (2, 1, 2)
    );

    // Differential Unicode equivalence: Kelvin sign (U+212A -> 'k') and mixed-script.
    let cases = [
        ("\u{212A}elvin FC", "k"),
        ("\u{212A}elvin FC", "kelvin"),
        ("İstanbul Başakşehir", "istanbul"),
        ("Nguyễn Công Phượng", "nguyễn"),
        ("São Paulo FC", "são"),
        ("Allianz Arena", "ARENA"),
        ("Plain ASCII", "xyz"),
    ];
    for (haystack, raw_query) in cases {
        let needle_lower = raw_query.trim().to_lowercase();
        let expected = haystack.to_lowercase().contains(&needle_lower);
        assert_eq!(
            contains_ci(haystack, &needle_lower, needle_lower.is_ascii()),
            expected,
            "contains_ci diverged for haystack={haystack:?} query={raw_query:?}"
        );
    }
}
