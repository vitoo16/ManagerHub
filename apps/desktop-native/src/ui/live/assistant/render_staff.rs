//! 3-Tier Staff & Coaching Audit + Live World Recruitment Advisor (`Assistant → Staff & Coaching`).
//!
//! Audits coaching quality independently across all three club teams (`First Team`, `U23 / U21`,
//! `U18`) plus club-wide `Medical & Scouting` (`Physio`, `Scouting`, `Youth Dev. / HoYD`,
//! `Assistant & Tactics`) and scans the live world staff database for the highest-impact hires.

use super::super::*;
use super::analysis::ClubAssistantReport;
use super::fmt_money_compact;
use super::staff_advisor::{
    StaffAdvisorScope, StaffDeptId, StaffHireFilter, TierDeptAudit, TierStaffAudit,
    audit_club_three_tier_staff, recommend_staff_hires,
};
use managerhub_fm_live::GameEdition;

fn stars_color(stars_x10: u8, dark: bool) -> Hsla {
    if stars_x10 >= 45 {
        crate::theme::emerald_accent(dark)
    } else if stars_x10 >= 40 {
        crate::theme::sky_accent(dark)
    } else if stars_x10 >= 30 {
        crate::theme::amber_accent(dark)
    } else {
        crate::theme::rose_accent(dark)
    }
}

fn fmt_stars(stars_x10: u8) -> String {
    if stars_x10 == 0 {
        "0.0 ★".into()
    } else {
        format!("{:.1} ★", f32::from(stars_x10) / 10.0)
    }
}

impl AppView {
    pub(super) fn render_assistant_staff(
        &self,
        observation: &Observation,
        report: &ClubAssistantReport,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let is_fm13 = observation.edition() == GameEdition::Fm2013;
        let game_date = observation.candidate_game_date();
        let audit = audit_club_three_tier_staff(roster, report.club_uid, is_fm13);

        let scope = self.live.assistant.staff_scope;
        let active_tier: &TierStaffAudit = audit.tier(scope);
        let selected_dept: StaffDeptId = self
            .live
            .assistant
            .staff_dept
            .filter(|d| active_tier.departments.iter().any(|x| x.dept == *d))
            .unwrap_or_else(|| {
                active_tier
                    .departments
                    .iter()
                    .min_by_key(|d| (d.stars_x10, d.score))
                    .map_or_else(|| scope.default_dept(), |d| d.dept)
            });
        let selected_audit: Option<&TierDeptAudit> = active_tier
            .departments
            .iter()
            .find(|d| d.dept == selected_dept);
        let current_stars_x10 = selected_audit.map_or(0, |d| d.stars_x10);

        let hire_filter = self.live.assistant.staff_hire_filter;
        let youth_wwy_only = self.live.assistant.staff_youth_wwy_only;
        let candidates = recommend_staff_hires(
            roster,
            report.club_uid,
            game_date,
            scope,
            selected_dept,
            current_stars_x10,
            hire_filter,
            youth_wwy_only,
            12,
        );

        let tier_strip = self.render_staff_tier_strip(&audit, scope, cx);
        let dept_grid = self.render_staff_dept_grid(active_tier, selected_dept, cx);
        let recruit_panel = self.render_staff_recruit_panel(
            active_tier,
            selected_dept,
            current_stars_x10,
            hire_filter,
            youth_wwy_only,
            &candidates,
            cx,
        );
        let club_roster = self.render_tier_staff_roster(active_tier, cx);

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(tier_strip)
            .child(dept_grid)
            .child(recruit_panel)
            .child(club_roster)
    }

    fn render_staff_tier_strip(
        &self,
        audit: &super::staff_advisor::ClubThreeTierStaffAudit,
        active_scope: StaffAdvisorScope,
        cx: &mut Context<Self>,
    ) -> Div {
        let vi = self.vi();
        let tiers = [
            &audit.first_team,
            &audit.reserve,
            &audit.youth,
            &audit.support,
        ];
        let amber = crate::theme::amber_accent(self.dark);
        let emerald = crate::theme::emerald_accent(self.dark);

        let mut row = div().flex().flex_wrap().gap_2();
        for (idx, t) in tiers.iter().enumerate() {
            let scope = t.scope;
            let active = scope == active_scope;
            let star_c = stars_color(t.avg_stars_x10, self.dark);
            let title = if vi { &t.label_vi } else { &t.label_en };
            row = row.child(
                div()
                    .id(("asst-staff-tier", idx))
                    .flex_1()
                    .min_w(px(200.))
                    .p_3()
                    .rounded(cx.theme().radius)
                    .bg(if active {
                        cx.theme()
                            .primary
                            .opacity(if self.dark { 0.16 } else { 0.10 })
                    } else {
                        cx.theme().sidebar
                    })
                    .border_1()
                    .border_color(if active {
                        cx.theme().primary
                    } else {
                        cx.theme().border
                    })
                    .cursor_pointer()
                    .hover(|s| s.border_color(cx.theme().primary.opacity(0.65)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.assistant.staff_scope = scope;
                        this.live.assistant.staff_dept = None;
                        cx.notify();
                    }))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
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
                                    .truncate()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if active {
                                        cx.theme().primary
                                    } else {
                                        cx.theme().foreground
                                    })
                                    .child(format!("{title} ({})", t.staff_count)),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .px(px(6.))
                                    .py(px(1.))
                                    .rounded(px(5.))
                                    .bg(star_c.opacity(0.16))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(star_c)
                                    .child(format!(
                                        "{} {}",
                                        self.t("Avg", "TB"),
                                        fmt_stars(t.avg_stars_x10)
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .text_xs()
                            .child(
                                div()
                                    .whitespace_nowrap()
                                    .text_color(if t.weak_count > 0 { amber } else { emerald })
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(if t.weak_count > 0 {
                                        format!(
                                            "▲ {} {}",
                                            t.weak_count,
                                            self.t("dept(s) < 4.0★", "mảng dưới 4.0★")
                                        )
                                    } else {
                                        self.t("✓ All ≥ 4.0★", "✓ Tất cả ≥ 4.0★").to_owned()
                                    }),
                            )
                            .child(
                                div()
                                    .whitespace_nowrap()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{} {}",
                                        t.departments.len(),
                                        self.t("areas", "mảng")
                                    )),
                            ),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "Audit coaching quality separately for First Team, U21/U23, U18 & Club Medical/Scouting. Click any department to see top world hires.",
                                "Đánh giá riêng chất lượng huấn luyện của Đội 1, U21/U23, U18 và Y tế/Tuyển trạch. Bấm từng mảng để xem gợi ý chiêu mộ nhân sự tốt nhất.",
                            )),
                    )
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if audit.total_weak_depts() > 0 {
                                amber
                            } else {
                                emerald
                            })
                            .child(format!(
                                "{}: {} {}",
                                self.t("Club-wide gaps", "Tổng mảng cần nâng"),
                                audit.total_weak_depts(),
                                self.t("below 4.0★", "dưới 4.0★")
                            )),
                    ),
            )
            .child(row)
    }

    fn render_staff_dept_grid(
        &self,
        tier: &TierStaffAudit,
        selected_dept: StaffDeptId,
        cx: &mut Context<Self>,
    ) -> Div {
        let vi = self.vi();
        const COLS: usize = 4;
        let mut grid = div().flex().flex_col().gap_2();

        for (row_idx, chunk) in tier.departments.chunks(COLS).enumerate() {
            let mut row = div().flex().flex_wrap().gap_2();
            for (col_idx, d) in chunk.iter().enumerate() {
                let dept = d.dept;
                let selected = dept == selected_dept;
                let color = stars_color(d.stars_x10, self.dark);
                let ratio = (f32::from(d.stars_x10) / 50.0).clamp(0.0, 1.0);
                let spec_uid = d.specialist_uid;
                let card_idx = row_idx * COLS + col_idx;

                row = row.child(
                    div()
                        .id(("asst-tier-dept-card", card_idx))
                        .flex_1()
                        .min_w(px(210.))
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(if selected {
                            color.opacity(if self.dark { 0.14 } else { 0.09 })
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
                        .hover(|s| s.border_color(cx.theme().primary.opacity(0.70)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.assistant.staff_dept = Some(dept);
                            cx.notify();
                        }))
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
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(cx.theme().foreground)
                                        .child(if vi { dept.label_vi() } else { dept.label_en() }),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(color)
                                        .child(fmt_stars(d.stars_x10)),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(5.))
                                .rounded_full()
                                .bg(cx.theme().muted)
                                .overflow_hidden()
                                .child(div().h_full().w(relative(ratio)).bg(color)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_1()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().foreground)
                                        .child(d.specialist_name.clone().unwrap_or_else(|| {
                                            self.t("No specialist", "Chưa có HLV").to_owned()
                                        })),
                                )
                                .when_some(spec_uid, |r, uid| {
                                    r.child(
                                        Button::new(("asst-tier-dept-edit", card_idx))
                                            .xsmall()
                                            .ghost()
                                            .label(self.t("Edit", "Sửa"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.live.open_staff(uid);
                                                cx.notify();
                                            })),
                                    )
                                }),
                        )
                        .when(!d.specialist_summary.is_empty(), |card| {
                            card.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(d.specialist_summary.clone()),
                            )
                        }),
                );
            }
            grid = grid.child(row);
        }
        grid
    }

    #[allow(clippy::too_many_arguments)]
    fn render_staff_recruit_panel(
        &self,
        tier: &TierStaffAudit,
        dept: StaffDeptId,
        current_stars_x10: u8,
        filter: StaffHireFilter,
        youth_wwy_only: bool,
        candidates: &[super::staff_advisor::StaffRecruitmentCandidate],
        cx: &mut Context<Self>,
    ) -> Div {
        let vi = self.vi();
        let emerald = crate::theme::emerald_accent(self.dark);
        let sky = crate::theme::sky_accent(self.dark);
        let amber = crate::theme::amber_accent(self.dark);
        let tier_name = if vi { &tier.label_vi } else { &tier.label_en };
        let dept_name = if vi { dept.label_vi() } else { dept.label_en() };

        let filter_btn =
            |id: &'static str, f: StaffHireFilter, label: &'static str, cx: &mut Context<Self>| {
                let active = filter == f;
                Button::new(id)
                    .xsmall()
                    .label(label)
                    .map(|b| if active { b.primary() } else { b.outline() })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.assistant.staff_hire_filter = f;
                        cx.notify();
                    }))
            };

        let mut panel = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().primary.opacity(0.40))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .pb_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(cx.theme().foreground)
                                            .child(format!(
                                                "{} · {tier_name} — {dept_name}",
                                                self.t(
                                                    "Recommended Staff Hires",
                                                    "Gợi ý chiêu mộ Nhân sự"
                                                )
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .whitespace_nowrap()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded(px(5.))
                                            .bg(stars_color(current_stars_x10, self.dark)
                                                .opacity(0.16))
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(stars_color(current_stars_x10, self.dark))
                                            .child(format!(
                                                "{}: {}",
                                                self.t("Current", "Hiện tại"),
                                                fmt_stars(current_stars_x10)
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{}: {}",
                                        self.t("Formula", "Tiêu chí"),
                                        dept.formula_hint(vi)
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(filter_btn(
                                "asst-hire-all",
                                StaffHireFilter::All,
                                self.t("All World", "Toàn thế giới"),
                                cx,
                            ))
                            .child(filter_btn(
                                "asst-hire-free",
                                StaffHireFilter::FreeAgentOnly,
                                self.t("Free Agents", "Tự do (Free)"),
                                cx,
                            ))
                            .child(filter_btn(
                                "asst-hire-exp",
                                StaffHireFilter::Expiring12m,
                                self.t("Expiring ≤ 12m", "Hết HĐ ≤ 12T"),
                                cx,
                            ))
                            .when(tier.scope.is_youth_tier(), |bar| {
                                bar.child(
                                    Button::new("asst-hire-wwy")
                                        .xsmall()
                                        .label(self.t("WWY ≥ 15", "HLV Trẻ ≥ 15"))
                                        .map(|b| {
                                            if youth_wwy_only {
                                                b.primary()
                                            } else {
                                                b.outline()
                                            }
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.live.assistant.staff_youth_wwy_only =
                                                !this.live.assistant.staff_youth_wwy_only;
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            );

        if candidates.is_empty() {
            return panel.child(
                div()
                    .py_3()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No higher-rated world staff match this filter right now. Try switching to All World or relaxing the WWY filter.",
                        "Chưa có nhân sự thế giới nào cao sao hơn theo bộ lọc này. Hãy thử chuyển sang Toàn thế giới hoặc tắt lọc HLV Trẻ.",
                    )),
            );
        }

        for (idx, c) in candidates.iter().enumerate() {
            let uid = c.uid;
            let st_color = stars_color(c.stars_x10, self.dark);
            let gain_label = if c.star_gain_x10 > 0 {
                format!(
                    "{} (+{:.1}★)",
                    fmt_stars(c.stars_x10),
                    f32::from(c.star_gain_x10) / 10.0
                )
            } else {
                fmt_stars(c.stars_x10)
            };
            let club_badge = if c.is_free_agent {
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded_sm()
                    .bg(emerald.opacity(0.18))
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(emerald)
                    .child(self.t("Free Agent", "Tự do"))
            } else {
                div()
                    .max_w(px(150.))
                    .truncate()
                    .text_xs()
                    .text_color(if c.expiring_12m {
                        amber
                    } else {
                        cx.theme().muted_foreground
                    })
                    .child(c.club_name.clone().unwrap_or_else(|| "—".into()))
            };
            let contract_text = if c.is_free_agent {
                self.t("No comp.", "Không phí").to_owned()
            } else {
                let wage = fmt_money_compact(c.weekly_wage_gbp);
                let exp = c
                    .expiry_date
                    .map(|d| d.format("%Y-%m").to_string())
                    .unwrap_or_else(|| "—".into());
                format!("{wage}/w · {exp}")
            };

            panel = panel.child(
                div()
                    .id(("asst-hire-row", uid as usize))
                    .px_2()
                    .py(px(6.))
                    .rounded(px(6.))
                    .border_t_1()
                    .border_color(cx.theme().border.opacity(0.5))
                    .hover(|s| s.bg(cx.theme().accent.opacity(0.35)))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.open_entity_context_menu(
                                super::super::context_menu::ContextMenuTarget::Staff(uid),
                                ev,
                                cx,
                            );
                        }),
                    )
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(210.))
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_none()
                                    .min_w(px(28.))
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("#{}", idx + 1)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(cx.theme().foreground)
                                                    .child(c.name.clone()),
                                            )
                                            .child(self.copy_name_button(
                                                ("asst-staff-copy", uid as usize),
                                                c.name.clone(),
                                                cx,
                                            ))
                                            .when_some(c.age, |r, age| {
                                                r.child(
                                                    div()
                                                        .flex_none()
                                                        .whitespace_nowrap()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(format!(
                                                            "{age}{}",
                                                            self.t("y", "t")
                                                        )),
                                                )
                                            })
                                            .child(club_badge),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(sky)
                                            .truncate()
                                            .child(c.key_stats.clone()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .bg(st_color.opacity(0.18))
                                    .border_1()
                                    .border_color(st_color.opacity(0.45))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(st_color)
                                    .child(gain_label),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .min_w(px(72.))
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(format!("CA {}/{}", c.ca, c.pa)),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .min_w(px(110.))
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(contract_text),
                            )
                            .child(
                                Button::new(("asst-hire-open", uid as usize))
                                    .xsmall()
                                    .outline()
                                    .label(self.t("Open Profile", "Mở hồ sơ"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.open_staff(uid);
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }
        panel
    }

    fn render_tier_staff_roster(&self, tier: &TierStaffAudit, cx: &mut Context<Self>) -> Div {
        let vi = self.vi();
        let tier_name = if vi { &tier.label_vi } else { &tier.label_en };
        let mut table = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .pb_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!(
                                "{} · {tier_name} ({})",
                                self.t("Current Staff Roster", "Đội ngũ hiện tại"),
                                tier.members.len()
                            )),
                    )
                    .child(
                        Button::new("asst-browse-all-staff")
                            .xsmall()
                            .outline()
                            .label(self.t("Browse All Staff ↗", "Duyệt toàn bộ Nhân sự ↗"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.object = LiveObject::Staff;
                                cx.notify();
                            })),
                    ),
            );

        if tier.members.is_empty() {
            return table.child(
                div()
                    .py_2()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No coaching/support staff currently assigned to this tier.",
                        "Chưa có nhân sự nào được phân công cho tuyến đội này.",
                    )),
            );
        }

        for m in &tier.members {
            let uid = m.uid;
            let st_color = stars_color(m.best_stars_x10, self.dark);
            table = table.child(
                div()
                    .id(("asst-roster-row", uid as usize))
                    .py(px(5.))
                    .border_t_1()
                    .border_color(cx.theme().border.opacity(0.5))
                    .hover(|s| s.bg(cx.theme().accent.opacity(0.28)))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.open_entity_context_menu(
                                super::super::context_menu::ContextMenuTarget::Staff(uid),
                                ev,
                                cx,
                            );
                        }),
                    )
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(160.))
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(if m.is_human {
                                format!("{} ({})", m.name, self.t("You", "Bạn"))
                            } else {
                                m.name.clone()
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(170.))
                            .whitespace_nowrap()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "{}: {}",
                                if vi {
                                    m.best_dept.label_vi()
                                } else {
                                    m.best_dept.label_en()
                                },
                                fmt_stars(m.best_stars_x10)
                            )),
                    )
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(62.))
                            .whitespace_nowrap()
                            .text_color(st_color)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("WWY {}", m.ratings.working_with_youngsters)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(82.))
                            .whitespace_nowrap()
                            .child(format!(
                                "CA {}/{}",
                                m.ratings.current_ability, m.ratings.potential_ability
                            )),
                    )
                    .child(
                        Button::new(("asst-staff-edit", uid as usize))
                            .xsmall()
                            .outline()
                            .label(self.t("Edit Staff", "Sửa nhân sự"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.open_staff(uid);
                                cx.notify();
                            })),
                    ),
            );
        }
        table
    }
}
