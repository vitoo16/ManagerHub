//! Multi-edition identity and explicit UI/analytics capability flags for ManagerHub Live.
//!
//! Each Football Manager edition has its own verified binary profile, memory architecture
//! (x86 32-bit for FM2013 vs x64 64-bit `game_plugin.dll` for FM2026), and football rule set.
//! Never silently transpose game rules or offsets across editions.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Verified Football Manager edition bound to a live [`crate::Candidate`] and [`crate::Observation`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum GameEdition {
    /// Football Manager 2013 (`13.3.3f359652`, native Win32 x86 `fm.exe`).
    #[default]
    Fm2013,
    /// Football Manager 26 (`26.3.2+2329565`, Unity x64 `fm.exe` + `game_plugin.dll`).
    Fm2026,
}

/// Static capability flags describing football semantics and UI conventions for one edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditionCapabilities {
    /// Short badge label (`"FM2013"` or `"FM2026"`).
    pub short_name: &'static str,
    /// Full display label (`"Football Manager 2013"` or `"Football Manager 26"`).
    pub display_name: &'static str,
    /// Whether the Sweeper (`SW`) pitch position exists in this edition (15 vs 14 positions).
    pub has_sweeper_position: bool,
    /// Whether modern SI attribute labels apply (`Vision`, `Leadership`, `Jumping Reach`, `Aerial Reach`).
    pub uses_modern_attribute_labels: bool,
    /// Whether FM26 dual-phase tactical roles (`In Possession` / `Out of Possession`) apply.
    pub has_dual_phase_roles: bool,
    /// Whether player weight (kg) is stored and displayed in this edition.
    pub has_player_weight: bool,
    /// Whether this edition uses direct 64-bit `DATABASE_TABLE<T>` traversal rather than x86 heap scan.
    pub is_64bit_engine: bool,
}

impl GameEdition {
    pub const fn capabilities(self) -> EditionCapabilities {
        match self {
            Self::Fm2013 => EditionCapabilities {
                short_name: "FM2013",
                display_name: "Football Manager 2013",
                has_sweeper_position: true,
                uses_modern_attribute_labels: false,
                has_dual_phase_roles: false,
                has_player_weight: true,
                is_64bit_engine: false,
            },
            Self::Fm2026 => EditionCapabilities {
                short_name: "FM2026",
                display_name: "Football Manager 26",
                has_sweeper_position: false,
                uses_modern_attribute_labels: true,
                has_dual_phase_roles: true,
                has_player_weight: false,
                is_64bit_engine: true,
            },
        }
    }

    pub const fn short_name(self) -> &'static str {
        self.capabilities().short_name
    }

    pub const fn display_name(self) -> &'static str {
        self.capabilities().display_name
    }

    /// Returns the edition-appropriate English label for canonical attribute keys whose UI name
    /// changed between FM2013 and FM2026 (`creativity` -> `Vision`, `influence` -> `Leadership`,
    /// `jumping` -> `Jumping Reach`, `aerialAbility` -> `Aerial Reach`).
    pub fn renamed_attribute_label(self, key: &str, vi: bool) -> Option<&'static str> {
        if !self.capabilities().uses_modern_attribute_labels {
            return None;
        }
        match key {
            "creativity" | "vision" => Some(if vi { "Tầm nhìn (Vision)" } else { "Vision" }),
            "influence" | "leadership" => Some(if vi {
                "Khả năng lãnh đạo (Leadership)"
            } else {
                "Leadership"
            }),
            "jumping" | "jumpingReach" => Some(if vi {
                "Tầm bật nhảy (Jumping Reach)"
            } else {
                "Jumping Reach"
            }),
            "aerialAbility" | "aerialReach" => Some(if vi {
                "Khống chế bóng bổng (Aerial Reach)"
            } else {
                "Aerial Reach"
            }),
            _ => None,
        }
    }
}

impl fmt::Display for GameEdition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.short_name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editions_expose_distinct_football_capabilities() {
        let fm13 = GameEdition::Fm2013.capabilities();
        let fm26 = GameEdition::Fm2026.capabilities();
        assert!(fm13.has_sweeper_position);
        assert!(!fm26.has_sweeper_position);
        assert!(!fm13.uses_modern_attribute_labels);
        assert!(fm26.uses_modern_attribute_labels);
        assert!(!fm13.has_dual_phase_roles);
        assert!(fm26.has_dual_phase_roles);
        assert!(fm13.has_player_weight);
        assert!(!fm26.has_player_weight);
        assert!(!fm13.is_64bit_engine);
        assert!(fm26.is_64bit_engine);
    }

    #[test]
    fn modern_attribute_renames_apply_only_to_fm26() {
        assert_eq!(
            GameEdition::Fm2013.renamed_attribute_label("creativity", false),
            None
        );
        assert_eq!(
            GameEdition::Fm2026.renamed_attribute_label("creativity", false),
            Some("Vision")
        );
        assert_eq!(
            GameEdition::Fm2026.renamed_attribute_label("influence", false),
            Some("Leadership")
        );
        assert_eq!(
            GameEdition::Fm2026.renamed_attribute_label("jumping", false),
            Some("Jumping Reach")
        );
        assert_eq!(
            GameEdition::Fm2026.renamed_attribute_label("aerialAbility", false),
            Some("Aerial Reach")
        );
    }
}
