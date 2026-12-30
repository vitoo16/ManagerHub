//! 5★ Coach Card Grid & Summary Strip (`Assistant → Staff & Coaching`).
//!
//! Renders a crisp 3-column grid of coaching / support department cards showing:
//! - Row 1: Category pill + Department name + 5-star visual rating + raw score (`255/300`)
//! - Row 2: Best coach Facepack avatar + Name + `CA` + 4 color-coded contributing attribute chips
//! - Row 3: Backup coach (`Backup: …`) + 1-click `Find 5★` / `★ Boost 5★` actions.

use super::super::*;
use super::render_staff::{fmt_stars, stars_color};
use super::staff_advisor::{StaffDeptId, TierStaffAudit};
use super::staff_boost::{dept_attr_chips, dept_category_tag, stage_dept_five_star_boost};
use managerhub_fm_live::writer::entity_writer::EntityTarget;
use std::num::NonZeroU32;

fn star_glyph_strip(stars_x10: u8) -> String {
    let full = (stars_x10 / 10).min(5) as usize;
    let half = usize::from(stars_x10 % 10 >= 5 && full < 5);
    let empty = 5usize.saturating_sub(full + half);
    let mut s = String::with_capacity(16);
    for _ in 0..full {
        s.push('★');
    }
    if half > 0 {
        s.push('⯨');
    }
    for _ in 0..empty {
        s.push('☆');
    }
    s
}

impl AppView {
    /// Summary strip directly above the 3-column Coach Card Grid:
    /// `Avg Stars · 5★ Ready (x/y) · Needs Upgrade (z)` + quick jump to weakest department.
    pub(super) fn render_staff_summary_strip(
        &self,
        tier: &TierStaffAudit,
        cx: &mut Context<Self>,
    ) -> Div {
        let vi = self.vi();
        let total = tier.departments.len();
        let five_star_count = tier
            .departments
            .iter()
            .filter(|d| d.stars_x10 >= 50)
            .count();
        let needs_upgrade = tier.weak_count;
        let avg_col = stars_color(tier.avg_stars_x10, self.dark);
        let emerald = crate::theme::emerald_accent(self.dark);
        let amber = crate::theme::amber_accent(self.dark);
        let weakest = tier
            .departments
            .iter()
            .min_by_key(|d| (d.stars_x10, d.score))
            .map(|d| d.dept);
        let tier_name = if vi { &tier.label_vi } else { &tier.label_en };

        div()
            .px_3()
            .py_2()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().foreground)
                            .child(format!(
                                "{tier_name} · {}",
                                self.t("5★ Coach Optimizer", "Tối ưu HLV 5★")
                            )),
                    )
                    .child(
                        div()
                            .px_2()
                            .py(px(2.))
                            .rounded(px(5.))
                            .bg(avg_col.opacity(0.16))
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(avg_col)
                            .child(format!(
                                "{} {}",
                                self.t("Avg", "TB"),
                                fmt_stars(tier.avg_stars_x10)
                            )),
                    )
                    .child(
                        div()
                            .px_2()
                            .py(px(2.))
                            .rounded(px(5.))
                            .bg(emerald.opacity(0.15))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(emerald)
                            .child(format!(
                                "★ {} ({five_star_count}/{total})",
                                self.t("5★ Ready", "Đạt chuẩn 5★")
                            )),
                    )
                    .child(
                        div()
                            .px_2()
                            .py(px(2.))
                            .rounded(px(5.))
                            .bg(if needs_upgrade > 0 {
                                amber.opacity(0.16)
                            } else {
                                emerald.opacity(0.12)
                            })
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if needs_upgrade > 0 { amber } else { emerald })
                            .child(format!(
                                "{} ({needs_upgrade})",
                                self.t("Needs Upgrade", "Cần nâng")
                            )),
                    ),
            )
            .when_some(weakest, |bar, weak_dept| {
                bar.child(
                    Button::new("asst-staff-focus-weakest")
                        .xsmall()
                        .outline()
                        .label(format!(
                            "{}: {}",
                            self.t("Focus Weakest", "Xem mảng yếu nhất"),
                            if vi {
                                weak_dept.label_vi()
                            } else {
                                weak_dept.label_en()
                            }
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.assistant.staff_dept = Some(weak_dept);
                            cx.notify();
                        })),
                )
            })
    }

    /// 3-Column Studio Coach Card Grid for all departments in the selected tier.
    pub(super) fn render_staff_dept_card_grid(
        &self,
        tier: &TierStaffAudit,
        selected_dept: StaffDeptId,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let vi = self.vi();
        const COLS: usize = 3;
        let mut grid = div().flex().flex_col().gap_2();
        let gold: Hsla = rgb(0xf59e0b).into();

        for (row_idx, chunk) in tier.departments.chunks(COLS).enumerate() {
            let mut row = div().flex().flex_wrap().gap_2();
            for (col_idx, d) in chunk.iter().enumerate() {
                let dept = d.dept;
                let selected = dept == selected_dept;
                let color = stars_color(d.stars_x10, self.dark);
                let ratio = (f32::from(d.stars_x10) / 50.0).clamp(0.0, 1.0);
                let spec_uid = d.specialist_uid;
                let spec_ratings = d.specialist_ratings;
                let card_idx = row_idx * COLS + col_idx;
                let (cat_lbl, cat_hex) = dept_category_tag(dept, vi);
                let cat_col: Hsla = rgb(cat_hex).into();

                let chips = d.specialist_ratings.map(|r| dept_attr_chips(dept, r, vi));

                row = row.child(
                    div()
                        .id(("asst-tier-dept-card", card_idx))
                        .flex_1()
                        .min_w(px(280.))
                        .p_3()
                        .rounded(px(10.))
                        .bg(if selected {
                            color.opacity(if self.dark { 0.14 } else { 0.08 })
                        } else {
                            cx.theme().sidebar
                        })
                        .border_1()
                        .border_color(if selected {
                            cx.theme().primary
                        } else if d.weak {
                            color.opacity(0.45)
                        } else {
                            cx.theme().border
                        })
                        .cursor_pointer()
                        .hover(|s| s.border_color(cx.theme().primary.opacity(0.75)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.assistant.staff_dept = Some(dept);
                            cx.notify();
                        }))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .gap(px(8.))
                        // ROW 1: Category Tag + Dept Name + 5-Star Visual + Score/300
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(5.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.))
                                                .child(
                                                    div()
                                                        .flex_none()
                                                        .px(px(5.))
                                                        .py(px(1.))
                                                        .rounded(px(4.))
                                                        .bg(cat_col.opacity(if self.dark {
                                                            0.20
                                                        } else {
                                                            0.14
                                                        }))
                                                        .text_size(px(9.5))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(cat_col)
                                                        .child(cat_lbl),
                                                )
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(cx.theme().foreground)
                                                        .child(if vi {
                                                            dept.label_vi()
                                                        } else {
                                                            dept.label_en()
                                                        }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_none()
                                                .flex()
                                                .items_center()
                                                .gap(px(4.))
                                                .whitespace_nowrap()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(gold)
                                                        .child(star_glyph_strip(d.stars_x10)),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(color)
                                                        .child(format!(
                                                            "{} · {}/300",
                                                            fmt_stars(d.stars_x10),
                                                            d.score
                                                        )),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(4.))
                                        .rounded_full()
                                        .bg(cx.theme().muted)
                                        .overflow_hidden()
                                        .child(div().h_full().w(relative(ratio)).bg(color)),
                                ),
                        )
                        // ROW 2: Best Specialist Avatar + Name + CA + 4 Contributing Attribute Chips
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .when_some(
                                                    spec_uid.zip(d.specialist_name.as_deref()),
                                                    |r, (u, nm)| {
                                                        r.child(self.person_avatar(u, nm, 24.0, cx))
                                                    },
                                                )
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(cx.theme().foreground)
                                                        .child(d.specialist_name.clone().unwrap_or_else(|| {
                                                            self.t("No coach assigned", "Chưa có HLV")
                                                                .to_owned()
                                                        })),
                                                ),
                                        )
                                        .when_some(d.specialist_ca, |r, ca| {
                                            r.child(
                                                div()
                                                    .flex_none()
                                                    .px(px(5.))
                                                    .py(px(1.))
                                                    .rounded(px(4.))
                                                    .bg(cx.theme().muted)
                                                    .text_size(px(10.5))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(cx.theme().foreground)
                                                    .child(format!("CA {ca}")),
                                            )
                                        }),
                                )
                                .when_some(chips, |col, attr_list| {
                                    col.child(div().flex().flex_wrap().gap(px(4.)).children(
                                        attr_list.into_iter().map(|(k, val)| {
                                            let val_col: Hsla = if val >= 16 {
                                                cx.theme().primary
                                            } else if val >= 12 {
                                                rgb(0xf59e0b).into()
                                            } else {
                                                cx.theme().muted_foreground
                                            };
                                            div()
                                                .px(px(6.))
                                                .py(px(1.5))
                                                .rounded(px(4.))
                                                .bg(cx.theme().muted.opacity(0.65))
                                                .border_1()
                                                .border_color(cx.theme().border.opacity(0.6))
                                                .flex()
                                                .items_center()
                                                .gap(px(3.))
                                                .text_size(px(10.5))
                                                .child(
                                                    div()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(k),
                                                )
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(val_col)
                                                        .child(val.to_string()),
                                                )
                                        }),
                                    ))
                                }),
                        )
                        // ROW 3: Backup Coach + 1-click Actions (`Find 5★` / `★ Boost 5★` / `Edit`)
                        .child(
                            div()
                                .pt(px(5.))
                                .border_t_1()
                                .border_color(cx.theme().border.opacity(0.55))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(10.5))
                                        .text_color(cx.theme().muted_foreground)
                                        .child(match &d.backup_name {
                                            Some(b_name) => format!(
                                                "{}: {b_name} ({})",
                                                self.t("Backup", "Dự bị"),
                                                fmt_stars(d.backup_stars_x10)
                                            ),
                                            None => {
                                                self.t("Backup: None", "Dự bị: Chưa có").to_owned()
                                            }
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.))
                                        .child(
                                            Button::new(("asst-card-find", card_idx))
                                                .xsmall()
                                                .outline()
                                                .label(self.t("Find 5★", "Tìm 5★"))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.live.assistant.staff_dept = Some(dept);
                                                    cx.stop_propagation();
                                                    cx.notify();
                                                })),
                                        )
                                        .when_some(
                                            (is_editor && d.stars_x10 < 50)
                                                .then(|| spec_uid.zip(spec_ratings))
                                                .flatten(),
                                            |bar, (uid, ratings)| {
                                                let spec_nm = d
                                                    .specialist_name
                                                    .clone()
                                                    .unwrap_or_default();
                                                bar.child(
                                                    Button::new(("asst-card-boost", card_idx))
                                                        .xsmall()
                                                        .primary()
                                                        .label(self.t("★ Boost 5★", "★ Nâng 5★"))
                                                        .tooltip(self.t(
                                                            "Stage 20/20 department ratings on this coach (press Ctrl+S to write live)",
                                                            "Nạp sẵn chỉ số 20/20 chuẩn 5★ cho HLV này (nhấn Ctrl+S để ghi vào game)",
                                                        ))
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                if let Some(nz) = NonZeroU32::new(uid)
                                                                {
                                                                    let count =
                                                                        stage_dept_five_star_boost(
                                                                            &mut this
                                                                                .live
                                                                                .entity_editor,
                                                                            EntityTarget::Staff(nz),
                                                                            dept,
                                                                            ratings,
                                                                        );
                                                                    this.live.apply_notice =
                                                                        Some(format!(
                                                                            "{spec_nm} · {} ({count}) · {}",
                                                                            this.t(
                                                                                "5★ Coach Boost staged",
                                                                                "Đã nạp nháp nâng chuẩn 5★"
                                                                            ),
                                                                            this.t(
                                                                                "Press Ctrl+S to apply.",
                                                                                "Nhấn Ctrl+S để lưu vào game."
                                                                            ),
                                                                        ));
                                                                    this.live.open_staff(uid);
                                                                    cx.notify();
                                                                }
                                                            },
                                                        )),
                                                )
                                            },
                                        )
                                        .when_some(spec_uid, |bar, uid| {
                                            bar.child(
                                                Button::new(("asst-tier-dept-edit", card_idx))
                                                    .xsmall()
                                                    .ghost()
                                                    .label(self.t("Edit", "Sửa"))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.live.open_staff(uid);
                                                        cx.notify();
                                                    })),
                                            )
                                        }),
                                ),
                        ),
                );
            }
            grid = grid.child(row);
        }
        grid
    }
}
