//! Field memory-address resolution and raw byte encoding/decoding for the FM2013 Live Writer.

#[cfg(any(windows, test))]
use super::{LiveField, LiveMemoryPort, ReputationField, WriteError};
#[cfg(any(windows, test))]
use crate::ObjectAnchor;
#[cfg(any(windows, test))]
use crate::incarnation::decode_date;
#[cfg(any(windows, test))]
use crate::players::decode::{
    CA_OFFSET, CAPS_OFFSET, HEIGHT_OFFSET, HIDDEN_OFFSETS, PA_OFFSET, PERSONALITY_BLOCK_OFFSET,
    PERSONALITY_PTR_OFFSET, PREFERRED_MOVES_OFFSET, REPUTATION_CURRENT_OFFSET,
    REPUTATION_HOME_OFFSET, REPUTATION_WORLD_OFFSET, WEIGHT_OFFSET, decode_ca_mode3,
    decode_pa_mode3, encode_ca_mode3, encode_pa_mode3, pointer,
};
#[cfg(any(windows, test))]
use crate::players::{AttributeDefinition, PositionDefinition};
#[cfg(any(windows, test))]
use chrono::{Datelike, NaiveDate};

/// Fixed-width raw byte representation of one FM2013 live scalar field (1, 2, or 4 bytes).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RawFieldBytes {
    U8(u8),
    U16([u8; 2]),
    U32([u8; 4]),
}

impl RawFieldBytes {
    #[cfg(any(windows, test))]
    pub(crate) fn as_slice(&self) -> &[u8] {
        match self {
            Self::U8(byte) => std::slice::from_ref(byte),
            Self::U16(bytes) => bytes.as_slice(),
            Self::U32(bytes) => bytes.as_slice(),
        }
    }
}

#[cfg(any(windows, test))]
fn read_u32_word(port: &mut impl LiveMemoryPort, address: u32) -> Option<u32> {
    let mut bytes = [0u8; 4];
    port.read_bytes(address, &mut bytes)
        .then(|| u32::from_le_bytes(bytes))
}

/// Resolves and double-verifies the indirect personality block pointer (`*(person + 112) + 32`).
/// Fails closed if the pointer is null, unaligned, changes between reads, or if any of the
/// 8 personality bytes fall outside the legal FM2013 `1..=20` domain.
#[cfg(any(windows, test))]
fn resolve_personality_block(port: &mut impl LiveMemoryPort, anchor: &ObjectAnchor) -> Option<u32> {
    let slot = anchor.person.checked_add(PERSONALITY_PTR_OFFSET)?;
    let ptr = pointer(read_u32_word(port, slot)?)?;
    let start = ptr.checked_add(PERSONALITY_BLOCK_OFFSET)?;
    let mut before = [0u8; 8];
    let mut after = [0u8; 8];
    if !port.read_bytes(start, &mut before)
        || !port.read_bytes(start, &mut after)
        || before != after
        || read_u32_word(port, slot)? != ptr
        || !before.iter().all(|&v| (1..=20).contains(&v))
    {
        return None;
    }
    Some(start)
}

#[cfg(any(windows, test))]
pub(super) fn encode_si_date_yyyymmdd(yyyymmdd: i32) -> Option<[u8; 4]> {
    let year = yyyymmdd / 10_000;
    let month = u32::try_from((yyyymmdd / 100) % 100).ok()?;
    let day = u32::try_from(yyyymmdd % 100).ok()?;
    if !(1901..=2200).contains(&year) {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let doy0 = u16::try_from(date.ordinal0()).ok()?;
    let yr = u16::try_from(year).ok()?;
    let [d0, d1] = doy0.to_le_bytes();
    let [y0, y1] = yr.to_le_bytes();
    Some([d0, d1, y0, y1])
}

#[cfg(any(windows, test))]
pub(super) fn decode_si_date_yyyymmdd(bytes: [u8; 4]) -> Option<i32> {
    let date = decode_date(bytes).ok()?;
    if date.year() <= 1900 {
        return None;
    }
    Some(date.year() * 10_000 + date.month() as i32 * 100 + date.day() as i32)
}

/// Resolves and double-verifies the primary active contract pointer (`anchor.base + 512` for
/// `Player`, `anchor.base + 608` for `PlayerStaff`). Confirms contract vector bounds,
/// `contract.person == anchor.person`, non-null `team`, and pointer stability across two reads.
#[cfg(any(windows, test))]
fn resolve_primary_contract(port: &mut impl LiveMemoryPort, anchor: &ObjectAnchor) -> Option<u32> {
    // FM2013 `PLAYER` places `PERSON` at `base + 356` (`contract_vec` at `+512`);
    // `PLAYER_STAFF` places `PERSON` at `base + 452` or higher (`contract_vec` at `+608`).
    let vec_offset = if anchor.person.saturating_sub(anchor.base) >= 400 {
        608
    } else {
        512
    };
    let slot = anchor.base.checked_add(vec_offset)?;
    let begin = pointer(read_u32_word(port, slot)?)?;
    let end = read_u32_word(port, slot.checked_add(4)?)?;
    let bytes = end.checked_sub(begin)?;
    if bytes == 0 || bytes % 4 != 0 || bytes / 4 > 8 {
        return None;
    }
    let contract = pointer(read_u32_word(port, begin)?)?;
    let c_person = read_u32_word(port, contract.checked_add(4)?)?;
    let c_team = pointer(read_u32_word(port, contract.checked_add(8)?)?)?;
    if c_person != anchor.person || c_team == 0 {
        return None;
    }
    // Double-read stability guard
    if read_u32_word(port, slot)? != begin
        || read_u32_word(port, begin)? != contract
        || read_u32_word(port, contract.checked_add(4)?)? != anchor.person
    {
        return None;
    }
    Some(contract)
}

/// Resolves and double-verifies the primary active `PlayerInjury` pointer
/// (`*(anchor.base + 236) -> *(inj_box + 0)`). Never mutates C++ vector headers.
#[cfg(any(windows, test))]
fn resolve_primary_injury(port: &mut impl LiveMemoryPort, anchor: &ObjectAnchor) -> Option<u32> {
    let box_slot = anchor.base.checked_add(236)?;
    let inj_box = pointer(read_u32_word(port, box_slot)?)?;
    let begin = pointer(read_u32_word(port, inj_box)?)?;
    let end = read_u32_word(port, inj_box.checked_add(4)?)?;
    let bytes = end.checked_sub(begin)?;
    if bytes == 0 || bytes % 4 != 0 || bytes / 4 > 16 {
        return None;
    }
    let pi0 = pointer(read_u32_word(port, begin)?)?;
    let _def = pointer(read_u32_word(port, pi0)?)?;
    // Double-read stability guard across the full pointer chain
    if read_u32_word(port, box_slot)? != inj_box
        || read_u32_word(port, inj_box)? != begin
        || read_u32_word(port, inj_box.checked_add(4)?)? != end
        || read_u32_word(port, begin)? != pi0
    {
        return None;
    }
    Some(pi0)
}

/// Resolves and double-verifies the in-place `value` (`+4`) address of the first existing
/// `MinimumFeeRelease` (`clause_type == 0`) entry in `*(primary_contract + 84)`.
/// Never mutates C++ vector pointers/size; fails closed if no release clause exists.
#[cfg(any(windows, test))]
fn resolve_min_fee_release_clause(
    port: &mut impl LiveMemoryPort,
    anchor: &ObjectAnchor,
) -> Option<u32> {
    let contract = resolve_primary_contract(port, anchor)?;
    let slot = contract.checked_add(84)?;
    let begin = pointer(read_u32_word(port, slot)?)?;
    let end = read_u32_word(port, slot.checked_add(4)?)?;
    let bytes = end.checked_sub(begin)?;
    if bytes == 0 || bytes % 12 != 0 || bytes / 12 > 16 {
        return None;
    }
    let count = bytes / 12;
    let mut matched_entry = None;
    for i in 0..count {
        let entry = begin.checked_add(i * 12)?;
        let mut r1 = [0u8; 12];
        let mut r2 = [0u8; 12];
        if !port.read_bytes(entry, &mut r1) || !port.read_bytes(entry, &mut r2) || r1 != r2 {
            return None;
        }
        if r1[8] == 0 {
            matched_entry = Some(entry);
            break;
        }
    }
    let entry = matched_entry?;
    // Revalidate vector header stability
    if read_u32_word(port, slot)? != begin || read_u32_word(port, slot.checked_add(4)?)? != end {
        return None;
    }
    entry.checked_add(4)
}

/// Resolves and double-verifies the flat `fluency` byte (`*(person + 188)[idx] + 4`, `1..=10`).
#[cfg(any(windows, test))]
pub(super) fn resolve_language_fluency_at(
    read_bytes: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    idx: u8,
) -> Option<u32> {
    if idx >= 16 {
        return None;
    }
    let read_u32 = |r: &mut dyn FnMut(u32, &mut [u8]) -> bool, a: u32| -> Option<u32> {
        let mut b = [0u8; 4];
        r(a, &mut b).then(|| u32::from_le_bytes(b))
    };
    let slot = person.checked_add(crate::person_meta::PERSON_LANGUAGES_OFFSET)?;
    let begin = pointer(read_u32(read_bytes, slot)?)?;
    let end = pointer(read_u32(read_bytes, slot.checked_add(4)?)?)?;
    let bytes = end.checked_sub(begin)?;
    if bytes == 0 || bytes % 4 != 0 || u32::from(idx) >= bytes / 4 || bytes / 4 > 16 {
        return None;
    }
    let entry_ptr = pointer(read_u32(
        read_bytes,
        begin.checked_add(u32::from(idx) * 4)?,
    )?)?;
    let mut r1 = [0u8; 8];
    let mut r2 = [0u8; 8];
    if !read_bytes(entry_ptr, &mut r1) || !read_bytes(entry_ptr, &mut r2) || r1 != r2 {
        return None;
    }
    let lang_ptr = u32::from_le_bytes([r1[0], r1[1], r1[2], r1[3]]);
    if pointer(lang_ptr).is_none() || !(1..=10).contains(&r1[4]) {
        return None;
    }
    if read_u32(read_bytes, slot)? != begin
        || read_u32(read_bytes, slot.checked_add(4)?)? != end
        || read_u32(read_bytes, begin.checked_add(u32::from(idx) * 4)?)? != entry_ptr
    {
        return None;
    }
    entry_ptr.checked_add(4)
}

/// Resolves and double-verifies the flat `real_value` strength byte (`*(person + 116)[idx] + 7`, `1..=100`).
/// Fails closed unless `entry[6]` is a personal affinity/rivalry (`1..=5`: Favoured/Disliked/Rival).
#[cfg(any(windows, test))]
pub(super) fn resolve_relation_strength_at(
    read_bytes: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    raw_idx: u8,
) -> Option<u32> {
    if raw_idx >= 64 {
        return None;
    }
    let read_u32 = |r: &mut dyn FnMut(u32, &mut [u8]) -> bool, a: u32| -> Option<u32> {
        let mut b = [0u8; 4];
        r(a, &mut b).then(|| u32::from_le_bytes(b))
    };
    let ptr_slot = person.checked_add(crate::person_meta::PERSON_RELATIONS_PTR_OFFSET)?;
    let rel_box = pointer(read_u32(read_bytes, ptr_slot)?)?;
    let begin = pointer(read_u32(read_bytes, rel_box)?)?;
    let end = pointer(read_u32(read_bytes, rel_box.checked_add(4)?)?)?;
    let bytes = end.checked_sub(begin)?;
    if bytes == 0 || bytes % 12 != 0 || u32::from(raw_idx) >= bytes / 12 || bytes / 12 > 64 {
        return None;
    }
    let entry_addr = begin.checked_add(u32::from(raw_idx) * 12)?;
    let mut r1 = [0u8; 12];
    let mut r2 = [0u8; 12];
    if !read_bytes(entry_addr, &mut r1) || !read_bytes(entry_addr, &mut r2) || r1 != r2 {
        return None;
    }
    // Only allow editing affinity/rivalry rows (1=LikesPerson..5=RivalClub), never registrations.
    if !(1..=5).contains(&r1[6]) || r1[7] > 100 {
        return None;
    }
    if read_u32(read_bytes, ptr_slot)? != rel_box
        || read_u32(read_bytes, rel_box)? != begin
        || read_u32(read_bytes, rel_box.checked_add(4)?)? != end
    {
        return None;
    }
    entry_addr.checked_add(7)
}

/// Resolves and double-verifies the `end` pointer slot (`inj_box + 44`) of the player's
/// `std::vector<PlayerBan*>` at `*(anchor.base + 236) + 40`. Preserves `begin` and `capacity`.
#[cfg(any(windows, test))]
fn resolve_active_ban_end(port: &mut impl LiveMemoryPort, anchor: &ObjectAnchor) -> Option<u32> {
    let box_slot = anchor.base.checked_add(236)?;
    let inj_box = pointer(read_u32_word(port, box_slot)?)?;
    let ban_slot = inj_box.checked_add(crate::person_meta::INJURY_BOX_BANS_OFFSET)?;
    let begin = pointer(read_u32_word(port, ban_slot)?)?;
    let end_slot = ban_slot.checked_add(4)?;
    let end = pointer(read_u32_word(port, end_slot)?)?;
    let bytes = end.checked_sub(begin)?;
    if bytes % 4 != 0 || bytes / 4 > 32 {
        return None;
    }
    if read_u32_word(port, box_slot)? != inj_box
        || read_u32_word(port, ban_slot)? != begin
        || read_u32_word(port, end_slot)? != end
    {
        return None;
    }
    Some(end_slot)
}

#[cfg(any(windows, test))]
pub(super) fn resolve_field_address(
    port: &mut impl LiveMemoryPort,
    field: &LiveField,
    anchor: &ObjectAnchor,
    attributes: &[AttributeDefinition],
    positions: &[PositionDefinition],
) -> Result<u32, WriteError> {
    let invalid = || WriteError::MemoryRegionInvalid(field.clone());
    match field {
        LiveField::Attribute(key) => {
            let def = attributes
                .iter()
                .find(|a| a.key() == key)
                .ok_or_else(|| WriteError::UnsupportedField(key.clone()))?;
            anchor.attr.checked_add(def.offset()).ok_or_else(invalid)
        }
        LiveField::Position(code) => {
            let def = positions
                .iter()
                .find(|p| p.native_code() == code)
                .ok_or_else(|| WriteError::UnsupportedField(format!("pos:{code}")))?;
            anchor.attr.checked_add(def.offset()).ok_or_else(invalid)
        }
        LiveField::CurrentAbility => anchor.base.checked_add(CA_OFFSET).ok_or_else(invalid),
        LiveField::PotentialAbility => anchor.base.checked_add(PA_OFFSET).ok_or_else(invalid),
        LiveField::Hidden(hidden) => anchor
            .attr
            .checked_add(HIDDEN_OFFSETS[hidden.offset_index()])
            .ok_or_else(invalid),
        LiveField::Personality(personality) => resolve_personality_block(port, anchor)
            .and_then(|block| block.checked_add(personality.block_index()))
            .ok_or_else(invalid),
        LiveField::Reputation(rep) => {
            let offset = match rep {
                ReputationField::Home => REPUTATION_HOME_OFFSET,
                ReputationField::Current => REPUTATION_CURRENT_OFFSET,
                ReputationField::World => REPUTATION_WORLD_OFFSET,
            };
            anchor.base.checked_add(offset).ok_or_else(invalid)
        }
        LiveField::WeightKg => anchor.base.checked_add(WEIGHT_OFFSET).ok_or_else(invalid),
        LiveField::HeightCm => anchor.base.checked_add(HEIGHT_OFFSET).ok_or_else(invalid),
        LiveField::IntCaps => anchor.person.checked_add(CAPS_OFFSET).ok_or_else(invalid),
        LiveField::U21Caps => anchor
            .person
            .checked_add(CAPS_OFFSET + 1)
            .ok_or_else(invalid),
        LiveField::IntGoals => anchor
            .person
            .checked_add(CAPS_OFFSET + 2)
            .ok_or_else(invalid),
        LiveField::U21Goals => anchor
            .person
            .checked_add(CAPS_OFFSET + 3)
            .ok_or_else(invalid),
        LiveField::Condition => anchor.base.checked_add(324).ok_or_else(invalid),
        LiveField::MatchSharpness => anchor.base.checked_add(326).ok_or_else(invalid),
        LiveField::Jadedness => anchor.base.checked_add(328).ok_or_else(invalid),
        LiveField::Morale => anchor.base.checked_add(348).ok_or_else(invalid),
        LiveField::MarketValue => anchor.base.checked_add(276).ok_or_else(invalid),
        LiveField::AskingPrice => anchor.base.checked_add(280).ok_or_else(invalid),
        LiveField::WeeklyWage => resolve_primary_contract(port, anchor)
            .and_then(|c| c.checked_add(16))
            .ok_or_else(invalid),
        LiveField::SquadNumber => resolve_primary_contract(port, anchor)
            .and_then(|c| c.checked_add(61))
            .ok_or_else(invalid),
        LiveField::ContractExpiryDate => resolve_primary_contract(port, anchor)
            .and_then(|c| c.checked_add(40))
            .ok_or_else(invalid),
        LiveField::PreferredMovesLow => anchor
            .person
            .checked_add(PREFERRED_MOVES_OFFSET)
            .ok_or_else(invalid),
        LiveField::PreferredMovesHigh => anchor
            .person
            .checked_add(PREFERRED_MOVES_OFFSET + 4)
            .ok_or_else(invalid),
        LiveField::PrimaryInjuryMinDays => resolve_primary_injury(port, anchor)
            .and_then(|pi| pi.checked_add(8))
            .ok_or_else(invalid),
        LiveField::PrimaryInjuryExtraDays => resolve_primary_injury(port, anchor)
            .and_then(|pi| pi.checked_add(10))
            .ok_or_else(invalid),
        LiveField::MinimumFeeReleaseClause => {
            resolve_min_fee_release_clause(port, anchor).ok_or_else(invalid)
        }
        LiveField::BirthDate => anchor.person.checked_add(80).ok_or_else(invalid),
        LiveField::ContractSquadStatus => resolve_primary_contract(port, anchor)
            .and_then(|c| c.checked_add(57))
            .ok_or_else(invalid),
        LiveField::ContractHappiness => resolve_primary_contract(port, anchor)
            .and_then(|c| c.checked_add(60))
            .ok_or_else(invalid),
        LiveField::LanguageFluency(idx) => {
            resolve_language_fluency_at(&mut |a, b| port.read_bytes(a, b), anchor.person, *idx)
                .ok_or_else(invalid)
        }
        LiveField::RelationStrength(idx) => {
            resolve_relation_strength_at(&mut |a, b| port.read_bytes(a, b), anchor.person, *idx)
                .ok_or_else(invalid)
        }
        LiveField::ActiveBanCount => resolve_active_ban_end(port, anchor).ok_or_else(invalid),
    }
}

#[cfg(any(windows, test))]
pub(super) fn read_decoded_field(
    port: &mut impl LiveMemoryPort,
    field: &LiveField,
    address: u32,
) -> Option<(i32, RawFieldBytes)> {
    match field {
        LiveField::Attribute(_) | LiveField::Hidden(_) => {
            let mut raw = [0u8; 1];
            port.read_bytes(address, &mut raw).then(|| {
                let display = i32::from(((raw[0].saturating_add(2)) / 5).max(1));
                (display, RawFieldBytes::U8(raw[0]))
            })
        }
        LiveField::Position(_)
        | LiveField::Personality(_)
        | LiveField::IntCaps
        | LiveField::U21Caps
        | LiveField::IntGoals
        | LiveField::U21Goals
        | LiveField::Morale
        | LiveField::SquadNumber
        | LiveField::ContractSquadStatus
        | LiveField::LanguageFluency(_)
        | LiveField::RelationStrength(_) => {
            let mut raw = [0u8; 1];
            port.read_bytes(address, &mut raw)
                .then(|| (i32::from(raw[0]), RawFieldBytes::U8(raw[0])))
        }
        LiveField::ContractHappiness => {
            let mut raw = [0u8; 1];
            port.read_bytes(address, &mut raw)
                .then(|| (i32::from(raw[0] as i8), RawFieldBytes::U8(raw[0])))
        }
        LiveField::CurrentAbility => {
            let mut raw = [0u8; 2];
            port.read_bytes(address, &mut raw).then(|| {
                let decoded = decode_ca_mode3(u16::from_le_bytes(raw), address);
                (i32::from(decoded), RawFieldBytes::U16(raw))
            })
        }
        LiveField::PotentialAbility => {
            let mut raw = [0u8; 2];
            port.read_bytes(address, &mut raw).then(|| {
                let decoded = decode_pa_mode3(u16::from_le_bytes(raw), address);
                (i32::from(decoded), RawFieldBytes::U16(raw))
            })
        }
        LiveField::Reputation(_)
        | LiveField::WeightKg
        | LiveField::HeightCm
        | LiveField::Condition
        | LiveField::MatchSharpness
        | LiveField::Jadedness
        | LiveField::PrimaryInjuryMinDays
        | LiveField::PrimaryInjuryExtraDays => {
            let mut raw = [0u8; 2];
            port.read_bytes(address, &mut raw)
                .then(|| (i32::from(i16::from_le_bytes(raw)), RawFieldBytes::U16(raw)))
        }
        LiveField::MarketValue
        | LiveField::AskingPrice
        | LiveField::WeeklyWage
        | LiveField::PreferredMovesLow
        | LiveField::PreferredMovesHigh
        | LiveField::MinimumFeeReleaseClause => {
            let mut raw = [0u8; 4];
            port.read_bytes(address, &mut raw)
                .then(|| (i32::from_le_bytes(raw), RawFieldBytes::U32(raw)))
        }
        LiveField::ContractExpiryDate | LiveField::BirthDate => {
            let mut raw = [0u8; 4];
            if !port.read_bytes(address, &mut raw) {
                return None;
            }
            decode_si_date_yyyymmdd(raw).map(|v| (v, RawFieldBytes::U32(raw)))
        }
        LiveField::ActiveBanCount => {
            let begin_addr = address.checked_sub(4)?;
            let begin = pointer(read_u32_word(port, begin_addr)?)?;
            let end = pointer(read_u32_word(port, address)?)?;
            let bytes = end.checked_sub(begin)?;
            if bytes % 4 != 0 || bytes / 4 > 32 {
                return None;
            }
            Some(((bytes / 4) as i32, RawFieldBytes::U32(end.to_le_bytes())))
        }
    }
}

#[cfg(any(windows, test))]
pub(super) fn encode_field_value(
    port: &mut impl LiveMemoryPort,
    field: &LiveField,
    value: i32,
    address: u32,
) -> Result<RawFieldBytes, WriteError> {
    if !field.valid_range().contains(&value) {
        return Err(WriteError::OutOfRange {
            field: field.clone(),
            value,
        });
    }
    Ok(match field {
        LiveField::Attribute(_) | LiveField::Hidden(_) => {
            RawFieldBytes::U8(((value as u8).saturating_mul(5)).clamp(1, 100))
        }
        LiveField::Position(_)
        | LiveField::Personality(_)
        | LiveField::IntCaps
        | LiveField::U21Caps
        | LiveField::IntGoals
        | LiveField::U21Goals
        | LiveField::Morale
        | LiveField::SquadNumber
        | LiveField::ContractSquadStatus
        | LiveField::LanguageFluency(_)
        | LiveField::RelationStrength(_) => RawFieldBytes::U8(value as u8),
        LiveField::ContractHappiness => RawFieldBytes::U8((value as i8) as u8),
        LiveField::CurrentAbility => {
            RawFieldBytes::U16(encode_ca_mode3(value as i16, address).to_le_bytes())
        }
        LiveField::PotentialAbility => {
            RawFieldBytes::U16(encode_pa_mode3(value as i16, address).to_le_bytes())
        }
        LiveField::Reputation(_)
        | LiveField::WeightKg
        | LiveField::HeightCm
        | LiveField::Condition
        | LiveField::MatchSharpness
        | LiveField::Jadedness
        | LiveField::PrimaryInjuryMinDays
        | LiveField::PrimaryInjuryExtraDays => RawFieldBytes::U16((value as i16).to_le_bytes()),
        LiveField::MarketValue
        | LiveField::AskingPrice
        | LiveField::WeeklyWage
        | LiveField::PreferredMovesLow
        | LiveField::PreferredMovesHigh
        | LiveField::MinimumFeeReleaseClause => RawFieldBytes::U32(value.to_le_bytes()),
        LiveField::ContractExpiryDate | LiveField::BirthDate => {
            let raw = encode_si_date_yyyymmdd(value).ok_or_else(|| WriteError::OutOfRange {
                field: field.clone(),
                value,
            })?;
            RawFieldBytes::U32(raw)
        }
        LiveField::ActiveBanCount => {
            let invalid = || WriteError::MemoryRegionInvalid(field.clone());
            let begin_addr = address.checked_sub(4).ok_or_else(invalid)?;
            let begin = read_u32_word(port, begin_addr)
                .and_then(pointer)
                .ok_or_else(invalid)?;
            let cur_end = read_u32_word(port, address)
                .and_then(pointer)
                .ok_or_else(invalid)?;
            let cur_count = cur_end.checked_sub(begin).ok_or_else(invalid)? / 4;
            let new_count = u32::try_from(value).map_err(|_| invalid())?;
            // Shrink-only safety guard: never extend vector past existing live elements/capacity.
            if new_count >= cur_count {
                return Err(WriteError::OutOfRange {
                    field: field.clone(),
                    value,
                });
            }
            let new_end = begin.checked_add(new_count * 4).ok_or_else(invalid)?;
            RawFieldBytes::U32(new_end.to_le_bytes())
        }
    })
}
