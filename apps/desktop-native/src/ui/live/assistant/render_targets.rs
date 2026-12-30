//! Transfer Targets sub-tab: Incumbent-compared Upgrade Finder bound to your club's real
//! formation slots & live transfer budget, with 1-click Shortlist and Radar Comparison.
//! Also seamlessly hosts exact-duty player replacements triggered from `Positions & Roles`.

use super::super::*;
use super::analysis::{ClubAssistantReport, TargetFilter, rank_slot_upgrade_targets};
use super::fmt_money_compact;
use crate::ui::live::analysis::analysis_key;

impl AppView {
    pub(super) fn render_assistant_targets(
        &self,
        observation: &Observation,
        report: &ClubAssistantReport,
        cx: &mut Context<Self>,
    ) -> Div {
        // When opened from a specific player's "Find replacements" button, show the exact
        // canonical DutyScorer view with an instant switch back to Club XI Upgrade Slots.
        if self.live.recruitment.has_brief() {
            return div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.t(
                                    "Exact Role-Replacement Search",
                                    "Tìm cầu thủ thay thế đúng vai trò chiến thuật",
                                )),
                        )
                        .child(
                            Button::new("asst-targets-to-xi")
                                .xsmall()
                                .outline()
                                .label(self.t(
                                    "Switch to Club XI Slots",
                                    "Chuyển về nâng cấp đội hình CLB",
                                ))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.recruitment = Default::default();
                                    this.ensure_scout_index(cx);
                                    cx.notify();
                                })),
                        ),
                )
                .child(self.live_recruitment(observation, cx));
        }

        let slot_idx = self
            .live
            .assistant
            .selected_slot
            .min(report.slots.len().saturating_sub(1));
        let slot = report.slots.get(slot_idx);
        let starter = slot.and_then(|s| s.starter.as_ref());
        let pos_code = slot.map_or("CM", |s| s.position.as_str());
        let starter_fit = starter.map(|s| s.fit);
        let starter_ca = starter.and_then(|s| s.ca);
        let starter_uid = starter.map(|s| s.uid);

        let budget_cap = self
            .live
            .assistant
            .within_budget
            .then_some(report.transfer_budget_gbp)
            .flatten()
            .filter(|&b| b > 0);
        let exclude_club = self.live.assistant.outside_club.then_some(report.club_uid);

        let slot_selector = div().flex().flex_wrap().items_center().gap_1().children(
            report.slots.iter().enumerate().map(|(idx, s)| {
                let active = idx == slot_idx;
                let fit_tag = s.starter.as_ref().map_or(0, |p| p.fit);
                let btn = Button::new(("asst-target-slot", idx))
                    .xsmall()
                    .label(format!("{} · {fit_tag}", s.position))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.assistant.selected_slot = idx;
                        this.ensure_scout_index(cx);
                        cx.notify();
                    }));
                if active { btn.primary() } else { btn.outline() }
            }),
        );

        let toggle_btn = |id: &'static str,
                          active: bool,
                          label: String,
                          on_click: Box<dyn Fn(&mut AppView) + 'static>,
                          cx: &mut Context<Self>| {
            let btn = Button::new(id).xsmall().label(label).on_click(cx.listener(
                move |this, _, _, cx| {
                    on_click(this);
                    this.ensure_scout_index(cx);
                    cx.notify();
                },
            ));
            if active { btn.primary() } else { btn.outline() }
        };

        let budget_label = match report.transfer_budget_gbp.filter(|&b| b > 0) {
            Some(b) => format!(
                "{} (≤ {})",
                self.t("Within Budget", "Trong ngân sách"),
                fmt_money_compact(Some(b))
            ),
            None => self.t("Within Budget", "Trong ngân sách").to_owned(),
        };

        let pos_owned = pos_code.to_owned();
        let club_uid = report.club_uid;
        let filter_row = div()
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
                    .gap_1()
                    .child(toggle_btn(
                        "asst-filter-budget",
                        self.live.assistant.within_budget,
                        budget_label,
                        Box::new(|this| {
                            this.live.assistant.within_budget = !this.live.assistant.within_budget;
                        }),
                        cx,
                    ))
                    .child(toggle_btn(
                        "asst-filter-u23",
                        self.live.assistant.u23_only,
                        self.t("U23 Succession", "Kế cận U23").to_owned(),
                        Box::new(|this| {
                            this.live.assistant.u23_only = !this.live.assistant.u23_only;
                        }),
                        cx,
                    ))
                    .child(toggle_btn(
                        "asst-filter-expiring",
                        self.live.assistant.expiring_only,
                        self.t("Expiring / Free", "Sắp hết HĐ / Tự do").to_owned(),
                        Box::new(|this| {
                            this.live.assistant.expiring_only = !this.live.assistant.expiring_only;
                        }),
                        cx,
                    ))
                    .child(toggle_btn(
                        "asst-filter-outside",
                        self.live.assistant.outside_club,
                        format!("{} {}", self.t("Outside", "Ngoài"), report.club_name),
                        Box::new(|this| {
                            this.live.assistant.outside_club = !this.live.assistant.outside_club;
                        }),
                        cx,
                    )),
            )
            .child(
                Button::new("asst-open-players-filter")
                    .xsmall()
                    .ghost()
                    .icon(IconName::Search)
                    .label(self.t(
                        "Open Full Filters in Players ↗",
                        "Mở bộ lọc đầy đủ tại Cầu thủ ↗",
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.scout_table.clear_filters();
                        this.live.scout_table.pos_filter =
                            scout_table::ScoutPosFilter::from_native_code(&pos_owned);
                        this.live.scout_table.max_value_gbp = budget_cap;
                        this.live.scout_table.exclude_club_uid = Some(club_uid);
                        if this.live.assistant.u23_only {
                            this.live.scout_table.max_age = Some(23);
                        }
                        if this.live.assistant.expiring_only {
                            this.live.scout_table.expiring_only = true;
                        }
                        this.live.scout_table.sort = scout_table::ScoutSort::FitDesc;
                        this.live.object = LiveObject::Player;
                        this.live.player_view_mode = scout_table::PlayerViewMode::ScoutTable;
                        this.ensure_scout_index(cx);
                        cx.notify();
                    })),
            );

        // Baseline banner showing the incumbent player you are trying to upgrade
        let baseline = div()
            .p_3()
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
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .px_2()
                            .py(px(2.))
                            .rounded_sm()
                            .bg(cx.theme().primary.opacity(0.16))
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(slot.map_or_else(String::new, |s| s.slot_label.clone())),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(match starter {
                                Some(s) => format!(
                                    "{}: {} · {} {} · CA {} / PA {} · Fit {}/100",
                                    self.t("Current Starter", "Đá chính hiện tại"),
                                    s.name,
                                    s.age.map_or_else(|| "—".into(), |a| a.to_string()),
                                    self.t("yo", "t"),
                                    s.ca.map_or_else(|| "—".into(), |c| c.to_string()),
                                    s.pa.map_or_else(|| "—".into(), |p| p.to_string()),
                                    s.fit
                                ),
                                None => self
                                    .t(
                                        "No natural starter in this slot",
                                        "Chưa có cầu thủ đá chính ở vị trí này",
                                    )
                                    .to_owned(),
                            }),
                    ),
            )
            .when_some(starter_uid, |row, uid| {
                row.child(
                    Button::new("asst-open-incumbent")
                        .xsmall()
                        .ghost()
                        .label(self.t("Inspect Starter", "Xem đá chính"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.open_player(uid);
                            cx.notify();
                        })),
                )
            });

        let st = &self.live.scout_table;
        let mut results_box = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_1();

        if st.scanning {
            results_box = results_box.child(
                div()
                    .py_3()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{} {}/{}…",
                        self.t(
                            "Indexing live player database",
                            "Đang lập chỉ mục toàn bộ cầu thủ"
                        ),
                        st.scanned_count.load(std::sync::atomic::Ordering::Relaxed),
                        st.total_count
                    )),
            );
        } else if st.rows.is_empty() {
            results_box = results_box.child(
                div()
                    .py_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "Build the live player index once to rank instant upgrade targets across the whole database.",
                                "Lập chỉ mục cầu thủ 1 lần để xếp hạng tức thì mục tiêu nâng cấp toàn giải.",
                            )),
                    )
                    .child(
                        Button::new("asst-targets-index-now")
                            .small()
                            .primary()
                            .icon(IconName::Play)
                            .label(self.t("Index Players Now", "Quét cầu thủ ngay"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.ensure_scout_index(cx);
                                cx.notify();
                            })),
                    ),
            );
        } else {
            let targets = rank_slot_upgrade_targets(
                &st.rows,
                &TargetFilter {
                    slot_pos: pos_code,
                    starter_fit,
                    starter_ca,
                    exclude_club_uid: exclude_club,
                    max_value_gbp: budget_cap,
                    u23_only: self.live.assistant.u23_only,
                    expiring_only: self.live.assistant.expiring_only,
                    active_world: st.active_world,
                    limit: 30,
                },
            );
            results_box = results_box.child(
                div()
                    .pb_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(160.))
                            .child(self.t("Candidate", "Ứng viên")),
                    )
                    .child(div().w(px(130.)).child(self.t("Club", "CLB")))
                    .child(div().w(px(40.)).child(self.t("Age", "Tuổi")))
                    .child(div().w(px(95.)).child(self.t("Fit (Δ)", "Độ hợp (Δ)")))
                    .child(div().w(px(85.)).child("CA / PA"))
                    .child(div().w(px(76.)).child(self.t("Value", "Giá trị")))
                    .child(div().w(px(160.)).child(self.t("Actions", "Thao tác"))),
            );

            if targets.is_empty() {
                results_box = results_box.child(
                    div()
                        .py_3()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "No players match the current budget / age / contract filters. Try disabling 'Within Budget' or 'Expiring'.",
                            "Không có cầu thủ nào khớp bộ lọc ngân sách / tuổi / hợp đồng. Thử tắt 'Trong ngân sách' hoặc 'Sắp hết HĐ'.",
                        )),
                );
            } else {
                let key = analysis_key(observation);
                for t in targets {
                    let r = t.row;
                    let uid = r.uid;
                    let starred = st.is_shortlisted(uid);
                    let fit_str = match (r.best_fit, t.fit_delta) {
                        (Some(f), Some(d)) if d > 0 => format!("{f} (+{d})"),
                        (Some(f), Some(d)) if d < 0 => format!("{f} ({d})"),
                        (Some(f), Some(_)) => format!("{f} (0)"),
                        (Some(f), None) => format!("{f}"),
                        _ => "—".to_owned(),
                    };
                    let fit_color: Hsla = match t.fit_delta {
                        Some(d) if d > 0 => cx.theme().primary,
                        Some(d) if d < 0 => cx.theme().muted_foreground,
                        _ => cx.theme().foreground,
                    };

                    results_box = results_box.child(
                        div()
                            .id(("asst-target-row", uid as usize))
                            .py(px(4.))
                            .border_t_1()
                            .border_color(cx.theme().border.opacity(0.5))
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().accent))
                            .on_mouse_down(
                                gpui::MouseButton::Right,
                                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.open_entity_context_menu(
                                        super::super::context_menu::ContextMenuTarget::Player(uid),
                                        ev,
                                        cx,
                                    );
                                }),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.open_player(uid);
                                cx.notify();
                            }))
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(160.))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(format!("{} · {}", r.name, r.best_pos)),
                                    )
                                    .child(self.copy_name_button(
                                        ("asst-tgt-copy", uid as usize),
                                        r.name.clone(),
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .w(px(130.))
                                    .truncate()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if r.club.is_empty() {
                                        self.t("Free Agent", "Tự do").to_owned()
                                    } else {
                                        r.club.clone()
                                    }),
                            )
                            .child(
                                div()
                                    .w(px(40.))
                                    .child(r.age.map_or_else(|| "—".into(), |a| a.to_string())),
                            )
                            .child(
                                div()
                                    .w(px(95.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(fit_color)
                                    .child(fit_str),
                            )
                            .child(div().w(px(85.)).child(format!(
                                "{}/{}",
                                r.ca.map_or_else(|| "—".into(), |c| c.to_string()),
                                r.pa.map_or_else(|| "—".into(), |p| p.to_string())
                            )))
                            .child(div().w(px(76.)).child(fmt_money_compact(r.value_gbp)))
                            .child(
                                div()
                                    .w(px(160.))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child({
                                        let btn = Button::new(("asst-star", uid as usize))
                                            .xsmall()
                                            .label(if starred { "★" } else { "☆" })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.live.scout_table.toggle_shortlist(uid);
                                                cx.notify();
                                            }));
                                        if starred { btn.primary() } else { btn.ghost() }
                                    })
                                    .when_some(starter_uid, |row, base_uid| {
                                        row.child(
                                            Button::new(("asst-cmp", uid as usize))
                                                .xsmall()
                                                .outline()
                                                .label(self.t("Compare", "So sánh"))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(
                                                        crate::ui::live::Admission::Observed(obs),
                                                    ) = &this.live_admission
                                                    {
                                                        this.live.analysis.pin_compare(
                                                            key,
                                                            obs.roster(),
                                                            base_uid,
                                                        );
                                                        this.live.open_player(uid);
                                                        this.live.tab = LiveTab::Compare;
                                                        cx.notify();
                                                    }
                                                })),
                                        )
                                    })
                                    .child(
                                        Button::new(("asst-open-cand", uid as usize))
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
            }
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(slot_selector)
            .child(baseline)
            .child(filter_row)
            .child(results_box)
    }
}
