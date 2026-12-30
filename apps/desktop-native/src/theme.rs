//! Native 2026 Studio Theme System for ManagerHub — 4 WCAG AA certified palettes:
//! 1. `Obsidian Pitch` (Default Dark — Carbon Obsidian + Signal Emerald)
//! 2. `Touchline Gold` (Prestige Dark — Deep Charcoal + Championship Gold)
//! 3. `European Night` (Broadcast Dark — Midnight Navy + Broadcast Sky)
//! 4. `Editorial Slate` (Studio Light — Warm Slate + Deep Pitch Emerald)

use crate::studio_settings::ThemePreset;
use gpui_kit::{
    App, Hsla,
    component::{Theme, ThemeMode},
    px, rgb,
};

struct Palette {
    background: u32,
    surface: u32,
    raised: u32,
    hover: u32,
    border: u32,
    foreground: u32,
    muted: u32,
    primary: u32,
    primary_active: u32,
    primary_ink: u32,
    danger: u32,
    danger_active: u32,
    danger_ink: u32,
    info: u32,
}

/// Obsidian Pitch — crisp carbon-obsidian studio dark mode with layered elevation & signal emerald accent.
const OBSIDIAN_PITCH: Palette = Palette {
    background: 0x090b10,
    surface: 0x0f131a,
    raised: 0x161c26,
    hover: 0x1e2633,
    border: 0x222b38,
    foreground: 0xf1f5f9,
    muted: 0x8e9bb0,
    primary: 0x34d399,
    primary_active: 0x10b981,
    primary_ink: 0x051c14,
    danger: 0xf87171,
    danger_active: 0xef4444,
    danger_ink: 0x2a0808,
    info: 0x60a5fa,
};

/// Touchline Gold — prestige dark charcoal canvas with warm championship-gold authority.
const TOUCHLINE_GOLD: Palette = Palette {
    background: 0x0b0b0e,
    surface: 0x131318,
    raised: 0x1c1c24,
    hover: 0x252530,
    border: 0x2c2b35,
    foreground: 0xf5f5f4,
    muted: 0x9ca3af,
    primary: 0xf59e0b,
    primary_active: 0xd97706,
    primary_ink: 0x1c1102,
    danger: 0xf87171,
    danger_active: 0xef4444,
    danger_ink: 0x2a0808,
    info: 0x34d399,
};

/// European Night — Champions League midnight navy studio with broadcast sky-cyan telemetry.
const EUROPEAN_NIGHT: Palette = Palette {
    background: 0x070d19,
    surface: 0x0e1729,
    raised: 0x15223b,
    hover: 0x1d2e4f,
    border: 0x233658,
    foreground: 0xf1f5f9,
    muted: 0x93a8c8,
    primary: 0x38bdf8,
    primary_active: 0x0ea5e9,
    primary_ink: 0x041a2b,
    danger: 0xfb7185,
    danger_active: 0xf43f5e,
    danger_ink: 0x2b0710,
    info: 0xfbbf24,
};

/// Editorial Slate — clean warm-neutral studio light mode with refined deep pitch emerald ink.
const EDITORIAL_SLATE: Palette = Palette {
    background: 0xf5f6f8,
    surface: 0xffffff,
    raised: 0xf8f9fb,
    hover: 0xecedf1,
    border: 0xe2e6ec,
    foreground: 0x0f172a,
    muted: 0x526075,
    primary: 0x047857,
    primary_active: 0x065f46,
    primary_ink: 0xffffff,
    danger: 0xdc2626,
    danger_active: 0xb91c1c,
    danger_ink: 0xffffff,
    info: 0x2563eb,
};

fn palette_for(preset: ThemePreset) -> &'static Palette {
    match preset {
        ThemePreset::ObsidianPitch => &OBSIDIAN_PITCH,
        ThemePreset::TouchlineGold => &TOUCHLINE_GOLD,
        ThemePreset::EuropeanNight => &EUROPEAN_NIGHT,
        ThemePreset::EditorialSlate => &EDITORIAL_SLATE,
    }
}

pub(crate) fn apply_preset(preset: ThemePreset, cx: &mut App) {
    let p = palette_for(preset);
    Theme::change(
        if preset.is_dark() {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    let color = |hex| -> Hsla { rgb(hex).into() };
    Theme::update(cx, |theme| {
        theme.font_family = "Be Vietnam Pro".into();
        theme.font_size = px(13.5);
        theme.radius = px(8.);
        let c = &mut theme.colors;
        c.background = color(p.background);
        c.foreground = color(p.foreground);
        c.border = color(p.border);
        c.title_bar = color(p.surface);
        c.title_bar_border = color(p.border);
        c.sidebar = color(p.surface);
        c.sidebar_foreground = c.foreground;
        c.sidebar_border = c.border;
        c.muted = color(p.raised);
        c.muted_foreground = color(p.muted);
        c.accent = color(p.hover);
        c.accent_foreground = c.foreground;
        c.primary = color(p.primary);
        c.primary_hover = color(p.primary_active);
        c.primary_active = c.primary_hover;
        c.primary_foreground = color(p.primary_ink);
        c.button_primary = c.primary;
        c.button_primary_hover = c.primary_hover;
        c.button_primary_active = c.primary_active;
        c.button_primary_foreground = c.primary_foreground;
        c.danger = color(p.danger);
        c.danger_hover = color(p.danger_active);
        c.danger_active = c.danger_hover;
        c.danger_foreground = color(p.danger_ink);
        c.button_danger = c.danger;
        c.button_danger_hover = c.danger_hover;
        c.button_danger_active = c.danger_active;
        c.button_danger_foreground = c.danger_foreground;
        c.ring = color(p.info);
        c.table_head = color(p.surface);
        c.table_head_foreground = c.foreground;
        c.table_even = color(p.raised);
        c.table_hover = color(p.hover);
        c.table_active = color(p.hover);
        c.table_active_border = c.ring;
        c.table_row_border = c.border;
        c.secondary = color(p.surface);
        c.secondary_hover = color(p.hover);
        c.secondary_active = c.secondary_hover;
        c.secondary_foreground = c.foreground;
        c.button_secondary = c.secondary;
        c.button_secondary_hover = c.secondary_hover;
        c.button_secondary_active = c.secondary_active;
        c.button_secondary_foreground = c.secondary_foreground;
    });
}

// ── Semantic Status & Accent Colors (WCAG AA ≥ 4.5:1 on both Dark & Light surfaces) ──
const AMBER_DARK: u32 = 0xf59e0b;
const AMBER_LIGHT: u32 = 0xb45309;
const SKY_DARK: u32 = 0x38bdf8;
const SKY_LIGHT: u32 = 0x0369a1;
const EMERALD_DARK: u32 = 0x10b981;
const EMERALD_LIGHT: u32 = 0x047857;
const ROSE_DARK: u32 = 0xf43f5e;
const ROSE_LIGHT: u32 = 0xbe123c;

#[must_use]
pub(crate) fn amber_accent(dark: bool) -> Hsla {
    rgb(if dark { AMBER_DARK } else { AMBER_LIGHT }).into()
}

#[must_use]
pub(crate) fn sky_accent(dark: bool) -> Hsla {
    rgb(if dark { SKY_DARK } else { SKY_LIGHT }).into()
}

#[must_use]
pub(crate) fn emerald_accent(dark: bool) -> Hsla {
    rgb(if dark { EMERALD_DARK } else { EMERALD_LIGHT }).into()
}

#[must_use]
pub(crate) fn rose_accent(dark: bool) -> Hsla {
    rgb(if dark { ROSE_DARK } else { ROSE_LIGHT }).into()
}

#[cfg(test)]
mod tests {
    use super::{
        AMBER_DARK, AMBER_LIGHT, EDITORIAL_SLATE, EMERALD_DARK, EMERALD_LIGHT, EUROPEAN_NIGHT,
        OBSIDIAN_PITCH, Palette, ROSE_DARK, ROSE_LIGHT, SKY_DARK, SKY_LIGHT, TOUCHLINE_GOLD,
    };

    fn relative_luminance(hex: u32) -> f64 {
        let channel = |shift: u32| -> f64 {
            let v = ((hex >> shift) & 0xff) as f64 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    fn contrast_ratio(a: u32, b: u32) -> f64 {
        let (l1, l2) = (relative_luminance(a), relative_luminance(b));
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn assert_wcag_aa(name: &str, p: &Palette) {
        assert!(
            contrast_ratio(p.foreground, p.background) >= 4.5,
            "{name} foreground/background contrast too low"
        );
        assert!(
            contrast_ratio(p.muted, p.background) >= 4.5,
            "{name} muted/background contrast too low"
        );
        assert!(
            contrast_ratio(p.primary_ink, p.primary) >= 4.5,
            "{name} primary button contrast too low"
        );
        assert!(
            contrast_ratio(p.danger_ink, p.danger) >= 4.5,
            "{name} danger button contrast too low"
        );
    }

    #[test]
    fn all_four_studio_palettes_meet_wcag_aa_contrast() {
        assert_wcag_aa("OBSIDIAN_PITCH", &OBSIDIAN_PITCH);
        assert_wcag_aa("TOUCHLINE_GOLD", &TOUCHLINE_GOLD);
        assert_wcag_aa("EUROPEAN_NIGHT", &EUROPEAN_NIGHT);
        assert_wcag_aa("EDITORIAL_SLATE", &EDITORIAL_SLATE);
    }

    #[test]
    fn semantic_accents_meet_wcag_aa_on_dark_and_light_surfaces() {
        for (name, hex) in [
            ("amber_dark", AMBER_DARK),
            ("sky_dark", SKY_DARK),
            ("emerald_dark", EMERALD_DARK),
            ("rose_dark", ROSE_DARK),
        ] {
            assert!(
                contrast_ratio(hex, OBSIDIAN_PITCH.surface) >= 4.5,
                "{name} contrast on dark surface too low: {:.2}",
                contrast_ratio(hex, OBSIDIAN_PITCH.surface)
            );
        }
        for (name, hex) in [
            ("amber_light", AMBER_LIGHT),
            ("sky_light", SKY_LIGHT),
            ("emerald_light", EMERALD_LIGHT),
            ("rose_light", ROSE_LIGHT),
        ] {
            assert!(
                contrast_ratio(hex, EDITORIAL_SLATE.surface) >= 4.5,
                "{name} contrast on light surface too low: {:.2}",
                contrast_ratio(hex, EDITORIAL_SLATE.surface)
            );
        }
    }
}
