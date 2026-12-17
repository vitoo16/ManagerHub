//! Native independent A/B plan controls. All membership, role and solver rules are Rust domain rules.
use super::{AppView, Request, property};
use crate::workspace::{SquadLibraryAction, SquadLibraryView, default_squad_plans};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
    },
    prelude::FluentBuilder,
    *,
};
use managerhub_domain::squad::{Formation, Plan, Solution, rotation_selected_exclusions, slots};
use managerhub_save_session::{
    MatchdayPlanKey, SavedSquadPlans, SessionSquad, SessionSquadCandidates,
};
mod library;
pub(super) mod rotation;
pub(super) mod tactics;
use crate::squad_rotation::{RotationControls, RotationEdit};
use rotation::RotationActions;

const CANDIDATE_PAGE: usize = 10;
const EXCLUSION_PAGE: usize = 10;

pub(super) struct SquadControls {
    plans: [Plan; 2],
    active: usize,
    slot: Option<String>,
    search: Entity<InputState>,
    result: Option<Box<SessionSquadCandidates>>,
    page: usize,
    exclusions_page: usize,
    library: Option<Option<SavedSquadPlans>>,
    confirm_forget: bool,
    archive: crate::workspace::ArtifactArchiveState,
    tactical: Option<tactics::TacticalView>,
    tactical_visible: bool,
    rotation: RotationControls,
    adoption_undo: Option<(usize, Plan)>,
    _subscription: Subscription,
}
impl SquadControls {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe(&search, |this, _, event, cx| match event {
            InputEvent::Change => {
                this.squad_controls.clear_candidates();
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.search_squad_candidates(cx),
            _ => {}
        });
        Self {
            plans: default_squad_plans(),
            active: 0,
            slot: None,
            search,
            result: None,
            page: 0,
            exclusions_page: 0,
            library: None,
            confirm_forget: false,
            archive: Default::default(),
            tactical: None,
            tactical_visible: false,
            rotation: Default::default(),
            adoption_undo: None,
            _subscription: subscription,
        }
    }
    pub(super) fn reset(&mut self) {
        self.plans = default_squad_plans();
        self.active = 0;
        self.slot = None;
        self.exclusions_page = 0;
        self.clear_library();
        self.clear_candidates();
        self.tactical = None;
        self.tactical_visible = false;
        self.rotation = Default::default();
        self.clear_adoption_undo();
    }
    pub(super) fn invalidate_tactical(&mut self) {
        self.tactical_visible = false;
        if let Some(view) = &mut self.tactical {
            view.clear_archive();
            view.invalidate();
        }
    }
    pub(super) fn artifact_state(
        &self,
        kind: managerhub_save_session::ArtifactKind,
    ) -> Option<(Option<&str>, &crate::workspace::ArtifactArchiveState)> {
        use managerhub_save_session::ArtifactKind::*;
        match kind {
            SquadPlans if !self.tactical_visible => Some((
                self.library.as_ref()?.as_ref().map(|r| r.raw.as_str()),
                &self.archive,
            )),
            TacticalScenarios if self.tactical_visible => self.tactical.as_ref()?.artifact_state(),
            _ => None,
        }
    }

    pub(super) fn artifact_state_mut(
        &mut self,
        kind: managerhub_save_session::ArtifactKind,
    ) -> Option<&mut crate::workspace::ArtifactArchiveState> {
        use managerhub_save_session::ArtifactKind::*;
        match kind {
            SquadPlans if !self.tactical_visible => {
                self.library.as_ref().map(|_| &mut self.archive)
            }
            TacticalScenarios if self.tactical_visible => {
                self.tactical.as_mut()?.artifact_state_mut()
            }
            _ => None,
        }
    }

    pub(super) fn clear_library(&mut self) {
        self.library = None;
        self.archive = Default::default();
        self.confirm_forget = false;
    }
    pub(super) fn has_constraints(&self) -> bool {
        self.plans
            .iter()
            .any(|p| !p.locked_slots.is_empty() || !p.excluded_player_ids.is_empty())
    }
    pub(super) fn clear_candidates(&mut self) {
        self.result = None;
        self.page = 0;
    }
    pub(super) fn active(&self) -> usize {
        self.active
    }
    pub(super) fn tactical_scenario(
        &self,
        index: usize,
    ) -> Option<managerhub_domain::tactical::Scenario> {
        self.tactical
            .as_ref()
            .map(|v| v.scenario(index))
            .filter(|s| s.formation == self.plans[index].formation)
            .cloned()
    }
    pub(super) fn plans(&self) -> &[Plan; 2] {
        &self.plans
    }
    pub(super) fn clear_adoption_undo(&mut self) {
        self.adoption_undo = None;
    }
    pub(super) fn record_adoption(&mut self, index: usize, previous: Plan) {
        self.active = index;
        self.slot = None;
        self.exclusions_page = 0;
        self.clear_candidates();
        self.adoption_undo = Some((index, previous));
    }
    pub(super) fn accept_plans(&mut self, plans: [Plan; 2]) {
        if self.plans != plans {
            self.clear_adoption_undo();
        }
        if self.plans[self.active].formation != plans[self.active].formation {
            self.slot = None;
            self.clear_candidates();
        }
        self.plans = plans;
        self.rotation = Default::default();
        self.exclusions_page = self.exclusions_page.min(
            self.plans[self.active]
                .excluded_player_ids
                .len()
                .saturating_sub(1)
                / EXCLUSION_PAGE
                * EXCLUSION_PAGE,
        );
    }
    pub(super) fn accept_candidates(&mut self, result: Box<SessionSquadCandidates>, cx: &App) {
        if result.formation() == self.plans[self.active].formation
            && result.slot_id() == self.slot.as_deref()
            && result.search() == self.search.read(cx).value().as_ref()
        {
            self.result = Some(result);
            self.page = 0;
        }
    }
}
fn player_uid(player: &str) -> &str {
    player.split_once(':').map_or(player, |(_, uid)| uid)
}
pub(super) fn formation_name(formation: Formation) -> &'static str {
    match formation {
        Formation::FourThreeThree => "4-3-3",
        Formation::FourTwoThreeOne => "4-2-3-1",
    }
}
fn choice(button: Button, selected: bool) -> Button {
    if selected {
        button.primary()
    } else {
        button.outline()
    }
}

impl AppView {
    pub(super) fn reset_squad_constraints(&mut self, cx: &mut Context<Self>) {
        let mut plans = self.squad_controls.plans.clone();
        for plan in &mut plans {
            plan.locked_slots.clear();
            plan.excluded_player_ids.clear();
        }
        self.submit_squad(plans, cx);
    }
    pub(super) fn recalculate_squad(&mut self, cx: &mut Context<Self>) {
        self.submit_squad(self.squad_controls.plans.clone(), cx);
    }
    fn submit_squad(&mut self, plans: [Plan; 2], cx: &mut Context<Self>) {
        if let Some(id) = self.id() {
            self.start(
                Request::Squad {
                    id,
                    plans: Box::new(plans),
                },
                cx,
            );
        }
    }
    fn undo_opponent_adoption(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.squad.is_none() {
            return;
        }
        if let Some((index, previous)) = &self.squad_controls.adoption_undo {
            let mut plans = self.squad_controls.plans.clone();
            plans[*index] = previous.clone();
            self.submit_squad(plans, cx);
        }
    }
    fn change_plan(&mut self, change: impl FnOnce(&mut Plan), cx: &mut Context<Self>) {
        if self.busy || self.squad.is_none() {
            return;
        }
        let mut plans = self.squad_controls.plans.clone();
        change(&mut plans[self.squad_controls.active]);
        self.submit_squad(plans, cx);
    }
    fn search_squad_candidates(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.squad.is_none() {
            return;
        }
        let Some(id) = self.id() else {
            return;
        };
        let controls = &mut self.squad_controls;
        let search = controls.search.read(cx).value().to_string();
        if search.len() > 256 {
            return;
        }
        controls.clear_candidates();
        let formation = controls.plans[controls.active].formation;
        let slot_id = controls.slot.clone();
        self.start(
            Request::SquadCandidates {
                id,
                formation,
                slot_id,
                search,
            },
            cx,
        );
    }
    fn edit_decoded_rotation(&mut self, edit: RotationEdit, cx: &mut Context<Self>) {
        if !self.busy && self.squad.is_some() {
            self.squad_controls.rotation.edit(edit);
            cx.notify();
        }
    }
    fn rotate_decoded_squad(&mut self, selected: Vec<String>, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(squad) = self.squad.as_ref() else {
            return;
        };
        let mut plans = self.squad_controls.plans.clone();
        let Ok(added) = rotation_selected_exclusions(&squad.solutions()[0], &plans[1], &selected)
        else {
            return;
        };
        if added.is_empty() {
            return;
        }
        let ids: Vec<_> = added.iter().map(|a| a.player_id.clone()).collect();
        plans[1].excluded_player_ids.extend(ids);
        self.submit_squad(plans, cx);
    }

    pub(super) fn squad_planner(
        &self,
        squad: &SessionSquad,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.squad_controls.tactical_visible
            && let Some(view) = self.squad_controls.tactical.as_ref()
        {
            return self.tactical_panel(view, cx).into_any_element();
        }
        let controls = &self.squad_controls;
        let plan = &controls.plans[controls.active];
        let (total, unknown) = squad.roster_counts();
        let mut panel=div().id("squad-workspace").flex_1().min_w_0().min_h_0().overflow_y_scroll().flex().flex_col().gap_3().p_4()
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().text_xl().font_weight(FontWeight::SEMIBOLD).child(self.t("Squad Planner · A/B", "Xếp đội hình · A/B")))
                .child(Button::new("open-tactical").primary().label(self.t("Tactical Lab / Set pieces","Chiến thuật / Bóng chết")).disabled(self.busy).on_click(cx.listener(|this,_,_,cx|this.open_tactical(cx)))))
            .child(self.report_button("squad-export",managerhub_save_session::ReportRequest::Squad{plans:Box::new(controls.plans.clone())},false,cx))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!("{}: {total} · {}: {unknown}",self.t("Roster","Đội hình"),self.t("Unknown positions","Không rõ vị trí"))))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Hypothetical lineups using known positions and role scores. No changes to the save or match forecasts.","Đội hình giả định theo vị trí và điểm vai trò đã biết. Không sửa save, không dự báo trận đấu.")))
            .child(div().flex().flex_wrap().gap_2().items_center()
                .children([0,1].into_iter().map(|index|choice(
                    Button::new(("squad-active",index)).label(format!("{} {}",self.t("Plan","Phương án"),if index==0{"A"}else{"B"})).disabled(self.busy)
                        .on_click(cx.listener(move|this,_,_,cx|{
                            this.squad_controls.active=index;
                            this.squad_controls.slot=None;
                            this.squad_controls.exclusions_page=0;
                            this.squad_controls.clear_candidates();
                            cx.notify();
                        })),controls.active==index)))
                .children([Formation::FourThreeThree,Formation::FourTwoThreeOne].into_iter().enumerate().map(|(i,formation)|choice(
                    Button::new(("squad-formation",i)).label(formation_name(formation)).disabled(self.busy||plan.formation==formation)
                        .on_click(cx.listener(move|this,_,_,cx|this.change_plan(|p|{p.formation=formation;p.locked_slots.clear();},cx))),plan.formation==formation)))
                .child(Button::new("squad-reset").outline().label(self.t("Reset constraints","Xóa ràng buộc")).disabled(self.busy||(plan.locked_slots.is_empty()&&plan.excluded_player_ids.is_empty()))
                    .on_click(cx.listener(|this,_,_,cx|this.change_plan(|p|{p.locked_slots.clear();p.excluded_player_ids.clear();},cx)))))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!("{}: {} · {}: {} · {}",self.t("Locks","Khóa"),plan.locked_slots.len(),self.t("Exclusions","Loại trừ"),plan.excluded_player_ids.len(),
                self.t("Changing formation clears slot locks only.","Đổi sơ đồ chỉ xóa khóa vị trí."))))
            .child(div().flex().gap_3().children(squad.solutions().iter().enumerate().map(|(index,solution)|self.lineup(index,solution,cx))));
        if let Some((index, _)) = &controls.adoption_undo {
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .p_2()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .child(div().flex_1().text_sm().child(format!(
                        "{} {} · {}",
                        self.t("Adopted XI in plan", "Đã áp dụng XI vào phương án"),
                        if *index == 0 { "A" } else { "B" },
                        self.t(
                            "Undo available until the next plan or career revision change.",
                            "Có thể hoàn tác trước khi kế hoạch hoặc phiên career thay đổi."
                        )
                    )))
                    .child(
                        Button::new("undo-opponent-adoption")
                            .small()
                            .outline()
                            .label(self.t("Undo XI adoption", "Hoàn tác áp dụng XI"))
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|this, _, _, cx| this.undo_opponent_adoption(cx)),
                            ),
                    ),
            );
        }
        let comparison = squad.comparison();
        panel=panel.child(if let (Some(changed),Some(delta))=(comparison.changed_slots,comparison.role_fit_delta) {
            div().text_sm().child(format!("{}: {changed} · {}: {delta:+.1}",self.t("Changed slots","Vị trí thay đổi"),self.t("Role-fit delta B−A","Chênh lệch vai trò B−A")))
        } else {
            div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Role-fit averages are only comparable with two complete XIs in the same formation.","Chỉ so sánh điểm vai trò trung bình khi cả hai đủ XI và cùng sơ đồ."))
        });
        panel = panel
            .child(self.rotation_panel(
                squad.solutions(),
                &controls.plans[1],
                &controls.rotation,
                RotationActions {
                    edit: Self::edit_decoded_rotation,
                    apply: Self::rotate_decoded_squad,
                },
                cx,
            ))
            .child(self.squad_library_panel(cx))
            .child(self.squad_candidates_panel(cx))
            .child(self.squad_exclusions_panel(cx));
        panel.into_any_element()
    }
    fn lineup(&self, index: usize, solution: &Solution, cx: &mut Context<Self>) -> Div {
        let controls = &self.squad_controls;
        let plan = &controls.plans[index];
        let active = controls.active == index;
        let score = solution
            .average_role_score
            .map_or_else(|| "—".into(), |s| format!("{s:.1}"));
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .border_1()
            .border_color(if active {
                cx.theme().primary
            } else {
                cx.theme().border
            })
            .rounded(cx.theme().radius)
            .p_3()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!(
                        "{} · {}",
                        if index == 0 { "A" } else { "B" },
                        formation_name(solution.formation)
                    )),
            )
            .child(div().text_sm().child(format!(
                "{}: {}/11 · {}: {score}",
                self.t("Assigned", "Đã xếp"),
                solution.lineup.len(),
                self.t("Mean role fit", "Điểm vai trò TB")
            )))
            .when(!solution.complete, |d| {
                d.child(div().text_sm().text_color(cx.theme().danger).child(self.t(
                    "Incomplete XI · unavailable slots remain empty",
                    "Chưa đủ XI · vị trí thiếu để trống",
                )))
            })
            .children(slots(solution.formation).iter().map(|slot| {
                let assignment = solution.lineup.iter().find(|a| a.slot.id == slot.id);
                let locked = plan.locked_slots.get(&slot.id);
                let candidates = solution.diagnostics.iter().find(|d| d.slot().id == slot.id);
                let id = slot.id.clone();
                let unlock_id = slot.id.clone();
                let lock_id = slot.id.clone();
                let player = assignment.map(|a| a.player_id.clone());
                let player_exclude = player.clone();
                let lock_allowed = player.as_ref().is_some_and(|p| {
                    !plan.excluded_player_ids.contains(p)
                        && !plan.locked_slots.values().any(|v| v == p)
                });
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .py_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(property(
                        format!("{} · {}", slot.label(), slot.position),
                        assignment.map_or_else(
                            || {
                                locked.map_or_else(
                                    || "—".into(),
                                    |id| {
                                        format!(
                                            "UID {} · {}",
                                            player_uid(id),
                                            self.t("Pinned", "Đã khóa")
                                        )
                                    },
                                )
                            },
                            |a| {
                                format!("{} · {} · {:.0}%", a.name, a.role_score, a.coverage * 100.)
                            },
                        ),
                        cx,
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "{}: {} / {}{}",
                                self.t("Scored / eligible", "Có điểm / hợp lệ"),
                                candidates.map_or(0, |c| c.scored_candidates()),
                                candidates.map_or(0, |c| c.eligible_candidates()),
                                if locked.is_some() {
                                    self.t(" · locked", " · đã khóa")
                                } else {
                                    ""
                                }
                            )),
                    )
                    .when(active, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1()
                                .child(choice(
                                    Button::new(SharedString::from(format!(
                                        "squad-slot-{}",
                                        slot.id
                                    )))
                                    .small()
                                    .label(self.t("Candidates", "Ứng viên"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.squad_controls.slot = Some(id.clone());
                                        this.search_squad_candidates(cx);
                                    })),
                                    controls.slot.as_deref() == Some(slot.id.as_str()),
                                ))
                                .when(locked.is_some(), |d| {
                                    d.child(
                                        Button::new(SharedString::from(format!(
                                            "squad-unlock-{}",
                                            slot.id
                                        )))
                                        .small()
                                        .label(self.t("Unlock", "Mở khóa"))
                                        .disabled(self.busy)
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.change_plan(
                                                    |p| {
                                                        p.locked_slots.remove(&unlock_id);
                                                    },
                                                    cx,
                                                )
                                            }),
                                        ),
                                    )
                                })
                                .when(locked.is_none(), |d| {
                                    d.child(
                                        Button::new(SharedString::from(format!(
                                            "squad-lock-{}",
                                            slot.id
                                        )))
                                        .small()
                                        .label(self.t("Lock", "Khóa"))
                                        .disabled(self.busy || !lock_allowed)
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                if let Some(player) = player.clone() {
                                                    this.change_plan(
                                                        |p| {
                                                            p.locked_slots
                                                                .insert(lock_id.clone(), player);
                                                        },
                                                        cx,
                                                    );
                                                }
                                            }),
                                        ),
                                    )
                                })
                                .child(
                                    Button::new(SharedString::from(format!(
                                        "squad-exclude-{}",
                                        slot.id
                                    )))
                                    .small()
                                    .outline()
                                    .label(self.t("Exclude", "Loại"))
                                    .disabled(self.busy || !lock_allowed)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(player) = player_exclude.clone() {
                                            this.change_plan(
                                                |p| p.excluded_player_ids.push(player),
                                                cx,
                                            );
                                        }
                                    })),
                                ),
                        )
                    })
            }))
    }
    fn squad_candidates_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = &self.squad_controls;
        let plan = &controls.plans[controls.active];
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .p_3()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{} · {}",
                    self.t("Candidates", "Ứng viên"),
                    controls
                        .slot
                        .as_deref()
                        .unwrap_or(self.t("Entire roster", "Toàn đội"))
                )))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(choice(
                        Button::new("squad-roster-mode")
                            .small()
                            .label(self.t("Roster", "Toàn đội"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.squad_controls.slot = None;
                                this.search_squad_candidates(cx);
                            })),
                        controls.slot.is_none(),
                    ))
                    .children(slots(plan.formation).iter().enumerate().map(|(i, slot)| {
                        let id = slot.id.clone();
                        choice(
                            Button::new(("squad-candidate-slot", i))
                                .small()
                                .label(slot.label().to_owned())
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.squad_controls.slot = Some(id.clone());
                                    this.search_squad_candidates(cx);
                                })),
                            controls.slot.as_deref() == Some(slot.id.as_str()),
                        )
                    })),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&controls.search).disabled(self.busy)),
                    )
                    .child(
                        Button::new("squad-candidate-search")
                            .label(self.t("Search name / UID", "Tìm tên / UID"))
                            .disabled(self.busy || controls.search.read(cx).value().len() > 256)
                            .on_click(
                                cx.listener(|this, _, _, cx| this.search_squad_candidates(cx)),
                            ),
                    ),
            );
        let Some(result) = controls.result.as_ref() else {
            return panel;
        };
        panel = panel.child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(format!(
                    "{}: {} · {} {}",
                    self.t("Matches", "Kết quả"),
                    result.total(),
                    self.t("Showing first", "Hiện tối đa"),
                    result.records().len()
                )),
        );
        let end = (controls.page + CANDIDATE_PAGE).min(result.records().len());
        let start = controls.page.min(end);
        for candidate in &result.records()[start..end] {
            let excluded = plan.excluded_player_ids.contains(&candidate.player_id);
            let locked = plan
                .locked_slots
                .values()
                .any(|p| p == &candidate.player_id);
            let player = candidate.player_id.clone();
            let exclude_id = player.clone();
            let candidate_id = player.clone();
            let slot = controls.slot.clone();
            panel = panel.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .py_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().flex_1().min_w_0().child(format!(
                            "{} · {} · {}{}",
                            candidate.name,
                            candidate.position,
                            candidate
                                .score
                                .map_or_else(|| "—".into(), |s| s.to_string()),
                            candidate
                                .coverage
                                .map_or_else(String::new, |v| format!(" · {:.0}%", v * 100.))
                        )))
                    .child(
                        Button::new(SharedString::from(format!("candidate-lock-{candidate_id}")))
                            .small()
                            .label(self.t("Lock here", "Khóa tại đây"))
                            .disabled(
                                self.busy
                                    || excluded
                                    || locked
                                    || slot.is_none()
                                    || candidate.score.is_none(),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(slot) = slot.clone() {
                                    this.change_plan(
                                        |p| {
                                            p.locked_slots.insert(slot, player.clone());
                                        },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!(
                            "candidate-exclude-{candidate_id}"
                        )))
                        .small()
                        .label(if excluded {
                            self.t("Include", "Đưa vào")
                        } else {
                            self.t("Exclude", "Loại")
                        })
                        .disabled(self.busy || locked)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.change_plan(
                                |p| {
                                    if excluded {
                                        p.excluded_player_ids.retain(|v| v != &exclude_id);
                                    } else {
                                        p.excluded_player_ids.push(exclude_id.clone());
                                    }
                                },
                                cx,
                            )
                        })),
                    ),
            );
        }
        if result.records().len() > CANDIDATE_PAGE {
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("squad-candidates-prev")
                            .small()
                            .label(self.t("Previous", "Trước"))
                            .disabled(self.busy || start == 0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.squad_controls.page =
                                    this.squad_controls.page.saturating_sub(CANDIDATE_PAGE);
                                cx.notify();
                            })),
                    )
                    .child(div().flex_1().text_sm().child(format!(
                        "{}–{} / {}",
                        start + 1,
                        end,
                        result.records().len()
                    )))
                    .child(
                        Button::new("squad-candidates-next")
                            .small()
                            .label(self.t("Next", "Sau"))
                            .disabled(self.busy || end == result.records().len())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.squad_controls.page += CANDIDATE_PAGE;
                                cx.notify();
                            })),
                    ),
            );
        }
        panel
    }
    fn squad_exclusions_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = &self.squad_controls;
        let plan = &controls.plans[controls.active];
        let total = plan.excluded_player_ids.len();
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                "{} · {total}",
                self.t("Excluded players", "Cầu thủ đã loại")
            )));
        if total == 0 {
            return panel;
        }
        let end = (controls.exclusions_page + EXCLUSION_PAGE).min(total);
        let start = controls.exclusions_page.min(end);
        for player in &plan.excluded_player_ids[start..end] {
            let id = player.clone();
            panel = panel.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div().flex_1().text_sm().child(
                            controls
                                .result
                                .as_ref()
                                .and_then(|r| r.records().iter().find(|r| &r.player_id == player))
                                .map_or_else(
                                    || format!("UID {}", player_uid(player)),
                                    |r| format!("{} · UID {}", r.name, player_uid(player)),
                                ),
                        ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("squad-include-{player}")))
                            .small()
                            .label(self.t("Include", "Đưa vào"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.change_plan(|p| p.excluded_player_ids.retain(|v| v != &id), cx)
                            })),
                    ),
            );
        }
        if total > EXCLUSION_PAGE {
            panel = panel.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("squad-excluded-prev")
                            .small()
                            .label(self.t("Previous", "Trước"))
                            .disabled(self.busy || start == 0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.squad_controls.exclusions_page = this
                                    .squad_controls
                                    .exclusions_page
                                    .saturating_sub(EXCLUSION_PAGE);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .child(format!("{}–{end} / {total}", start + 1)),
                    )
                    .child(
                        Button::new("squad-excluded-next")
                            .small()
                            .label(self.t("Next", "Sau"))
                            .disabled(self.busy || end == total)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.squad_controls.exclusions_page += EXCLUSION_PAGE;
                                cx.notify();
                            })),
                    ),
            );
        }
        panel
    }
}
