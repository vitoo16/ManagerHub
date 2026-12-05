//! Same-export slot sensitivity, using the worker's current shortlist.
use super::{AppView, PlayerLibraryView, property};
use crate::ui::scout::{assignment, choice, delta, formation_label, status_label};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};
use managerhub_domain::squad::{Formation, slots};
use managerhub_save_session::{SlotNeed, player_library::ImportedShortlistAction as A};

pub(super) struct Controls {
    pub(super) visible: bool,
    club: Option<String>,
    formation: Formation,
    slot_id: String,
    explain: Option<String>,
    lineups: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            visible: false,
            club: None,
            formation: Formation::FourThreeThree,
            slot_id: "st".into(),
            explain: None,
            lineups: false,
        }
    }
}
impl Controls {
    pub(super) fn clear_result(&mut self) {
        self.explain = None;
        self.lineups = false;
    }
}

impl AppView {
    fn run_slot_depth(&mut self, trial_id: Option<String>, cx: &mut Context<Self>) {
        let state = &self.player_library.shortlist.slot_depth;
        let Some(club) = state.club.clone() else {
            return;
        };
        self.request_imported_shortlist(
            A::SlotDepth {
                club,
                formation: state.formation,
                slot_id: state.slot_id.clone(),
                trial_id,
            },
            cx,
        );
    }
    pub(super) fn roster_slot_depth_panel(
        &self,
        view: &PlayerLibraryView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let shortlist = &self.player_library.shortlist;
        let state = &shortlist.slot_depth;
        let club = view.detail.as_ref().and_then(|d| d.row.club.clone());
        let mut panel = div().flex().flex_col().gap_3()
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Hypothetical slot need in the same export. Group by exact observed club name; declared positions and FM2013 reference weights only. No verified completeness, transfer availability, fees or wages.",
                "Nhu cầu vị trí giả định trong cùng file xuất. Nhóm theo tên CLB quan sát chính xác; chỉ vị trí khai báo và trọng số tham chiếu FM2013. Chưa xác thực độ đầy đủ, khả năng chuyển nhượng, phí hay lương.")))
            .child(div().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius).flex().flex_col().gap_2()
                .child(property(self.t("Club group", "Nhóm CLB").into(),state.club.clone().unwrap_or_else(||"—".into()),cx))
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                    "Inspect a player in Players, then use that player's club here. Candidates come from the current shortlist.",
                    "Xem một cầu thủ ở tab Cầu thủ, rồi dùng CLB của cầu thủ đó tại đây. Ứng viên lấy từ danh sách theo dõi hiện tại.")))
                .child(div().flex().flex_wrap().gap_2()
                    .child(Button::new("imported-depth-club").small().outline()
                        .label(club.as_ref().map_or_else(||self.t("Use selected player's club","Dùng CLB cầu thủ đã chọn").into(),|c|format!("{}: {c}",self.t("Use club","Dùng CLB"))))
                        .disabled(self.busy || club.is_none() || club == state.club)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.invalidate_shortlist_review();
                            this.player_library.shortlist.slot_depth.club = club.clone();
                            cx.notify();
                        }))))
                .child(div().flex().gap_2().children([Formation::FourThreeThree,Formation::FourTwoThreeOne].into_iter().enumerate().map(|(index, formation)| {
                    choice(Button::new(("imported-depth-formation",index)).small().label(formation_label(formation)),formation == state.formation)
                        .disabled(self.busy || formation == state.formation)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.invalidate_shortlist_review();
                            let state = &mut this.player_library.shortlist.slot_depth;
                            state.formation = formation;
                            if !slots(formation).iter().any(|s| s.id == state.slot_id) {
                                state.slot_id = "st".into();
                            }
                            cx.notify();
                        }))
                })))
                .child(div().flex().flex_wrap().gap_1().children(slots(state.formation).iter().map(|slot| {
                    choice(Button::new(format!("imported-depth-slot-{}",slot.id)).small().label(slot.label().to_owned()),slot.id == state.slot_id)
                        .disabled(self.busy || slot.id == state.slot_id)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.invalidate_shortlist_review();
                            this.player_library.shortlist.slot_depth.slot_id = slot.id.clone();
                            cx.notify();
                        }))
                })))
                .child(Button::new("imported-depth-run").small().primary().label(self.t("Analyze slot & internal depth","Phân tích vị trí & chiều sâu nội bộ"))
                    .disabled(self.busy || state.club.is_none() || shortlist.result.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.run_slot_depth(None,cx)))));
        if let Some(need) = shortlist
            .result
            .as_ref()
            .and_then(|r| r.slot_need.as_deref())
        {
            panel = panel.child(self.imported_slot_result(need, cx));
        }
        panel
    }

    fn imported_slot_result(
        &self,
        need: &SlotNeed<Option<String>>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let state = &self.player_library.shortlist.slot_depth;
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                "{} · {}",
                need.slot.label(),
                super::super::development::option_name(&need.slot.role_id, self.vi())
            )))
            .child(property(
                self.t("Observed club players", "Cầu thủ quan sát của CLB")
                    .into(),
                need.club_player_count.to_string(),
                cx,
            ))
            .child(self.solution_summary(
                self.t("Baseline XI", "XI cơ sở"),
                need.baseline.as_ref(),
                cx,
            ))
            .child(property(
                self.t("Incumbent", "Cầu thủ chính").into(),
                assignment(need.incumbent.as_ref()),
                cx,
            ));
        if let Some(depth) = &need.internal_depth {
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .child(div().font_weight(FontWeight::MEDIUM).child(self.t(
                        "Internal replacement (exclude incumbent)",
                        "Thay thế nội bộ (bỏ cầu thủ chính)",
                    )))
                    .child(self.solution_summary(
                        self.t("XI without incumbent", "XI không có cầu thủ chính"),
                        Some(&depth.without_incumbent),
                        cx,
                    ))
                    .child(property(
                        self.t("Replacement", "Cầu thủ thay thế").into(),
                        assignment(depth.replacement.as_ref()),
                        cx,
                    ))
                    .child(property(
                        self.t(
                            "Without minus baseline · points",
                            "XI không có cầu thủ chính trừ XI cơ sở · điểm",
                        )
                        .into(),
                        delta(depth.average_role_fit_delta),
                        cx,
                    ))
                    .child(property(
                        self.t("Changed slots", "Vị trí thay đổi").into(),
                        depth
                            .changed_slots
                            .map_or_else(|| "—".into(), |n| n.to_string()),
                        cx,
                    )),
            );
        } else {
            panel = panel.child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "No complete baseline XI; incumbent, differences and depth trial are unavailable.",
                "Chưa đủ XI cơ sở; không xác định cầu thủ chính, chênh lệch và thử chiều sâu.")));
        }
        if let Some(trial) = &need.candidate_depth_trial {
            let candidate = need
                .candidates
                .iter()
                .find(|r| r.candidate_id == trial.candidate_id);
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .child(div().font_weight(FontWeight::MEDIUM).child(format!(
                        "{}: {}",
                        self.t(
                            "Outside candidate depth trial",
                            "Thử chiều sâu ứng viên bên ngoài"
                        ),
                        candidate.map_or(trial.candidate_id.as_str(), |r| r.name.as_str())
                    )))
                    .child(self.solution_summary(
                        self.t(
                            "XI with candidate (incumbent excluded)",
                            "XI có ứng viên (bỏ cầu thủ chính)",
                        ),
                        Some(&trial.with_candidate),
                        cx,
                    ))
                    .child(property(
                        self.t("Candidate assignment", "Vị trí ứng viên được xếp")
                            .into(),
                        assignment(trial.candidate_assignment.as_ref()),
                        cx,
                    ))
                    .child(property(
                        self.t(
                            "With candidate minus internal XI · points",
                            "XI có ứng viên trừ XI nội bộ · điểm",
                        )
                        .into(),
                        delta(trial.average_role_fit_delta),
                        cx,
                    ))
                    .child(property(
                        self.t("Changed slots", "Vị trí thay đổi").into(),
                        trial
                            .changed_slots
                            .map_or_else(|| "—".into(), |n| n.to_string()),
                        cx,
                    )),
            );
            let outcome = if !trial.with_candidate.complete {
                Some(self.t(
                    "Candidate XI is incomplete; no numeric comparison.",
                    "XI có ứng viên chưa đủ; không so sánh bằng điểm.",
                ))
            } else if trial.candidate_assignment.is_none() {
                Some(self.t(
                    "Candidate is not selected in the optimized XI.",
                    "Ứng viên không được chọn vào XI tối ưu.",
                ))
            } else if trial.average_role_fit_delta.is_none() {
                Some(self.t("Candidate completes the XI; internal XI was incomplete, so no numeric improvement is claimed.", "Ứng viên giúp đủ XI; XI nội bộ thiếu người nên không khẳng định mức cải thiện bằng điểm."))
            } else {
                None
            };
            if let Some(outcome) = outcome {
                panel = panel.child(div().text_sm().child(outcome));
            }
        }
        if need.baseline.is_some() {
            panel = panel.child(
                Button::new("imported-depth-lineups")
                    .small()
                    .outline()
                    .label(if state.lineups {
                        self.t("Hide lineup details", "Ẩn đội hình chi tiết")
                    } else {
                        self.t("Show lineup details", "Xem đội hình chi tiết")
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.player_library.shortlist.slot_depth.lineups =
                            !this.player_library.shortlist.slot_depth.lineups;
                        cx.notify();
                    })),
            );
            if state.lineups
                && let Some(baseline) = &need.baseline
            {
                if let Some(depth) = &need.internal_depth {
                    panel = panel.child(self.roster_lineup_comparison(
                        baseline,
                        &depth.without_incumbent,
                        state.formation,
                        self.t("Baseline", "Cơ sở"),
                        self.t("Without incumbent", "Không cầu thủ chính"),
                        cx,
                    ));
                    if let Some(trial) = &need.candidate_depth_trial {
                        panel = panel.child(self.roster_lineup_comparison(
                            &depth.without_incumbent,
                            &trial.with_candidate,
                            state.formation,
                            self.t("Internal XI", "XI nội bộ"),
                            self.t("With candidate", "Có ứng viên"),
                            cx,
                        ));
                    }
                } else {
                    // Incomplete baseline: show only slot coverage, no partial XI.
                    panel = panel.child(div().flex().flex_col().gap_1().children(
                        baseline.diagnostics.iter().map(|d| {
                            property(
                                d.slot().label().into(),
                                format!(
                                    "{} / {} {}",
                                    d.scored_candidates(),
                                    d.eligible_candidates(),
                                    self.t(
                                        "scored / declared-position candidates",
                                        "có điểm / ứng viên đúng vị trí"
                                    )
                                ),
                                cx,
                            )
                        }),
                    ));
                }
            }
        }
        panel = panel.child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
            "Score /100 requires ≥65% weighted coverage. Candidate Δ is role-fit points versus the incumbent, not CA/PA or match performance. Both XIs must be complete for numeric differences. The optimizer can reassign versatile players to other slots.",
            "Điểm /100 cần độ phủ trọng số ≥65%. Δ ứng viên là điểm độ hợp so với cầu thủ chính, không phải CA/PA hay thành tích trận đấu. Cả hai XI phải đủ mới có chênh lệch. Bộ tối ưu có thể xếp cầu thủ đa năng sang vị trí khác.")));
        let rows = &need.candidates;
        let offset = self
            .player_library
            .shortlist
            .offset
            .min(rows.len().saturating_sub(1) / 10 * 10);
        panel = panel.child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(self.t("Shortlisted candidates", "Ứng viên trong danh sách")),
        );
        if rows.is_empty() {
            panel = panel.child(self.t(
                "No candidates; internal depth is still available when the XI is complete.",
                "Chưa có ứng viên; vẫn có thể xem chiều sâu nội bộ khi đủ XI.",
            ));
        } else {
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("imported-depth-prev")
                            .small()
                            .label(self.t("Previous", "Trước"))
                            .disabled(self.busy || offset == 0)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.player_library.shortlist.offset = offset.saturating_sub(10);
                                cx.notify();
                            })),
                    )
                    .child(format!("{} / {}", offset / 10 + 1, rows.len().div_ceil(10)))
                    .child(
                        Button::new("imported-depth-next")
                            .small()
                            .label(self.t("Next", "Tiếp"))
                            .disabled(self.busy || offset + 10 >= rows.len())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.player_library.shortlist.offset = offset + 10;
                                cx.notify();
                            })),
                    ),
            );
        }
        for row in rows.iter().skip(offset).take(10) {
            let id = row.candidate_id.clone();
            let explain = state.explain.as_deref() == Some(&id);
            let evidence_id = id.clone();
            let chosen = need
                .candidate_depth_trial
                .as_ref()
                .is_some_and(|trial| trial.candidate_id == id);
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .py_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(row.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!(
                                                "{} · {} · {}",
                                                row.position.as_deref().unwrap_or("—"),
                                                row.club.as_deref().unwrap_or("—"),
                                                status_label(row.status, self.vi())
                                            )),
                                    ),
                            )
                            .child(div().text_sm().child(format!(
                                    "{} · {} · Δ {}",
                                    row.role_fit
                                        .map_or_else(|| "—".into(), |v| format!("{v}/100")),
                                    row.coverage.map_or_else(
                                        || "—".into(),
                                        |v| format!("{:.1}%", v * 100.)
                                    ),
                                    row.difference_from_incumbent
                                        .map_or_else(|| "—".into(), |v| format!("{v:+}"))
                                )))
                            .child(
                                Button::new(format!("imported-depth-explain-{id}"))
                                    .small()
                                    .label(if explain {
                                        self.t("Hide evidence", "Ẩn căn cứ")
                                    } else {
                                        self.t("Evidence", "Căn cứ")
                                    })
                                    .disabled(self.busy || row.coverage.is_none())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.player_library.shortlist.slot_depth.explain =
                                            (!explain).then(|| evidence_id.clone());
                                        cx.notify();
                                    })),
                            )
                            .child(
                                choice(
                                    Button::new(format!("imported-depth-trial-{id}"))
                                        .small()
                                        .label(if chosen {
                                            self.t("Trial applied", "Đã thử")
                                        } else {
                                            self.t("Try depth", "Thử chiều sâu")
                                        }),
                                    chosen,
                                )
                                .disabled(
                                    self.busy
                                        || chosen
                                        || need.incumbent.is_none()
                                        || row.status != "eligible",
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| this.run_slot_depth(Some(id.clone()), cx),
                                )),
                            ),
                    )
                    .when(explain, |p| {
                        p.child(self.shortlist_evidence(&row.evidence, &row.missing))
                    }),
            );
        }
        panel
    }
}
