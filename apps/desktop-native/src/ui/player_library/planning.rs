//! Same-export planning panel. The worker owns the roster and all model computations.
use super::{Action, AppView, PlayerLibraryView, property};
use crate::ui::scout::{assignment, choice, delta, formation_label, status_label};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};
use managerhub_domain::squad::{Formation, Solution, slots};
use managerhub_save_session::player_library::RosterAnalysis;

pub(super) struct Controls {
    pub(super) visible: bool,
    formation: Formation,
    club: Option<String>,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            visible: false,
            formation: Formation::FourThreeThree,
            club: None,
        }
    }
}

impl AppView {
    pub(super) fn invalidate_roster_analysis(&mut self) {
        if let Some(view) = self.player_library.view.as_mut() {
            view.analysis = None;
        }
    }

    pub(super) fn roster_section_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let visible = if self.player_library.squad.visible {
            3
        } else if self.player_library.shortlist.visible {
            2
        } else if self.player_library.planning.visible {
            1
        } else {
            0
        };
        div().flex().flex_wrap().gap_2().children(
            [
                ("roster-players", 0, self.t("Players", "Cầu thủ")),
                ("roster-planning", 1, self.t("XI planning", "Lập đội hình XI")),
                ("roster-shortlist", 2, self.t("Scouting shortlist", "Danh sách theo dõi")),
                ("roster-squad", 3, self.t("Squad A/B", "Đội hình A/B")),
            ].into_iter().map(|(id, value, label)| {
                choice(Button::new(id).small().label(label), visible == value)
                    .disabled(self.busy || visible == value)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.player_library.planning.visible = value == 1;
                        this.player_library.shortlist.visible = value == 2;
                        this.player_library.squad.visible = value == 3;
                        this.invalidate_roster_analysis();
                        this.invalidate_shortlist_review();
                        this.player_library.squad.confirm_forget = false;
                        if value == 2 {
                            this.request_imported_shortlist(managerhub_save_session::player_library::ImportedShortlistAction::Read, cx);
                        } else if value == 3 {
                            this.request_roster_squad_storage(managerhub_save_session::player_library::ImportedSquadStorageAction::Read, cx);
                        }
                        cx.notify();
                    }))
            }),
        )
    }

    fn run_roster_analysis(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(view) = self.player_library.view.as_ref() else {
            return;
        };
        let (Some(page), Some(snapshot), Some(detail)) = (&view.page, &view.snapshot, &view.detail)
        else {
            return;
        };
        self.player_library_action(
            Action::Analyze {
                id: page.summary.id.clone(),
                expected: snapshot.token.clone(),
                player: detail.row.id.clone(),
                formation: self.player_library.planning.formation,
                club: self.player_library.planning.club.clone(),
            },
            cx,
        );
    }

    pub(super) fn roster_planning_panel(
        &self,
        view: &PlayerLibraryView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let state = &self.player_library.planning;
        let detail = view.detail.as_ref();
        let selected_club = detail.and_then(|d| d.row.club.clone());
        let has_club = state.club.is_some();
        let mut panel = div().flex().flex_col().gap_3()
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Same-export hypothetical XI · FM2013 reference role weights · declared positions only. The export may omit players. Fitness, registration, fees, wages and verified familiarity are unknown.",
                "XI giả định trong cùng file xuất · trọng số vai trò FM2013 · chỉ vị trí khai báo. File có thể thiếu cầu thủ. Chưa rõ thể lực, đăng ký, phí, lương và độ quen vị trí."
            )))
            .child(div().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius).flex().flex_col().gap_2()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Scenario inputs", "Đầu vào kịch bản")))
                .child(property(self.t("Selected player", "Cầu thủ đã chọn").into(), detail.map_or_else(|| "—".into(), |d| format!("{} · {} · {}", d.row.name, d.row.position.as_deref().unwrap_or("—"), d.row.club.as_deref().unwrap_or("—"))), cx))
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t("Choose a player in Players. Use their club here if you want to set a club group, then select an outside candidate in Players.", "Chọn một cầu thủ ở tab Cầu thủ. Nếu muốn đặt nhóm CLB, dùng CLB của cầu thủ đó tại đây rồi chọn ứng viên bên ngoài ở tab Cầu thủ.")))
                .child(property(self.t("Pool", "Nhóm cầu thủ").into(), state.club.clone().unwrap_or_else(|| self.t("Entire export · with / without selected player", "Toàn bộ file · có / không cầu thủ đã chọn").into()), cx))
                .child(div().flex().flex_wrap().gap_2()
                    .child(Button::new("roster-use-club").small().outline().label(self.t("Use selected player's club", "Dùng CLB của cầu thủ đã chọn"))
                        .disabled(self.busy || selected_club.is_none() || selected_club == state.club)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.player_library.planning.club = selected_club.clone();
                            this.invalidate_roster_analysis();
                            cx.notify();
                        })))
                    .child(Button::new("roster-all-players").small().outline().label(self.t("Use entire export", "Dùng toàn bộ file"))
                        .disabled(self.busy || !has_club)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.player_library.planning.club = None;
                            this.invalidate_roster_analysis();
                            cx.notify();
                        }))))
                .child(div().flex().items_center().flex_wrap().gap_2()
                    .children([Formation::FourThreeThree, Formation::FourTwoThreeOne].into_iter().enumerate().map(|(index, formation)| {
                        let label = formation_label(formation);
                        choice(Button::new(("roster-formation", index)).small().label(label), formation == state.formation)
                            .disabled(self.busy || formation == state.formation)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.player_library.planning.formation = formation;
                                this.invalidate_roster_analysis();
                                cx.notify();
                            }))
                    }))
                    .child(Button::new("roster-compute-xi").small().primary()
                        .label(if has_club { self.t("Try outside candidate", "Thử ứng viên bên ngoài") } else { self.t("Compare with / without player", "So sánh có / không cầu thủ") })
                        .disabled(self.busy || detail.is_none())
                        .on_click(cx.listener(|this, _, _, cx| this.run_roster_analysis(cx))))));
        if let Some(result) = &view.analysis {
            panel = panel.child(self.roster_analysis_result(result, state.formation, cx));
        }
        panel
    }

    fn roster_analysis_result(
        &self,
        analysis: &RosterAnalysis,
        formation: Formation,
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
        let (before, after, left, right, status, changed, fit_delta) = match analysis {
            RosterAnalysis::Contribution(r) => {
                panel = panel.child(property(
                    self.t("Assignment", "Vị trí được xếp").into(),
                    assignment(r.assignment.as_ref()),
                    cx,
                ));
                (
                    r.baseline.as_ref(),
                    r.without_player.as_ref(),
                    self.t("Baseline XI", "XI cơ sở"),
                    self.t("Without player", "Không có cầu thủ"),
                    r.status,
                    r.changed_slots,
                    r.role_fit_delta,
                )
            }
            RosterAnalysis::ClubTrial(r) => {
                panel = panel
                    .child(property(
                        self.t("Observed club players", "Cầu thủ quan sát của CLB")
                            .into(),
                        r.club_player_count.to_string(),
                        cx,
                    ))
                    .child(property(
                        self.t("Candidate assignment", "Vị trí ứng viên").into(),
                        assignment(r.candidate_assignment.as_ref()),
                        cx,
                    ))
                    .child(property(
                        self.t("Previous incumbent", "Cầu thủ trước đó").into(),
                        assignment(r.previous_assignment.as_ref()),
                        cx,
                    ));
                (
                    r.before.as_ref(),
                    r.after.as_ref(),
                    self.t("Club XI", "XI của CLB"),
                    self.t("With candidate", "Có ứng viên"),
                    r.status,
                    r.changed_slots,
                    r.role_fit_delta,
                )
            }
        };
        let label = match analysis {
            RosterAnalysis::Contribution(_) => self.t(
                "Baseline minus without player · role-fit points",
                "XI cơ sở trừ XI không cầu thủ · điểm độ hợp",
            ),
            RosterAnalysis::ClubTrial(_) => self.t(
                "With candidate minus club XI · role-fit points",
                "XI có ứng viên trừ XI CLB · điểm độ hợp",
            ),
        };
        panel = panel
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(status_label(status, self.vi())),
            )
            .child(self.solution_summary(left, before, cx))
            .child(self.solution_summary(right, after, cx))
            .child(property(label.into(), delta(fit_delta), cx))
            .child(property(
                self.t("Changed slots", "Vị trí thay đổi").into(),
                changed.map_or_else(|| "—".into(), |n| n.to_string()),
                cx,
            ));
        if let (Some(a), Some(b)) = (before, after) {
            panel = panel.child(self.roster_lineup_comparison(a, b, formation, left, right, cx));
        }
        panel.child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
            "Role fit is an attribute heuristic, not CA/PA, transfer value or expected match performance. Each player occupies at most one slot; unknowns are not imputed. No source file is edited.",
            "Độ hợp vai trò là chỉ số thuộc tính, không phải CA/PA, giá chuyển nhượng hay dự báo trận đấu. Mỗi cầu thủ tối đa một vị trí; không suy diễn dữ liệu thiếu. Không sửa file nguồn."
        )))
    }

    pub(super) fn roster_lineup_comparison(
        &self,
        a: &Solution,
        b: &Solution,
        formation: Formation,
        left: &str,
        right: &str,
        cx: &App,
    ) -> impl IntoElement {
        // The incomplete result exposes slot coverage, not a fabricated partial XI.
        let cell = |solution: &Solution, slot: &str| {
            if let Some(row) = solution.lineup.iter().find(|row| row.slot.id == slot) {
                format!(
                    "{} · {}/100 · {:.0}%",
                    row.name,
                    row.role_score,
                    row.coverage * 100.0
                )
            } else if let Some(d) = solution.diagnostics.iter().find(|d| d.slot().id == slot) {
                format!(
                    "{} / {} {}",
                    d.scored_candidates(),
                    d.eligible_candidates(),
                    self.t("scored", "có điểm")
                )
            } else {
                "—".into()
            }
        };
        div().flex().flex_col().gap_1()
            .child(div().flex().gap_2().font_weight(FontWeight::MEDIUM).text_sm()
                .child(div().w(px(48.)).child(self.t("Slot", "Vị trí")))
                .child(div().flex_1().min_w_0().child(left.to_owned()))
                .child(div().flex_1().min_w_0().child(right.to_owned())))
            .children(slots(formation).iter().map(|slot| {
                let cell_a = cell(a, &slot.id);
                let cell_b = cell(b, &slot.id);
                div().flex().gap_2().items_center().py_1().border_b_1().border_color(cx.theme().border).text_sm()
                    .child(div().w(px(48.)).font_weight(FontWeight::MEDIUM).child(slot.label().to_owned()))
                    .child(div().flex_1().min_w_0().child(cell_a))
                    .child(div().flex_1().min_w_0().child(cell_b))
            }))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Complete XI: player · score / 100 · weighted coverage. Incomplete XI: scored / declared-position candidates (at least 65% role coverage required).",
                "XI đủ: cầu thủ · điểm / 100 · độ phủ trọng số. XI thiếu: số có điểm / số ứng viên đúng vị trí khai báo (cần độ phủ vai trò ít nhất 65%)."
            )))
    }
}
