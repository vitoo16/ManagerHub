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

        let risk_total = report.injured.len() + report.fitness_risks.len();
        let contract_age_total = report.expiring.len() + report.aging_starters.len();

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
                self.t("Contracts & Succession", "Hợp đồng & Kế cận"),
                contract_age_total.to_string(),
                format!(
                    "{} {} · {} 31+",
                    report.expiring.len(),
                    self.t("expiring", "sắp hết HĐ"),
                    report.aging_starters.len()
                ),
                (contract_age_total > 0).then_some(sky),
                cx,
            ))
            .child(kpi(
                self.t("Squad Readiness Risks", "Cảnh báo thể lực & y tế"),
                risk_total.to_string(),
                format!(
                    "{} {} · {} {}",
                    report.injured.len(),
                    self.t("injured", "chấn thương"),
                    report.fitness_risks.len(),
                    self.t("tired/low morale", "mệt/tinh thần thấp")
                ),
                (risk_total > 0).then_some(rose),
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

        // Card 2: Contracts & Aging Succession
        let mut contracts_card = div()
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
                            .child(Icon::new(IconName::BookOpen).size(px(15.)).text_color(sky))
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                self.t(
                                    "Expiring Contracts & Succession",
                                    "Hợp đồng sắp hết & Kế cận trụ cột",
                                ),
                            )),
                    )
                    .when(!report.expiring.is_empty(), |hdr| {
                        let all_uids: Vec<u32> =
                            report.expiring.iter().take(12).map(|e| e.uid).collect();
                        hdr.child(
                            Button::new("asst-renew-all-expiring")
                                .xsmall()
                                .outline()
                                .label(self.t("Renew Top +3Y", "Gia hạn +3 năm"))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.renew_players_contracts_live(all_uids.clone(), 3, cx);
                                })),
                        )
                    }),
            );

        if report.expiring.is_empty() && report.aging_starters.is_empty() {
            contracts_card = contracts_card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No contracts expiring within 12 months and no starters aged 31+.",
                        "Không có cầu thủ hết hạn HĐ trong 12 tháng và không có trụ cột 31+ tuổi.",
                    )),
            );
        } else {
            for e in report.expiring.iter().take(4) {
                let uid = e.uid;
                contracts_card = contracts_card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().flex_1().min_w_0().truncate().text_xs().child(format!(
                            "{} · CA {} · {}/wk · {} {}",
                            e.name,
                            e.ca.map_or_else(|| "—".into(), |c| c.to_string()),
                            fmt_money_compact(e.weekly_wage),
                            self.t("Exp", "Hết"),
                            e.expiry
                        )))
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new(("asst-exp-renew", uid as usize))
                                        .xsmall()
                                        .outline()
                                        .label("+3Y")
                                        .disabled(self.busy)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.renew_players_contracts_live(vec![uid], 3, cx);
                                        })),
                                )
                                .child(
                                    Button::new(("asst-exp-open", uid as usize))
                                        .xsmall()
                                        .ghost()
                                        .label(self.t("Open", "Mở"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.open_player(uid);
                                            cx.notify();
                                        })),
                                ),
                        ),
                );
            }
            for ag in report.aging_starters.iter().take(3) {
                let slot_idx = ag.slot_idx;
                let succ_text = ag.successor.as_ref().map_or_else(
                    || {
                        self.t("No U23 successor in squad", "Chưa có cầu thủ U23 kế cận")
                            .to_owned()
                    },
                    |succ| {
                        format!(
                            "{}: {} ({} {} · PA {})",
                            self.t("Heir", "Kế cận"),
                            succ.name,
                            succ.age,
                            self.t("yo", "t"),
                            succ.pa.map_or_else(|| "—".into(), |p| p.to_string())
                        )
                    },
                );
                contracts_card = contracts_card.child(
                    div()
                        .pt_1()
                        .border_t_1()
                        .border_color(cx.theme().border.opacity(0.5))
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
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(format!(
                                            "[{}] {} ({} {})",
                                            ag.position,
                                            ag.starter_name,
                                            ag.starter_age,
                                            self.t("yo", "tuổi")
                                        )),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(succ_text),
                                ),
                        )
                        .child(
                            Button::new(("asst-succ-find", slot_idx))
                                .xsmall()
                                .outline()
                                .label(self.t("U23 Targets", "Tìm U23"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.recruitment = Default::default();
                                    this.live.assistant.selected_slot = slot_idx;
                                    this.live.assistant.u23_only = true;
                                    this.live.assistant.tab = AssistantTab::Targets;
                                    this.ensure_scout_index(cx);
                                    cx.notify();
                                })),
                        ),
                );
            }
        }

        // Card 3: Squad Fitness & Injury Triage
        let mut medical_card = div()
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
                            .child(Icon::new(IconName::Heart).size(px(15.)).text_color(rose))
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                self.t("Fitness & Injury Triage", "Y tế, Thể lực & Tinh thần"),
                            )),
                    )
                    .child(
                        Button::new("asst-heal-whole-squad")
                            .xsmall()
                            .primary()
                            .icon(IconName::Heart)
                            .label(self.t("Heal Whole Squad", "Hồi 100% cả đội"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.heal_and_inspire_whole_squad(club_uid, cx);
                            })),
                    ),
            );

        if report.injured.is_empty() && report.fitness_risks.is_empty() {
            medical_card =
                medical_card.child(div().text_xs().text_color(cx.theme().primary).child(self.t(
                    "Full squad is fit (≥85%), healthy, and in good morale.",
                    "Toàn đội khỏe mạnh (≥85%), không chấn thương và tinh thần ổn định.",
                )));
        } else {
            for p in report.injured.iter().take(4) {
                let uid = p.uid;
                medical_card = medical_card.child(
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
                                .text_color(rose)
                                .child(format!(
                                    "{} ({}) · {}",
                                    p.name,
                                    p.best_pos,
                                    p.injury_text.as_deref().unwrap_or("Injured")
                                )),
                        )
                        .child(
                            Button::new(("asst-heal-inj", uid as usize))
                                .xsmall()
                                .outline()
                                .label(self.t("Heal", "Chữa trị"))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.heal_single_player_live(uid, cx);
                                })),
                        ),
                );
            }
            for p in report.fitness_risks.iter().take(5) {
                let uid = p.uid;
                medical_card = medical_card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().flex_1().min_w_0().truncate().text_xs().child(format!(
                            "{} ({}) · {} {}% · {} {}/20{}",
                            p.name,
                            p.best_pos,
                            self.t("Cond", "TL"),
                            p.cond_pct,
                            self.t("Mor", "TT"),
                            p.morale,
                            if p.ban_count > 0 {
                                format!(" · {}", self.t("Banned", "Treo giò"))
                            } else {
                                String::new()
                            }
                        )))
                        .child(
                            Button::new(("asst-heal-fit", uid as usize))
                                .xsmall()
                                .ghost()
                                .label(self.t("Heal 100%", "Hồi 100%"))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.heal_single_player_live(uid, cx);
                                })),
                        ),
                );
            }
        }

        // Card 4: Academy U21 Gems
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

        div().flex().flex_col().gap_3().child(kpi_strip).child(
            div()
                .flex()
                .flex_wrap()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(380.))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(upgrades_card)
                        .child(contracts_card),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(360.))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(medical_card)
                        .child(youth_card),
                ),
        )
    }
}
