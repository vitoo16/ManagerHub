//! Address resolution and raw byte codecs for Club, Staff, Stadium, Nation, and Competition live writes.
use super::*;

#[cfg(any(windows, test))]
fn read_u32(port: &mut impl EntityMemoryPort, addr: u32) -> Option<u32> {
    let mut b = [0u8; 4];
    port.read_bytes(addr, &mut b).then(|| u32::from_le_bytes(b))
}

#[cfg(any(windows, test))]
pub(super) fn resolve_entity_field_address(
    port: &mut impl EntityMemoryPort,
    anchor: ResolvedEntityAnchor,
    field: EntityField,
) -> Result<u32, EntityWriteError> {
    let inv = || EntityWriteError::MemoryRegionInvalid(field);
    match (anchor, field) {
        (ResolvedEntityAnchor::Club(c), EntityField::Club(cf)) => match cf {
            ClubField::BalanceGbp => c
                .finance_ptr
                .and_then(|f| f.checked_add(12))
                .ok_or_else(inv),
            ClubField::RemainingTransferBudget => c
                .finance_ptr
                .and_then(|f| f.checked_add(88))
                .ok_or_else(inv),
            ClubField::SeasonTransferBudget => c
                .finance_ptr
                .and_then(|f| f.checked_add(92))
                .ok_or_else(inv),
            ClubField::TransferRevenuePct => c
                .finance_ptr
                .and_then(|f| f.checked_add(96))
                .ok_or_else(inv),
            ClubField::WeeklyWageBudget => c
                .finance_ptr
                .and_then(|f| f.checked_add(248))
                .ok_or_else(inv),
            ClubField::MaxWageGbp => c
                .finance_ptr
                .and_then(|f| f.checked_add(252))
                .ok_or_else(inv),
            ClubField::SugarDaddy => c
                .finance_ptr
                .and_then(|f| f.checked_add(74))
                .ok_or_else(inv),
            ClubField::TransferEmbargoEndDate => c
                .finance_ptr
                .and_then(|f| f.checked_add(60))
                .ok_or_else(inv),
            ClubField::DebtAmount(idx) => crate::club_meta::resolve_club_debt_amount_at(
                &mut |a, b| port.read_bytes(a, b),
                c.club_ptr,
                idx,
            )
            .ok_or_else(inv),
            ClubField::CorporateFacilities => c
                .finance_ptr
                .and_then(|f| f.checked_add(77))
                .ok_or_else(inv),
            ClubField::TrainingFacilities => c.club_ptr.checked_add(626).ok_or_else(inv),
            ClubField::YouthFacilities => c.club_ptr.checked_add(294).ok_or_else(inv),
            ClubField::YouthRecruitment => c.club_ptr.checked_add(295).ok_or_else(inv),
            ClubField::JuniorCoaching => c.club_ptr.checked_add(297).ok_or_else(inv),
            ClubField::Reputation => c
                .first_team_ptr
                .and_then(|t| t.checked_add(340))
                .ok_or_else(inv),
            ClubField::Status => c.club_ptr.checked_add(622).ok_or_else(inv),
            ClubField::ChairmanStatus => c.club_ptr.checked_add(620).ok_or_else(inv),
            ClubField::Morale => c.club_ptr.checked_add(623).ok_or_else(inv),
            ClubField::AverageAttendance => c.club_ptr.checked_add(228).ok_or_else(inv),
            ClubField::MinAttendance => c.club_ptr.checked_add(232).ok_or_else(inv),
            ClubField::MaxAttendance => c.club_ptr.checked_add(236).ok_or_else(inv),
        },
        (ResolvedEntityAnchor::Staff(s), EntityField::Staff(sf)) => match sf {
            StaffField::HomeReputation => s.staff_base.checked_add(76).ok_or_else(inv),
            StaffField::CurrentReputation => s.staff_base.checked_add(78).ok_or_else(inv),
            StaffField::WorldReputation => s.staff_base.checked_add(80).ok_or_else(inv),
            StaffField::CurrentAbility => s.staff_base.checked_add(82).ok_or_else(inv),
            StaffField::PotentialAbility => s.staff_base.checked_add(84).ok_or_else(inv),
            StaffField::ContractWeeklyWage | StaffField::ContractExpiryDate => {
                let slot = s.person.checked_add(156).ok_or_else(inv)?;
                let begin = read_u32(port, slot).and_then(pointer).ok_or_else(inv)?;
                let end = read_u32(port, slot.checked_add(4).ok_or_else(inv)?).ok_or_else(inv)?;
                let bytes = end.checked_sub(begin).ok_or_else(inv)?;
                if bytes == 0 || bytes % 4 != 0 || bytes / 4 > 8 {
                    return Err(inv());
                }
                let contract = read_u32(port, begin).and_then(pointer).ok_or_else(inv)?;
                let c_person =
                    read_u32(port, contract.checked_add(4).ok_or_else(inv)?).ok_or_else(inv)?;
                let c_team = read_u32(port, contract.checked_add(8).ok_or_else(inv)?)
                    .and_then(pointer)
                    .ok_or_else(inv)?;
                if c_person != s.person || c_team == 0 {
                    return Err(inv());
                }
                // Double-read stability check
                if read_u32(port, slot) != Some(begin)
                    || read_u32(port, begin) != Some(contract)
                    || read_u32(port, contract.checked_add(4).ok_or_else(inv)?) != Some(s.person)
                {
                    return Err(inv());
                }
                let off = if sf == StaffField::ContractWeeklyWage {
                    16
                } else {
                    40
                };
                contract.checked_add(off).ok_or_else(inv)
            }
            StaffField::Personality(pf) => {
                let slot = s
                    .person
                    .checked_add(PERSONALITY_PTR_OFFSET)
                    .ok_or_else(inv)?;
                let ptr = read_u32(port, slot).and_then(pointer).ok_or_else(inv)?;
                let start = ptr.checked_add(PERSONALITY_BLOCK_OFFSET).ok_or_else(inv)?;
                let mut b1 = [0u8; 8];
                let mut b2 = [0u8; 8];
                if !port.read_bytes(start, &mut b1)
                    || !port.read_bytes(start, &mut b2)
                    || b1 != b2
                    || read_u32(port, slot) != Some(ptr)
                    || !b1.iter().all(|&v| (1..=20).contains(&v))
                {
                    return Err(inv());
                }
                start.checked_add(pf.block_index()).ok_or_else(inv)
            }
            StaffField::Role(rf) => {
                let slot = s.person.checked_add(316).ok_or_else(inv)?;
                let raw_ptr = read_u32(port, slot).ok_or_else(inv)?;
                if !(0x10000..=0xffff_f000).contains(&raw_ptr) {
                    return Err(inv());
                }
                let mut r1 = [0u8; 10];
                let mut r2 = [0u8; 10];
                if !port.read_bytes(raw_ptr, &mut r1)
                    || !port.read_bytes(raw_ptr, &mut r2)
                    || r1 != r2
                    || read_u32(port, slot) != Some(raw_ptr)
                    || !r1.iter().all(|&v| v <= 20)
                {
                    return Err(inv());
                }
                raw_ptr.checked_add(rf.block_index()).ok_or_else(inv)
            }
            StaffField::LanguageFluency(idx) => super::super::codec::resolve_language_fluency_at(
                &mut |a, b| port.read_bytes(a, b),
                s.person,
                idx,
            )
            .ok_or_else(inv),
            StaffField::RelationStrength(idx) => super::super::codec::resolve_relation_strength_at(
                &mut |a, b| port.read_bytes(a, b),
                s.person,
                idx,
            )
            .ok_or_else(inv),
            other => {
                let slot = s.staff_base.checked_add(8).ok_or_else(inv)?;
                let attr_ptr = read_u32(port, slot).and_then(pointer).ok_or_else(inv)?;
                let off: u32 = match other {
                    StaffField::Adaptability => 34,
                    StaffField::LevelOfDiscipline => 36,
                    StaffField::WorkingWithYoungsters => 44,
                    StaffField::Determination => 45,
                    StaffField::PlayerCoaching => 58,
                    StaffField::Goalkeepers => 59,
                    StaffField::JudgingPlayerAbility => 60,
                    StaffField::JudgingPlayerPotential => 61,
                    StaffField::ManManagement => 62,
                    StaffField::Motivating => 63,
                    StaffField::Physiotherapy => 64,
                    StaffField::TacticalKnowledge => 65,
                    StaffField::Attacking => 66,
                    StaffField::Defending => 67,
                    StaffField::Fitness => 68,
                    StaffField::Mental => 69,
                    StaffField::Technical => 70,
                    StaffField::Tactical => 71,
                    _ => return Err(inv()),
                };
                if read_u32(port, slot) != Some(attr_ptr) {
                    return Err(inv());
                }
                attr_ptr.checked_add(off).ok_or_else(inv)
            }
        },
        (ResolvedEntityAnchor::Stadium(st), EntityField::Stadium(stf)) => {
            let off: u32 = match stf {
                StadiumField::Capacity => 140,
                StadiumField::SeatingCapacity => 144,
                StadiumField::ExpansionCapacity => 156,
                StadiumField::PitchCondition => 224,
                StadiumField::Decay => 176,
                StadiumField::Extras => 222,
            };
            st.object.checked_add(off).ok_or_else(inv)
        }
        (ResolvedEntityAnchor::Nation(n), EntityField::Nation(nf)) => {
            let off: u32 = match nf {
                NationField::YouthRating => 1350,
                NationField::Development => 1364,
                NationField::GameImportance => 1366,
                NationField::LeagueImportance => 1367,
                NationField::Economy => 1368,
                NationField::FaFinancialPower => 1369,
                NationField::YearsToGainNationality => 1370,
                NationField::FaPatience => 1382,
                NationField::FifaPosition => 576,
                NationField::FifaScore => 578,
            };
            n.object.checked_add(off).ok_or_else(inv)
        }
        (ResolvedEntityAnchor::Competition(c), EntityField::Competition(cf)) => {
            let off: u32 = match cf {
                CompetitionField::Reputation => 60,
                CompetitionField::PreviousReputation => 62,
            };
            c.object.checked_add(off).ok_or_else(inv)
        }
        _ => Err(EntityWriteError::TargetFieldMismatch(field)),
    }
}

#[cfg(any(windows, test))]
pub(super) fn read_entity_field(
    port: &mut impl EntityMemoryPort,
    field: EntityField,
    addr: u32,
) -> Option<(i32, RawFieldBytes)> {
    match field {
        EntityField::Club(ClubField::BalanceGbp) => {
            let mut b = [0u8; 4];
            port.read_bytes(addr, &mut b).then(|| {
                (
                    decode_balance_mode3(u32::from_le_bytes(b), addr),
                    RawFieldBytes::U32(b),
                )
            })
        }
        EntityField::Club(
            ClubField::RemainingTransferBudget
            | ClubField::SeasonTransferBudget
            | ClubField::WeeklyWageBudget
            | ClubField::MaxWageGbp
            | ClubField::DebtAmount(_)
            | ClubField::AverageAttendance
            | ClubField::MinAttendance
            | ClubField::MaxAttendance,
        )
        | EntityField::Staff(StaffField::ContractWeeklyWage) => {
            let mut b = [0u8; 4];
            port.read_bytes(addr, &mut b)
                .then(|| (i32::from_le_bytes(b), RawFieldBytes::U32(b)))
        }
        EntityField::Club(ClubField::TransferEmbargoEndDate)
        | EntityField::Staff(StaffField::ContractExpiryDate) => {
            let mut b = [0u8; 4];
            if !port.read_bytes(addr, &mut b) {
                return None;
            }
            decode_si_date_yyyymmdd(b).map(|v| (v, RawFieldBytes::U32(b)))
        }
        EntityField::Club(ClubField::TransferRevenuePct) => {
            let mut b = [0u8; 1];
            port.read_bytes(addr, &mut b)
                .then(|| (i32::from(b[0] as i8), RawFieldBytes::U8(b[0])))
        }
        EntityField::Club(
            ClubField::TrainingFacilities
            | ClubField::YouthFacilities
            | ClubField::YouthRecruitment
            | ClubField::JuniorCoaching
            | ClubField::CorporateFacilities
            | ClubField::SugarDaddy
            | ClubField::Status
            | ClubField::Morale,
        )
        | EntityField::Stadium(
            StadiumField::PitchCondition | StadiumField::Decay | StadiumField::Extras,
        ) => {
            let mut b = [0u8; 1];
            port.read_bytes(addr, &mut b)
                .then(|| (i32::from(b[0]), RawFieldBytes::U8(b[0])))
        }
        EntityField::Club(ClubField::ChairmanStatus) => {
            let mut b = [0u8; 2];
            port.read_bytes(addr, &mut b)
                .then(|| (i32::from(u16::from_le_bytes(b)), RawFieldBytes::U16(b)))
        }
        EntityField::Club(ClubField::Reputation) => {
            let mut b = [0u8; 2];
            port.read_bytes(addr, &mut b).then(|| {
                (
                    i32::from(decode_team_rep_mode3(u16::from_le_bytes(b), addr)),
                    RawFieldBytes::U16(b),
                )
            })
        }
        EntityField::Staff(
            StaffField::CurrentAbility
            | StaffField::PotentialAbility
            | StaffField::HomeReputation
            | StaffField::CurrentReputation
            | StaffField::WorldReputation,
        ) => {
            let mut b = [0u8; 2];
            port.read_bytes(addr, &mut b)
                .then(|| (i32::from(i16::from_le_bytes(b)), RawFieldBytes::U16(b)))
        }
        EntityField::Staff(
            StaffField::WorkingWithYoungsters
            | StaffField::LevelOfDiscipline
            | StaffField::Personality(_)
            | StaffField::Role(_)
            | StaffField::LanguageFluency(_)
            | StaffField::RelationStrength(_),
        ) => {
            let mut b = [0u8; 1];
            port.read_bytes(addr, &mut b)
                .then(|| (i32::from(b[0]), RawFieldBytes::U8(b[0])))
        }
        EntityField::Staff(_) => {
            let mut b = [0u8; 1];
            port.read_bytes(addr, &mut b).then(|| {
                let display = i32::from(((b[0].saturating_add(2)) / 5).max(1));
                (display, RawFieldBytes::U8(b[0]))
            })
        }
        EntityField::Stadium(
            StadiumField::Capacity
            | StadiumField::SeatingCapacity
            | StadiumField::ExpansionCapacity,
        ) => {
            let mut b = [0u8; 4];
            port.read_bytes(addr, &mut b).then(|| {
                (
                    decode_stadium_cap_mode3(u32::from_le_bytes(b), addr),
                    RawFieldBytes::U32(b),
                )
            })
        }
        EntityField::Nation(
            NationField::YouthRating
            | NationField::Development
            | NationField::GameImportance
            | NationField::LeagueImportance
            | NationField::Economy
            | NationField::FaFinancialPower
            | NationField::FaPatience
            | NationField::FifaPosition,
        )
        | EntityField::Competition(CompetitionField::PreviousReputation) => {
            let mut b = [0u8; 1];
            port.read_bytes(addr, &mut b)
                .then(|| (i32::from(b[0]), RawFieldBytes::U8(b[0])))
        }
        EntityField::Nation(NationField::FifaScore) => {
            let mut b = [0u8; 2];
            port.read_bytes(addr, &mut b)
                .then(|| (i32::from(i16::from_le_bytes(b)), RawFieldBytes::U16(b)))
        }
        EntityField::Nation(NationField::YearsToGainNationality) => {
            let mut b = [0u8; 1];
            port.read_bytes(addr, &mut b)
                .then(|| (i32::from(b[0] as i8), RawFieldBytes::U8(b[0])))
        }
        EntityField::Competition(CompetitionField::Reputation) => {
            let mut b = [0u8; 2];
            port.read_bytes(addr, &mut b).then(|| {
                (
                    i32::from(decode_pa_mode3(u16::from_le_bytes(b), addr)),
                    RawFieldBytes::U16(b),
                )
            })
        }
    }
}

#[cfg(any(windows, test))]
pub(super) fn encode_entity_field(
    field: EntityField,
    value: i32,
    addr: u32,
) -> Result<RawFieldBytes, EntityWriteError> {
    if !field.valid_range().contains(&value) {
        return Err(EntityWriteError::OutOfRange { field, value });
    }
    Ok(match field {
        EntityField::Club(ClubField::BalanceGbp) => {
            RawFieldBytes::U32(encode_balance_mode3(value, addr).to_le_bytes())
        }
        EntityField::Club(
            ClubField::RemainingTransferBudget
            | ClubField::SeasonTransferBudget
            | ClubField::WeeklyWageBudget
            | ClubField::MaxWageGbp
            | ClubField::DebtAmount(_)
            | ClubField::AverageAttendance
            | ClubField::MinAttendance
            | ClubField::MaxAttendance,
        )
        | EntityField::Staff(StaffField::ContractWeeklyWage) => {
            RawFieldBytes::U32(value.to_le_bytes())
        }
        EntityField::Club(ClubField::TransferEmbargoEndDate)
        | EntityField::Staff(StaffField::ContractExpiryDate) => {
            let raw = encode_si_date_yyyymmdd(value)
                .ok_or(EntityWriteError::OutOfRange { field, value })?;
            RawFieldBytes::U32(raw)
        }
        EntityField::Club(ClubField::TransferRevenuePct) => RawFieldBytes::U8((value as i8) as u8),
        EntityField::Club(
            ClubField::TrainingFacilities
            | ClubField::YouthFacilities
            | ClubField::YouthRecruitment
            | ClubField::JuniorCoaching
            | ClubField::CorporateFacilities
            | ClubField::SugarDaddy
            | ClubField::Status
            | ClubField::Morale,
        )
        | EntityField::Stadium(
            StadiumField::PitchCondition | StadiumField::Decay | StadiumField::Extras,
        ) => RawFieldBytes::U8(value as u8),
        EntityField::Club(ClubField::ChairmanStatus) => {
            RawFieldBytes::U16((value as u16).to_le_bytes())
        }
        EntityField::Club(ClubField::Reputation) => {
            RawFieldBytes::U16(encode_team_rep_mode3(value as i16, addr).to_le_bytes())
        }
        EntityField::Staff(
            StaffField::CurrentAbility
            | StaffField::PotentialAbility
            | StaffField::HomeReputation
            | StaffField::CurrentReputation
            | StaffField::WorldReputation,
        ) => RawFieldBytes::U16((value as i16).to_le_bytes()),
        EntityField::Staff(
            StaffField::WorkingWithYoungsters
            | StaffField::LevelOfDiscipline
            | StaffField::Personality(_)
            | StaffField::Role(_)
            | StaffField::LanguageFluency(_)
            | StaffField::RelationStrength(_),
        ) => RawFieldBytes::U8(value as u8),
        EntityField::Staff(_) => RawFieldBytes::U8(((value as u8).saturating_mul(5)).clamp(1, 100)),
        EntityField::Stadium(
            StadiumField::Capacity
            | StadiumField::SeatingCapacity
            | StadiumField::ExpansionCapacity,
        ) => RawFieldBytes::U32(encode_stadium_cap_mode3(value, addr).to_le_bytes()),
        EntityField::Nation(
            NationField::YouthRating
            | NationField::Development
            | NationField::GameImportance
            | NationField::LeagueImportance
            | NationField::Economy
            | NationField::FaFinancialPower
            | NationField::FaPatience
            | NationField::FifaPosition,
        )
        | EntityField::Competition(CompetitionField::PreviousReputation) => {
            RawFieldBytes::U8(value as u8)
        }
        EntityField::Nation(NationField::FifaScore) => {
            RawFieldBytes::U16((value as i16).to_le_bytes())
        }
        EntityField::Nation(NationField::YearsToGainNationality) => {
            RawFieldBytes::U8((value as i8) as u8)
        }
        EntityField::Competition(CompetitionField::Reputation) => {
            RawFieldBytes::U16(encode_pa_mode3(value as i16, addr).to_le_bytes())
        }
    })
}
