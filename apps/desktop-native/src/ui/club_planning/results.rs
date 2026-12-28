//! Club planning results, lineup projection, and pagination renderers.
use super::*;

impl AppView {
    fn open_planning_player(&mut self, uid: i32, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.search
            .update(cx, |state, cx| state.set_value(uid.to_string(), window, cx));
        self.restore_uid = Some(uid);
        let query = super::super::IdentityQuery {
            search: uid.to_string(),
            ..Default::default()
        };
        self.browse_kind(super::super::EntityKind::Player, query, 0, cx);
    }
    fn planning_player_link(&self, uid: i32, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new(SharedString::from(format!("planning-inspect-{uid}")))
            .small()
            .outline()
            .label(self.t("Open player profile", "Mở hồ sơ cầu thủ"))
            .disabled(self.busy)
            .on_click(
                cx.listener(move |this, _, window, cx| this.open_planning_player(uid, window, cx)),
            )
    }
    fn planning_pager(
        &self,
        offset: usize,
        size: usize,
        total: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let end = (offset + size).min(total);
        div()
            .flex()
            .gap_2()
            .items_center()
            .child(
                Button::new("planning-prev")
                    .small()
                    .label(self.t("Previous", "Trước"))
                    .disabled(self.busy || offset == 0)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.run_planning(offset.saturating_sub(size), cx)
                    })),
            )
            .child(div().flex_1().text_sm().child(format!(
                "{}–{end} / {total}",
                if total == 0 { 0 } else { offset + 1 }
            )))
            .child(
                Button::new("planning-next")
                    .small()
                    .label(self.t("Next", "Sau"))
                    .disabled(self.busy || end == total)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.run_planning(offset + size, cx)),
                    ),
            )
    }
    fn planning_lineup(&self, label: &str, s: &Solution, cx: &App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{} · {}/11 · {}",
                    label,
                    s.lineup.len(),
                    s.average_role_score
                        .map_or_else(|| "—".into(), |n| format!("{n:.1}"))
                )))
            .children(s.lineup.iter().map(|a| {
                property(
                    a.slot.label().into(),
                    format!("{} · {}", a.name, a.role_score),
                    cx,
                )
            }))
    }
    pub(super) fn planning_results(
        &self,
        result: &SessionClubPlanning,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius);
        macro_rules! info {
            ($en:literal,$vi:literal,$value:expr) => {
                panel = panel.child(property(self.t($en, $vi).into(), $value, cx));
            };
        }
        match result.data() {
            PlanningData::Runway(r) => {
                let f = r.finance;
                info!(
                    "Finance source",
                    "Nguồn tài chính",
                    match f.finance_type {
                        FinanceType::Full => self.t("Full", "Đầy đủ"),
                        FinanceType::Basic => self.t("Basic", "Cơ bản"),
                        FinanceType::None => self.t("Unavailable", "Không có"),
                    }
                    .into()
                );
                info!("Cash balance", "Số dư", gbp(f.balance_gbp.map(i64::from)));
                info!(
                    "Transfer budget",
                    "Ngân sách chuyển nhượng",
                    gbp(f.transfer_budget_gbp.map(i64::from))
                );
                info!(
                    "Season transfer budget",
                    "Ngân sách chuyển nhượng mùa",
                    gbp(f.transfer_budget_season_gbp.map(i64::from))
                );
                info!(
                    "Weekly wage bill",
                    "Quỹ lương tuần",
                    gbp(f.weekly_wage_bill_gbp.map(i64::from))
                );
                info!(
                    "Weekly wage budget",
                    "Ngân sách lương tuần",
                    gbp(f.weekly_wage_budget_gbp.map(i64::from))
                );
                info!(
                    "Flat wage cost (chosen horizon)",
                    "Chi phí lương cố định (thời hạn đã chọn)",
                    gbp(r.flat_wage_cost)
                );
                info!(
                    "Known player wage subtotal / week",
                    "Tổng lương cầu thủ đã biết / tuần",
                    gbp(Some(r.totals.known_wage))
                );
                info!(
                    "Missing wage / expiry",
                    "Thiếu lương / hết hạn",
                    format!("{} / {}", r.totals.missing_wage, r.totals.missing_expiry)
                );
                info!(
                    "All player wages / week (if complete)",
                    "Tổng lương cầu thủ / tuần (nếu đủ)",
                    gbp(r.total_player_wage)
                );
                info!(
                    "Expired / expiring within 1 year",
                    "Hết hạn / trong vòng 1 năm",
                    format!("{} / {}", r.totals.expired, r.totals.expiring_within_year)
                );
                for row in &r.rows {
                    panel = panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .py_2()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .child(div().font_weight(FontWeight::MEDIUM).child(format!(
                                "{} · UID {} · {} · {}",
                                row.name,
                                row.uid,
                                row.position,
                                value(row.age)
                            )))
                            .child(div().text_sm().child(format!(
                                "{} · {} · {} {}{}",
                                gbp(row.wage),
                                row.expiry.as_deref().unwrap_or("—"),
                                value(row.days_remaining),
                                self.t("days remaining", "ngày còn lại"),
                                if row.loaned_in {
                                    self.t(" · Loaned in", " · Mượn về")
                                } else {
                                    ""
                                }
                            )))
                            .child(self.planning_player_link(row.uid, cx)),
                    );
                }
                if let ClubPlanningRequest::Runway { offset, .. } = result.request() {
                    panel =
                        panel.child(self.planning_pager(*offset, CONTRACT_PAGE_SIZE, r.total, cx));
                }
            }
            PlanningData::Search(_) => {}
            PlanningData::Transfer(r) => {
                let f = &r.financial;
                info!(
                    "Budget assessment",
                    "Đánh giá ngân sách",
                    match f.status {
                        Status::Within =>
                            self.t("Within observed limits", "Trong giới hạn quan sát"),
                        Status::Exceeds => self.t(
                            "Exceeds at least one known limit",
                            "Vượt ít nhất một giới hạn đã biết"
                        ),
                        Status::Insufficient => self.t("Insufficient evidence", "Thiếu dữ liệu"),
                    }
                    .into()
                );
                info!("Fee", "Phí", gbp(f.fee));
                info!(
                    "Immediate cash movement",
                    "Biến động tiền mặt tức thời",
                    gbp(f.cash_movement)
                );
                info!("Weekly wage before", "Lương tuần trước", gbp(f.wage_before));
                info!("Weekly wage after", "Lương tuần sau", gbp(f.wage_after));
                info!(
                    "Weekly wage delta",
                    "Chênh lệch lương tuần",
                    gbp(f.wage_delta)
                );
                info!(
                    "Projected weekly wage bill",
                    "Quỹ lương tuần giả định",
                    gbp(f.projected_wage_bill)
                );
                info!(
                    "Remaining weekly wage budget",
                    "Ngân sách lương tuần còn lại",
                    gbp(f.remaining_wage_budget)
                );
                info!(
                    "Remaining transfer budget",
                    "Ngân sách chuyển nhượng còn lại",
                    gbp(f.remaining_transfer_budget)
                );
                info!(
                    "Immediate cash after fee",
                    "Tiền mặt sau phí",
                    gbp(f.immediate_cash)
                );
                info!(
                    "Incremental cash vs keep (chosen horizon)",
                    "Chênh lệch tiền mặt so với giữ (thời hạn đã chọn)",
                    gbp(f.incremental_cash)
                );
                info!(
                    "Roster size before / after",
                    "Số cầu thủ trước / sau",
                    format!("{} / {}", r.lineup.roster_before, r.lineup.roster_after)
                );
                info!(
                    "Comparable role-fit delta",
                    "Chênh lệch phù hợp vai trò",
                    fit(r.lineup.fit_delta)
                );
                panel = panel
                    .child(self.planning_lineup(self.t("Before", "Trước"), &r.lineup.before, cx))
                    .child(self.planning_lineup(
                        self.t("After (hypothetical)", "Sau (giả định)"),
                        &r.lineup.after,
                        cx,
                    ));
            }
            PlanningData::Youth(r) => {
                info!(
                    "Prospects / unknown age",
                    "Cầu thủ trẻ / chưa rõ tuổi",
                    format!("{} / {}", r.total, r.unknown_age)
                );
                for row in &r.rows {
                    panel = panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .py_2()
                            .child(div().font_weight(FontWeight::MEDIUM).child(format!(
                                "{} · UID {} · {} · {}",
                                row.name, row.uid, row.age, row.position
                            )))
                            .child(div().text_sm().child(row.best.as_ref().map_or_else(
                                || "—".into(),
                                |best| {
                                    format!(
                                        "{} · {} · {} · {:.0}%",
                                        best.slot.label(),
                                        super::super::development::option_name(
                                            &best.slot.role_id,
                                            self.vi()
                                        ),
                                        best.score,
                                        best.coverage * 100.
                                    )
                                },
                            )))
                            .child(div().text_sm().child(format!(
                                "{}: {} · Δ {}{}",
                                self.t("Incumbent", "Cầu thủ hiện tại"),
                                row.incumbent.as_deref().unwrap_or("—"),
                                value(row.fit_gap),
                                if row.starts_in_model {
                                    self.t(" · In model XI", " · Trong XI mô hình")
                                } else {
                                    ""
                                }
                            )))
                            .child(div().text_sm().child(format!(
                                "{} · {}",
                                row.contract_expiry.as_deref().unwrap_or("—"),
                                gbp(row.wage.map(i64::from))
                            )))
                            .child(self.planning_player_link(row.uid, cx)),
                    );
                }
                if let ClubPlanningRequest::Youth { offset, .. } = result.request() {
                    panel = panel.child(self.planning_pager(*offset, YOUTH_PAGE_SIZE, r.total, cx));
                }
            }
            PlanningData::Continuity(r) => {
                if let Some(r) = r.as_ref() {
                    info!("Horizon date", "Ngày mục tiêu", r.horizon.clone());
                    info!(
                        "Roster / retained / at risk",
                        "Đội hình / giữ lại / rủi ro",
                        format!("{} / {} / {}", r.roster_count, r.retained_count, r.at_risk)
                    );
                    info!(
                        "Current XI known wage subtotal / week",
                        "Tổng lương XI hiện tại đã biết / tuần",
                        gbp(r.current_wages.known)
                    );
                    info!(
                        "Future XI known wage subtotal / week",
                        "Tổng lương XI tương lai đã biết / tuần",
                        gbp(r.future_wages.known)
                    );
                    info!(
                        "Missing wage current / future",
                        "Thiếu lương hiện tại / tương lai",
                        format!(
                            "{} / {}",
                            value(r.current_wages.missing),
                            value(r.future_wages.missing)
                        )
                    );
                    info!(
                        "Current XI total wage / week",
                        "Tổng lương XI hiện tại / tuần",
                        gbp(r.current_wages.total)
                    );
                    info!(
                        "Future XI total wage / week",
                        "Tổng lương XI tương lai / tuần",
                        gbp(r.future_wages.total)
                    );
                    info!(
                        "Fit goal",
                        "Mục tiêu phù hợp",
                        match r.fit_goal_met {
                            Some(true) => self.t("Met", "Đạt"),
                            Some(false) => self.t("Not met", "Chưa đạt"),
                            None => "—",
                        }
                        .into()
                    );
                    info!(
                        "Comparable role-fit delta",
                        "Chênh lệch điểm phù hợp",
                        fit(r.comparison.role_fit_delta)
                    );
                    info!(
                        "Released pinned slots",
                        "Vị trí bỏ ghim",
                        if r.released_pins.is_empty() {
                            "—".into()
                        } else {
                            r.released_pins.join(", ")
                        }
                    );
                    for row in &r.rows {
                        let reasons = row
                            .issues
                            .iter()
                            .map(|i| match i {
                                RetentionIssue::LoanedIn => self.t("Loaned in", "Mượn về"),
                                RetentionIssue::ContractUnknown => {
                                    self.t("Unknown contract", "Chưa rõ hợp đồng")
                                }
                                RetentionIssue::ContractEnding => {
                                    self.t("Contract ending", "Hợp đồng sắp hết")
                                }
                                RetentionIssue::AgeUnknown => self.t("Age unknown", "Chưa rõ tuổi"),
                                RetentionIssue::AgeLimit => self.t("Age limit", "Giới hạn tuổi"),
                                RetentionIssue::WageUnknown => {
                                    self.t("Unknown wage", "Chưa rõ lương")
                                }
                                RetentionIssue::WageLimit => self.t("Wage limit", "Giới hạn lương"),
                                RetentionIssue::Excluded => {
                                    self.t("Excluded", "Loại khỏi kế hoạch")
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" · ");
                        panel = panel.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .py_2()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .child(div().font_weight(FontWeight::MEDIUM).child(format!(
                                    "{} · {} · {}",
                                    row.assignment.slot.label(),
                                    row.assignment.name,
                                    row.assignment.role_score
                                )))
                                .child(div().text_sm().child(format!(
                                    "{}: {} · {}: {}",
                                    self.t("Age at horizon", "Tuổi tại mốc"),
                                    value(row.age_at_horizon),
                                    self.t("Expiry", "Hết hạn"),
                                    row.expiry.as_deref().unwrap_or("—")
                                )))
                                .child(div().text_sm().child(if reasons.is_empty() {
                                    self.t("Retained by constraints", "Giữ lại theo ràng buộc")
                                        .into()
                                } else {
                                    reasons
                                }))
                                .child(div().text_sm().child(format!(
                                    "{}: {} · {}",
                                    self.t("Replacement", "Thay thế"),
                                    row.replacement.as_ref().map_or("—", |a| a.name.as_str()),
                                    value(row.replacement_age)
                                ))),
                        );
                    }
                    panel = panel.child(self.planning_lineup(
                        self.t(
                            "Future XI (no assumed growth)",
                            "XI tương lai (không giả định tăng trưởng)",
                        ),
                        &r.future,
                        cx,
                    ));
                } else {
                    panel = panel.child(self.t(
                        "Unknown game date or unavailable continuity evidence.",
                        "Không rõ ngày trong game hoặc thiếu dữ liệu kế thừa.",
                    ));
                }
            }
        }
        panel
    }
}
