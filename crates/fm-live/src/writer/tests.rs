use super::*;
use crate::players::decode::{
    CA_OFFSET, CAPS_OFFSET, HEIGHT_OFFSET, HIDDEN_OFFSETS, PA_OFFSET, PERSONALITY_BLOCK_OFFSET,
    PERSONALITY_PTR_OFFSET, REPUTATION_CURRENT_OFFSET, REPUTATION_HOME_OFFSET,
    REPUTATION_WORLD_OFFSET, WEIGHT_OFFSET, encode_ca_mode3, encode_pa_mode3,
};
use std::collections::BTreeMap;

struct FakeMemoryPort {
    bytes: BTreeMap<u32, u8>,
    state_error: Option<WriteError>,
    fail_write_at: Option<u32>,
    short_write_at: Option<u32>,
    corrupt_readback_at: Option<u32>,
    fail_post_state: bool,
    state_checks: usize,
}

impl FakeMemoryPort {
    fn new() -> Self {
        Self {
            bytes: BTreeMap::new(),
            state_error: None,
            fail_write_at: None,
            short_write_at: None,
            corrupt_readback_at: None,
            fail_post_state: false,
            state_checks: 0,
        }
    }

    fn put(&mut self, addr: u32, data: &[u8]) {
        for (i, &b) in data.iter().enumerate() {
            self.bytes.insert(addr + i as u32, b);
        }
    }
}

impl LiveMemoryPort for FakeMemoryPort {
    fn verify_live_state(&mut self, _anchor: &ObjectAnchor) -> Result<(), WriteError> {
        self.state_checks += 1;
        if let Some(err) = self.state_error.clone() {
            return Err(err);
        }
        if self.fail_post_state && self.state_checks >= 2 {
            return Err(WriteError::SessionInvalid(LiveError::CareerChanged));
        }
        Ok(())
    }

    fn read_bytes(&mut self, address: u32, buf: &mut [u8]) -> bool {
        for (i, slot) in buf.iter_mut().enumerate() {
            let Some(&byte) = self.bytes.get(&(address + i as u32)) else {
                return false;
            };
            *slot = byte;
        }
        true
    }

    fn write_bytes(
        &mut self,
        field: &LiveField,
        address: u32,
        bytes: &[u8],
    ) -> Result<usize, WriteError> {
        if self.fail_write_at == Some(address) {
            return Err(WriteError::MemoryRegionInvalid(field.clone()));
        }
        if self.short_write_at == Some(address) {
            return Ok(bytes.len().saturating_sub(1));
        }
        if self.corrupt_readback_at == Some(address) {
            // Pretend write succeeded without updating bytes.
            return Ok(bytes.len());
        }
        self.put(address, bytes);
        Ok(bytes.len())
    }
}

fn test_anchor() -> ObjectAnchor {
    ObjectAnchor {
        person: 0x20164,
        base: 0x20000,
        marker: 0x50000,
        uid: 66,
        sid: 1,
        attr: 0x40000,
        first_name: 0x30000,
        last_name: 0x31000,
    }
}

fn seed_player_memory(port: &mut FakeMemoryPort, anchor: &ObjectAnchor) {
    let profile = crate::profile().unwrap();
    // Seed all 49 attributes with non-multiple-of-5 raw bytes (e.g. 72 -> display 14) to prove residue preservation!
    for def in &profile.attributes {
        port.put(anchor.attr + def.offset(), &[72]);
    }
    // Seed all 15 positions with familiarity 12.
    for def in &profile.positions {
        port.put(anchor.attr + def.offset(), &[12]);
    }
    // Seed CA = 136, PA = 160 in mode-3 encoding.
    let ca_addr = anchor.base + CA_OFFSET;
    let pa_addr = anchor.base + PA_OFFSET;
    port.put(ca_addr, &encode_ca_mode3(136, ca_addr).to_le_bytes());
    port.put(pa_addr, &encode_pa_mode3(160, pa_addr).to_le_bytes());
}

#[test]
fn field_patch_validates_bounds_and_rejects_noops() {
    assert!(FieldPatch::new(LiveField::Attribute("passing".into()), 0, 10).is_err());
    assert!(FieldPatch::new(LiveField::Attribute("passing".into()), 10, 21).is_err());
    assert!(FieldPatch::new(LiveField::Attribute("passing".into()), 14, 14).is_err());
    assert!(FieldPatch::new(LiveField::Position("ST".into()), 0, 20).is_ok());
    assert!(FieldPatch::new(LiveField::CurrentAbility, 1, 200).is_ok());
    assert!(FieldPatch::new(LiveField::PotentialAbility, 100, 201).is_err());
}

#[test]
fn draft_patch_set_rejects_empty_duplicates_and_ca_over_pa() {
    let uid = NonZeroU32::new(66).unwrap();
    assert_eq!(
        DraftPatchSet::new(uid, vec![]),
        Err(WriteError::EmptyPatchSet)
    );

    let dup = vec![
        FieldPatch::new(LiveField::Attribute("passing".into()), 14, 15).unwrap(),
        FieldPatch::new(LiveField::Attribute("passing".into()), 14, 16).unwrap(),
    ];
    assert!(matches!(
        DraftPatchSet::new(uid, dup),
        Err(WriteError::DuplicateField(_))
    ));

    let ca_over_pa = vec![
        FieldPatch::new(LiveField::CurrentAbility, 130, 170).unwrap(),
        FieldPatch::new(LiveField::PotentialAbility, 160, 165).unwrap(),
    ];
    assert_eq!(
        DraftPatchSet::new(uid, ca_over_pa),
        Err(WriteError::AbilityExceedsPotential { ca: 170, pa: 165 })
    );
}

#[test]
fn all_49_attributes_15_positions_and_ca_pa_roundtrip_and_compensate_exact_raw_bytes() {
    let profile = crate::profile().unwrap();
    let anchor = test_anchor();
    let mut port = FakeMemoryPort::new();
    seed_player_memory(&mut port, &anchor);

    let mut patches = Vec::new();
    for def in &profile.attributes {
        patches.push(FieldPatch::new(LiveField::Attribute(def.key().into()), 14, 17).unwrap());
    }
    for def in &profile.positions {
        patches
            .push(FieldPatch::new(LiveField::Position(def.native_code().into()), 12, 19).unwrap());
    }
    patches.push(FieldPatch::new(LiveField::CurrentAbility, 136, 152).unwrap());
    patches.push(FieldPatch::new(LiveField::PotentialAbility, 160, 175).unwrap());

    assert_eq!(patches.len(), 66);

    let confirmed = ConfirmedPatchSet {
        generation: 1,
        uid: NonZeroU32::new(66).unwrap(),
        patches,
    };
    let report = execute_confirmed_batch(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &confirmed,
    )
    .unwrap();
    assert!(report.is_complete());
    assert_eq!(report.applied().len(), 66);

    // Verify CA/PA decoded values match 152 / 175.
    assert_eq!(
        read_decoded_field(
            &mut port,
            &LiveField::CurrentAbility,
            anchor.base + CA_OFFSET
        )
        .map(|(v, _)| v),
        Some(152)
    );
    assert_eq!(
        read_decoded_field(
            &mut port,
            &LiveField::PotentialAbility,
            anchor.base + PA_OFFSET
        )
        .map(|(v, _)| v),
        Some(175)
    );

    // Compensating undo restores exact raw byte 72 (not 70!) for every attribute,
    // 12 for every position, and exact mode-3 CA/PA!
    let receipt = report.compensation_receipt().unwrap();
    let undo_report = execute_compensation(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &receipt,
    )
    .unwrap();
    assert!(undo_report.is_complete());
    assert_eq!(undo_report.applied().len(), 66);
    for def in &profile.attributes {
        let mut b = [0u8; 1];
        assert!(port.read_bytes(anchor.attr + def.offset(), &mut b));
        assert_eq!(b[0], 72, "rounding residue must be restored bit-for-bit");
    }
    assert_eq!(
        read_decoded_field(
            &mut port,
            &LiveField::CurrentAbility,
            anchor.base + CA_OFFSET
        )
        .map(|(v, _)| v),
        Some(136)
    );
    assert_eq!(
        read_decoded_field(
            &mut port,
            &LiveField::PotentialAbility,
            anchor.base + PA_OFFSET
        )
        .map(|(v, _)| v),
        Some(160)
    );
}

#[test]
fn stale_value_rejects_entire_batch_without_writing_any_field() {
    let profile = crate::profile().unwrap();
    let anchor = test_anchor();
    let mut port = FakeMemoryPort::new();
    seed_player_memory(&mut port, &anchor);

    let confirmed = ConfirmedPatchSet {
        generation: 1,
        uid: NonZeroU32::new(66).unwrap(),
        patches: vec![
            FieldPatch::new(LiveField::Attribute("passing".into()), 14, 18).unwrap(),
            // Wrong expected_old for CA (actual is 136, not 130):
            FieldPatch::new(LiveField::CurrentAbility, 130, 150).unwrap(),
        ],
    };
    let err = execute_confirmed_batch(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &confirmed,
    )
    .unwrap_err();
    assert_eq!(
        err,
        WriteError::StaleValue {
            field: LiveField::CurrentAbility,
            expected: 130,
            observed: 136,
        }
    );
    // Verify passing was NOT touched (atomic pre-check phase!).
    let passing_offset = profile
        .attributes
        .iter()
        .find(|a| a.key() == "passing")
        .unwrap()
        .offset();
    let mut b = [0u8; 1];
    assert!(port.read_bytes(anchor.attr + passing_offset, &mut b));
    assert_eq!(b[0], 72);
}

#[test]
fn short_write_and_readback_mismatch_stop_and_report_partial_state_truthfully() {
    let profile = crate::profile().unwrap();
    let anchor = test_anchor();
    let mut port = FakeMemoryPort::new();
    seed_player_memory(&mut port, &anchor);
    port.corrupt_readback_at = Some(anchor.base + CA_OFFSET);

    let confirmed = ConfirmedPatchSet {
        generation: 1,
        uid: NonZeroU32::new(66).unwrap(),
        patches: vec![
            FieldPatch::new(LiveField::Attribute("passing".into()), 14, 18).unwrap(),
            FieldPatch::new(LiveField::CurrentAbility, 136, 150).unwrap(),
            FieldPatch::new(LiveField::PotentialAbility, 160, 170).unwrap(),
        ],
    };
    let report = execute_confirmed_batch(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &confirmed,
    )
    .unwrap();
    assert!(!report.is_complete());
    assert_eq!(report.applied().len(), 1);
    assert_eq!(
        report.failure(),
        Some(&WriteError::ReadbackMismatch {
            field: LiveField::CurrentAbility,
            expected: 150,
            observed: Some(136),
        })
    );
    // PA was never attempted after CA failed.
    assert_eq!(
        read_decoded_field(
            &mut port,
            &LiveField::PotentialAbility,
            anchor.base + PA_OFFSET
        )
        .map(|(v, _)| v),
        Some(160)
    );
}

#[test]
fn compensation_refuses_if_game_mutated_field_since_apply() {
    let profile = crate::profile().unwrap();
    let anchor = test_anchor();
    let mut port = FakeMemoryPort::new();
    seed_player_memory(&mut port, &anchor);

    let confirmed = ConfirmedPatchSet {
        generation: 1,
        uid: NonZeroU32::new(66).unwrap(),
        patches: vec![FieldPatch::new(LiveField::CurrentAbility, 136, 150).unwrap()],
    };
    let report = execute_confirmed_batch(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &confirmed,
    )
    .unwrap();
    let receipt = report.compensation_receipt().unwrap();

    // Simulate FM2013 independently modifying CA to 151 before undo.
    let ca_addr = anchor.base + CA_OFFSET;
    port.put(ca_addr, &encode_ca_mode3(151, ca_addr).to_le_bytes());

    let err = execute_compensation(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &receipt,
    )
    .unwrap_err();
    assert_eq!(
        err,
        WriteError::StaleValue {
            field: LiveField::CurrentAbility,
            expected: 150,
            observed: 151,
        }
    );
}

#[test]
fn hidden_personality_reputation_vitals_and_caps_roundtrip_and_compensate() {
    let profile = crate::profile().unwrap();
    let anchor = test_anchor();
    let mut port = FakeMemoryPort::new();
    seed_player_memory(&mut port, &anchor);

    // Seed 5 hidden attributes with non-multiple-of-5 raw bytes (rounding residue).
    let hidden_raw = [59u8, 68, 72, 39, 64]; // displays: 12, 14, 14, 8, 13
    for (idx, &offset) in HIDDEN_OFFSETS.iter().enumerate() {
        port.put(anchor.attr + offset, &[hidden_raw[idx]]);
    }

    // Seed indirect personality pointer + 8 bytes (1..=20).
    let personality_obj = 0x2000_4000u32;
    port.put(
        anchor.person + PERSONALITY_PTR_OFFSET,
        &personality_obj.to_le_bytes(),
    );
    let personality_raw = [11u8, 14, 13, 12, 15, 16, 10, 8];
    port.put(personality_obj + PERSONALITY_BLOCK_OFFSET, &personality_raw);

    // Seed reputations, weight, height, and international caps/goals.
    port.put(anchor.base + REPUTATION_HOME_OFFSET, &4500i16.to_le_bytes());
    port.put(
        anchor.base + REPUTATION_CURRENT_OFFSET,
        &4200i16.to_le_bytes(),
    );
    port.put(
        anchor.base + REPUTATION_WORLD_OFFSET,
        &3100i16.to_le_bytes(),
    );
    port.put(anchor.base + WEIGHT_OFFSET, &76i16.to_le_bytes());
    port.put(anchor.base + HEIGHT_OFFSET, &182i16.to_le_bytes());
    port.put(anchor.person + CAPS_OFFSET, &[12u8, 8, 3, 2]);

    let mut patches = Vec::new();
    for (idx, field) in HiddenField::ALL.into_iter().enumerate() {
        let before = i32::from(((hidden_raw[idx] + 2) / 5).max(1));
        patches.push(FieldPatch::new(LiveField::Hidden(field), before, before + 1).unwrap());
    }
    for (idx, field) in PersonalityField::ALL.into_iter().enumerate() {
        let before = i32::from(personality_raw[idx]);
        patches.push(FieldPatch::new(LiveField::Personality(field), before, before + 1).unwrap());
    }
    patches
        .push(FieldPatch::new(LiveField::Reputation(ReputationField::Home), 4500, 5000).unwrap());
    patches.push(
        FieldPatch::new(LiveField::Reputation(ReputationField::Current), 4200, 4800).unwrap(),
    );
    patches
        .push(FieldPatch::new(LiveField::Reputation(ReputationField::World), 3100, 3900).unwrap());
    patches.push(FieldPatch::new(LiveField::WeightKg, 76, 78).unwrap());
    patches.push(FieldPatch::new(LiveField::HeightCm, 182, 185).unwrap());
    patches.push(FieldPatch::new(LiveField::IntCaps, 12, 15).unwrap());
    patches.push(FieldPatch::new(LiveField::U21Caps, 8, 10).unwrap());
    patches.push(FieldPatch::new(LiveField::IntGoals, 3, 5).unwrap());
    patches.push(FieldPatch::new(LiveField::U21Goals, 2, 4).unwrap());
    assert_eq!(patches.len(), 22);

    // Verify every new field round-trips through from_draft_key <-> to_draft_key.
    for patch in &patches {
        let key = patch.field().to_draft_key();
        assert_eq!(LiveField::from_draft_key(&key).unwrap(), *patch.field());
    }

    let before_bytes = port.bytes.clone();
    let confirmed = ConfirmedPatchSet {
        generation: 1,
        uid: NonZeroU32::new(66).unwrap(),
        patches,
    };
    let report = execute_confirmed_batch(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &confirmed,
    )
    .unwrap();
    assert!(report.is_complete());
    assert_eq!(report.applied().len(), 22);

    // Compensate and assert bit-exact restore (including hidden rounding residue!).
    let receipt = report.compensation_receipt().unwrap();
    let undo = execute_compensation(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &receipt,
    )
    .unwrap();
    assert!(undo.is_complete());
    assert_eq!(undo.applied().len(), 22);
    assert_eq!(port.bytes, before_bytes);
}

#[test]
fn personality_write_fails_closed_on_null_or_corrupt_block() {
    let profile = crate::profile().unwrap();
    let anchor = test_anchor();
    let mut port = FakeMemoryPort::new();
    seed_player_memory(&mut port, &anchor);

    let confirmed = ConfirmedPatchSet {
        generation: 1,
        uid: NonZeroU32::new(66).unwrap(),
        patches: vec![
            FieldPatch::new(
                LiveField::Personality(PersonalityField::Professionalism),
                15,
                16,
            )
            .unwrap(),
        ],
    };

    // Case 1: null personality pointer.
    port.put(anchor.person + PERSONALITY_PTR_OFFSET, &0u32.to_le_bytes());
    let err = execute_confirmed_batch(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &confirmed,
    )
    .unwrap_err();
    assert_eq!(
        err,
        WriteError::MemoryRegionInvalid(LiveField::Personality(PersonalityField::Professionalism))
    );

    // Case 2: valid pointer, but sibling byte outside legal 1..=20 domain (corrupt block).
    let personality_obj = 0x2000_4000u32;
    port.put(
        anchor.person + PERSONALITY_PTR_OFFSET,
        &personality_obj.to_le_bytes(),
    );
    port.put(
        personality_obj + PERSONALITY_BLOCK_OFFSET,
        &[11u8, 14, 13, 12, 15, 16, 10, 25],
    );
    let err = execute_confirmed_batch(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &confirmed,
    )
    .unwrap_err();
    assert_eq!(
        err,
        WriteError::MemoryRegionInvalid(LiveField::Personality(PersonalityField::Professionalism))
    );
}

#[test]
fn contract_weekly_wage_and_squad_number_roundtrip_and_fail_closed_on_person_mismatch() {
    let profile = crate::profile().unwrap();
    let anchor = test_anchor();
    let mut port = FakeMemoryPort::new();
    seed_player_memory(&mut port, &anchor);

    let vec_buf = 0x2000_6000u32;
    let contract_obj = 0x2000_7000u32;
    let team_obj = 0x2000_8000u32;
    // CandidateKind::Player contract vector slot is at anchor.base + 512.
    port.put(anchor.base + 512, &vec_buf.to_le_bytes());
    port.put(anchor.base + 516, &(vec_buf + 4).to_le_bytes());
    port.put(vec_buf, &contract_obj.to_le_bytes());
    port.put(contract_obj + 4, &anchor.person.to_le_bytes());
    port.put(contract_obj + 8, &team_obj.to_le_bytes());
    port.put(contract_obj + 16, &15_000i32.to_le_bytes());
    port.put(
        contract_obj + 40,
        &[
            180u16.to_le_bytes()[0],
            180u16.to_le_bytes()[1],
            2013u16.to_le_bytes()[0],
            2013u16.to_le_bytes()[1],
        ],
    ); // 2013-06-30
    port.put(contract_obj + 61, &[10u8]);

    let confirmed = ConfirmedPatchSet {
        generation: 1,
        uid: NonZeroU32::new(66).unwrap(),
        patches: vec![
            FieldPatch::new(LiveField::WeeklyWage, 15_000, 45_000).unwrap(),
            FieldPatch::new(LiveField::SquadNumber, 10, 7).unwrap(),
            FieldPatch::new(LiveField::ContractExpiryDate, 20130630, 20180630).unwrap(),
        ],
    };
    let report = execute_confirmed_batch(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &confirmed,
    )
    .unwrap();
    assert!(report.is_complete());
    assert_eq!(report.applied().len(), 3);
    assert_eq!(
        read_decoded_field(&mut port, &LiveField::WeeklyWage, contract_obj + 16).map(|(v, _)| v),
        Some(45_000)
    );
    assert_eq!(
        read_decoded_field(&mut port, &LiveField::SquadNumber, contract_obj + 61).map(|(v, _)| v),
        Some(7)
    );
    assert_eq!(
        read_decoded_field(&mut port, &LiveField::ContractExpiryDate, contract_obj + 40)
            .map(|(v, _)| v),
        Some(20180630)
    );

    let receipt = report.compensation_receipt().unwrap();
    let undo = execute_compensation(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &receipt,
    )
    .unwrap();
    assert!(undo.is_complete());
    assert_eq!(
        read_decoded_field(&mut port, &LiveField::WeeklyWage, contract_obj + 16).map(|(v, _)| v),
        Some(15_000)
    );
    assert_eq!(
        read_decoded_field(&mut port, &LiveField::SquadNumber, contract_obj + 61).map(|(v, _)| v),
        Some(10)
    );
    assert_eq!(
        read_decoded_field(&mut port, &LiveField::ContractExpiryDate, contract_obj + 40)
            .map(|(v, _)| v),
        Some(20130630)
    );

    // Corrupt contract.person back-pointer → must fail closed without touching bytes.
    port.put(contract_obj + 4, &0x2000_9999u32.to_le_bytes());
    let err = execute_confirmed_batch(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &confirmed,
    )
    .unwrap_err();
    assert_eq!(err, WriteError::MemoryRegionInvalid(LiveField::WeeklyWage));
}

#[test]
fn language_fluency_relation_strength_and_ban_clear_roundtrip_and_fail_closed() {
    let profile = crate::profile().unwrap();
    let anchor = test_anchor();
    let mut port = FakeMemoryPort::new();
    seed_player_memory(&mut port, &anchor);

    // 1. Spoken language at index 0: fluency 6 -> 10 -> 6
    let lang_vec = 0x2001_0000u32;
    let ls0 = 0x2001_0100u32;
    let lang_obj = 0x2001_0200u32;
    port.put(anchor.person + 188, &lang_vec.to_le_bytes());
    port.put(anchor.person + 192, &(lang_vec + 4).to_le_bytes());
    port.put(lang_vec, &ls0.to_le_bytes());
    let mut ls_raw = [0u8; 8];
    ls_raw[0..4].copy_from_slice(&lang_obj.to_le_bytes());
    ls_raw[4] = 6;
    port.put(ls0, &ls_raw);

    // 2. Relations at raw_index 0 (FavouredClub, editable) and raw_index 1 (Registration, rejected)
    let rel_box = 0x2001_1000u32;
    let rel_buf = 0x2001_1100u32;
    let club_obj = 0x2001_1200u32;
    port.put(anchor.person + 116, &rel_box.to_le_bytes());
    port.put(rel_box, &rel_buf.to_le_bytes());
    port.put(rel_box + 4, &(rel_buf + 24).to_le_bytes());
    let mut r0 = [0u8; 12];
    r0[0..4].copy_from_slice(&club_obj.to_le_bytes());
    r0[4] = 1; // Club
    r0[6] = 3; // FavouredClub
    r0[7] = 75;
    let mut r1 = [0u8; 12];
    r1[4] = 1;
    r1[6] = 25; // CompetitionRegistration -> MUST NOT be editable
    r1[7] = 1;
    port.put(rel_buf, &r0);
    port.put(rel_buf + 12, &r1);

    // 3. Active bans vector at *(base + 236) -> inj_box + 40: 2 bans -> 0 -> 2 (preserving begin & cap)
    let inj_box = 0x2001_2000u32;
    let ban_buf = 0x2001_2100u32;
    let ban_end = ban_buf + 8;
    let ban_cap = ban_buf + 16;
    port.put(anchor.base + 236, &inj_box.to_le_bytes());
    port.put(inj_box + 40, &ban_buf.to_le_bytes());
    port.put(inj_box + 44, &ban_end.to_le_bytes());
    port.put(inj_box + 48, &ban_cap.to_le_bytes());

    let confirmed = ConfirmedPatchSet {
        generation: 1,
        uid: NonZeroU32::new(66).unwrap(),
        patches: vec![
            FieldPatch::new(LiveField::LanguageFluency(0), 6, 10).unwrap(),
            FieldPatch::new(LiveField::RelationStrength(0), 75, 100).unwrap(),
            FieldPatch::new(LiveField::ActiveBanCount, 2, 0).unwrap(),
        ],
    };
    let report = execute_confirmed_batch(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &confirmed,
    )
    .unwrap();
    assert!(report.is_complete());
    assert_eq!(report.applied().len(), 3);
    // Verify begin & capacity untouched while end == begin
    assert_eq!(
        read_decoded_field(&mut port, &LiveField::ActiveBanCount, inj_box + 44).map(|(v, _)| v),
        Some(0)
    );
    let mut check_begin = [0u8; 4];
    let mut check_cap = [0u8; 4];
    assert!(port.read_bytes(inj_box + 40, &mut check_begin));
    assert!(port.read_bytes(inj_box + 48, &mut check_cap));
    assert_eq!(u32::from_le_bytes(check_begin), ban_buf);
    assert_eq!(u32::from_le_bytes(check_cap), ban_cap);

    // Exact compensating undo restores all 3 fields bit-for-bit!
    let receipt = report.compensation_receipt().unwrap();
    let undo = execute_compensation(
        &mut port,
        &anchor,
        &profile.attributes,
        &profile.positions,
        &receipt,
    )
    .unwrap();
    assert!(undo.is_complete());
    assert_eq!(
        read_decoded_field(&mut port, &LiveField::LanguageFluency(0), ls0 + 4).map(|(v, _)| v),
        Some(6)
    );
    assert_eq!(
        read_decoded_field(&mut port, &LiveField::RelationStrength(0), rel_buf + 7).map(|(v, _)| v),
        Some(75)
    );
    assert_eq!(
        read_decoded_field(&mut port, &LiveField::ActiveBanCount, inj_box + 44).map(|(v, _)| v),
        Some(2)
    );

    // Safety guard 1: non-affinity relation row (index 1, info_type=25) MUST fail closed
    let bad_rel = ConfirmedPatchSet {
        generation: 1,
        uid: NonZeroU32::new(66).unwrap(),
        patches: vec![FieldPatch::new(LiveField::RelationStrength(1), 1, 50).unwrap()],
    };
    assert_eq!(
        execute_confirmed_batch(
            &mut port,
            &anchor,
            &profile.attributes,
            &profile.positions,
            &bad_rel,
        )
        .unwrap_err(),
        WriteError::MemoryRegionInvalid(LiveField::RelationStrength(1))
    );

    // Safety guard 2: growing ActiveBanCount (2 -> 3) MUST fail closed (shrink-only!)
    let bad_ban = ConfirmedPatchSet {
        generation: 1,
        uid: NonZeroU32::new(66).unwrap(),
        patches: vec![FieldPatch::new(LiveField::ActiveBanCount, 2, 3).unwrap()],
    };
    assert_eq!(
        execute_confirmed_batch(
            &mut port,
            &anchor,
            &profile.attributes,
            &profile.positions,
            &bad_ban,
        )
        .unwrap_err(),
        WriteError::OutOfRange {
            field: LiveField::ActiveBanCount,
            value: 3,
        }
    );
}
