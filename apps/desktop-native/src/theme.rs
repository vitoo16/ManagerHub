//! Native projection of the existing ManagerHub semantic palette.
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
    info: u32,
}

const DARK: Palette = Palette {
    background: 0x080d12,
    surface: 0x101821,
    raised: 0x16212d,
    hover: 0x1e2a36,
    border: 0x293744,
    foreground: 0xeaf0f3,
    muted: 0x9eabb7,
    primary: 0xa7e4bb,
    primary_active: 0x6bc89a,
    primary_ink: 0x10281a,
    danger: 0xf1a39e,
    info: 0x93b9eb,
};
const LIGHT: Palette = Palette {
    background: 0xedf2f1,
    surface: 0xffffff,
    raised: 0xf6f9f9,
    hover: 0xe8efed,
    border: 0xd9e4e1,
    foreground: 0x172525,
    muted: 0x4f6063,
    primary: 0x25784d,
    primary_active: 0x13683c,
    primary_ink: 0xffffff,
    danger: 0xb84e41,
    info: 0x245a91,
};
pub(crate) fn apply(dark: bool, cx: &mut App) {
    let p = if dark { &DARK } else { &LIGHT };
    Theme::change(
        if dark {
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
        theme.font_size = px(14.);
        theme.radius = px(10.);
        let c = &mut theme.colors;
        c.background = color(p.background);
        c.foreground = color(p.foreground);
        c.border = color(p.border);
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
        c.danger = color(p.danger);
        c.ring = color(p.info);
        c.table_head = color(p.surface);
        c.table_head_foreground = c.foreground;
        c.table_even = color(p.raised);
        c.table_hover = color(p.hover);
        c.table_active = color(p.hover);
        c.table_active_border = c.ring;
        c.table_row_border = c.border;
        c.secondary = color(p.raised);
        c.secondary_hover = color(p.hover);
        c.secondary_active = c.secondary_hover;
        c.secondary_foreground = c.foreground;
    });
}
