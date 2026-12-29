//! Typed FM2013 live-writable player field enums, draft-key parsing, and valid bounds.
use super::WriteError;
use std::fmt;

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
    /// Spoken language fluency at vector index `0..16` (`*(person + 188)[i] + 4`, `u8`, `1..=10`).
    LanguageFluency(u8),
    /// Affinity/rivalry relation strength at raw slot `0..64` (`*(person + 116)[i] + 7`, `u8`, `1..=100`).
    RelationStrength(u8),
    /// Active ban count shrink (`*(base + 236) + 44` vector `end = begin + count * 4`; shrink-only, e.g. `N -> 0`).
    ActiveBanCount,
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
            "active_ban_count" | "activeBanCount" => Ok(Self::ActiveBanCount),
            other => {
                if let Some(idx) = other
                    .strip_prefix("lang_fluency:")
                    .and_then(|s| s.parse::<u8>().ok())
                    .filter(|&i| i < 16)
                {
                    return Ok(Self::LanguageFluency(idx));
                }
                if let Some(idx) = other
                    .strip_prefix("rel_strength:")
                    .and_then(|s| s.parse::<u8>().ok())
                    .filter(|&i| i < 64)
                {
                    return Ok(Self::RelationStrength(idx));
                }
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
            Self::LanguageFluency(idx) => format!("lang_fluency:{idx}"),
            Self::RelationStrength(idx) => format!("rel_strength:{idx}"),
            Self::ActiveBanCount => "active_ban_count".to_owned(),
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
            Self::LanguageFluency(_) => 1..=10,
            Self::RelationStrength(_) => 1..=100,
            Self::ActiveBanCount => 0..=32,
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
            Self::LanguageFluency(idx) => write!(f, "lang_fluency:{idx}"),
            Self::RelationStrength(idx) => write!(f, "rel_strength:{idx}"),
            Self::ActiveBanCount => f.write_str("active_ban_count"),
        }
    }
}
