//! Persistent local-first desktop Studio settings (`%LOCALAPPDATA%\ManagerHub\studio-settings.json`).
//! Kept strictly separate from `preferences.v1` so cross-host browser/Tauri preference backups
//! remain 100% schema-compatible.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ThemePreset {
    #[default]
    ObsidianPitch,
    TouchlineGold,
    EuropeanNight,
    EditorialSlate,
}

impl ThemePreset {
    pub(crate) const ALL: [Self; 4] = [
        Self::ObsidianPitch,
        Self::TouchlineGold,
        Self::EuropeanNight,
        Self::EditorialSlate,
    ];

    pub(crate) const fn is_dark(self) -> bool {
        !matches!(self, Self::EditorialSlate)
    }

    pub(crate) const fn label(self, vi: bool) -> &'static str {
        match (self, vi) {
            (Self::ObsidianPitch, false) => "Obsidian Pitch",
            (Self::ObsidianPitch, true) => "Obsidian Pitch (Ngọc)",
            (Self::TouchlineGold, false) => "Touchline Gold",
            (Self::TouchlineGold, true) => "Touchline Gold (Vàng)",
            (Self::EuropeanNight, false) => "European Night",
            (Self::EuropeanNight, true) => "European Night (Xanh đêm)",
            (Self::EditorialSlate, false) => "Editorial Slate",
            (Self::EditorialSlate, true) => "Editorial Slate (Sáng)",
        }
    }

    pub(crate) const fn accent_hex(self) -> u32 {
        match self {
            Self::ObsidianPitch => 0x34d399,
            Self::TouchlineGold => 0xf59e0b,
            Self::EuropeanNight => 0x38bdf8,
            Self::EditorialSlate => 0x047857,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StudioSettings {
    #[serde(default)]
    pub(crate) theme_preset: ThemePreset,
    #[serde(default)]
    pub(crate) onboarding_dismissed: bool,
    #[serde(default)]
    pub(crate) license_key: Option<String>,
    #[serde(default)]
    pub(crate) last_backup_folder: Option<String>,
    #[serde(default)]
    pub(crate) custom_graphics_dir: Option<String>,
    #[serde(default)]
    pub(crate) hidden_scout_cols: Vec<String>,
}

fn default_settings_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|dir| dir.join("ManagerHub").join("studio-settings.json"))
}

pub(crate) fn load_studio_settings() -> StudioSettings {
    let Some(path) = default_settings_path() else {
        return StudioSettings::default();
    };
    load_studio_settings_from(&path)
}

pub(crate) fn save_studio_settings(settings: &StudioSettings) -> Result<(), String> {
    let path =
        default_settings_path().ok_or_else(|| "Local app data dir unavailable".to_owned())?;
    save_studio_settings_to(&path, settings)
}

pub(crate) fn load_studio_settings_from(path: &Path) -> StudioSettings {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return StudioSettings::default();
    };
    if raw.len() > 64 * 1024 {
        return StudioSettings::default();
    }
    serde_json::from_str(&raw).unwrap_or_default()
}

pub(crate) fn save_studio_settings_to(
    path: &Path,
    settings: &StudioSettings,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_settings_roundtrip_and_fallback_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("studio-settings.json");
        assert_eq!(load_studio_settings_from(&path), StudioSettings::default());

        let custom = StudioSettings {
            theme_preset: ThemePreset::TouchlineGold,
            onboarding_dismissed: true,
            license_key: Some("MHPRO-test.sig".into()),
            last_backup_folder: Some(r"C:\Games\FM2013".into()),
            custom_graphics_dir: Some(r"C:\FM\graphics".into()),
            hidden_scout_cols: vec!["scout.gem".into()],
        };
        save_studio_settings_to(&path, &custom).unwrap();
        assert_eq!(load_studio_settings_from(&path), custom);

        std::fs::write(&path, "not valid json").unwrap();
        assert_eq!(load_studio_settings_from(&path), StudioSettings::default());
        assert!(ThemePreset::ObsidianPitch.is_dark());
        assert!(ThemePreset::TouchlineGold.is_dark());
        assert!(ThemePreset::EuropeanNight.is_dark());
        assert!(!ThemePreset::EditorialSlate.is_dark());
    }
}
