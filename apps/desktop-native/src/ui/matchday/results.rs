//! Matchday reserve depth, trial, lineup, and result rendering panels.
use super::*;

impl AppView {
    /// Reused in imported and decoded workbenches; only bounded top-three rows.
    pub(in crate::ui) fn reserve_depth_panel(
        &self,
        report: Option<&ReserveDepth>,
        try_reserve: fn(&mut Self, String, String, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> Div {
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Reserve depth · role-fit evidence",
                "Chiều sâu dự bị · bằng chứng độ phù hợp vai trò",
            )));
        let Some(r) = report else {
            return panel.child(self.matchday_incomplete(cx));
        };
        panel = panel
            .child(property(self.t("Distinct scored / eligible reserves", "Dự bị khác nhau có điểm / đúng vị trí").into(), format!("{} / {}", r.distinct_scored, r.distinct_eligible), cx))
            .child(property(self.t("Slots with a scored alternative", "Vị trí có phương án có điểm").into(), format!("{} / 11", r.covered_slots), cx))
            .child(property(self.t("Simultaneous unique coverage", "Vị trí có thể thay đồng thời, không trùng người").into(), format!("{} / 11", r.simultaneous_slots), cx))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Top 3 per slot · role-fit score (0–100) and observed attribute coverage (%). The same versatile reserve may appear in several lists. Unique coverage uses distinct identities across all scored options, not just the displayed names. No fitness or registration is verified.",
                "Tối đa 3 người mỗi vị trí · điểm vai trò (0–100) và độ phủ thuộc tính quan sát (%). Một cầu thủ đa năng có thể xuất hiện nhiều nơi. Độ phủ đồng thời dựa trên danh tính khác nhau của mọi phương án có điểm, không chỉ tên hiển thị. Chưa xác minh thể lực hoặc đăng ký thi đấu."
            )));
        for (index, row) in r.rows.iter().enumerate() {
            let mut card = div()
                .flex()
                .flex_col()
                .gap_1()
                .border_b_1()
                .border_color(cx.theme().border)
                .pb_2()
                .child(property(
                    format!("{} · {}", row.starter.slot.label(), row.starter.name),
                    format!(
                        "{}: {} / {}",
                        self.t("Scored / eligible", "Có điểm / đúng vị trí"),
                        row.scored,
                        row.eligible
                    ),
                    cx,
                ));
            if row.candidates.is_empty() {
                card = card.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(self.t("No scored reserve", "Chưa có dự bị đủ dữ liệu")),
                );
            } else {
                for (option, candidate) in row.candidates.iter().enumerate() {
                    let slot_id = row.starter.slot.id.clone();
                    let reserve_id = candidate.player_id.clone();
                    card = card.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().min_w_0().text_sm().child(format!(
                                "{} · {} · {:.0}%",
                                candidate.name,
                                candidate.score,
                                candidate.coverage * 100.
                            )))
                            .child(
                                Button::new(("reserve-trial-option", index * 3 + option))
                                    .small()
                                    .outline()
                                    .label(self.t("Try replacement", "Thử thay người"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        try_reserve(this, slot_id.clone(), reserve_id.clone(), cx)
                                    })),
                            ),
                    );
                }
            }
            panel = panel.child(card);
        }
        panel
    }

    pub(in crate::ui) fn reserve_trial_panel(
        &self,
        report: Option<&Contingency>,
        go_back: fn(&mut Self, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap_2().p_3()
            .border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Direct substitute trial", "Thử thay người trực tiếp")))
            .child(Button::new("reserve-trial-back").small().outline()
                .label(self.t("Back to reserve options", "Về danh sách dự bị"))
                .disabled(self.busy)
                .on_click(cx.listener(move |this,_,_,cx| go_back(this,cx))))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Temporary preview only. The other ten starters are retained; Plan A/B and the original save/export are unchanged. Role-fit difference is not a match outcome forecast.",
                "Chỉ xem trước tạm thời. Giữ nguyên 10 người còn lại; không sửa phương án A/B hay save/file xuất. Chênh lệch điểm vai trò không phải dự báo kết quả trận đấu."
            )));
        let Some(r) = report else {
            return panel.child(self.matchday_incomplete(cx));
        };
        if let Some(out) = r.absent.first() {
            panel = panel.child(property(
                self.t("Outgoing starter", "Cầu thủ rời XI").into(),
                format!("{} · {} · {}", out.slot.label(), out.name, out.role_score),
                cx,
            ));
        }
        if let Some(incoming) = r.incoming.first() {
            panel = panel.child(property(
                self.t("Incoming reserve", "Cầu thủ dự bị vào XI").into(),
                format!(
                    "{} · {} · {}",
                    incoming.slot.label(),
                    incoming.name,
                    incoming.role_score
                ),
                cx,
            ));
        }
        panel = panel
            .child(property(
                self.t("Changed slots", "Vị trí thay đổi").into(),
                value(r.comparison.changed_slots),
                cx,
            ))
            .child(property(
                self.t("Mean role-fit difference", "Chênh lệch điểm vai trò TB")
                    .into(),
                delta(r.comparison.role_fit_delta),
                cx,
            ));
        if !r.released_pins.is_empty() {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Outgoing starter pin is released only in this temporary trial.",
                        "Khóa cầu thủ rời XI chỉ được bỏ trong bản thử tạm thời.",
                    )),
            );
        }
        panel.child(self.matchday_lineup(&r.solution, cx))
    }

    pub(super) fn matchday_incomplete(&self, cx: &App) -> impl IntoElement {
        div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(self.t(
                "A complete eligible XI is required; unknown values are not imputed.",
                "Cần XI hợp lệ đầy đủ; không điền giá trị chưa biết.",
            ))
    }
    pub(super) fn matchday_lineup(&self, solution: &Solution, cx: &App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{}/11 · {}",
                    solution.lineup.len(),
                    solution
                        .average_role_score
                        .map_or_else(|| "—".into(), |n| format!("{n:.1}"))
                )))
            .children(solution.lineup.iter().map(|a| {
                property(
                    a.slot.label().into(),
                    format!("{} · {} · {:.0}%", a.name, a.role_score, a.coverage * 100.),
                    cx,
                )
            }))
    }
    pub(super) fn matchday_result(
        &self,
        v: &MatchdayView,
        r: &SessionMatchday,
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
        match r.data() {
            MatchdayData::Reserves(report) => {
                panel = panel.child(
                    if let Some(MatchdayData::ReserveTrial(trial)) =
                        v.reserve_trial.as_ref().map(|r| r.data())
                    {
                        self.reserve_trial_panel(trial.as_deref(), Self::close_decoded_trial, cx)
                    } else {
                        self.reserve_depth_panel(report.as_ref(), Self::try_decoded_reserve, cx)
                    },
                );
            }
            MatchdayData::Contingency(Some(report)) => {
                info!(
                    "Unavailable starters",
                    "Cầu thủ vắng mặt",
                    report
                        .absent
                        .iter()
                        .map(|a| a.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" · ")
                );
                info!(
                    "Incoming players",
                    "Cầu thủ bổ sung",
                    report
                        .incoming
                        .iter()
                        .map(|a| a.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" · ")
                );
                info!(
                    "Changed slots",
                    "Vị trí thay đổi",
                    value(report.comparison.changed_slots)
                );
                info!(
                    "Comparable role-fit delta",
                    "Chênh lệch điểm vai trò",
                    delta(report.comparison.role_fit_delta)
                );
                info!(
                    "Released pins",
                    "Vị trí bỏ ghim",
                    if report.released_pins.is_empty() {
                        "—".into()
                    } else {
                        report.released_pins.join(", ")
                    }
                );
                panel = panel.child(self.matchday_lineup(&report.solution, cx));
            }
            MatchdayData::Training(Some(report)) => {
                info!("Benchmark", "Mốc", report.benchmark.to_string());
                panel = panel.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Team priorities (ranked)", "Ưu tiên đội (xếp hạng)")),
                );
                let end = (v.training_page + 10).min(report.team.len());
                let start = v.training_page.min(end);
                for row in &report.team[start..end] {
                    panel = panel.child(property(
                        self.field_label(DraftEntity::Player, &format!("attributes.{}", row.key)),
                        format!(
                            "{} · {} {} · {} {} / {} {}",
                            row.priority,
                            row.affected,
                            self.t("affected", "cần cải thiện"),
                            row.observed,
                            self.t("observed", "quan sát"),
                            row.missing,
                            self.t("missing", "thiếu")
                        ),
                        cx,
                    ));
                }
                if report.team.len() > 10 {
                    panel = panel.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("training-team-prev")
                                    .small()
                                    .label(self.t("Previous", "Trước"))
                                    .disabled(self.busy || start == 0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(v) = this.matchday.as_mut() {
                                            v.training_page = v.training_page.saturating_sub(10);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(div().flex_1().text_sm().child(format!(
                                "{}–{end} / {}",
                                start + 1,
                                report.team.len()
                            )))
                            .child(
                                Button::new("training-team-next")
                                    .small()
                                    .label(self.t("Next", "Sau"))
                                    .disabled(self.busy || end == report.team.len())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(v) = this.matchday.as_mut() {
                                            v.training_page += 10;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    );
                }
                panel = panel
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(
                        self.t("Individual role priorities", "Ưu tiên cá nhân theo vai trò"),
                    ))
                    .child(div().flex().flex_wrap().gap_1().children(
                        report.rows.iter().enumerate().map(|(i, row)| {
                            let id = row.assignment.player_id.clone();
                            choice(
                                Button::new(("training-player", i))
                                    .small()
                                    .label(row.assignment.name.clone())
                                    .disabled(self.busy || v.player.as_ref() == Some(&id))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(v) = this.matchday.as_mut() {
                                            v.player = Some(id.clone());
                                        }
                                        cx.notify();
                                    })),
                                v.player.as_ref() == Some(&row.assignment.player_id),
                            )
                        }),
                    ));
                if let Some(row) = report
                    .rows
                    .iter()
                    .find(|row| v.player.as_ref() == Some(&row.assignment.player_id))
                {
                    info!(
                        "Missing role attributes",
                        "Thuộc tính vai trò thiếu",
                        row.missing.to_string()
                    );
                    for priority in &row.priorities {
                        let color = super::super::attribute_tier(i64::from(priority.value), false)
                            .map(|i| {
                                rgb(if self.dark {
                                    super::super::DARK_TIERS[i]
                                } else {
                                    super::super::LIGHT_TIERS[i]
                                })
                                .into()
                            });
                        panel = panel.child(super::super::colored_property(
                            format!(
                                "{} · {} {}",
                                self.field_label(
                                    DraftEntity::Player,
                                    &format!("attributes.{}", priority.key)
                                ),
                                self.t("priority", "ưu tiên"),
                                priority.priority
                            ),
                            priority.value.to_string(),
                            color,
                            cx,
                        ));
                    }
                    let uid = row.native_id;
                    panel = panel.child(
                        Button::new("training-profile")
                            .outline()
                            .label(self.t("Open player profile", "Mở hồ sơ cầu thủ"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_matchday_player(uid, window, cx)
                            })),
                    );
                }
            }
            MatchdayData::Opponent(report) => {
                info!("Club", "CLB", report.club.full_name.clone());
                info!(
                    "Observed roster size",
                    "Số cầu thủ quan sát",
                    report.club.player_count.to_string()
                );
                panel = panel.child(self.opposition_lineup(&report.solution, cx));
            }
            MatchdayData::OpponentMatchups(report) => {
                panel = panel.child(self.opposition_comparison(v, report, cx));
            }
            MatchdayData::OpponentTrial(report) => {
                if v.opposition_page == 3 {
                    panel = panel.child(self.opposition_trial(report, cx));
                } else {
                    panel = panel.child(self.opposition_comparison(v, &report.baseline, cx));
                }
            }
            MatchdayData::Briefing(report) => {
                if let MatchdayRequest::Briefing {
                    plan,
                    active,
                    scenario,
                } = r.request()
                {
                    panel = panel.child(self.report_button(
                        "briefing-export",
                        managerhub_save_session::ReportRequest::Briefing {
                            plan: plan.clone(),
                            active: *active,
                            scenario: scenario.clone(),
                        },
                        false,
                        cx,
                    ));
                }
                info!("Club", "CLB", report.club_name.clone());
                panel = panel.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Tactical analyst", "Phân tích chiến thuật")),
                );
                info!(
                    "Cautions (complete XI only)",
                    "Cảnh báo (chỉ XI đủ)",
                    value(report.cautions)
                );
                panel = panel.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Recruitment analyst", "Phân tích tuyển dụng")),
                );
                info!(
                    "Slots with 0 / 1 scored candidates",
                    "Vị trí có 0 / 1 cầu thủ đủ điểm",
                    format!(
                        "{} / {}",
                        report.no_scored_candidate, report.one_scored_candidate
                    )
                );
                panel = panel.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Development analyst", "Phân tích phát triển")),
                );
                info!(
                    "Prospects / with eligible fit / unknown age",
                    "Cầu thủ trẻ / đủ vai trò / chưa rõ tuổi",
                    format!(
                        "{} / {} / {}",
                        report.prospects, report.prospects_with_fit, report.unknown_age
                    )
                );
                panel = panel.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Contract analyst", "Phân tích hợp đồng")),
                );
                info!(
                    "Expired / within one year",
                    "Hết hạn / trong một năm",
                    format!(
                        "{} / {}",
                        report.contracts.expired, report.contracts.expiring_within_year
                    )
                );
                info!(
                    "Known weekly wage subtotal (GBP)",
                    "Tổng lương tuần đã biết (GBP)",
                    report.contracts.known_wage.to_string()
                );
                info!(
                    "Missing wages / expiry",
                    "Thiếu lương / hết hạn",
                    format!(
                        "{} / {}",
                        report.contracts.missing_wage, report.contracts.missing_expiry
                    )
                );
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                        "Deterministic offline report; review evidence in the related workbenches.",
                        "Báo cáo offline xác định; kiểm tra bằng chứng tại khu vực liên quan.",
                    )),
                );
            }
            MatchdayData::Review(Some(review)) => {
                panel = panel.child(self.review_panel(v, review, cx));
            }
            MatchdayData::Contingency(None)
            | MatchdayData::Training(None)
            | MatchdayData::Review(None) => {
                panel = panel.child(self.matchday_incomplete(cx));
            }
            _ => {}
        }
        panel
    }
    fn open_matchday_player(&mut self, uid: i32, window: &mut Window, cx: &mut Context<Self>) {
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
}
