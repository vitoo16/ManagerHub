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

/// Verified FM2013 live Club fields (21 fields: Finances, Sugar Daddy, Embargo, Debts, Facilities, Status, Reputation, Morale, Attendance).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClubField {
    BalanceGbp,
    RemainingTransferBudget,
    SeasonTransferBudget,
    TransferRevenuePct,
    WeeklyWageBudget,
    MaxWageGbp,
    SugarDaddy,
    TransferEmbargoEndDate,
    DebtAmount(u8),
    TrainingFacilities,
    YouthFacilities,
    YouthRecruitment,
    JuniorCoaching,
    CorporateFacilities,
    Reputation,
    Status,
    ChairmanStatus,
    Morale,
    AverageAttendance,
    MinAttendance,
    MaxAttendance,
}

impl ClubField {
    pub const fn valid_range(self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::BalanceGbp => -2_000_000_000..=2_000_000_000,
            Self::RemainingTransferBudget | Self::SeasonTransferBudget | Self::DebtAmount(_) => {
                0..=2_000_000_000
            }
            Self::TransferRevenuePct => 0..=100,
            Self::WeeklyWageBudget => 0..=100_000_000,
            Self::MaxWageGbp => 0..=10_000_000,
            Self::SugarDaddy => 0..=3,
            Self::TransferEmbargoEndDate => 19_010_101..=22_001_231,
            Self::Status => 1..=3,
            Self::ChairmanStatus => 0..=10_000,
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

/// Verified FM2013 live Staff Role proficiency byte (`*(person + 316) + 0..=9`, `1..=20`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StaffRoleField {
    Manager,
    AssistantManager,
    Coach,
    Physio,
    Scout,
    GoalkeepingCoach,
    FitnessCoach,
    Chairman,
    DirectorOfFootball,
    HeadOfYouthDevelopment,
}

impl StaffRoleField {
    pub const fn block_index(self) -> u32 {
        match self {
            Self::Manager => 0,
            Self::AssistantManager => 1,
            Self::Coach => 2,
            Self::Physio => 3,
            Self::Scout => 4,
            Self::GoalkeepingCoach => 5,
            Self::FitnessCoach => 6,
            Self::Chairman => 7,
            Self::DirectorOfFootball => 8,
            Self::HeadOfYouthDevelopment => 9,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "role_manager" => Some(Self::Manager),
            "role_assistant_manager" => Some(Self::AssistantManager),
            "role_coach" => Some(Self::Coach),
            "role_physio" => Some(Self::Physio),
            "role_scout" => Some(Self::Scout),
            "role_goalkeeping_coach" => Some(Self::GoalkeepingCoach),
            "role_fitness_coach" => Some(Self::FitnessCoach),
            "role_chairman" => Some(Self::Chairman),
            "role_director_of_football" => Some(Self::DirectorOfFootball),
            "role_head_of_youth_development" => Some(Self::HeadOfYouthDevelopment),
            _ => None,
        }
    }
}

/// Verified FM2013 live Staff fields (43 fields: CA/PA, 3 Reps, 18 NON_PLAYING_DATA, 8 Personality, 10 Roles, 2 Contract).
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
    // Staff Role Proficiencies (10)
    Role(StaffRoleField),
    // Primary Contract (2)
    ContractWeeklyWage,
    ContractExpiryDate,
    // Person Spoken Languages & Relations (2 indexed flat-byte families)
    LanguageFluency(u8),
    RelationStrength(u8),
}

impl StaffField {
    pub const fn valid_range(self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::CurrentAbility | Self::PotentialAbility => 1..=200,
            Self::HomeReputation | Self::CurrentReputation | Self::WorldReputation => 0..=10_000,
            Self::ContractWeeklyWage => 0..=5_000_000,
            Self::ContractExpiryDate => 19_010_101..=22_001_231,
            Self::LanguageFluency(_) => 1..=10,
            Self::RelationStrength(_) => 1..=100,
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
            other => {
                if let Some(idx) = other
                    .strip_prefix("lang_fluency:")
                    .and_then(|s| s.parse::<u8>().ok())
                    .filter(|&i| i < 16)
                {
                    return Some(Self::LanguageFluency(idx));
                }
                if let Some(idx) = other
                    .strip_prefix("rel_strength:")
                    .and_then(|s| s.parse::<u8>().ok())
                    .filter(|&i| i < 64)
                {
                    return Some(Self::RelationStrength(idx));
                }
                StaffRoleField::from_key(other)
                    .map(Self::Role)
                    .or_else(|| PersonalityField::from_key(other).map(Self::Personality))
            }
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

/// Verified FM2013 live Nation fields (10 fields: Youth Rating, Development, Importance, Economy, FA metrics, Nationality Years, FIFA Rank/Score).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NationField {
    YouthRating,
    Development,
    GameImportance,
    LeagueImportance,
    Economy,
    FaFinancialPower,
    YearsToGainNationality,
    FaPatience,
    FifaPosition,
    FifaScore,
}

impl NationField {
    pub const fn valid_range(self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::YouthRating => 1..=200,
            Self::Development => 1..=3,
            Self::GameImportance | Self::LeagueImportance => 1..=4,
            Self::Economy => 1..=20,
            Self::FaFinancialPower | Self::FaPatience => 0..=20,
            Self::YearsToGainNationality => 0..=50,
            Self::FifaPosition => 1..=220,
            Self::FifaScore => 0..=2_500,
        }
    }
}

/// Verified FM2013 live Competition fields (Reputation `1..=200` mode-3 at `+60`, PreviousReputation `0..=200` at `+62`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompetitionField {
    Reputation,
    PreviousReputation,
}

impl CompetitionField {
    pub const fn valid_range(self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::Reputation => 1..=200,
            Self::PreviousReputation => 0..=200,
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
pub(crate) struct AppliedEntityField {
    pub(crate) field: EntityField,
    pub(crate) old_decoded: i32,
    pub(crate) new_decoded: i32,
    pub(crate) old_raw: RawFieldBytes,
    pub(crate) new_raw: RawFieldBytes,
}

/// Opaque receipt storing exact pre-write raw bytes for bit-exact Undo on Club/Staff/Stadium.
#[derive(Clone, PartialEq, Eq)]
pub struct EntityCompensationReceipt {
    pub(crate) generation: u64,
    pub(crate) target: EntityTarget,
    pub(crate) applied: Vec<AppliedEntityField>,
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
mod codec;
#[cfg(any(windows, test))]
use codec::{encode_entity_field, read_entity_field, resolve_entity_field_address};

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
mod tests;
