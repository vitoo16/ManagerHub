//! Fail-closed FM2013 (`13.3.3f359652`) live memory writer for Club, Staff, and Stadium entities.
//!
//! Zero `unsafe` code. Every write enforces:
//! 1. Exact build, EditorPreview mode, valid non-expired generation, and verified entity anchor.
//! 2. Pre-write Compare-and-Swap (`expected_old == current_live`) for every patch in the batch.
//! 3. Immediate readback verification after each write.
//! 4. Opaque [`EntityCompensationReceipt`] preserving exact pre-write raw bytes for bit-exact Undo.

#[cfg(any(windows, test))]
use super::codec::{decode_si_date_yyyymmdd, encode_si_date_yyyymmdd};
use super::{PersonalityField, RawFieldBytes};
use crate::LiveError;
#[cfg(any(windows, test))]
use crate::entities::{
    ClubAnchor, CompetitionAnchor, NationAnchor, StadiumAnchor, StaffAnchor, decode_balance_mode3,
    decode_stadium_cap_mode3, decode_team_rep_mode3, encode_balance_mode3,
    encode_stadium_cap_mode3, encode_team_rep_mode3,
};
#[cfg(any(windows, test))]
use crate::players::decode::{
    PERSONALITY_BLOCK_OFFSET, PERSONALITY_PTR_OFFSET, decode_pa_mode3, encode_pa_mode3, pointer,
};
use std::{collections::BTreeSet, fmt, num::NonZeroU32};

/// Verified FM2013 live Club fields (15 fields: Finances, Facilities, Reputation, Morale, Attendance).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClubField {
    BalanceGbp,
    RemainingTransferBudget,
    SeasonTransferBudget,
    TransferRevenuePct,
    WeeklyWageBudget,
    TrainingFacilities,
    YouthFacilities,
    YouthRecruitment,
    JuniorCoaching,
    CorporateFacilities,
    Reputation,
    Morale,
    AverageAttendance,
    MinAttendance,
    MaxAttendance,
}

impl ClubField {
    pub const fn valid_range(self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::BalanceGbp => -2_000_000_000..=2_000_000_000,
            Self::RemainingTransferBudget | Self::SeasonTransferBudget => 0..=2_000_000_000,
            Self::TransferRevenuePct => 0..=100,
            Self::WeeklyWageBudget => 0..=100_000_000,
            Self::TrainingFacilities
            | Self::YouthFacilities
            | Self::YouthRecruitment
            | Self::JuniorCoaching
            | Self::CorporateFacilities
            | Self::Morale => 1..=20,
            Self::Reputation => 0..=10_000,
            Self::AverageAttendance | Self::MinAttendance | Self::MaxAttendance => 0..=250_000,
        }
    }
}

/// Verified FM2013 live Staff fields (33 fields: CA/PA, 3 Reps, 18 NON_PLAYING_DATA, 8 Personality, 2 Contract).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StaffField {
    CurrentAbility,
    PotentialAbility,
    HomeReputation,
    CurrentReputation,
    WorldReputation,
    // Coaching (10)
    Attacking,
    Defending,
    Fitness,
    Goalkeepers,
    ManManagement,
    Mental,
    PlayerCoaching,
    Tactical,
    Technical,
    WorkingWithYoungsters,
    // Mental / Scouting / Medical (8)
    Adaptability,
    Determination,
    JudgingPlayerAbility,
    JudgingPlayerPotential,
    LevelOfDiscipline,
    Motivating,
    Physiotherapy,
    TacticalKnowledge,
    // Personality (8)
    Personality(PersonalityField),
    // Primary Contract (2)
    ContractWeeklyWage,
    ContractExpiryDate,
}

impl StaffField {
    pub const fn valid_range(self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::CurrentAbility | Self::PotentialAbility => 1..=200,
            Self::HomeReputation | Self::CurrentReputation | Self::WorldReputation => 0..=10_000,
            Self::ContractWeeklyWage => 0..=5_000_000,
            Self::ContractExpiryDate => 19_010_101..=22_001_231,
            _ => 1..=20,
        }
    }

    pub fn from_draft_key(key: &str) -> Option<Self> {
        let bare = key.strip_prefix("staff:").unwrap_or(key);
        match bare {
            "CA" | "ca" => Some(Self::CurrentAbility),
            "PA" | "pa" => Some(Self::PotentialAbility),
            "home_reputation" => Some(Self::HomeReputation),
            "current_reputation" => Some(Self::CurrentReputation),
            "world_reputation" => Some(Self::WorldReputation),
            "attacking" => Some(Self::Attacking),
            "defending" => Some(Self::Defending),
            "fitness" => Some(Self::Fitness),
            "goalkeepers" => Some(Self::Goalkeepers),
            "man_management" | "people_management" => Some(Self::ManManagement),
            "mental" => Some(Self::Mental),
            "player_coaching" => Some(Self::PlayerCoaching),
            "tactical" => Some(Self::Tactical),
            "technical" => Some(Self::Technical),
            "working_with_youngsters" | "youngsters" => Some(Self::WorkingWithYoungsters),
            "adaptability" => Some(Self::Adaptability),
            "determination" => Some(Self::Determination),
            "judging_player_ability" | "judging_ability" => Some(Self::JudgingPlayerAbility),
            "judging_player_potential" | "judging_potential" => Some(Self::JudgingPlayerPotential),
            "level_of_discipline" | "discipline" => Some(Self::LevelOfDiscipline),
            "motivating" => Some(Self::Motivating),
            "physiotherapy" => Some(Self::Physiotherapy),
            "tactical_knowledge" => Some(Self::TacticalKnowledge),
            other => PersonalityField::from_key(other).map(Self::Personality),
        }
    }
}

/// Verified FM2013 live Stadium fields (6 fields: Capacity, Seating, Expansion, Pitch Condition, Decay, Extras).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StadiumField {
    Capacity,
    SeatingCapacity,
    ExpansionCapacity,
    /// Pitch condition in `0..=200` (`200` = `100%`).
    PitchCondition,
    /// Stadium decay counter (`0..=100`, `0` = brand new).
    Decay,
    /// Facilities bitmask (`0x01` Retractable Roof, `0x02` Under-Soil Heating, `0x04` Covered).
    Extras,
}

impl StadiumField {
    pub const fn valid_range(self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::Capacity | Self::SeatingCapacity | Self::ExpansionCapacity => 0..=500_000,
            Self::PitchCondition => 0..=200,
            Self::Decay => 0..=100,
            Self::Extras => 0..=255,
        }
    }
}

/// Verified FM2013 live Nation fields (Youth Rating, Game Importance, Economy, Nationality Years).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NationField {
    YouthRating,
    GameImportance,
    Economy,
    YearsToGainNationality,
}

impl NationField {
    pub const fn valid_range(self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::YouthRating => 1..=200,
            Self::GameImportance => 1..=4,
            Self::Economy => 1..=20,
            Self::YearsToGainNationality => 0..=50,
        }
    }
}

/// Verified FM2013 live Competition fields (Reputation `1..=200`, mode-3 encoded at `+60`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompetitionField {
    Reputation,
}

impl CompetitionField {
    pub const fn valid_range(self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::Reputation => 1..=200,
        }
    }
}

/// Unified typed field across Club, Staff, Stadium, Nation, and Competition live writers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntityField {
    Club(ClubField),
    Staff(StaffField),
    Stadium(StadiumField),
    Nation(NationField),
    Competition(CompetitionField),
}

impl EntityField {
    pub const fn valid_range(self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::Club(f) => f.valid_range(),
            Self::Staff(f) => f.valid_range(),
            Self::Stadium(f) => f.valid_range(),
            Self::Nation(f) => f.valid_range(),
            Self::Competition(f) => f.valid_range(),
        }
    }
}

impl fmt::Display for EntityField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Club(c) => write!(f, "Club::{c:?}"),
            Self::Staff(s) => write!(f, "Staff::{s:?}"),
            Self::Stadium(st) => write!(f, "Stadium::{st:?}"),
            Self::Nation(n) => write!(f, "Nation::{n:?}"),
            Self::Competition(c) => write!(f, "Competition::{c:?}"),
        }
    }
}

/// Target entity family & UID for an [`EntityPatchBatch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityTarget {
    Club(NonZeroU32),
    Staff(NonZeroU32),
    Stadium(NonZeroU32),
    Nation(NonZeroU32),
    Competition(NonZeroU32),
}

impl EntityTarget {
    pub fn uid(self) -> u32 {
        match self {
            Self::Club(id)
            | Self::Staff(id)
            | Self::Stadium(id)
            | Self::Nation(id)
            | Self::Competition(id) => id.get(),
        }
    }
}

/// One validated scalar edit for a Club, Staff, or Stadium field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityFieldPatch {
    field: EntityField,
    expected_old: i32,
    proposed_new: i32,
}

impl EntityFieldPatch {
    pub fn new(
        field: EntityField,
        expected_old: i32,
        proposed_new: i32,
    ) -> Result<Self, EntityWriteError> {
        let range = field.valid_range();
        if !range.contains(&expected_old) {
            return Err(EntityWriteError::OutOfRange {
                field,
                value: expected_old,
            });
        }
        if !range.contains(&proposed_new) {
            return Err(EntityWriteError::OutOfRange {
                field,
                value: proposed_new,
            });
        }
        if expected_old == proposed_new {
            return Err(EntityWriteError::NoChange(field));
        }
        Ok(Self {
            field,
            expected_old,
            proposed_new,
        })
    }

    pub fn field(self) -> EntityField {
        self.field
    }

    pub fn expected_old(self) -> i32 {
        self.expected_old
    }

    pub fn proposed_new(self) -> i32 {
        self.proposed_new
    }
}

/// Explicit failure taxonomy for Club, Staff, and Stadium live writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityWriteError {
    ConsentRequired,
    EmptyBatch,
    DuplicateField(EntityField),
    TargetFieldMismatch(EntityField),
    OutOfRange {
        field: EntityField,
        value: i32,
    },
    NoChange(EntityField),
    UnsupportedBuild,
    ReadOnlyMode,
    UnsupportedTarget,
    SessionInvalid(LiveError),
    Cancelled,
    StaleValue {
        field: EntityField,
        expected: i32,
        observed: i32,
    },
    MemoryRegionInvalid(EntityField),
    WriteFailed {
        field: EntityField,
        expected_bytes: usize,
        written_bytes: usize,
    },
    ReadbackMismatch {
        field: EntityField,
        expected: i32,
        readback: i32,
    },
}

/// Validated, user-confirmed patch batch targeting one Club, Staff, or Stadium.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityPatchBatch {
    generation: u64,
    target: EntityTarget,
    patches: Vec<EntityFieldPatch>,
}

impl EntityPatchBatch {
    pub fn confirm(
        generation: u64,
        target: EntityTarget,
        patches: Vec<EntityFieldPatch>,
        user_confirmed: bool,
    ) -> Result<Self, EntityWriteError> {
        if !user_confirmed {
            return Err(EntityWriteError::ConsentRequired);
        }
        if patches.is_empty() {
            return Err(EntityWriteError::EmptyBatch);
        }
        let mut seen = BTreeSet::new();
        for p in &patches {
            let matches_target = matches!(
                (target, p.field),
                (EntityTarget::Club(_), EntityField::Club(_))
                    | (EntityTarget::Staff(_), EntityField::Staff(_))
                    | (EntityTarget::Stadium(_), EntityField::Stadium(_))
                    | (EntityTarget::Nation(_), EntityField::Nation(_))
                    | (EntityTarget::Competition(_), EntityField::Competition(_))
            );
            if !matches_target {
                return Err(EntityWriteError::TargetFieldMismatch(p.field));
            }
            if !seen.insert(p.field) {
                return Err(EntityWriteError::DuplicateField(p.field));
            }
        }
        Ok(Self {
            generation,
            target,
            patches,
        })
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn target(&self) -> EntityTarget {
        self.target
    }

    pub fn patches(&self) -> &[EntityFieldPatch] {
        &self.patches
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct AppliedEntityField {
    field: EntityField,
    old_decoded: i32,
    new_decoded: i32,
    old_raw: RawFieldBytes,
    new_raw: RawFieldBytes,
}

/// Opaque receipt storing exact pre-write raw bytes for bit-exact Undo on Club/Staff/Stadium.
#[derive(Clone, PartialEq, Eq)]
pub struct EntityCompensationReceipt {
    generation: u64,
    target: EntityTarget,
    applied: Vec<AppliedEntityField>,
}

impl fmt::Debug for EntityCompensationReceipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EntityCompensationReceipt")
            .field("generation", &self.generation)
            .field("target", &self.target)
            .field("fields", &self.applied.len())
            .finish()
    }
}

impl EntityCompensationReceipt {
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn target(&self) -> EntityTarget {
        self.target
    }

    pub fn len(&self) -> usize {
        self.applied.len()
    }

    pub fn is_empty(&self) -> bool {
        self.applied.is_empty()
    }

    #[cfg(any(test, feature = "test-fixtures"))]
    pub fn empty_for_test(generation: u64, target: EntityTarget) -> Self {
        Self {
            generation,
            target,
            applied: Vec::new(),
        }
    }
}

/// Outcome of an [`EntityPatchBatch`] apply or compensation transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityApplyReport {
    pub target: EntityTarget,
    pub fields_applied: usize,
    pub receipt: EntityCompensationReceipt,
}

/// Private anchor union used inside `fm-live` only.
#[cfg(any(windows, test))]
#[derive(Clone, Copy)]
pub(crate) enum ResolvedEntityAnchor {
    Club(ClubAnchor),
    Staff(StaffAnchor),
    Stadium(StadiumAnchor),
    Nation(NationAnchor),
    Competition(CompetitionAnchor),
}

/// Abstract memory transport for entity writes (implemented for Win32 and unit tests).
#[cfg(any(windows, test))]
pub(crate) trait EntityMemoryPort {
    fn verify_entity_live_state(
        &mut self,
        anchor: ResolvedEntityAnchor,
    ) -> Result<(), EntityWriteError>;
    fn read_bytes(&mut self, address: u32, buf: &mut [u8]) -> bool;
    fn write_bytes(
        &mut self,
        field: EntityField,
        address: u32,
        bytes: &[u8],
    ) -> Result<usize, EntityWriteError>;
}

#[cfg(any(windows, test))]
fn read_u32(port: &mut impl EntityMemoryPort, addr: u32) -> Option<u32> {
    let mut b = [0u8; 4];
    port.read_bytes(addr, &mut b).then(|| u32::from_le_bytes(b))
}

#[cfg(any(windows, test))]
fn resolve_entity_field_address(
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
                NationField::GameImportance => 1366,
                NationField::Economy => 1368,
                NationField::YearsToGainNationality => 1370,
            };
            n.object.checked_add(off).ok_or_else(inv)
        }
        (ResolvedEntityAnchor::Competition(c), EntityField::Competition(cf)) => {
            let off: u32 = match cf {
                CompetitionField::Reputation => 60,
            };
            c.object.checked_add(off).ok_or_else(inv)
        }
        _ => Err(EntityWriteError::TargetFieldMismatch(field)),
    }
}

#[cfg(any(windows, test))]
fn read_entity_field(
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
            | ClubField::AverageAttendance
            | ClubField::MinAttendance
            | ClubField::MaxAttendance,
        )
        | EntityField::Staff(StaffField::ContractWeeklyWage) => {
            let mut b = [0u8; 4];
            port.read_bytes(addr, &mut b)
                .then(|| (i32::from_le_bytes(b), RawFieldBytes::U32(b)))
        }
        EntityField::Staff(StaffField::ContractExpiryDate) => {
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
            | ClubField::Morale,
        )
        | EntityField::Stadium(
            StadiumField::PitchCondition | StadiumField::Decay | StadiumField::Extras,
        ) => {
            let mut b = [0u8; 1];
            port.read_bytes(addr, &mut b)
                .then(|| (i32::from(b[0]), RawFieldBytes::U8(b[0])))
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
            | StaffField::Personality(_),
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
            NationField::YouthRating | NationField::GameImportance | NationField::Economy,
        ) => {
            let mut b = [0u8; 1];
            port.read_bytes(addr, &mut b)
                .then(|| (i32::from(b[0]), RawFieldBytes::U8(b[0])))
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
fn encode_entity_field(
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
            | ClubField::AverageAttendance
            | ClubField::MinAttendance
            | ClubField::MaxAttendance,
        )
        | EntityField::Staff(StaffField::ContractWeeklyWage) => {
            RawFieldBytes::U32(value.to_le_bytes())
        }
        EntityField::Staff(StaffField::ContractExpiryDate) => {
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
            | ClubField::Morale,
        )
        | EntityField::Stadium(
            StadiumField::PitchCondition | StadiumField::Decay | StadiumField::Extras,
        ) => RawFieldBytes::U8(value as u8),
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
            | StaffField::Personality(_),
        ) => RawFieldBytes::U8(value as u8),
        EntityField::Staff(_) => RawFieldBytes::U8(((value as u8).saturating_mul(5)).clamp(1, 100)),
        EntityField::Stadium(
            StadiumField::Capacity
            | StadiumField::SeatingCapacity
            | StadiumField::ExpansionCapacity,
        ) => RawFieldBytes::U32(encode_stadium_cap_mode3(value, addr).to_le_bytes()),
        EntityField::Nation(
            NationField::YouthRating | NationField::GameImportance | NationField::Economy,
        ) => RawFieldBytes::U8(value as u8),
        EntityField::Nation(NationField::YearsToGainNationality) => {
            RawFieldBytes::U8((value as i8) as u8)
        }
        EntityField::Competition(CompetitionField::Reputation) => {
            RawFieldBytes::U16(encode_pa_mode3(value as i16, addr).to_le_bytes())
        }
    })
}

/// Executes a 3-phase fail-closed Club/Staff/Stadium live write transaction.
#[cfg(any(windows, test))]
pub(crate) fn execute_entity_batch(
    port: &mut impl EntityMemoryPort,
    anchor: ResolvedEntityAnchor,
    batch: &EntityPatchBatch,
) -> Result<EntityApplyReport, EntityWriteError> {
    // Phase 1: Re-verify live state & CAS every field BEFORE writing a single byte.
    port.verify_entity_live_state(anchor)?;
    let mut plan = Vec::with_capacity(batch.patches().len());
    for patch in batch.patches() {
        let addr = resolve_entity_field_address(port, anchor, patch.field())?;
        let (observed, old_raw) = read_entity_field(port, patch.field(), addr)
            .ok_or(EntityWriteError::MemoryRegionInvalid(patch.field()))?;
        if observed != patch.expected_old() {
            return Err(EntityWriteError::StaleValue {
                field: patch.field(),
                expected: patch.expected_old(),
                observed,
            });
        }
        let new_raw = encode_entity_field(patch.field(), patch.proposed_new(), addr)?;
        plan.push((patch, addr, old_raw, new_raw));
    }

    // Phase 2: Write each field sequentially and verify readback immediately.
    let mut applied = Vec::with_capacity(plan.len());
    for (patch, addr, old_raw, new_raw) in plan {
        let slice = new_raw.as_slice();
        let written = port.write_bytes(patch.field(), addr, slice)?;
        if written != slice.len() {
            return Err(EntityWriteError::WriteFailed {
                field: patch.field(),
                expected_bytes: slice.len(),
                written_bytes: written,
            });
        }
        let (readback, _) = read_entity_field(port, patch.field(), addr)
            .ok_or(EntityWriteError::MemoryRegionInvalid(patch.field()))?;
        if readback != patch.proposed_new() {
            return Err(EntityWriteError::ReadbackMismatch {
                field: patch.field(),
                expected: patch.proposed_new(),
                readback,
            });
        }
        applied.push(AppliedEntityField {
            field: patch.field(),
            old_decoded: patch.expected_old(),
            new_decoded: patch.proposed_new(),
            old_raw,
            new_raw,
        });
    }

    // Phase 3: Final live-state integrity check.
    port.verify_entity_live_state(anchor)?;

    let fields_applied = applied.len();
    Ok(EntityApplyReport {
        target: batch.target(),
        fields_applied,
        receipt: EntityCompensationReceipt {
            generation: batch.generation(),
            target: batch.target(),
            applied,
        },
    })
}

/// Restores exact pre-write bytes recorded in an [`EntityCompensationReceipt`].
#[cfg(any(windows, test))]
pub(crate) fn execute_entity_compensation(
    port: &mut impl EntityMemoryPort,
    anchor: ResolvedEntityAnchor,
    receipt: &EntityCompensationReceipt,
) -> Result<EntityApplyReport, EntityWriteError> {
    if receipt.applied.is_empty() {
        return Err(EntityWriteError::EmptyBatch);
    }
    port.verify_entity_live_state(anchor)?;

    // CAS check: confirm game has not mutated any field since we wrote it.
    let mut plan = Vec::with_capacity(receipt.applied.len());
    for item in receipt.applied.iter().rev() {
        let addr = resolve_entity_field_address(port, anchor, item.field)?;
        let (observed, raw_now) = read_entity_field(port, item.field, addr)
            .ok_or(EntityWriteError::MemoryRegionInvalid(item.field))?;
        if raw_now != item.new_raw || observed != item.new_decoded {
            return Err(EntityWriteError::StaleValue {
                field: item.field,
                expected: item.new_decoded,
                observed,
            });
        }
        plan.push((item, addr));
    }

    let mut restored = Vec::with_capacity(plan.len());
    for (item, addr) in plan {
        let slice = item.old_raw.as_slice();
        let written = port.write_bytes(item.field, addr, slice)?;
        if written != slice.len() {
            return Err(EntityWriteError::WriteFailed {
                field: item.field,
                expected_bytes: slice.len(),
                written_bytes: written,
            });
        }
        let (readback, raw_after) = read_entity_field(port, item.field, addr)
            .ok_or(EntityWriteError::MemoryRegionInvalid(item.field))?;
        if raw_after != item.old_raw || readback != item.old_decoded {
            return Err(EntityWriteError::ReadbackMismatch {
                field: item.field,
                expected: item.old_decoded,
                readback,
            });
        }
        restored.push(AppliedEntityField {
            field: item.field,
            old_decoded: item.new_decoded,
            new_decoded: item.old_decoded,
            old_raw: item.new_raw,
            new_raw: item.old_raw,
        });
    }

    port.verify_entity_live_state(anchor)?;
    let fields_applied = restored.len();
    Ok(EntityApplyReport {
        target: receipt.target(),
        fields_applied,
        receipt: EntityCompensationReceipt {
            generation: receipt.generation(),
            target: receipt.target(),
            applied: restored,
        },
    })
}

#[cfg(test)]
mod tests {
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
                EntityFieldPatch::new(EntityField::Club(ClubField::YouthFacilities), 16, 20)
                    .unwrap(),
                EntityFieldPatch::new(EntityField::Club(ClubField::Reputation), 5_300, 8_500)
                    .unwrap(),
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
        mem.put(staff_base + 8, &attr_ptr.to_le_bytes());
        mem.put(staff_base + 82, &165i16.to_le_bytes());
        mem.put(staff_base + 84, &170i16.to_le_bytes());
        mem.put(attr_ptr + 66, &[55u8]); // Attacking = 11 (11*5)
        mem.put(attr_ptr + 44, &[15u8]); // WorkingWithYoungsters = 15 (direct)
        mem.put(person + 112, &pers_ptr.to_le_bytes());
        mem.put(pers_ptr + 32, &[12, 14, 15, 16, 17, 18, 19, 5]);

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
            ],
            true,
        )
        .unwrap();

        let before = mem.bytes.clone();
        let report = execute_entity_batch(&mut mem, anchor, &batch).unwrap();
        assert_eq!(report.fields_applied, 4);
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
}
