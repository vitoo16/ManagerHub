use super::*;
use std::collections::BTreeMap;

struct FakeEntityMem {
    bytes: BTreeMap<u32, u8>,
}

impl FakeEntityMem {
    fn new() -> Self {
        Self {
            bytes: BTreeMap::new(),
        }
    }
    fn put(&mut self, addr: u32, slice: &[u8]) {
        for (i, &b) in slice.iter().enumerate() {
            self.bytes.insert(addr + i as u32, b);
        }
    }
}

impl EntityMemoryPort for FakeEntityMem {
    fn verify_entity_live_state(
        &mut self,
        _anchor: ResolvedEntityAnchor,
    ) -> Result<(), EntityWriteError> {
        Ok(())
    }
    fn read_bytes(&mut self, address: u32, buf: &mut [u8]) -> bool {
        for (i, slot) in buf.iter_mut().enumerate() {
            let Some(&b) = self.bytes.get(&(address + i as u32)) else {
                return false;
            };
            *slot = b;
        }
        true
    }
    fn write_bytes(
        &mut self,
        _field: EntityField,
        address: u32,
        bytes: &[u8],
    ) -> Result<usize, EntityWriteError> {
        self.put(address, bytes);
        Ok(bytes.len())
    }
}

#[test]
fn club_finance_facilities_and_reputation_roundtrip_and_compensate() {
    let mut mem = FakeEntityMem::new();
    let club_ptr = 0x2000_0000u32;
    let fin_ptr = 0x2000_1000u32;
    let team_ptr = 0x2000_2000u32;
    mem.put(
        fin_ptr + 12,
        &encode_balance_mode3(9_798_117, fin_ptr + 12).to_le_bytes(),
    );
    mem.put(fin_ptr + 88, &750_000i32.to_le_bytes());
    mem.put(fin_ptr + 92, &750_000i32.to_le_bytes());
    mem.put(fin_ptr + 96, &[55u8]);
    mem.put(fin_ptr + 248, &104_513i32.to_le_bytes());
    mem.put(fin_ptr + 77, &[13u8]);
    mem.put(club_ptr + 626, &[15u8]);
    mem.put(club_ptr + 294, &[16u8]);
    mem.put(club_ptr + 295, &[15u8]);
    mem.put(club_ptr + 297, &[14u8]);
    mem.put(
        team_ptr + 340,
        &encode_team_rep_mode3(5_300, team_ptr + 340).to_le_bytes(),
    );

    let anchor = ResolvedEntityAnchor::Club(ClubAnchor {
        club_ptr,
        uid: 732,
        finance_ptr: Some(fin_ptr),
        first_team_ptr: Some(team_ptr),
    });
    let target = EntityTarget::Club(NonZeroU32::new(732).unwrap());
    let batch = EntityPatchBatch::confirm(
        1,
        target,
        vec![
            EntityFieldPatch::new(
                EntityField::Club(ClubField::BalanceGbp),
                9_798_117,
                100_000_000,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::RemainingTransferBudget),
                750_000,
                50_000_000,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::WeeklyWageBudget),
                104_513,
                500_000,
            )
            .unwrap(),
            EntityFieldPatch::new(EntityField::Club(ClubField::TrainingFacilities), 15, 20)
                .unwrap(),
            EntityFieldPatch::new(EntityField::Club(ClubField::YouthFacilities), 16, 20).unwrap(),
            EntityFieldPatch::new(EntityField::Club(ClubField::Reputation), 5_300, 8_500).unwrap(),
        ],
        true,
    )
    .unwrap();

    let before = mem.bytes.clone();
    let report = execute_entity_batch(&mut mem, anchor, &batch).unwrap();
    assert_eq!(report.fields_applied, 6);
    assert_eq!(
        read_entity_field(
            &mut mem,
            EntityField::Club(ClubField::BalanceGbp),
            fin_ptr + 12
        )
        .unwrap()
        .0,
        100_000_000
    );
    let undo = execute_entity_compensation(&mut mem, anchor, &report.receipt).unwrap();
    assert_eq!(undo.fields_applied, 6);
    assert_eq!(mem.bytes, before);
}

#[test]
fn staff_and_stadium_roundtrip_and_reject_stale_cas() {
    let mut mem = FakeEntityMem::new();
    let staff_base = 0x3000_0000u32;
    let person = staff_base + 100;
    let attr_ptr = 0x3000_1000u32;
    let pers_ptr = 0x3000_2000u32;
    let roles_ptr = 0x3000_300Au32; // 2-byte aligned packed FM2013 RolesAttributes
    mem.put(staff_base + 8, &attr_ptr.to_le_bytes());
    mem.put(staff_base + 82, &165i16.to_le_bytes());
    mem.put(staff_base + 84, &170i16.to_le_bytes());
    mem.put(attr_ptr + 66, &[55u8]); // Attacking = 11 (11*5)
    mem.put(attr_ptr + 44, &[15u8]); // WorkingWithYoungsters = 15 (direct)
    mem.put(person + 112, &pers_ptr.to_le_bytes());
    mem.put(pers_ptr + 32, &[12, 14, 15, 16, 17, 18, 19, 5]);
    mem.put(person + 316, &roles_ptr.to_le_bytes());
    mem.put(roles_ptr, &[10, 13, 18, 1, 1, 1, 1, 10, 1, 12]);

    let anchor = ResolvedEntityAnchor::Staff(StaffAnchor {
        person,
        staff_base,
        marker: 0x0200_0000,
        uid: 52,
    });
    let target = EntityTarget::Staff(NonZeroU32::new(52).unwrap());
    let batch = EntityPatchBatch::confirm(
        2,
        target,
        vec![
            EntityFieldPatch::new(EntityField::Staff(StaffField::CurrentAbility), 165, 190)
                .unwrap(),
            EntityFieldPatch::new(EntityField::Staff(StaffField::Attacking), 11, 20).unwrap(),
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::WorkingWithYoungsters),
                15,
                20,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::Personality(PersonalityField::Professionalism)),
                17,
                20,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::Role(StaffRoleField::HeadOfYouthDevelopment)),
                12,
                20,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();

    let before = mem.bytes.clone();
    let report = execute_entity_batch(&mut mem, anchor, &batch).unwrap();
    assert_eq!(report.fields_applied, 5);
    // Stale batch must fail without touching RAM
    assert!(matches!(
        execute_entity_batch(&mut mem, anchor, &batch),
        Err(EntityWriteError::StaleValue { .. })
    ));
    execute_entity_compensation(&mut mem, anchor, &report.receipt).unwrap();
    assert_eq!(mem.bytes, before);

    // Stadium capacity + pitch condition roundtrip
    let st_obj = 0x4000_0000u32;
    mem.put(
        st_obj + 140,
        &encode_stadium_cap_mode3(20_877, st_obj + 140).to_le_bytes(),
    );
    mem.put(
        st_obj + 144,
        &encode_stadium_cap_mode3(20_877, st_obj + 144).to_le_bytes(),
    );
    mem.put(
        st_obj + 156,
        &encode_stadium_cap_mode3(30_000, st_obj + 156).to_le_bytes(),
    );
    mem.put(st_obj + 224, &[180u8]);
    let st_anchor = ResolvedEntityAnchor::Stadium(StadiumAnchor {
        object: st_obj,
        marker: 0x0200_0004,
        uid: 732,
    });
    let st_batch = EntityPatchBatch::confirm(
        3,
        EntityTarget::Stadium(NonZeroU32::new(732).unwrap()),
        vec![
            EntityFieldPatch::new(EntityField::Stadium(StadiumField::Capacity), 20_877, 45_000)
                .unwrap(),
            EntityFieldPatch::new(EntityField::Stadium(StadiumField::PitchCondition), 180, 200)
                .unwrap(),
        ],
        true,
    )
    .unwrap();
    let st_before = mem.bytes.clone();
    let st_report = execute_entity_batch(&mut mem, st_anchor, &st_batch).unwrap();
    assert_eq!(st_report.fields_applied, 2);
    execute_entity_compensation(&mut mem, st_anchor, &st_report.receipt).unwrap();
    assert_eq!(mem.bytes, st_before);
}
