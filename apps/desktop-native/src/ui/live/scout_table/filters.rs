//! Dynamic Player Filter engine: football pitch position order (`GK → ST`),
//! 49-attribute catalog for arbitrary Min–Max rules, 51-trait (PPM) include/exclude masks,
//! contract horizon / squad status matching, and live text-input parsing.

use crate::ui::AppView;
use crate::ui::live::direct_inputs::{NumericParseMode, parse_direct_number};
use gpui_kit::AppContext;
use gpui_kit::component::input::InputState;
use gpui_kit::gpui::{Context, Entity, Window};

/// Canonical FM2013 anatomical pitch order (`0 = GK` through `14 = ST`) for ascending/descending sort.
pub(in crate::ui::live) fn position_pitch_order(code: &str) -> u8 {
    match code {
        "GK" => 0,
        "SW" => 1,
        "DL" | "LB" => 2,
        "DC" | "CB" => 3,
        "DR" | "RB" => 4,
        "WBL" => 5,
        "WBR" => 6,
        "DM" => 7,
        "ML" => 8,
        "MC" | "CM" => 9,
        "MR" => 10,
        "AML" | "LW" => 11,
        "AMC" | "AM" => 12,
        "AMR" | "RW" => 13,
        "ST" => 14,
        _ => 99,
    }
}

/// All 15 native FM2013 position codes in anatomical GK → ST order with their bitmask.
pub(super) const ALL_15_POSITIONS: [(&str, u16); 15] = [
    ("GK", 1 << 0),
    ("SW", 1 << 1),
    ("DL", 1 << 2),
    ("DC", 1 << 3),
    ("DR", 1 << 4),
    ("WBL", 1 << 5),
    ("WBR", 1 << 6),
    ("DM", 1 << 7),
    ("ML", 1 << 8),
    ("MC", 1 << 9),
    ("MR", 1 << 10),
    ("AML", 1 << 11),
    ("AMC", 1 << 12),
    ("AMR", 1 << 13),
    ("ST", 1 << 14),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AttrGroup {
    Technical,
    Mental,
    Physical,
    Goalkeeping,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::ui::live) struct AttrFilterDef {
    pub key: &'static str,
    pub en: &'static str,
    pub vi: &'static str,
    #[allow(dead_code)]
    pub(super) group: AttrGroup,
}

/// All 49 FM2013 live-observed player attributes in canonical index order (`0..49`).
pub(in crate::ui::live) const ATTR_FILTER_CATALOG: [AttrFilterDef; 49] = [
    // Technical (14)
    AttrFilterDef {
        key: "corners",
        en: "Corners",
        vi: "Phạt góc",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "crossing",
        en: "Crossing",
        vi: "Tạt bóng",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "dribbling",
        en: "Dribbling",
        vi: "Rê bóng",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "finishing",
        en: "Finishing",
        vi: "Dứt điểm",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "firstTouch",
        en: "First Touch",
        vi: "Đỡ bước một",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "freekicks",
        en: "Free Kicks",
        vi: "Đá phạt",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "heading",
        en: "Heading",
        vi: "Đánh đầu",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "longShots",
        en: "Long Shots",
        vi: "Sút xa",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "longthrows",
        en: "Long Throws",
        vi: "Ném biên xa",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "marking",
        en: "Marking",
        vi: "Kèm người",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "passing",
        en: "Passing",
        vi: "Chuyền bóng",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "penaltyTaking",
        en: "Penalties",
        vi: "Phạt đền",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "tackling",
        en: "Tackling",
        vi: "Xoạc bóng",
        group: AttrGroup::Technical,
    },
    AttrFilterDef {
        key: "technique",
        en: "Technique",
        vi: "Kỹ thuật",
        group: AttrGroup::Technical,
    },
    // Mental (14)
    AttrFilterDef {
        key: "aggression",
        en: "Aggression",
        vi: "Quyết liệt",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "anticipation",
        en: "Anticipation",
        vi: "Phán đoán",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "bravery",
        en: "Bravery",
        vi: "Dũng cảm",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "composure",
        en: "Composure",
        vi: "Bình tĩnh",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "concentration",
        en: "Concentration",
        vi: "Tập trung",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "creativity",
        en: "Creativity",
        vi: "Sáng tạo",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "decisions",
        en: "Decisions",
        vi: "Quyết định",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "determination",
        en: "Determination",
        vi: "Quyết tâm",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "flair",
        en: "Flair",
        vi: "Ngẫu hứng",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "influence",
        en: "Influence",
        vi: "Lãnh đạo",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "offTheBall",
        en: "Off The Ball",
        vi: "Không bóng",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "positioning",
        en: "Positioning",
        vi: "Chọn vị trí",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "teamwork",
        en: "Teamwork",
        vi: "Đồng đội",
        group: AttrGroup::Mental,
    },
    AttrFilterDef {
        key: "workrate",
        en: "Work Rate",
        vi: "Chăm chỉ",
        group: AttrGroup::Mental,
    },
    // Physical (8)
    AttrFilterDef {
        key: "acceleration",
        en: "Acceleration",
        vi: "Tăng tốc",
        group: AttrGroup::Physical,
    },
    AttrFilterDef {
        key: "agility",
        en: "Agility",
        vi: "Khéo léo",
        group: AttrGroup::Physical,
    },
    AttrFilterDef {
        key: "balance",
        en: "Balance",
        vi: "Thăng bằng",
        group: AttrGroup::Physical,
    },
    AttrFilterDef {
        key: "jumping",
        en: "Jumping",
        vi: "Bật nhảy",
        group: AttrGroup::Physical,
    },
    AttrFilterDef {
        key: "naturalFitness",
        en: "Natural Fitness",
        vi: "Thể chất nền",
        group: AttrGroup::Physical,
    },
    AttrFilterDef {
        key: "pace",
        en: "Pace",
        vi: "Tốc độ",
        group: AttrGroup::Physical,
    },
    AttrFilterDef {
        key: "stamina",
        en: "Stamina",
        vi: "Thể lực",
        group: AttrGroup::Physical,
    },
    AttrFilterDef {
        key: "strength",
        en: "Strength",
        vi: "Sức mạnh",
        group: AttrGroup::Physical,
    },
    // Goalkeeping + Feet (13)
    AttrFilterDef {
        key: "aerialAbility",
        en: "Aerial Ability",
        vi: "Không chiến TM",
        group: AttrGroup::Goalkeeping,
    },
    AttrFilterDef {
        key: "commandOfArea",
        en: "Command of Area",
        vi: "Làm chủ vòng cấm",
        group: AttrGroup::Goalkeeping,
    },
    AttrFilterDef {
        key: "communication",
        en: "Communication",
        vi: "Chỉ huy hàng thủ",
        group: AttrGroup::Goalkeeping,
    },
    AttrFilterDef {
        key: "eccentricity",
        en: "Eccentricity",
        vi: "Lập dị TM",
        group: AttrGroup::Goalkeeping,
    },
    AttrFilterDef {
        key: "handling",
        en: "Handling",
        vi: "Bắt bóng",
        group: AttrGroup::Goalkeeping,
    },
    AttrFilterDef {
        key: "kicking",
        en: "Kicking",
        vi: "Phát bóng",
        group: AttrGroup::Goalkeeping,
    },
    AttrFilterDef {
        key: "oneOnOnes",
        en: "One on Ones",
        vi: "Đối mặt 1v1",
        group: AttrGroup::Goalkeeping,
    },
    AttrFilterDef {
        key: "reflexes",
        en: "Reflexes",
        vi: "Phản xạ",
        group: AttrGroup::Goalkeeping,
    },
    AttrFilterDef {
        key: "rushingOut",
        en: "Rushing Out",
        vi: "Băng ra",
        group: AttrGroup::Goalkeeping,
    },
    AttrFilterDef {
        key: "tendencyToPunch",
        en: "Tendency to Punch",
        vi: "Đấm bóng",
        group: AttrGroup::Goalkeeping,
    },
    AttrFilterDef {
        key: "throwing",
        en: "Throwing",
        vi: "Ném bóng TM",
        group: AttrGroup::Goalkeeping,
    },
    AttrFilterDef {
        key: "leftFoot",
        en: "Left Foot",
        vi: "Chân trái",
        group: AttrGroup::Physical,
    },
    AttrFilterDef {
        key: "rightFoot",
        en: "Right Foot",
        vi: "Chân phải",
        group: AttrGroup::Physical,
    },
];

pub(in crate::ui::live) fn attr_index_by_key(key: &str) -> Option<usize> {
    ATTR_FILTER_CATALOG.iter().position(|d| d.key == key)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct AttributeRule {
    pub attr_idx: usize,
    pub min: u8,
    pub max: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::ui::live) enum ContractHorizon {
    #[default]
    Any,
    FreeAgent,
    Expiring6m,
    Expiring12m,
    Expiring24m,
}

/// Filters FM2026+ records between Men's and Women's football worlds.
/// `ActiveWorld` (default) automatically matches the loaded save's managed world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui::live) enum WorldFilter {
    #[default]
    ActiveWorld,
    Men,
    Women,
    All,
}

impl WorldFilter {
    pub(in crate::ui::live) fn matches(
        self,
        entity: managerhub_fm_live::FootballWorld,
        active: managerhub_fm_live::FootballWorld,
    ) -> bool {
        use managerhub_fm_live::FootballWorld;
        match self {
            Self::All => true,
            Self::Men => entity.available_in(FootballWorld::Men),
            Self::Women => entity.available_in(FootballWorld::Women),
            Self::ActiveWorld => entity.available_in(active),
        }
    }

    pub(in crate::ui::live) fn resolved_is_men(
        self,
        active: managerhub_fm_live::FootballWorld,
    ) -> bool {
        matches!(
            self,
            Self::Men
                | Self::ActiveWorld
                    if matches!(self, Self::Men)
                        || !active.is_women_only()
        )
    }

    pub(in crate::ui::live) fn resolved_is_women(
        self,
        active: managerhub_fm_live::FootballWorld,
    ) -> bool {
        matches!(self, Self::Women) || (matches!(self, Self::ActiveWorld) && active.is_women_only())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum PosMatchMode {
    #[default]
    Accomplished, // >= 15
    Natural, // >= 18
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum FilterSubPicker {
    #[default]
    None,
    Attributes,
    Traits,
}

/// Compact human-readable Best Role + Duty string (e.g. `Box-to-Box (S)`, `Adv. Playmaker (A)`).
pub(in crate::ui::live) fn compact_role_duty(title: &str, duty: &str) -> String {
    let short_title = title
        .replace("Midfielder", "Mid.")
        .replace("Advanced ", "Adv. ")
        .replace("Deep-Lying ", "Deep ")
        .replace("Complete ", "Comp. ")
        .replace("Ball-Playing ", "Ball-Play ")
        .replace("Ball-Winning ", "Ball-Win ")
        .replace("Defensive ", "Def. ")
        .replace("Central ", "Cent. ")
        .replace("Limited ", "Lim. ");
    let duty_tag = match duty {
        "attack" => "A",
        "support" => "S",
        "defend" => "D",
        "stopper" => "St",
        "cover" => "Co",
        "in_possession" => "IP",
        "out_of_possession" => "OOP",
        _ => "",
    };
    if duty_tag.is_empty() {
        short_title
    } else {
        format!("{short_title} ({duty_tag})")
    }
}

/// Live text input handles for custom user-entered filter bounds (zero hardcoded thresholds).
pub(super) struct DynamicFilterInputs {
    pub min_age: Entity<InputState>,
    pub max_age: Entity<InputState>,
    pub min_ca: Entity<InputState>,
    pub max_ca: Entity<InputState>,
    pub min_pa: Entity<InputState>,
    pub max_pa: Entity<InputState>,
    pub min_val: Entity<InputState>,
    pub max_val: Entity<InputState>,
    pub max_wage: Entity<InputState>,
    pub min_fit: Entity<InputState>,
    pub attr_search: Entity<InputState>,
    pub attr_min: Entity<InputState>,
    pub ppm_search: Entity<InputState>,
}

impl DynamicFilterInputs {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let mk = |placeholder: &'static str, window: &mut Window, cx: &mut Context<AppView>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        Self {
            min_age: mk("Min", window, cx),
            max_age: mk("Max", window, cx),
            min_ca: mk("Min", window, cx),
            max_ca: mk("Max", window, cx),
            min_pa: mk("Min", window, cx),
            max_pa: mk("Max", window, cx),
            min_val: mk("0", window, cx),
            max_val: mk("e.g. 5m", window, cx),
            max_wage: mk("e.g. 25k", window, cx),
            min_fit: mk("e.g. 68", window, cx),
            attr_search: mk("Search attribute (e.g. finishing, pace)...", window, cx),
            attr_min: mk("15", window, cx),
            ppm_search: mk("Search trait (e.g. curls, killer)...", window, cx),
        }
    }

    pub(super) fn clear_all(&self, window: &mut Window, cx: &mut Context<AppView>) {
        for input in [
            &self.min_age,
            &self.max_age,
            &self.min_ca,
            &self.max_ca,
            &self.min_pa,
            &self.max_pa,
            &self.min_val,
            &self.max_val,
            &self.max_wage,
            &self.min_fit,
            &self.attr_search,
            &self.attr_min,
            &self.ppm_search,
        ] {
            input.update(cx, |s, cx| s.set_value("", window, cx));
        }
    }
}

pub(in crate::ui::live) fn parse_opt_i32(raw: &str) -> Option<i32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    parse_direct_number(
        trimmed,
        NumericParseMode::Integer {
            allow_negative: false,
        },
        0,
        2_000_000_000,
    )
}

pub(in crate::ui::live) fn parse_opt_u8(raw: &str, max_allowed: u8) -> Option<u8> {
    parse_opt_i32(raw).map(|v| v.clamp(0, i32::from(max_allowed)) as u8)
}

pub(in crate::ui::live) fn parse_opt_i16(raw: &str, max_allowed: i16) -> Option<i16> {
    parse_opt_i32(raw).map(|v| v.clamp(0, i32::from(max_allowed)) as i16)
}

pub(super) fn squad_status_label(status: u8, vi: bool) -> &'static str {
    match status {
        1 => {
            if vi {
                "Trụ cột (Key)"
            } else {
                "Key Player"
            }
        }
        2 => {
            if vi {
                "Đội chính (First Team)"
            } else {
                "First Team"
            }
        }
        3 => {
            if vi {
                "Xoay tua (Rotation)"
            } else {
                "Rotation"
            }
        }
        4 => {
            if vi {
                "Dự bị (Backup)"
            } else {
                "Backup"
            }
        }
        5 => {
            if vi {
                "Triển vọng (Hot Prospect)"
            } else {
                "Hot Prospect"
            }
        }
        6 => {
            if vi {
                "Cầu thủ trẻ (Youth)"
            } else {
                "Youngster"
            }
        }
        _ => {
            if vi {
                "Không cần dùng"
            } else {
                "Not Needed"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn position_pitch_order_sorts_gk_through_st() {
        let codes = [
            "ST", "GK", "DC", "MC", "DL", "AMC", "DM", "DR", "AMR", "AML", "SW", "WBL", "WBR",
            "ML", "MR",
        ];
        let mut sorted = codes;
        sorted.sort_by_key(|c| position_pitch_order(c));
        assert_eq!(
            sorted,
            [
                "GK", "SW", "DL", "DC", "DR", "WBL", "WBR", "DM", "ML", "MC", "MR", "AML", "AMC",
                "AMR", "ST"
            ]
        );
    }

    #[test]
    fn attr_catalog_has_all_49_unique_fm2013_keys() {
        assert_eq!(ATTR_FILTER_CATALOG.len(), 49);
        let keys: BTreeSet<&str> = ATTR_FILTER_CATALOG.iter().map(|d| d.key).collect();
        assert_eq!(keys.len(), 49);
        assert_eq!(attr_index_by_key("finishing"), Some(3));
        assert_eq!(attr_index_by_key("pace"), Some(33));
        assert_eq!(attr_index_by_key("reflexes"), Some(43));
    }

    #[test]
    fn parses_custom_shorthand_money_and_bounds() {
        assert_eq!(parse_opt_i32("5m"), Some(5_000_000));
        assert_eq!(parse_opt_i32("£25k"), Some(25_000));
        assert_eq!(parse_opt_u8("21", 60), Some(21));
        assert_eq!(parse_opt_i16("155", 200), Some(155));
        assert_eq!(parse_opt_i32("   "), None);
    }
}
