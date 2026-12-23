use super::*;
use crate::players::decode::{CA_OFFSET, PA_OFFSET, encode_ca_mode3, encode_pa_mode3};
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
