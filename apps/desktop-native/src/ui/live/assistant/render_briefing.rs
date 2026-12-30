//! Action Briefing sub-tab: prioritized club health strip, weakest XI position upgrades,
//! immediate fitness/injury triage with 1-click live recovery, expiring/aging alerts, and U21 gems.

use super::super::*;
use super::analysis::{ClubAssistantReport, GapSeverity};
use super::{AssistantTab, fmt_money_compact};

impl AppView {
    pub(super) fn render_assistant_briefing(
        &self,
        report: &ClubAssistantReport,
        cx: &mut Context<Self>,
    ) -> Div {
        let amber = crate::theme::amber_accent(self.dark);
        let sky = crate::theme::sky_accent(self.dark);
        let rose = crate::theme::rose_accent(self.dark);
        let club_uid = report.club_uid;
        let budget = report.transfer_budget_gbp;
        let wage_room = report
            .wage_budget_gbp
            .zip(report.wage_used_gbp)
            .map(|(b, u)| b - u);
        let kpi = |title: &str, value: String, sub: String, accent: Option<Hsla>, cx: &App| {
            div()
                .flex_1()
                .min_w(px(170.))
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
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(title.to_owned()),
                )
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::BOLD)
                        .text_color(accent.unwrap_or(cx.theme().foreground))
                        .child(value),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(sub),
                )
        };

        let doc = &report.doctor;
        let kpi_strip = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(kpi(
                self.t("Best XI Strength", "Sức mạnh đội hình chính"),
                format!("{}/100", report.avg_xi_fit),
                format!("{} {}", self.t("Avg CA", "CA TB"), report.avg_xi_ca),
                Some(cx.theme().primary),
                cx,
            ))
            .child(kpi(
                self.t("Transfer Budget", "Ngân sách chuyển nhượng"),
                fmt_money_compact(budget),
                wage_room.map_or_else(
                    || self.t("Wage room n/a", "Quỹ lương —").to_owned(),
                    |r| {
                        format!(
                            "{} {}/wk",
                            self.t("Wage room", "Dư quỹ lương"),
                            fmt_money_compact(Some(r))
                        )
                    },
                ),
                None,
                cx,
            ))
            .child(kpi(
                self.t("Positions to Upgrade", "Vị trí cần nâng cấp"),
                report.weak_slot_count.to_string(),
                self.t(
                    "Missing cover or below XI avg",
                    "Thiếu dự bị hoặc dưới TB đội",
                )
                .to_owned(),
                (report.weak_slot_count > 0).then_some(amber),
                cx,
            ))
            .child(kpi(
                self.t("Contracts & Dressing Room", "Hợp đồng & Phòng thay đồ"),
                (doc.contract_count + doc.dressing_room_count).to_string(),
                format!(
                    "{} {} · {} {}",
                    doc.contract_count,
                    self.t("contract/wage", "HĐ/lương"),
                    doc.dressing_room_count,
                    self.t("morale/pro", "tâm lý")
                ),
                ((doc.contract_count + doc.dressing_room_count) > 0).then_some(sky),
                cx,
            ))
            .child(kpi(
                self.t("Medical & Bans", "Y tế & Án phạt"),
                doc.medical_count.to_string(),
                format!(
                    "{} · {} {}",
                    doc.grade,
                    doc.succession_count,
                    self.t("aging 31+", "trụ cột 31+")
                ),
                (doc.medical_count > 0).then_some(rose),
                cx,
            ));

        // Card 1: Priority Position Upgrades
        let mut upgrades_card = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .pb_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Icon::new(IconName::Star)
                                    .size(px(15.))
                                    .text_color(cx.theme().primary),
                            )
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                self.t("Priority Position Upgrades", "Vị trí ưu tiên nâng cấp"),
                            )),
                    )
                    .child(
                        Button::new("asst-open-full-depth")
                            .xsmall()
                            .ghost()
                            .label(self.t("Full XI Depth →", "Xem đủ 11 vị trí →"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.assistant.tab = AssistantTab::BestXi;
                                cx.notify();
                            })),
                    ),
            );

        for (i, &slot_idx) in report.priority_upgrades.iter().enumerate() {
            let slot = &report.slots[slot_idx];
            let pos_code = slot.position.clone();
            let cur_fit = slot.starter.as_ref().map_or(55, |s| s.fit);
            let badge_color: Hsla = match slot.severity {
                GapSeverity::Critical => rose,
                GapSeverity::Watch => amber,
                GapSeverity::Solid => cx.theme().primary,
            };
            let starter_line = slot.starter.as_ref().map_or_else(
                || self.t("Empty slot", "Chưa có cầu thủ").to_owned(),
                |s| {
                    format!(
                        "{} · {} {} · CA {} · Fit {}/100",
                        s.name,
                        s.age.map_or_else(|| "—".into(), |a| a.to_string()),
                        self.t("yo", "t"),
                        s.ca.map_or_else(|| "—".into(), |c| c.to_string()),
                        s.fit
                    )
                },
            );
            upgrades_card = upgrades_card.child(
                div()
                    .py_2()
                    .when(i > 0, |r| {
                        r.border_t_1().border_color(cx.theme().border.opacity(0.6))
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .px_2()
                                            .py(px(1.))
                                            .rounded_sm()
                                            .bg(badge_color.opacity(0.16))
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(badge_color)
                                            .child(slot.slot_label.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(cx.theme().foreground)
                                            .child(self.t(slot.reason_en, slot.reason_vi)),
                                    ),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(starter_line),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new(("asst-brief-targets", slot_idx))
                                    .xsmall()
                                    .primary()
                                    .label(self.t("Targets", "Gợi ý"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.recruitment = Default::default();
                                        this.live.assistant.selected_slot = slot_idx;
                                        this.live.assistant.u23_only = false;
                                        this.live.assistant.tab = AssistantTab::Targets;
                                        this.ensure_scout_index(cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new(("asst-brief-filter", slot_idx))
                                    .xsmall()
                                    .outline()
                                    .label(self.t("Filter ↗", "Lọc ↗"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.scout_table.clear_filters();
                                        this.live.scout_table.pos_filter =
                                            scout_table::ScoutPosFilter::from_native_code(
                                                &pos_code,
                                            );
                                        this.live.scout_table.min_fit =
                                            Some(cur_fit.saturating_add(2).clamp(55, 78));
                                        this.live.scout_table.max_value_gbp = budget;
                                        this.live.scout_table.exclude_club_uid = Some(club_uid);
                                        this.live.scout_table.sort =
                                            scout_table::ScoutSort::FitDesc;
                                        this.live.object = LiveObject::Player;
                                        this.live.player_view_mode =
                                            scout_table::PlayerViewMode::ScoutTable;
                                        this.ensure_scout_index(cx);
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }

        // Card 2: Academy U21 Gems (Medical, Contracts, Dressing Room & Aging are unified in Club Doctor above)
        let mut youth_card = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .pb_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        Icon::new(IconName::User)
                            .size(px(15.))
                            .text_color(cx.theme().primary),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t(
                                "Top U21 Academy Prospects",
                                "Tài năng trẻ U21 nổi bật tại CLB",
                            )),
                    ),
            );

        if report.academy_gems.is_empty() {
            youth_card = youth_card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No U21 prospects with recorded potential in this club.",
                        "Chưa có cầu thủ U21 ghi nhận PA trong đội hình hiện tại.",
                    )),
            );
        } else {
            for g in &report.academy_gems {
                let uid = g.uid;
                youth_card = youth_card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().flex_1().min_w_0().truncate().text_xs().child(format!(
                            "{} · {} · {} {} · CA {} → PA {} (+{})",
                            g.name,
                            g.best_pos,
                            g.age,
                            self.t("yo", "t"),
                            g.ca,
                            g.pa,
                            g.headroom
                        )))
                        .child(
                            Button::new(("asst-youth-open", uid as usize))
                                .xsmall()
                                .ghost()
                                .label(self.t("Inspect", "Xem"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_player(uid);
                                    cx.notify();
                                })),
                        ),
                );
            }
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(kpi_strip)
            .child(self.render_club_doctor_panel(report, cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .child(div().flex_1().min_w(px(380.)).child(upgrades_card))
                    .child(div().flex_1().min_w(px(340.)).child(youth_card)),
            )
    }
}
