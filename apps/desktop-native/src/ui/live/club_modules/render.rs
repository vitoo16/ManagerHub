//! GPUI rendering for Live Club analytical tabs (Finance, Contracts, Season, Squad, Youth).
use super::super::*;
use super::squad::apply_club_formation_change;
use super::summary::ClubAnalyticalResult;
use managerhub_domain::{set_piece, squad::Formation};
use managerhub_fm_live::{ObservationMode, ObservedClub, PlayerBatchCoverage, RosterObservation};

impl AppView {
    pub(in crate::ui::live) fn live_analysis_coverage(
        &self,
        indexed: usize,
        coverage: PlayerBatchCoverage,
        unavailable: Option<usize>,
        cx: &App,
    ) -> impl IntoElement {
        property(
            self.t(
                "Indexed / Requested / Processed / Rejected / Unavailable / Unprocessed",
                "Chỉ mục / Yêu cầu / Đã xử lý / Từ chối / Không khả dụng / Chưa xử lý",
            )
            .into(),
            format!(
                "{} / {} / {} / {} / {} / {}",
                indexed,
                coverage.requested,
                coverage.processed,
                coverage.rejected,
                unavailable.map_or("—".into(), |value| value.to_string()),
                coverage.unprocessed()
            ),
            cx,
        )
    }

    pub(in crate::ui::live) fn live_club_season_summary(
        &self,
        roster: &RosterObservation,
        club: &ObservedClub,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(ClubAnalyticalResult::Season(leaders)) = self.live.queries.club_summary.as_ref()
        else {
            return div().child(self.t(
                "Season analysis not loaded.",
                "Chưa nạp phân tích mùa giải.",
            ));
        };
        let leaders = leaders.clone();
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Linked Players — Season Leaders (Public)",
                "Cầu thủ liên kết — Thống kê dẫn đầu mùa (Công khai)",
            )))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Current-season competitive totals of players currently linked to this club. May include stats earned at previous clubs before a mid-season transfer; not verified club-only attribution or match-event data.",
                    "Tổng thống kê thi đấu chính thức mùa hiện tại của các cầu thủ đang liên kết với CLB. Có thể gồm số liệu từ CLB cũ trước khi chuyển nhượng giữa mùa; không phải dữ liệu từng trận.",
                ),
            ))
            .child(self.live_analysis_coverage(roster.players().len(), PlayerBatchCoverage {
                requested: club.player_uids().len(), processed: leaders.observed_players, rejected: 0,
            }, Some(leaders.unavailable_stats_players), cx))
            .child(div().text_xs().child(self.t(
                "Sequential source-validated reads; not an atomic game snapshot. Rankings cover available observations only.",
                "Đọc tuần tự có xác minh nguồn; không phải snapshot nguyên tử. Xếp hạng chỉ gồm các quan sát khả dụng.",
            )))
            .when(leaders.unavailable_stats_players > 0, |panel| panel.child(div().text_sm().child(self.t(
                "Partial ranking: some requested statistics are unavailable.",
                "Xếp hạng một phần: một số thống kê yêu cầu không khả dụng.",
            ))))
            .child(property(
                self.t(
                    "Stats container / 0-app / Unavailable",
                    "Có bảng thống kê / 0 trận / Không rõ",
                )
                .into(),
                format!(
                    "{} / {} / {} (total {})",
                    leaders.with_stats_container,
                    leaders.zero_appearance_players,
                    leaders.unavailable_stats_players,
                    leaders.observed_players
                ),
                cx,
            ));
        if !leaders.top_scorers.is_empty() {
            panel = panel
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Top Scorers", "Ghi bàn hàng đầu")),
                )
                .children(leaders.top_scorers.into_iter().map(|(uid, name, g, apps)| {
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(
                            Button::new(("club-leader-goal", uid as usize))
                                .xsmall()
                                .ghost()
                                .label(name)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_player(uid);
                                    cx.notify();
                                })),
                        )
                        .child(div().text_sm().child(format!("{g} goals ({apps} apps)")))
                }));
        }
        if !leaders.top_assisters.is_empty() {
            panel = panel
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Top Assisters", "Kiến tạo hàng đầu")),
                )
                .children(
                    leaders
                        .top_assisters
                        .into_iter()
                        .map(|(uid, name, a, apps)| {
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .child(
                                    Button::new(("club-leader-ast", uid as usize))
                                        .xsmall()
                                        .ghost()
                                        .label(name)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.open_player(uid);
                                            cx.notify();
                                        })),
                                )
                                .child(div().text_sm().child(format!("{a} assists ({apps} apps)")))
                        }),
                );
        }
        if !leaders.top_rated.is_empty() {
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Highest Average Rating (≥ 3 rated apps)",
                    "Điểm trung bình cao nhất (≥ 3 trận có điểm)",
                )))
                .children(leaders.top_rated.into_iter().map(|(uid, name, avg, rcnt)| {
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(
                            Button::new(("club-leader-rat", uid as usize))
                                .xsmall()
                                .ghost()
                                .label(name)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_player(uid);
                                    cx.notify();
                                })),
                        )
                        .child(div().text_sm().child(format!("{avg:.2} ({rcnt} rated)")))
                }));
        }
        panel
    }

    pub(in crate::ui::live) fn live_club_contracts_and_finance(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        finance_focus: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap_2();
        if observation.roster().mode() != ObservationMode::EditorPreview {
            return panel.child(self.t(
                "Provisional contract & wage summaries require Editor Preview mode (withheld in Public Realism mode).",
                "Tổng hợp hợp đồng & lương tạm thời cần chế độ Xem trước Editor (ẩn trong chế độ Realism công khai).",
            ));
        }
        let Some(ClubAnalyticalResult::Contracts(sum)) = self.live.queries.club_summary.as_ref()
        else {
            return panel.child(self.t(
                "Contract analysis not loaded.",
                "Chưa nạp phân tích hợp đồng.",
            ));
        };
        let sum = sum.clone();
        panel = panel.child(self.live_analysis_coverage(observation.roster().players().len(), PlayerBatchCoverage {
            requested: club.player_uids().len(), processed: sum.observed_players, rejected: 0,
        }, Some(sum.unavailable_contracts), cx)).child(div().text_xs().child(self.t(
            "Sequential source-validated reads; not an atomic game snapshot or a complete payroll liability.",
            "Đọc tuần tự có xác minh nguồn; không phải snapshot nguyên tử hay toàn bộ nghĩa vụ lương.",
        )));
        let wage_text = match sum.provisional_weekly_wage_gbp {
            Some(total)
                if sum.unavailable_contracts > 0
                    || sum.wage_unknown > 0
                    || sum.unverified_zero_wage > 0 =>
            {
                format!(
                    "£{total} / wk — {}",
                    self.t(
                        "partial (unverified contracts or wages)",
                        "một phần (HĐ hoặc lương chưa xác minh)"
                    )
                )
            }
            Some(total) => format!("£{total} / wk"),
            None => self
                .t(
                    "Unavailable (no positive wage observed in eligible rows)",
                    "Không khả dụng (chưa ghi nhận lương dương trong các bản ghi đủ điều kiện)",
                )
                .into(),
        };
        panel = panel
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "The total covers positive wages from single-club records with dates that include the observed day. Contract type and wage responsibility remain unverified.",
                    "Tổng chỉ gồm lương dương từ bản ghi khớp một CLB có khoảng ngày chứa ngày quan sát. Loại hợp đồng và trách nhiệm trả lương chưa được xác minh.",
                ),
            ))
            .child(property(
                self.t(
                    "Provisional weekly wage sum (eligible linked records)",
                    "Tổng lương tuần tạm thời (bản ghi liên kết đủ điều kiện)",
                )
                .into(),
                wage_text,
                cx,
            ))
            .child(property(
                self.t(
                    "Date-current wages (positive / unverified zero / unavailable)",
                    "Lương trong bản ghi còn hạn (dương / số 0 chưa xác minh / không khả dụng)",
                )
                .into(),
                format!(
                    "{} / {} / {}",
                    sum.with_positive_wage, sum.unverified_zero_wage, sum.wage_unknown
                ),
                cx,
            ))
            .child(property(
                self.t(
                    "Current by date / Expired / Future / Unverified / Invalid / Missing / Unavailable / Ambiguous-Loan",
                    "Còn hạn theo ngày / Hết hạn / Tương lai / Chưa rõ hạn / Ngày lỗi / Thiếu / Không khả dụng / Mơ hồ-Mượn",
                )
                .into(),
                format!(
                    "{} / {} / {} / {} / {} / {} / {} / {} (total {})",
                    sum.current_contracts,
                    sum.expired_contracts,
                    sum.future_contracts,
                    sum.unverified_validity_contracts,
                    sum.invalid_date_contracts,
                    sum.missing_contracts,
                    sum.unavailable_contracts,
                    sum.ambiguous_or_loan_contracts,
                    sum.observed_players
                ),
                cx,
            ))
            .child(property(
                self.t(
                    "Calendar expiry ≤ 12m / 12–24m / > 24m / Unavailable",
                    "Hết hạn theo lịch ≤ 12th / 12–24th / > 24th / Không rõ",
                )
                .into(),
                format!(
                    "{} / {} / {} / {}",
                    sum.expiring_12m, sum.expiring_24m, sum.longer_term, sum.expiry_unavailable
                ),
                cx,
            ));
        if !finance_focus && !sum.soonest_expiring.is_empty() {
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Earliest expiry dates in matching current rows",
                    "Ngày hết hạn gần nhất trong các bản ghi khớp còn hạn",
                )))
                .children(
                    sum.soonest_expiring
                        .into_iter()
                        .map(|(uid, name, exp, wage)| {
                            let w = self.live_contract_wage_text(wage);
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .child(
                                    Button::new(("club-exp-player", uid as usize))
                                        .xsmall()
                                        .ghost()
                                        .label(name)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.open_player(uid);
                                            cx.notify();
                                        })),
                                )
                                .child(div().text_sm().child(format!("{exp} · {w}")))
                        }),
                );
        }
        panel
    }

    pub(in crate::ui::live) fn live_club_squad_tab(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let expected_key = analysis::analysis_key(observation);
        let club_uid = club.club().uid();
        let mut panel = div().flex().flex_col().gap_3();
        if roster.mode() != ObservationMode::EditorPreview {
            return panel.child(self.t(
                "Squad XI, Set-Piece, and Youth projections require Editor Preview mode (withheld in Public Realism mode).",
                "Phân tích Đội hình tối ưu, Cố định và Cầu thủ trẻ cần chế độ Xem trước Editor (ẩn trong Realism công khai).",
            ));
        }
        let form = self.live.club_formation;
        panel = panel
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Uses canonical FM2013 squad optimizer & set-piece engine on observed linked players only. Does NOT verify first-team membership or match eligibility. Read-only.",
                    "Dùng engine tối ưu đội hình & bóng cố định chuẩn FM2013 trên nhóm cầu thủ liên kết. KHÔNG xác minh biên chế đội 1 hay tư cách thi đấu. Chỉ đọc.",
                ),
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .children(
                        [
                            (Formation::FourThreeThree, "4-3-3"),
                            (Formation::FourTwoThreeOne, "4-2-3-1"),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (f, label))| {
                            let btn = Button::new(("live-club-form", i))
                                .small()
                                .label(label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(Admission::Observed(obs)) = &this.live_admission
                                        && apply_club_formation_change(
                                            expected_key,
                                            analysis::analysis_key(obs),
                                            this.live.club_selected,
                                            club_uid,
                                            &mut this.live.club_formation,
                                            f,
                                        )
                                    {
                                        cx.notify();
                                    }
                                }));
                            if form == f { btn.primary() } else { btn.ghost() }
                        }),
                    ),
            );
        if let Some(ClubAnalyticalResult::Squad(summary)) = &self.live.queries.club_summary
            && summary.solution.formation == form
        {
            let sol = &summary.solution;
            panel = panel.child(self.live_analysis_coverage(
                roster.players().len(),
                PlayerBatchCoverage {
                    requested: club.player_uids().len(),
                    processed: club.player_uids().len(),
                    rejected: 0,
                },
                Some(summary.unavailable_players),
                cx,
            ));
            panel = panel
                .child(property(
                    self.t(
                        "Cohort provenance (Direct team / Contract-only)",
                        "Nguồn liên kết (Đội trực tiếp / Chỉ hợp đồng)",
                    )
                    .into(),
                    format!(
                        "{} direct · {} contract-only",
                        summary.direct_team_links, summary.contract_only_links
                    ),
                    cx,
                ))
                .child(property(
                    self.t(
                        "Best XI Status / Avg Role Score",
                        "Trạng thái XI tối ưu / Điểm TB",
                    )
                    .into(),
                    format!(
                        "{} · {}",
                        if summary.unavailable_players > 0 {
                            self.t(
                                "XI withheld: missing squad inputs",
                                "Chưa hiện XI: thiếu dữ liệu đội hình",
                            )
                        } else if sol.complete {
                            self.t("Complete 11/11", "Đủ 11/11")
                        } else {
                            self.t("Incomplete linked cohort", "Chưa đủ 11 vị trí")
                        },
                        sol.average_role_score
                            .filter(|_| summary.unavailable_players == 0)
                            .map_or("—".into(), |v| format!("{v:.1}/100"))
                    ),
                    cx,
                ));
            if summary.unavailable_players == 0 && !sol.lineup.is_empty() {
                panel = panel.children(sol.lineup.iter().enumerate().map(|(idx, a)| {
                    let uid = a.player_id.parse::<u32>().ok();
                    let label = format!("{} ({})", a.slot.label(), a.slot.position);
                    let score = format!(
                        "{} · {}/100 · {:.0}%",
                        a.name,
                        a.role_score,
                        a.coverage * 100.
                    );
                    if let Some(puid) = uid {
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(div().text_sm().child(label))
                            .child(
                                Button::new(("club-xi-player", idx))
                                    .xsmall()
                                    .ghost()
                                    .label(score)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.open_player(puid);
                                        cx.notify();
                                    })),
                            )
                            .into_any_element()
                    } else {
                        property(label, score, cx).into_any_element()
                    }
                }));
            }
            // Slot depth coverage summary
            let depth_summary = sol
                .diagnostics
                .iter()
                .map(|c| format!("{}:{}", c.slot().position, c.scored_candidates()))
                .collect::<Vec<_>>()
                .join(" · ");
            panel = panel.child(property(
                self.t(
                    "Slot depth (scored candidates)",
                    "Chiều sâu vị trí (ứng viên)",
                )
                .into(),
                depth_summary,
                cx,
            ));

            if sol.complete && summary.unavailable_players == 0 {
                panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Set-Piece Specialists (MH-10, Best XI Outfield)",
                    "Chuyên gia bóng cố định (MH-10, 10 cầu thủ XI)",
                )));
                if summary.set_pieces.len() < set_piece::routine_choices().count() {
                    panel = panel.child(div().text_sm().child(self.t(
                        "Some routines lack complete verified assignments.",
                        "Một số bài cố định thiếu dữ liệu để xếp đủ vai trò.",
                    )));
                }
                for (routine_label, picks) in &summary.set_pieces {
                    let summary_str = picks
                        .iter()
                        .map(|(role, name, score)| format!("{role}: {name} ({score})"))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    panel = panel.child(property((*routine_label).into(), summary_str, cx));
                }
            }
            let youth = &summary.youth;
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Youth Cohort (Age ≤ 21, MH-14)",
                    "Nhóm cầu thủ trẻ (Tuổi ≤ 21, MH-14)",
                )))
                .child(property(
                    self.t(
                        "Age eligible / Age unavailable / Incomplete ratings",
                        "Đủ tuổi / Không có tuổi / Thiếu chỉ số",
                    )
                    .into(),
                    format!(
                        "{} / {} / {}",
                        youth.eligible, youth.age_unavailable, youth.evidence_unavailable
                    ),
                    cx,
                ));
            if youth.leaders.is_empty() && youth.age_unavailable == 0 {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "No observed linked players aged ≤ 21.",
                            "Không có cầu thủ liên kết nào ≤ 21 tuổi.",
                        )),
                );
            } else {
                panel = panel.children(youth.leaders.iter().map(|y| {
                    let uid = y.uid;
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(
                            Button::new(("club-youth-player", uid as usize))
                                .xsmall()
                                .ghost()
                                .label(format!("{} (Age {})", y.name, y.age))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_player(uid);
                                    cx.notify();
                                })),
                        )
                        .child(div().text_sm().child(format!(
                            "CA {} · PA {} · Rem {} · RCA {}",
                            y.ca.map_or("—".into(), |v| v.to_string()),
                            y.pa.map_or("—".into(), |v| v.to_string()),
                            y.remaining.map_or("—".into(), |v| format!("{v:+}")),
                            y.advisory_rca.map_or("—".into(), |v| v.to_string()),
                        )))
                }));
            }
        }
        panel
    }
}
