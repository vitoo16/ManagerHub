//! GPUI rendering for Live Club analytical tabs (Finance, Contracts, Season, Squad, Youth).
use super::super::*;
use super::squad::apply_club_formation_change;
use super::summary::ClubAnalyticalResult;
use managerhub_domain::squad::Formation;
use managerhub_fm_live::{ObservationMode, ObservedClub, PlayerBatchCoverage, RosterObservation};

impl AppView {
    pub(in crate::ui::live) fn live_analysis_coverage(
        &self,
        indexed: usize,
        coverage: PlayerBatchCoverage,
        unavailable: Option<usize>,
        cx: &App,
    ) -> impl IntoElement {
        let _ = indexed;
        let summary = match unavailable.filter(|&u| u > 0) {
            Some(u) => format!(
                "{} / {} ({} {})",
                coverage.processed,
                coverage.requested,
                u,
                self.t("without data", "chưa có dữ liệu"),
            ),
            None => format!("{} / {}", coverage.processed, coverage.requested),
        };
        property(
            self.t("Players Analyzed", "Cầu thủ đã phân tích").into(),
            summary,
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
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Squad Season Leaders", "Thống kê dẫn đầu mùa giải")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Current-season competitive statistics for players in this club's squad.",
                        "Thống kê thi đấu chính thức mùa hiện tại của các cầu thủ trong đội hình.",
                    )),
            )
            .child(self.live_analysis_coverage(
                roster.players().len(),
                PlayerBatchCoverage {
                    requested: club.player_uids().len(),
                    processed: leaders.observed_players,
                    rejected: 0,
                },
                Some(leaders.unavailable_stats_players),
                cx,
            ))
            .child(property(
                self.t(
                    "With Appearances / 0 Appearances",
                    "Có ra sân / Chưa ra sân",
                )
                .into(),
                format!(
                    "{} / {} ({} {})",
                    leaders.with_stats_container,
                    leaders.zero_appearance_players,
                    leaders.observed_players,
                    self.t("total", "tổng")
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
                "Switch to Editor mode to view squad contract & wage summaries.",
                "Chuyển sang chế độ Editor để xem tổng hợp hợp đồng và quỹ lương đội bóng.",
            ));
        }
        let Some(ClubAnalyticalResult::Contracts(sum)) = self.live.queries.club_summary.as_ref()
        else {
            return panel.child(self.t("Loading contract summary…", "Đang tải tổng hợp hợp đồng…"));
        };
        let sum = sum.clone();
        panel = panel.child(self.live_analysis_coverage(
            observation.roster().players().len(),
            PlayerBatchCoverage {
                requested: club.player_uids().len(),
                processed: sum.observed_players,
                rejected: 0,
            },
            Some(sum.unavailable_contracts),
            cx,
        ));
        let wage_text = match sum.provisional_weekly_wage_gbp {
            Some(total)
                if sum.unavailable_contracts > 0
                    || sum.wage_unknown > 0
                    || sum.unverified_zero_wage > 0 =>
            {
                format!(
                    "£{total} / {} ({})",
                    self.t("wk", "tuần"),
                    self.t("partial", "tạm tính")
                )
            }
            Some(total) => format!("£{total} / {}", self.t("wk", "tuần")),
            None => self.missing_live().into(),
        };
        panel = panel
            .child(property(
                self.t(
                    "Estimated Weekly Wage Bill",
                    "Tổng quỹ lương tuần (tạm tính)",
                )
                .into(),
                wage_text,
                cx,
            ))
            .child(property(
                self.t(
                    "Active Contracts / Loans & Multi-club",
                    "Hợp đồng hiệu lực / Cho mượn",
                )
                .into(),
                format!(
                    "{} / {}",
                    sum.current_contracts, sum.ambiguous_or_loan_contracts
                ),
                cx,
            ))
            .child(property(
                self.t(
                    "Expiring ≤ 12m / 12–24m / > 24m",
                    "Hết hạn ≤ 12 tháng / 12–24 tháng / > 24 tháng",
                )
                .into(),
                format!(
                    "{} / {} / {}",
                    sum.expiring_12m, sum.expiring_24m, sum.longer_term
                ),
                cx,
            ));
        if !finance_focus && !sum.soonest_expiring.is_empty() {
            panel = panel
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Soonest Expiring Contracts", "Hợp đồng sắp hết hạn")),
                )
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
                "Switch to Editor mode to view Best XI, Set Pieces, and Youth projections.",
                "Chuyển sang chế độ Editor để xem Đội hình tối ưu, Bóng cố định và Cầu thủ trẻ.",
            ));
        }
        let form = self.live.club_formation;
        panel = panel
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Recommended Best XI, Set-Piece specialists, and U21 prospects calculated from live squad attributes.",
                    "Đội hình tối ưu, chuyên gia bóng cố định và nhóm cầu thủ trẻ U21 tính từ chỉ số thực tế của đội.",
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
            panel = panel.child(property(
                self.t(
                    "Best XI / Average Role Score",
                    "Đội hình tối ưu / Điểm trung bình",
                )
                .into(),
                format!(
                    "{} · {}",
                    if summary.unavailable_players > 0 {
                        self.t("Missing squad inputs", "Thiếu dữ liệu đội hình")
                    } else if sol.complete {
                        self.t("Complete 11/11", "Đủ 11/11")
                    } else {
                        self.t("Incomplete squad", "Chưa đủ 11 vị trí")
                    },
                    sol.average_role_score
                        .filter(|_| summary.unavailable_players == 0)
                        .map_or("—".into(), |v| format!("{v:.1}/100"))
                ),
                cx,
            ));
            if summary.unavailable_players == 0 && !sol.lineup.is_empty() {
                let club_budget = club
                    .details()
                    .and_then(|d| d.finance)
                    .map(|f| f.remaining_transfer_budget_gbp)
                    .filter(|&b| b > 0);
                let mut weakest: Vec<(usize, &str, u8)> = sol
                    .lineup
                    .iter()
                    .enumerate()
                    .map(|(i, a)| (i, a.slot.position.as_str(), a.role_score))
                    .collect();
                weakest.sort_by_key(|&(_, _, score)| score);
                let weak_slots: std::collections::BTreeSet<usize> =
                    weakest.iter().take(2).map(|&(i, _, _)| i).collect();

                if !weakest.is_empty() {
                    panel = panel.child(
                        div()
                            .p_2()
                            .rounded(px(8.))
                            .bg(cx
                                .theme()
                                .primary
                                .opacity(if self.dark { 0.12 } else { 0.08 }))
                            .border_1()
                            .border_color(cx.theme().primary.opacity(0.45))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(self.t(
                                        "SMART UPGRADE TARGETS (WEAKEST XI SLOTS)",
                                        "GỢI Ý NÂNG CẤP (VỊ TRÍ YẾU NHẤT ĐỘI HÌNH)",
                                    )),
                            )
                            .child(div().flex().flex_wrap().gap_1().children(
                                weakest.iter().take(2).enumerate().map(
                                    |(w_idx, &(_, pos, cur_score))| {
                                        let pos_str = pos.to_owned();
                                        let club_uid = club.club().uid();
                                        Button::new(("club-find-upgrade-top", w_idx))
                                            .xsmall()
                                            .primary()
                                            .label(format!(
                                                "{} {pos} ({cur_score}/100) ↗",
                                                self.t("Find Upgrade", "Tìm thay thế")
                                            ))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.live.scout_table.clear_filters();
                                                this.live.scout_table.pos_filter =
                                                    scout_table::ScoutPosFilter::from_native_code(
                                                        &pos_str,
                                                    );
                                                this.live.scout_table.min_fit =
                                                    Some(cur_score.saturating_add(3).clamp(55, 78));
                                                this.live.scout_table.max_value_gbp = club_budget;
                                                this.live.scout_table.exclude_club_uid =
                                                    Some(club_uid);
                                                this.live.scout_table.sort =
                                                    scout_table::ScoutSort::FitDesc;
                                                this.live.object = LiveObject::Player;
                                                this.live.player_view_mode =
                                                    scout_table::PlayerViewMode::ScoutTable;
                                                this.live.apply_notice = Some(format!(
                                                    "{} {pos_str} (Fit ≥ {}){}",
                                                    this.t(
                                                        "Players filtered for",
                                                        "Đã bật bộ lọc Cầu thủ tìm"
                                                    ),
                                                    cur_score.saturating_add(3).clamp(55, 78),
                                                    club_budget.map_or_else(String::new, |b| {
                                                        format!(" · ≤£{:.1}M", f64::from(b) / 1e6)
                                                    })
                                                ));
                                                this.ensure_scout_index(cx);
                                                cx.notify();
                                            }))
                                    },
                                ),
                            )),
                    );
                }

                panel = panel.children(sol.lineup.iter().enumerate().map(|(idx, a)| {
                    let uid = a.player_id.parse::<u32>().ok();
                    let label = format!("{} ({})", a.slot.label(), a.slot.position);
                    let score = format!(
                        "{} · {}/100 · {:.0}%",
                        a.name,
                        a.role_score,
                        a.coverage * 100.
                    );
                    let is_weak = weak_slots.contains(&idx);
                    if let Some(puid) = uid {
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_sm()
                                    .child(label)
                                    .when(is_weak, |r| {
                                        r.child(
                                            div()
                                                .px_1()
                                                .rounded_sm()
                                                .bg(rgb(0xf59e0b).opacity(0.2))
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xf59e0b))
                                                .child(self.t("Upgrade", "Nên nâng")),
                                        )
                                    }),
                            )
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
                panel = panel.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Set-Piece Specialists", "Chuyên gia bóng cố định")),
                );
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
                    "Youth Prospects (Age ≤ 21)",
                    "Cầu thủ trẻ triển vọng (≤ 21 tuổi)",
                )))
                .child(property(
                    self.t("U21 Players", "Số cầu thủ U21").into(),
                    youth.eligible.to_string(),
                    cx,
                ));
            if youth.leaders.is_empty() && youth.age_unavailable == 0 {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "No players aged ≤ 21 in this squad.",
                            "Không có cầu thủ ≤ 21 tuổi trong đội hình này.",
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
