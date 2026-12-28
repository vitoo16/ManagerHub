//! Fail-closed, typestate FM2013 live memory writer engine.
//!
//! No `unsafe` code, raw pointers, or raw OS handles exist in this module.
//! All memory writes flow through an explicit typestate pipeline:
//! [`DraftPatchSet`] → [`ReviewedPatchSet`] → [`ConfirmedPatchSet`] → [`ApplyReport`].
//!
//! Supported fields on exact verified FM2013 `13.3.3f359652` in [`ObservationMode::EditorPreview`]:
//! - All 49 ordinary player attributes (`u8` scaled `display * 5`, display `1..=20`)
//! - All 15 position familiarity ratings (`u8`, `0..=20`)
//! - Current Ability & Potential Ability (`i16` mode-3 encoded `u16`, `1..=200`)
//! - All 5 hidden attributes (`u8` scaled `display * 5`, display `1..=20`)
//! - All 8 personality attributes (`u8` via verified indirect block, `1..=20`)
//! - Home / Current / World Reputations (`i16`, `0..=10_000`)
//! - Physical Vitals (`weight_kg` `0..=200`, `height_cm` `0..=250`)
//! - International Caps & Goals (`int_caps`, `u21_caps`, `int_goals`, `u21_goals`, `u8` `0..=255`)

#[cfg(any(windows, test))]
use crate::ObjectAnchor;
use crate::{
    AttributeDefinition, CandidateKind, LiveError, Observation, ObservationMode, PositionDefinition,
};
use std::{collections::BTreeSet, fmt, num::NonZeroU32};

mod codec;
pub mod entity_writer;
pub(crate) use codec::RawFieldBytes;
#[cfg(any(windows, test))]
use codec::{encode_field_value, read_decoded_field, resolve_field_address};

/// Exact FM2013 build string admitted by the live writer.
pub const SUPPORTED_LIVE_WRITE_BUILD: &str = "13.3.3f359652";

/// Total number of verified, CAS-checked, bit-exact reversible live-writable fields
/// across all FM2013 entity families (Player, Staff, Club, Stadium, Nation, Competition).
pub const VERIFIED_LIVE_FIELD_COUNT: usize = 164;

/// Verified FM2013 hidden playing attributes (`anchor.attr + HIDDEN_OFFSETS[i]`, scaled `×5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HiddenField {
    Dirtiness,
    Consistency,
    ImportantMatches,
    InjuryProneness,
    Versatility,
}

impl HiddenField {
    pub const ALL: [Self; 5] = [
        Self::Dirtiness,
        Self::Consistency,
        Self::ImportantMatches,
        Self::InjuryProneness,
        Self::Versatility,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Dirtiness => "dirtiness",
            Self::Consistency => "consistency",
            Self::ImportantMatches => "important_matches",
            Self::InjuryProneness => "injury_proneness",
            Self::Versatility => "versatility",
        }
    }

    pub const fn offset_index(self) -> usize {
        match self {
            Self::Dirtiness => 0,
            Self::Consistency => 1,
            Self::ImportantMatches => 2,
            Self::InjuryProneness => 3,
            Self::Versatility => 4,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        let bare = key.strip_prefix("hidden:").unwrap_or(key);
        match bare {
            "dirtiness" => Some(Self::Dirtiness),
            "consistency" => Some(Self::Consistency),
            "important_matches" | "importantMatches" => Some(Self::ImportantMatches),
            "injury_proneness" | "injuryProneness" => Some(Self::InjuryProneness),
            "versatility" => Some(Self::Versatility),
            _ => None,
        }
    }
}

/// Verified FM2013 personality attributes (`*(anchor.person + 112) + 32 + index`, raw `1..=20`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PersonalityField {
    Adaptability,
    Ambition,
    Loyalty,
    Pressure,
    Professionalism,
    Sportsmanship,
    Temperament,
    Controversy,
}

impl PersonalityField {
    pub const ALL: [Self; 8] = [
        Self::Adaptability,
        Self::Ambition,
        Self::Loyalty,
        Self::Pressure,
        Self::Professionalism,
        Self::Sportsmanship,
        Self::Temperament,
        Self::Controversy,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Adaptability => "adaptability",
            Self::Ambition => "ambition",
            Self::Loyalty => "loyalty",
            Self::Pressure => "pressure",
            Self::Professionalism => "professionalism",
            Self::Sportsmanship => "sportsmanship",
            Self::Temperament => "temperament",
            Self::Controversy => "controversy",
        }
    }

    pub const fn block_index(self) -> u32 {
        match self {
            Self::Adaptability => 0,
            Self::Ambition => 1,
            Self::Loyalty => 2,
            Self::Pressure => 3,
            Self::Professionalism => 4,
            Self::Sportsmanship => 5,
            Self::Temperament => 6,
            Self::Controversy => 7,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        let bare = key.strip_prefix("personality:").unwrap_or(key);
        match bare {
            "adaptability" => Some(Self::Adaptability),
            "ambition" => Some(Self::Ambition),
            "loyalty" => Some(Self::Loyalty),
            "pressure" => Some(Self::Pressure),
            "professionalism" => Some(Self::Professionalism),
            "sportsmanship" => Some(Self::Sportsmanship),
            "temperament" => Some(Self::Temperament),
            "controversy" => Some(Self::Controversy),
            _ => None,
        }
    }
}

/// Verified FM2013 player reputation fields (`anchor.base + 330/332/334`, `i16` `0..=10_000`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReputationField {
    Home,
    Current,
    World,
}

impl ReputationField {
    pub const ALL: [Self; 3] = [Self::Home, Self::Current, Self::World];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Home => "home_reputation",
            Self::Current => "current_reputation",
            Self::World => "world_reputation",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "home_reputation" | "homeReputation" => Some(Self::Home),
            "current_reputation" | "currentReputation" => Some(Self::Current),
            "world_reputation" | "worldReputation" => Some(Self::World),
            _ => None,
        }
    }
}

/// Strongly-typed player field supported by the live writer (94 verified FM2013 live fields).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LiveField {
    /// One of the 49 ordinary FM2013 attribute keys (e.g. `"passing"`, `"finishing"`).
    Attribute(String),
    /// One of the 15 native position familiarity codes (e.g. `"ST"`, `"MC"`, `"GK"`).
    Position(String),
    /// Player Current Ability (`1..=200`, mode-3 encoded in live memory).
    CurrentAbility,
    /// Player Potential Ability (`1..=200`, mode-3 encoded in live memory).
    PotentialAbility,
    /// One of the 5 hidden playing attributes (`1..=20`, scaled `×5`).
    Hidden(HiddenField),
    /// One of the 8 personality attributes (`1..=20`, indirect block).
    Personality(PersonalityField),
    /// Home / Current / World reputation (`0..=10_000`, `i16` LE).
    Reputation(ReputationField),
    /// Weight in kg (`0..=200`, `i16` LE).
    WeightKg,
    /// Height in cm (`0..=250`, `i16` LE).
    HeightCm,
    /// Senior international caps (`0..=255`, `u8`).
    IntCaps,
    /// U21 international caps (`0..=255`, `u8`).
    U21Caps,
    /// Senior international goals (`0..=255`, `u8`).
    IntGoals,
    /// U21 international goals (`0..=255`, `u8`).
    U21Goals,
    /// Match condition (`0..=10_000`, `i16` LE; `10_000` = `100.0%`).
    Condition,
    /// Match sharpness / fitness (`0..=10_000`, `i16` LE; `10_000` = `100.0%`).
    MatchSharpness,
    /// Jadedness (`-10_000..=10_000`, `i16` LE; lower = fresher).
    Jadedness,
    /// Morale (`1..=20`, `u8`).
    Morale,
    /// Market value in GBP (`0..=2_000_000_000`, `i32` LE).
    MarketValue,
    /// Club asking price in GBP (`-1..=2_000_000_000`, `i32` LE; `-1` = unset).
    AskingPrice,
    /// Primary contract weekly wage in GBP (`0..=5_000_000`, `i32` LE via verified contract vector).
    WeeklyWage,
    /// Primary contract squad number (`1..=99`, `u8` via verified contract vector).
    SquadNumber,
    /// Primary contract expiry date encoded as `YYYYMMDD` (`19010101..=22001231`, 4-byte SI date at `contract + 40`).
    ContractExpiryDate,
    /// Player Preferred Moves bitmask low 32 bits (`bits 0..=31`, `person + 276`, 4-byte LE).
    PreferredMovesLow,
    /// Player Preferred Moves bitmask high 32 bits (`bits 32..=63`, `person + 280`, 4-byte LE).
    PreferredMovesHigh,
    /// Primary active injury minimum remaining days (`*(base + 236) -> pi0 + 8`, `i16` LE, `0..=2_000`).
    PrimaryInjuryMinDays,
    /// Primary active injury extra remaining days (`*(base + 236) -> pi0 + 10`, `i16` LE, `0..=2_000`).
    PrimaryInjuryExtraDays,
    /// Primary contract `MinimumFeeRelease` clause amount in GBP (`*(contract + 84)` `type == 0`, `+4`, `i32` LE).
    MinimumFeeReleaseClause,
    /// Player date of birth encoded as `YYYYMMDD` (`19400101..=20101231`, 4-byte SI date at `person + 80`).
    BirthDate,
    /// Primary contract squad status (`contract + 57`, `u8`, `0..=11`).
    ContractSquadStatus,
    /// Primary contract happiness (`contract + 60`, `i8`, `-100..=100`; `100` = completely happy).
    ContractHappiness,
}

impl LiveField {
    /// Parses a draft editor key into a strongly-typed [`LiveField`].
    pub fn from_draft_key(key: &str) -> Result<Self, WriteError> {
        match key {
            "CA" => Ok(Self::CurrentAbility),
            "PA" => Ok(Self::PotentialAbility),
            "weight_kg" | "weightKg" => Ok(Self::WeightKg),
            "height_cm" | "heightCm" => Ok(Self::HeightCm),
            "int_caps" | "intCaps" => Ok(Self::IntCaps),
            "u21_caps" | "u21Caps" => Ok(Self::U21Caps),
            "int_goals" | "intGoals" => Ok(Self::IntGoals),
            "u21_goals" | "u21Goals" => Ok(Self::U21Goals),
            "condition" => Ok(Self::Condition),
            "match_sharpness" | "matchSharpness" | "fitness" => Ok(Self::MatchSharpness),
            "jadedness" => Ok(Self::Jadedness),
            "morale" => Ok(Self::Morale),
            "market_value" | "marketValue" => Ok(Self::MarketValue),
            "asking_price" | "askingPrice" => Ok(Self::AskingPrice),
            "weekly_wage" | "weeklyWage" => Ok(Self::WeeklyWage),
            "squad_number" | "squadNumber" => Ok(Self::SquadNumber),
            "contract_expiry_date" | "contractExpiryDate" => Ok(Self::ContractExpiryDate),
            "ppm_low" | "preferred_moves_low" => Ok(Self::PreferredMovesLow),
            "ppm_high" | "preferred_moves_high" => Ok(Self::PreferredMovesHigh),
            "injury_min_days" | "primary_injury_min_days" => Ok(Self::PrimaryInjuryMinDays),
            "injury_extra_days" | "primary_injury_extra_days" => Ok(Self::PrimaryInjuryExtraDays),
            "min_fee_release" | "minimum_fee_release_clause" => Ok(Self::MinimumFeeReleaseClause),
            "birth_date" | "birthDate" | "dob" => Ok(Self::BirthDate),
            "squad_status" | "squadStatus" | "team_status" => Ok(Self::ContractSquadStatus),
            "contract_happiness" | "contractHappiness" => Ok(Self::ContractHappiness),
            other => {
                if let Some(hidden) = HiddenField::from_key(other) {
                    return Ok(Self::Hidden(hidden));
                }
                if let Some(personality) = PersonalityField::from_key(other) {
                    return Ok(Self::Personality(personality));
                }
                if let Some(reputation) = ReputationField::from_key(other) {
                    return Ok(Self::Reputation(reputation));
                }
                if let Some(code) = other.strip_prefix("pos:") {
                    if code.is_empty() || code.len() > 4 {
                        return Err(WriteError::UnsupportedField(key.to_owned()));
                    }
                    Ok(Self::Position(code.to_owned()))
                } else if !other.is_empty() && other.len() <= 64 {
                    Ok(Self::Attribute(other.to_owned()))
                } else {
                    Err(WriteError::UnsupportedField(key.to_owned()))
                }
            }
        }
    }

    /// Returns the canonical draft key representation used by the UI.
    pub fn to_draft_key(&self) -> String {
        match self {
            Self::Attribute(key) => key.clone(),
            Self::Position(code) => format!("pos:{code}"),
            Self::CurrentAbility => "CA".to_owned(),
            Self::PotentialAbility => "PA".to_owned(),
            Self::Hidden(field) => field.key().to_owned(),
            Self::Personality(field) => field.key().to_owned(),
            Self::Reputation(field) => field.key().to_owned(),
            Self::WeightKg => "weight_kg".to_owned(),
            Self::HeightCm => "height_cm".to_owned(),
            Self::IntCaps => "int_caps".to_owned(),
            Self::U21Caps => "u21_caps".to_owned(),
            Self::IntGoals => "int_goals".to_owned(),
            Self::U21Goals => "u21_goals".to_owned(),
            Self::Condition => "condition".to_owned(),
            Self::MatchSharpness => "match_sharpness".to_owned(),
            Self::Jadedness => "jadedness".to_owned(),
            Self::Morale => "morale".to_owned(),
            Self::MarketValue => "market_value".to_owned(),
            Self::AskingPrice => "asking_price".to_owned(),
            Self::WeeklyWage => "weekly_wage".to_owned(),
            Self::SquadNumber => "squad_number".to_owned(),
            Self::ContractExpiryDate => "contract_expiry_date".to_owned(),
            Self::PreferredMovesLow => "ppm_low".to_owned(),
            Self::PreferredMovesHigh => "ppm_high".to_owned(),
            Self::PrimaryInjuryMinDays => "injury_min_days".to_owned(),
            Self::PrimaryInjuryExtraDays => "injury_extra_days".to_owned(),
            Self::MinimumFeeReleaseClause => "min_fee_release".to_owned(),
            Self::BirthDate => "birth_date".to_owned(),
            Self::ContractSquadStatus => "squad_status".to_owned(),
            Self::ContractHappiness => "contract_happiness".to_owned(),
        }
    }

    pub fn valid_range(&self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::Attribute(_) | Self::Hidden(_) | Self::Personality(_) | Self::Morale => 1..=20,
            Self::Position(_) => 0..=20,
            Self::CurrentAbility | Self::PotentialAbility => 1..=200,
            Self::Reputation(_) | Self::Condition | Self::MatchSharpness => 0..=10_000,
            Self::Jadedness => -10_000..=10_000,
            Self::WeightKg => 0..=200,
            Self::HeightCm => 0..=250,
            Self::IntCaps | Self::U21Caps | Self::IntGoals | Self::U21Goals => 0..=255,
            Self::MarketValue => 0..=2_000_000_000,
            Self::AskingPrice => -1..=2_000_000_000,
            Self::WeeklyWage => 0..=5_000_000,
            Self::SquadNumber => 1..=99,
            Self::ContractExpiryDate => 19_010_101..=22_001_231,
            Self::PreferredMovesLow | Self::PreferredMovesHigh => i32::MIN..=i32::MAX,
            Self::PrimaryInjuryMinDays | Self::PrimaryInjuryExtraDays => 0..=2_000,
            Self::MinimumFeeReleaseClause => 0..=2_000_000_000,
            Self::BirthDate => 19_400_101..=20_101_231,
            Self::ContractSquadStatus => 0..=11,
            Self::ContractHappiness => -100..=100,
        }
    }
}

impl fmt::Display for LiveField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Attribute(key) => f.write_str(key),
            Self::Position(code) => write!(f, "pos:{code}"),
            Self::CurrentAbility => f.write_str("CA"),
            Self::PotentialAbility => f.write_str("PA"),
            Self::Hidden(field) => f.write_str(field.key()),
            Self::Personality(field) => f.write_str(field.key()),
            Self::Reputation(field) => f.write_str(field.key()),
            Self::WeightKg => f.write_str("weight_kg"),
            Self::HeightCm => f.write_str("height_cm"),
            Self::IntCaps => f.write_str("int_caps"),
            Self::U21Caps => f.write_str("u21_caps"),
            Self::IntGoals => f.write_str("int_goals"),
            Self::U21Goals => f.write_str("u21_goals"),
            Self::Condition => f.write_str("condition"),
            Self::MatchSharpness => f.write_str("match_sharpness"),
            Self::Jadedness => f.write_str("jadedness"),
            Self::Morale => f.write_str("morale"),
            Self::MarketValue => f.write_str("market_value"),
            Self::AskingPrice => f.write_str("asking_price"),
            Self::WeeklyWage => f.write_str("weekly_wage"),
            Self::SquadNumber => f.write_str("squad_number"),
            Self::ContractExpiryDate => f.write_str("contract_expiry_date"),
            Self::PreferredMovesLow => f.write_str("ppm_low"),
            Self::PreferredMovesHigh => f.write_str("ppm_high"),
            Self::PrimaryInjuryMinDays => f.write_str("injury_min_days"),
            Self::PrimaryInjuryExtraDays => f.write_str("injury_extra_days"),
            Self::MinimumFeeReleaseClause => f.write_str("min_fee_release"),
            Self::BirthDate => f.write_str("birth_date"),
            Self::ContractSquadStatus => f.write_str("squad_status"),
            Self::ContractHappiness => f.write_str("contract_happiness"),
        }
    }
}

/// Explicit failure modes for live writer validation and execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// User confirmation was not explicitly granted.
    ConsentRequired,
    /// Patch set contained no changes.
    EmptyPatchSet,
    /// Two patches targeted the same field for the same player.
    DuplicateField(LiveField),
    /// Proposed or expected value is outside the legal domain range.
    OutOfRange { field: LiveField, value: i32 },
    /// Patch attempted a no-op (`expected_old == proposed_new`).
    NoChange(LiveField),
    /// Proposed CA exceeds proposed or observed PA.
    AbilityExceedsPotential { ca: i32, pa: i32 },
    /// Field key is not in the verified FM2013 field catalogue.
    UnsupportedField(String),
    /// Build string or executable identity does not match `13.3.3f359652`.
    UnsupportedBuild,
    /// Live session is in Public / Realism mode; writes are Editor-only.
    ReadOnlyMode,
    /// Target entity class is unsupported (e.g. non-Player) or missing from index.
    UnsupportedTarget,
    /// Session ticket expired, process changed, career changed, or FM is mid-load/save.
    SessionInvalid(LiveError),
    /// Live memory value did not match `expected_old` (Compare-and-Swap guard).
    StaleValue {
        field: LiveField,
        expected: i32,
        observed: i32,
    },
    /// Target memory region was unreadable, non-writable, or pointer arithmetic overflowed.
    MemoryRegionInvalid(LiveField),
    /// OS write call failed or wrote fewer bytes than required.
    WriteFailed {
        field: LiveField,
        expected_bytes: usize,
        written_bytes: usize,
    },
    /// Immediate post-write readback did not match the requested value.
    ReadbackMismatch {
        field: LiveField,
        expected: i32,
        observed: Option<i32>,
    },
    /// Operation was cancelled before writing started or between fields.
    Cancelled,
    /// Platform does not support Windows live process memory operations.
    UnsupportedPlatform,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConsentRequired => f.write_str("explicit user confirmation is required"),
            Self::EmptyPatchSet => f.write_str("patch set is empty"),
            Self::DuplicateField(field) => write!(f, "duplicate patch for field {field}"),
            Self::OutOfRange { field, value } => {
                write!(f, "value {value} is out of range for {field}")
            }
            Self::NoChange(field) => write!(f, "no change requested for {field}"),
            Self::AbilityExceedsPotential { ca, pa } => {
                write!(f, "proposed CA ({ca}) exceeds PA ({pa})")
            }
            Self::UnsupportedField(field) => write!(f, "unsupported live write field: {field}"),
            Self::UnsupportedBuild => f.write_str("unsupported FM2013 build for live write"),
            Self::ReadOnlyMode => f.write_str("live writes require Editor Preview mode"),
            Self::UnsupportedTarget => f.write_str("target player is unavailable or unsupported"),
            Self::SessionInvalid(err) => write!(f, "live session is no longer valid: {err:?}"),
            Self::StaleValue {
                field,
                expected,
                observed,
            } => write!(
                f,
                "stale live value for {field}: expected {expected}, observed {observed}"
            ),
            Self::MemoryRegionInvalid(field) => {
                write!(
                    f,
                    "target memory region is invalid or non-writable for {field}"
                )
            }
            Self::WriteFailed {
                field,
                expected_bytes,
                written_bytes,
            } => write!(
                f,
                "write failed for {field}: wrote {written_bytes}/{expected_bytes} bytes"
            ),
            Self::ReadbackMismatch {
                field,
                expected,
                observed,
            } => write!(
                f,
                "post-write readback mismatch for {field}: expected {expected}, observed {observed:?}"
            ),
            Self::Cancelled => f.write_str("live write cancelled"),
            Self::UnsupportedPlatform => f.write_str("live memory writes are Windows-only"),
        }
    }
}

impl std::error::Error for WriteError {}

/// Single validated field change request (range and non-no-op checked at construction).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldPatch {
    field: LiveField,
    expected_old: i32,
    proposed_new: i32,
}

impl FieldPatch {
    /// Constructs a validated patch after checking field bounds and rejecting no-ops.
    pub fn new(field: LiveField, expected_old: i32, proposed_new: i32) -> Result<Self, WriteError> {
        let range = field.valid_range();
        if !range.contains(&expected_old) {
            return Err(WriteError::OutOfRange {
                field,
                value: expected_old,
            });
        }
        if !range.contains(&proposed_new) {
            return Err(WriteError::OutOfRange {
                field,
                value: proposed_new,
            });
        }
        if expected_old == proposed_new {
            return Err(WriteError::NoChange(field));
        }
        Ok(Self {
            field,
            expected_old,
            proposed_new,
        })
    }

    pub fn field(&self) -> &LiveField {
        &self.field
    }

    pub const fn expected_old(&self) -> i32 {
        self.expected_old
    }

    pub const fn proposed_new(&self) -> i32 {
        self.proposed_new
    }
}

/// Stage 1 typestate: a deduplicated, range-checked draft batch for one player UID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftPatchSet {
    uid: NonZeroU32,
    patches: Vec<FieldPatch>,
}

impl DraftPatchSet {
    /// Builds a validated batch for one player, rejecting empty sets and duplicate fields.
    pub fn new(uid: NonZeroU32, patches: Vec<FieldPatch>) -> Result<Self, WriteError> {
        if patches.is_empty() {
            return Err(WriteError::EmptyPatchSet);
        }
        let mut seen = BTreeSet::new();
        let mut proposed_ca = None;
        let mut proposed_pa = None;
        for patch in &patches {
            if !seen.insert(patch.field().clone()) {
                return Err(WriteError::DuplicateField(patch.field().clone()));
            }
            match patch.field() {
                LiveField::CurrentAbility => proposed_ca = Some(patch.proposed_new()),
                LiveField::PotentialAbility => proposed_pa = Some(patch.proposed_new()),
                _ => {}
            }
        }
        if let (Some(ca), Some(pa)) = (proposed_ca, proposed_pa)
            && ca > pa
        {
            return Err(WriteError::AbilityExceedsPotential { ca, pa });
        }
        Ok(Self { uid, patches })
    }

    pub const fn uid(&self) -> NonZeroU32 {
        self.uid
    }

    pub fn patches(&self) -> &[FieldPatch] {
        &self.patches
    }

    /// Transitions to [`ReviewedPatchSet`] after validating build, mode, target entity,
    /// field catalogue membership, and CA <= PA invariants against the active observation.
    pub fn review_against(self, observation: &Observation) -> Result<ReviewedPatchSet, WriteError> {
        if observation.build() != SUPPORTED_LIVE_WRITE_BUILD {
            return Err(WriteError::UnsupportedBuild);
        }
        if observation.roster().mode() != ObservationMode::EditorPreview {
            return Err(WriteError::ReadOnlyMode);
        }
        if observation.ticket().expired() {
            return Err(WriteError::SessionInvalid(LiveError::ChangingDate));
        }
        let player = observation
            .roster()
            .player(self.uid.get())
            .ok_or(WriteError::UnsupportedTarget)?;
        if !matches!(
            player.kind(),
            CandidateKind::Player | CandidateKind::PlayerStaff
        ) {
            return Err(WriteError::UnsupportedTarget);
        }
        let roster = observation.roster();
        for patch in &self.patches {
            match patch.field() {
                LiveField::Attribute(key) => {
                    if !roster
                        .attribute_definitions()
                        .iter()
                        .any(|def| def.key() == key)
                    {
                        return Err(WriteError::UnsupportedField(key.clone()));
                    }
                }
                LiveField::Position(code) => {
                    if !roster
                        .position_definitions()
                        .iter()
                        .any(|def| def.native_code() == code)
                    {
                        return Err(WriteError::UnsupportedField(format!("pos:{code}")));
                    }
                }
                LiveField::CurrentAbility
                | LiveField::PotentialAbility
                | LiveField::Hidden(_)
                | LiveField::Personality(_)
                | LiveField::Reputation(_)
                | LiveField::WeightKg
                | LiveField::HeightCm
                | LiveField::IntCaps
                | LiveField::U21Caps
                | LiveField::IntGoals
                | LiveField::U21Goals
                | LiveField::Condition
                | LiveField::MatchSharpness
                | LiveField::Jadedness
                | LiveField::Morale
                | LiveField::MarketValue
                | LiveField::AskingPrice
                | LiveField::WeeklyWage
                | LiveField::SquadNumber
                | LiveField::ContractExpiryDate
                | LiveField::PreferredMovesLow
                | LiveField::PreferredMovesHigh
                | LiveField::PrimaryInjuryMinDays
                | LiveField::PrimaryInjuryExtraDays
                | LiveField::MinimumFeeReleaseClause
                | LiveField::BirthDate
                | LiveField::ContractSquadStatus
                | LiveField::ContractHappiness => {}
            }
        }
        if let Some(ability) = player.editor_values().and_then(|v| v.ability()) {
            let final_ca = self
                .patches
                .iter()
                .find(|p| p.field() == &LiveField::CurrentAbility)
                .map_or(i32::from(ability.current_ability), FieldPatch::proposed_new);
            let final_pa = self
                .patches
                .iter()
                .find(|p| p.field() == &LiveField::PotentialAbility)
                .map_or(
                    i32::from(ability.potential_ability),
                    FieldPatch::proposed_new,
                );
            if final_pa > 0 && final_ca > final_pa {
                return Err(WriteError::AbilityExceedsPotential {
                    ca: final_ca,
                    pa: final_pa,
                });
            }
        }
        Ok(ReviewedPatchSet {
            generation: observation.ticket().generation(),
            uid: self.uid,
            patches: self.patches,
        })
    }
}

/// Stage 2 typestate: validated against the active observation; requires explicit user consent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewedPatchSet {
    generation: u64,
    uid: NonZeroU32,
    patches: Vec<FieldPatch>,
}

impl ReviewedPatchSet {
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub const fn uid(&self) -> NonZeroU32 {
        self.uid
    }

    pub fn patches(&self) -> &[FieldPatch] {
        &self.patches
    }

    /// Transitions to [`ConfirmedPatchSet`] only when `user_confirmed` is explicitly `true`.
    pub fn confirm(self, user_confirmed: bool) -> Result<ConfirmedPatchSet, WriteError> {
        if !user_confirmed {
            return Err(WriteError::ConsentRequired);
        }
        Ok(ConfirmedPatchSet {
            generation: self.generation,
            uid: self.uid,
            patches: self.patches,
        })
    }
}

/// Stage 3 typestate: reviewed and explicitly confirmed by the user; executable by [`Observation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmedPatchSet {
    generation: u64,
    uid: NonZeroU32,
    patches: Vec<FieldPatch>,
}

impl ConfirmedPatchSet {
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub const fn uid(&self) -> NonZeroU32 {
        self.uid
    }

    pub fn patches(&self) -> &[FieldPatch] {
        &self.patches
    }
}

/// Opaque, bit-exact original-value record kept inside `fm-live` so GPUI can request
/// exact compensating undo without ever seeing raw memory bytes or addresses.
#[derive(Clone, PartialEq, Eq)]
pub struct AppliedField {
    field: LiveField,
    before_display: i32,
    after_display: i32,
    before_raw: RawFieldBytes,
    after_raw: RawFieldBytes,
}

impl fmt::Debug for AppliedField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppliedField")
            .field("field", &self.field)
            .field("before_display", &self.before_display)
            .field("after_display", &self.after_display)
            .finish_non_exhaustive()
    }
}

impl AppliedField {
    pub fn field(&self) -> &LiveField {
        &self.field
    }

    pub const fn before_display(&self) -> i32 {
        self.before_display
    }

    pub const fn after_display(&self) -> i32 {
        self.after_display
    }
}

/// Opaque compensating-undo receipt bound to the exact session generation and player UID.
#[derive(Clone, PartialEq, Eq)]
pub struct CompensationReceipt {
    generation: u64,
    uid: NonZeroU32,
    fields: Vec<AppliedField>,
}

impl fmt::Debug for CompensationReceipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompensationReceipt")
            .field("generation", &self.generation)
            .field("uid", &self.uid)
            .field("field_count", &self.fields.len())
            .finish()
    }
}

impl CompensationReceipt {
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub const fn uid(&self) -> NonZeroU32 {
        self.uid
    }

    pub fn fields(&self) -> &[AppliedField] {
        &self.fields
    }
}

/// Truthful result of a live write batch, distinguishing complete success from partial failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyReport {
    uid: NonZeroU32,
    generation: u64,
    applied: Vec<AppliedField>,
    failure: Option<WriteError>,
}

impl ApplyReport {
    pub const fn uid(&self) -> NonZeroU32 {
        self.uid
    }

    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub fn applied(&self) -> &[AppliedField] {
        &self.applied
    }

    pub fn failure(&self) -> Option<&WriteError> {
        self.failure.as_ref()
    }

    pub fn is_complete(&self) -> bool {
        self.failure.is_none()
    }

    /// Produces a compensating undo receipt for all fields that were written,
    /// preserving their exact pre-write raw bytes (including attribute rounding residue).
    pub fn compensation_receipt(&self) -> Option<CompensationReceipt> {
        (!self.applied.is_empty()).then(|| CompensationReceipt {
            generation: self.generation,
            uid: self.uid,
            fields: self.applied.clone(),
        })
    }
}

/// Sans-IO boundary implemented by the Win32 backend and in-memory unit test doubles.
#[cfg(any(windows, test))]
pub(crate) trait LiveMemoryPort {
    /// Verifies process identity, image base, career marker, RootIncarnation,
    /// `LOAD_UTILITY`/`SAVE_UTILITY` idle state, and target player anchor.
    fn verify_live_state(&mut self, anchor: &ObjectAnchor) -> Result<(), WriteError>;

    /// Reads exact bytes from target live memory.
    fn read_bytes(&mut self, address: u32, buf: &mut [u8]) -> bool;

    /// Verifies target memory region is committed & writable, writes `bytes`,
    /// and returns exact bytes written.
    fn write_bytes(
        &mut self,
        field: &LiveField,
        address: u32,
        bytes: &[u8],
    ) -> Result<usize, WriteError>;
}

/// Executes a confirmed patch batch against any [`LiveMemoryPort`].
///
/// Fails closed before any write if live state or expected old values mismatch.
/// Stops immediately on mid-batch error and returns all applied fields honestly.
#[cfg(any(windows, test))]
pub(crate) fn execute_confirmed_batch(
    port: &mut impl LiveMemoryPort,
    anchor: &ObjectAnchor,
    attributes: &[AttributeDefinition],
    positions: &[PositionDefinition],
    confirmed: &ConfirmedPatchSet,
) -> Result<ApplyReport, WriteError> {
    port.verify_live_state(anchor)?;

    // Phase 1: pre-resolve every address and verify CAS expected_old BEFORE writing a single byte.
    let mut plan = Vec::with_capacity(confirmed.patches.len());
    for patch in &confirmed.patches {
        let address = resolve_field_address(port, patch.field(), anchor, attributes, positions)?;
        let (observed, before_raw) = read_decoded_field(port, patch.field(), address)
            .ok_or_else(|| WriteError::MemoryRegionInvalid(patch.field().clone()))?;
        if observed != patch.expected_old() {
            return Err(WriteError::StaleValue {
                field: patch.field().clone(),
                expected: patch.expected_old(),
                observed,
            });
        }
        let target_raw = encode_field_value(patch.field(), patch.proposed_new(), address)?;
        plan.push((patch, address, before_raw, target_raw));
    }

    // Phase 2: write each verified field sequentially with immediate byte-count and readback proof.
    let mut applied = Vec::with_capacity(plan.len());
    let mut failure = None;
    for (patch, address, before_raw, target_raw) in plan {
        let slice = target_raw.as_slice();
        match port.write_bytes(patch.field(), address, slice) {
            Ok(written) if written == slice.len() => {}
            Ok(written) => {
                failure = Some(WriteError::WriteFailed {
                    field: patch.field().clone(),
                    expected_bytes: slice.len(),
                    written_bytes: written,
                });
                break;
            }
            Err(err) => {
                failure = Some(err);
                break;
            }
        }
        match read_decoded_field(port, patch.field(), address) {
            Some((observed, _)) if observed == patch.proposed_new() => {
                applied.push(AppliedField {
                    field: patch.field().clone(),
                    before_display: patch.expected_old(),
                    after_display: patch.proposed_new(),
                    before_raw,
                    after_raw: target_raw,
                });
            }
            other => {
                failure = Some(WriteError::ReadbackMismatch {
                    field: patch.field().clone(),
                    expected: patch.proposed_new(),
                    observed: other.map(|(val, _)| val),
                });
                break;
            }
        }
    }

    // Phase 3: re-verify live state after the batch so any concurrent career change is surfaced.
    if failure.is_none()
        && let Err(err) = port.verify_live_state(anchor)
    {
        failure = Some(err);
    }

    Ok(ApplyReport {
        uid: confirmed.uid,
        generation: confirmed.generation,
        applied,
        failure,
    })
}

/// Executes a fresh, conflict-checked compensating undo restoring exact pre-write raw bytes.
#[cfg(any(windows, test))]
pub(crate) fn execute_compensation(
    port: &mut impl LiveMemoryPort,
    anchor: &ObjectAnchor,
    attributes: &[AttributeDefinition],
    positions: &[PositionDefinition],
    receipt: &CompensationReceipt,
) -> Result<ApplyReport, WriteError> {
    port.verify_live_state(anchor)?;

    // Verify every field still holds the exact post-write raw bytes before reverting any field.
    let mut plan = Vec::with_capacity(receipt.fields.len());
    for entry in receipt.fields.iter().rev() {
        let address = resolve_field_address(port, &entry.field, anchor, attributes, positions)?;
        let (observed, current_raw) = read_decoded_field(port, &entry.field, address)
            .ok_or_else(|| WriteError::MemoryRegionInvalid(entry.field.clone()))?;
        if current_raw != entry.after_raw {
            return Err(WriteError::StaleValue {
                field: entry.field.clone(),
                expected: entry.after_display,
                observed,
            });
        }
        plan.push((entry, address));
    }

    let mut restored = Vec::with_capacity(plan.len());
    let mut failure = None;
    for (entry, address) in plan {
        let slice = entry.before_raw.as_slice();
        match port.write_bytes(&entry.field, address, slice) {
            Ok(written) if written == slice.len() => {}
            Ok(written) => {
                failure = Some(WriteError::WriteFailed {
                    field: entry.field.clone(),
                    expected_bytes: slice.len(),
                    written_bytes: written,
                });
                break;
            }
            Err(err) => {
                failure = Some(err);
                break;
            }
        }
        match read_decoded_field(port, &entry.field, address) {
            Some((_, raw_after)) if raw_after == entry.before_raw => {
                restored.push(AppliedField {
                    field: entry.field.clone(),
                    before_display: entry.after_display,
                    after_display: entry.before_display,
                    before_raw: entry.after_raw,
                    after_raw: entry.before_raw,
                });
            }
            other => {
                failure = Some(WriteError::ReadbackMismatch {
                    field: entry.field.clone(),
                    expected: entry.before_display,
                    observed: other.map(|(val, _)| val),
                });
                break;
            }
        }
    }

    if failure.is_none()
        && let Err(err) = port.verify_live_state(anchor)
    {
        failure = Some(err);
    }

    Ok(ApplyReport {
        uid: receipt.uid,
        generation: receipt.generation,
        applied: restored,
        failure,
    })
}

#[cfg(test)]
mod tests;
