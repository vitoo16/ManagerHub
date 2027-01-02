//! Persistent Column Visibility Picker (`Columns (x/y)`) and visual metric cell primitives
//! (semantic Condition/Sharpness progress bars, Morale badge pills) shared across Scout & Squad tables.

use super::super::*;

pub(super) const COL_STAR: f32 = 24.0;
pub(super) const COL_NAME_MIN: f32 = 152.0;
pub(super) const COL_POS: f32 = 48.0;
pub(super) const COL_ROLE: f32 = 124.0;
pub(super) const COL_FIT: f32 = 44.0;
pub(super) const COL_META: f32 = 48.0;
pub(super) const COL_GEM: f32 = 44.0;
pub(super) const COL_AGE: f32 = 36.0;
pub(super) const COL_CLUB: f32 = 116.0;
pub(super) const COL_CA: f32 = 40.0;
pub(super) const COL_PA: f32 = 44.0;
pub(super) const COL_VAL: f32 = 64.0;
pub(super) const COL_GA: f32 = 52.0;
pub(super) const COL_AVG: f32 = 44.0;
pub(super) const COL_ACT: f32 = 28.0;

#[derive(Clone, Copy)]
pub(in crate::ui::live) struct TableColSpec {
    pub key: &'static str,
    pub en: &'static str,
    pub vi: &'static str,
}

pub(in crate::ui::live) const SCOUT_TOGGLE_COLS: &[TableColSpec] = &[
    TableColSpec {
        key: "scout.role",
        en: "Best Role",
        vi: "Vai trò tốt nhất",
    },
    TableColSpec {
        key: "scout.fit",
        en: "Fit",
        vi: "Độ phù hợp",
    },
    TableColSpec {
        key: "scout.meta",
        en: "Meta",
        vi: "Meta",
    },
    TableColSpec {
        key: "scout.gem",
        en: "Gem",
        vi: "Món hời",
    },
    TableColSpec {
        key: "scout.age",
        en: "Age",
        vi: "Tuổi",
    },
    TableColSpec {
        key: "scout.club",
        en: "Club",
        vi: "CLB",
    },
    TableColSpec {
        key: "scout.ca",
        en: "CA",
        vi: "CA",
    },
    TableColSpec {
        key: "scout.pa",
        en: "PA",
        vi: "PA",
    },
    TableColSpec {
        key: "scout.val",
        en: "Value",
        vi: "Giá trị",
    },
    TableColSpec {
        key: "scout.ga",
        en: "G/A",
        vi: "B/KT",
    },
    TableColSpec {
        key: "scout.avg",
        en: "Avg",
        vi: "ĐTB",
    },
];

pub(in crate::ui::live) const SQUAD_TOGGLE_COLS: &[TableColSpec] = &[
    TableColSpec {
        key: "squad.role",
        en: "Best Role",
        vi: "Vai trò tốt nhất",
    },
    TableColSpec {
        key: "squad.age",
        en: "Age",
        vi: "Tuổi",
    },
    TableColSpec {
        key: "squad.cond",
        en: "Cond",
        vi: "Thể lực",
    },
    TableColSpec {
        key: "squad.sharp",
        en: "Sharp",
        vi: "Cảm giác bóng",
    },
    TableColSpec {
        key: "squad.mor",
        en: "Morale",
        vi: "Tinh thần",
    },
    TableColSpec {
        key: "squad.capa",
        en: "CA / PA",
        vi: "CA / PA",
    },
    TableColSpec {
        key: "squad.ga",
        en: "G / A",
        vi: "B / KT",
    },
    TableColSpec {
        key: "squad.val",
        en: "Value",
        vi: "Giá trị",
    },
];

/// Compact semantic horizontal progress bar for Condition / Sharpness cells.
pub(in crate::ui::live) fn metric_progress_cell(
    pct: Option<f32>,
    color: Hsla,
    width: f32,
    cx: &App,
) -> Div {
    let frac = pct.map_or(0.0, |v| (v / 100.0).clamp(0.0, 1.0));
    div()
        .w(px(width))
        .flex_none()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .whitespace_nowrap()
                .child(pct.map_or_else(|| "…".to_owned(), |c| format!("{c:.0}%"))),
        )
        .child(
            div()
                .w(px((width - 6.0).max(24.0)))
                .h(px(3.5))
                .rounded_full()
                .bg(cx.theme().border.opacity(0.6))
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(px(((width - 6.0).max(24.0) * frac).round()))
                        .rounded_full()
                        .bg(color),
                ),
        )
}

/// Crisp semantic pill badge for player Morale (`0..=20`).
pub(in crate::ui::live) fn morale_badge_cell(morale: Option<i32>, dark: bool, cx: &App) -> Div {
    let (fg, bg) = match morale {
        Some(m) if m >= 16 => (
            cx.theme().primary,
            cx.theme().primary.opacity(if dark { 0.18 } else { 0.12 }),
        ),
        Some(m) if m >= 11 => (cx.theme().foreground, cx.theme().muted.opacity(0.65)),
        Some(m) if m >= 8 => (
            Hsla::from(rgb(0xf59e0b)),
            Hsla::from(rgb(0xf59e0b)).opacity(if dark { 0.20 } else { 0.14 }),
        ),
        Some(_) => (
            cx.theme().danger,
            cx.theme().danger.opacity(if dark { 0.22 } else { 0.14 }),
        ),
        None => (cx.theme().muted_foreground, Hsla::transparent_black()),
    };
    div().w(px(46.)).flex_none().flex().justify_end().child(
        div()
            .px(px(5.))
            .py(px(1.5))
            .rounded(px(4.))
            .bg(bg)
            .text_size(px(10.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(fg)
            .whitespace_nowrap()
            .child(morale.map_or_else(|| "…".to_owned(), |m| format!("{m}/20"))),
    )
}

impl AppView {
    pub(in crate::ui::live) fn is_table_col_visible(&self, key: &str) -> bool {
        !self
            .studio_settings
            .hidden_scout_cols
            .iter()
            .any(|hidden| hidden == key)
    }

    pub(in crate::ui::live) fn visible_col_counts(&self, cols: &[TableColSpec]) -> (usize, usize) {
        let visible = cols
            .iter()
            .filter(|c| self.is_table_col_visible(c.key))
            .count();
        (visible, cols.len())
    }

    pub(in crate::ui::live) fn toggle_table_col(&mut self, key: &'static str) {
        let list = &mut self.studio_settings.hidden_scout_cols;
        if let Some(pos) = list.iter().position(|k| k == key) {
            list.remove(pos);
        } else {
            list.push(key.to_owned());
        }
        let _ = crate::studio_settings::save_studio_settings(&self.studio_settings);
    }

    pub(in crate::ui::live) fn reset_table_cols(&mut self, cols: &[TableColSpec]) {
        self.studio_settings
            .hidden_scout_cols
            .retain(|k| !cols.iter().any(|c| c.key == k));
        let _ = crate::studio_settings::save_studio_settings(&self.studio_settings);
    }

    pub(in crate::ui::live) fn render_column_picker_strip(
        &self,
        id_prefix: &'static str,
        cols: &'static [TableColSpec],
        cx: &mut Context<Self>,
    ) -> Div {
        let (vis, total) = self.visible_col_counts(cols);
        div()
            .px_3()
            .py_2()
            .rounded(px(8.))
            .bg(cx.theme().muted.opacity(0.45))
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().primary)
                    .child(format!(
                        "{} ({vis}/{total}):",
                        self.t("Visible Columns", "Cột hiển thị")
                    )),
            )
            .children(cols.iter().enumerate().map(|(i, spec)| {
                let shown = self.is_table_col_visible(spec.key);
                let key = spec.key;
                let btn = Button::new((id_prefix, i))
                    .xsmall()
                    .label(format!(
                        "{} {}",
                        if shown { "✓" } else { "○" },
                        self.t(spec.en, spec.vi)
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_table_col(key);
                        cx.notify();
                    }));
                if shown { btn.primary() } else { btn.outline() }
            }))
            .when(vis < total, |row| {
                row.child(
                    Button::new((id_prefix, 999usize))
                        .xsmall()
                        .ghost()
                        .label(self.t("Show All", "Hiện tất cả"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.reset_table_cols(cols);
                            cx.notify();
                        })),
                )
            })
    }
}
