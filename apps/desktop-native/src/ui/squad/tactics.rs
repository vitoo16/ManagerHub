//! Source-bound tactical hypotheses using the existing tactical and specialist engines.
use super::*;
use crate::workspace::{TacticalLibraryAction, TacticalLibraryView};
use managerhub_save_session::SavedTacticalScenarios;
mod library;
use managerhub_domain::{
    set_piece::{role_title, routine_choices},
    squad::slots,
    tactical::{Finding, Level, Point, Role, Scenario, Shape, Width},
};
use managerhub_save_session::{DraftEntity, SessionSetPiece, SessionTactical};
use std::collections::BTreeMap;

#[derive(Clone)]
struct PitchDrag {
    selection_id: String,
    plan: usize,
    attacking: bool,
    slot: String,
    label: String,
}
impl Render for PitchDrag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(cx.theme().primary)
            .text_color(cx.theme().primary_foreground)
            .rounded_md()
            .p_2()
            .child(self.label.clone())
    }
}

pub(super) struct TacticalView {
    scenarios: [Scenario; 2],
    lineups: [BTreeMap<String, String>; 2],
    names: [BTreeMap<String, String>; 2],
    preferences: [BTreeMap<String, BTreeMap<String, String>>; 2],
    history: [Vec<Scenario>; 2],
    active: usize,
    attacking: bool,
    selected_slot: String,
    set_piece: bool,
    routine: String,
    role_index: usize,
    tactical: Option<Box<SessionTactical>>,
    pieces: Option<Box<SessionSetPiece>>,
    library: Option<Option<SavedTacticalScenarios>>,
    confirm_forget: bool,
    archive: crate::workspace::ArtifactArchiveState,
}
impl TacticalView {
    pub(super) fn artifact_state(
        &self,
    ) -> Option<(Option<&str>, &crate::workspace::ArtifactArchiveState)> {
        Some((
            self.library.as_ref()?.as_ref().map(|r| r.raw.as_str()),
            &self.archive,
        ))
    }
    pub(super) fn artifact_state_mut(
        &mut self,
    ) -> Option<&mut crate::workspace::ArtifactArchiveState> {
        self.library.as_ref().map(|_| &mut self.archive)
    }
    pub(super) fn clear_archive(&mut self) {
        self.archive = Default::default();
    }

    pub(super) fn scenario(&self, index: usize) -> &Scenario {
        &self.scenarios[index]
    }
    fn new(squad: &SessionSquad, active: usize) -> Self {
        let mut view = Self {
            scenarios: squad
                .solutions()
                .each_ref()
                .map(|s| Scenario::new(s.formation)),
            lineups: Default::default(),
            names: Default::default(),
            preferences: Default::default(),
            history: Default::default(),
            active,
            attacking: true,
            selected_slot: "gk".into(),
            set_piece: false,
            routine: "corner-attack".into(),
            role_index: 0,
            tactical: None,
            pieces: None,
            library: None,
            confirm_forget: false,
            archive: Default::default(),
        };
        view.bind(squad, active);
        view
    }
    fn bind(&mut self, squad: &SessionSquad, active: usize) {
        for (i, solution) in squad.solutions().iter().enumerate() {
            if self.scenarios[i].formation != solution.formation {
                self.scenarios[i] = Scenario::new(solution.formation);
                self.history[i].clear();
            }
            self.lineups[i] = if solution.complete {
                solution
                    .lineup
                    .iter()
                    .map(|a| (a.slot.id.clone(), a.player_id.clone()))
                    .collect()
            } else {
                BTreeMap::new()
            };
            self.names[i] = solution
                .lineup
                .iter()
                .map(|a| (a.slot.id.clone(), a.name.clone()))
                .collect();
            self.preferences[i].retain(|_, prefs| {
                prefs.retain(|_, id| {
                    self.lineups[i]
                        .iter()
                        .any(|(slot, player)| slot != "gk" && player == id)
                });
                !prefs.is_empty()
            });
        }
        self.active = active;
        self.selected_slot = "gk".into();
        self.library = None;
        self.archive = Default::default();
        self.confirm_forget = false;
        self.invalidate();
    }
    pub(super) fn invalidate(&mut self) {
        self.tactical = None;
        self.pieces = None;
    }
    fn record(&mut self, next: Scenario) {
        let current = &mut self.scenarios[self.active];
        if *current == next {
            return;
        }
        let history = &mut self.history[self.active];
        if history.len() == 20 {
            history.remove(0);
        }
        history.push(current.clone());
        *current = next;
        self.tactical = None;
    }
}
impl SquadControls {
    pub(in crate::ui) fn receive_tactical(&mut self, plan: usize, result: Box<SessionTactical>) {
        if let Some(view) = self.tactical.as_mut()
            && view.active == plan
            && self.tactical_visible
        {
            view.tactical = Some(result);
        }
    }
    pub(in crate::ui) fn receive_set_piece(&mut self, plan: usize, result: Box<SessionSetPiece>) {
        if let Some(view) = self.tactical.as_mut()
            && view.active == plan
            && self.tactical_visible
            && view.routine == result.routine()
            && view.scenarios[plan].formation == result.formation()
        {
            view.preferences[plan].insert(view.routine.clone(), result.preferences().clone());
            view.pieces = Some(result);
        }
    }
}
pub(in crate::ui) fn level_label(level: Level, vi: bool) -> &'static str {
    match (level, vi) {
        (Level::Low, true) => "Thấp",
        (Level::Balanced, true) => "Cân bằng",
        (Level::High, true) => "Cao",
        (Level::Low, false) => "Low",
        (Level::Balanced, false) => "Balanced",
        (Level::High, false) => "High",
    }
}
pub(in crate::ui) fn width_label(width: Width, vi: bool) -> &'static str {
    match (width, vi) {
        (Width::Narrow, true) => "Hẹp",
        (Width::Balanced, true) => "Cân bằng",
        (Width::Wide, true) => "Rộng",
        (Width::Narrow, false) => "Narrow",
        (Width::Balanced, false) => "Balanced",
        (Width::Wide, false) => "Wide",
    }
}
fn shape_label(shape: Shape, vi: bool) -> &'static str {
    match (shape, vi) {
        (Shape::IncompleteXi, true) => "Thiếu XI hợp lệ",
        (Shape::IncompleteXi, false) => "Incomplete XI",
        (Shape::HighLineLowPress, true) => "Hàng thủ dâng cao, pressing thấp",
        (Shape::HighLineLowPress, false) => "High defensive line with low pressing",
        (Shape::AdvancedFullbacksWithoutCover, true) => "Hai hậu vệ biên dâng cao thiếu bọc lót",
        (Shape::AdvancedFullbacksWithoutCover, false) => "Advanced fullbacks without cover",
        (Shape::OpenCentralChannel, true) => "Khoảng trống giữa trung vệ",
        (Shape::OpenCentralChannel, false) => "Open central channel",
    }
}
fn role_label(role: Role, vi: bool) -> &'static str {
    match (role, vi) {
        (Role::IncompleteRoleEvidence, true) => "Thiếu dữ liệu vai trò",
        (Role::IncompleteRoleEvidence, false) => "Incomplete role evidence",
        (Role::FlankAdvanceExposure, true) => "Hở hành lang biên",
        (Role::FlankAdvanceExposure, false) => "Flank advance exposure",
        (Role::CentralCoverPartnership, true) => "Có tiền vệ bọc lót trung lộ",
        (Role::CentralCoverPartnership, false) => "Central cover partnership",
        (Role::UncoveredCentralPivot, true) => "Thiếu điểm tựa trung tâm",
        (Role::UncoveredCentralPivot, false) => "Uncovered central pivot",
        (Role::CentralMidfieldCongestion, true) => "Tiền vệ trung tâm chồng vị trí",
        (Role::CentralMidfieldCongestion, false) => "Central midfield congestion",
    }
}
fn finding_label(f: &Finding, vi: bool) -> String {
    match f {
        Finding::Shape { id } => shape_label(*id, vi).into(),
        Finding::Role { finding } => format!(
            "{} · {}",
            role_label(finding.id, vi),
            finding.slot_ids.join(" / ").to_uppercase()
        ),
    }
}
fn routine_label(id: &str, en: &str, vi: bool) -> String {
    if vi {
        match id {
            "corner-attack" => "Phạt góc tấn công",
            "corner-defend" => "Phạt góc phòng ngự",
            "free-kick-attack" => "Đá phạt tấn công",
            "free-kick-defend" => "Đá phạt phòng ngự",
            "throw-in-attack" => "Ném biên tấn công",
            "throw-in-defend" => "Ném biên phòng ngự",
            _ => en,
        }
        .into()
    } else {
        en.into()
    }
}
fn specialist_label(id: &str, vi: bool) -> String {
    let en = role_title(id).unwrap_or(id);
    if vi {
        match id {
            "corner-taker" => "Đá phạt góc",
            "free-kick-taker" => "Đá phạt",
            "throw-in-taker" => "Ném biên",
            "aerial-target" => "Mục tiêu không chiến",
            "counter-cover" => "Bọc lót phản công",
            "aerial-marker" => "Kèm người không chiến",
            "defensive-screen" => "Che chắn phòng ngự",
            "counter-outlet" => "Thoát phản công",
            "short-receiver" => "Nhận bóng ngắn",
            _ => en,
        }
        .into()
    } else {
        en.into()
    }
}

impl AppView {
    pub(super) fn open_tactical(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(squad) = self.squad.as_ref() else {
            return;
        };
        let active = self.squad_controls.active;
        let controls = &mut self.squad_controls;
        if let Some(view) = controls.tactical.as_mut() {
            view.bind(squad, active);
        } else {
            controls.tactical = Some(TacticalView::new(squad, active));
        }
        controls.tactical_visible = true;
        self.calculate_tactical(cx);
    }
    pub(in crate::ui) fn calculate_tactical(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(id) = self.id() else {
            return;
        };
        let Some(view) = self.squad_controls.tactical.as_mut() else {
            return;
        };
        let plan = view.active;
        let request = if view.set_piece {
            view.pieces = None;
            Request::SetPiece {
                id,
                plan,
                formation: view.scenarios[plan].formation,
                lineup: view.lineups[plan].clone(),
                routine: view.routine.clone(),
                preferences: view.preferences[plan]
                    .get(&view.routine)
                    .cloned()
                    .unwrap_or_default(),
            }
        } else {
            view.tactical = None;
            Request::Tactical {
                id,
                plan,
                scenario: view.scenarios[plan].clone(),
                lineup: view.lineups[plan].clone(),
            }
        };
        self.start(request, cx);
    }
    fn change_tactical(&mut self, change: impl FnOnce(&mut Scenario), cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if let Some(view) = self.squad_controls.tactical.as_mut() {
            let mut next = view.scenarios[view.active].clone();
            change(&mut next);
            if next.valid() && next != view.scenarios[view.active] {
                view.record(next);
                self.calculate_tactical(cx);
            }
        }
    }
    fn adjust_point(&mut self, dx: i8, dy: i8, cx: &mut Context<Self>) {
        let Some(view) = self.squad_controls.tactical.as_ref() else {
            return;
        };
        let attacking = view.attacking;
        let id = view.selected_slot.clone();
        if let Some(point) = view.scenarios[view.active].position(attacking, &id) {
            let next = Point {
                x: (i16::from(point.x) + i16::from(dx)).clamp(1, 19) as u8,
                y: (i16::from(point.y) + i16::from(dy)).clamp(1, 19) as u8,
            };
            self.change_tactical(
                |s| {
                    s.set_position(attacking, &id, next);
                },
                cx,
            );
        }
    }
    pub(super) fn tactical_panel(
        &self,
        view: &TacticalView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let plan = &view.scenarios[view.active];
        let mut panel=div().id("tactical-scroll").flex_1().min_h_0().min_w_0().overflow_y_scroll().flex().flex_col().gap_3().p_4()
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().text_xl().font_weight(FontWeight::SEMIBOLD).child(self.t("Tactical workbench","Không gian chiến thuật")))
                .child(Button::new("tactics-back").outline().label(self.t("Back to Squad Planner","Về Xếp đội hình")).disabled(self.busy)
                    .on_click(cx.listener(|this,_,_,cx|{this.squad_controls.tactical_visible=false;cx.notify();}))))
            .child(div().flex().flex_wrap().gap_2().items_center()
                .children([0,1].into_iter().map(|index|choice(Button::new(("tac-plan",index)).label(format!("{} {} · {}",self.t("Plan","Phương án"),if index==0{"A"}else{"B"},formation_name(view.scenarios[index].formation))).disabled(self.busy||view.active==index)
                    .on_click(cx.listener(move|this,_,_,cx|{
                        if let Some(view)=this.squad_controls.tactical.as_mut(){view.active=index;view.selected_slot="gk".into();view.invalidate();}
                        this.squad_controls.active=index;this.squad_controls.slot=None;this.squad_controls.clear_candidates();this.squad_controls.exclusions_page=0;
                        this.calculate_tactical(cx);
                    })),view.active==index)))
                .child(choice(Button::new("tac-shape").label(self.t("Tactical Lab","Chiến thuật")).disabled(self.busy||!view.set_piece)
                    .on_click(cx.listener(|this,_,_,cx|{if let Some(v)=this.squad_controls.tactical.as_mut(){v.set_piece=false;}this.calculate_tactical(cx);})),!view.set_piece))
                .child(choice(Button::new("tac-setpiece").label(self.t("Set pieces","Bóng chết")).disabled(self.busy||view.set_piece)
                    .on_click(cx.listener(|this,_,_,cx|{if let Some(v)=this.squad_controls.tactical.as_mut(){v.set_piece=true;}this.calculate_tactical(cx);})),view.set_piece)))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Manager-authored hypotheses, not decoded match tactics or performance forecasts. No save edits.","Giả định chiến thuật do người dùng lập, không phải chiến thuật giải mã hay dự báo trận đấu. Không sửa save.")));
        if view.set_piece {
            return panel.child(self.set_piece_panel(view, cx));
        }
        panel = panel.child(self.report_button(
            "tactical-export",
            managerhub_save_session::ReportRequest::Tactical {
                plan: self.squad_controls.plans[view.active].clone(),
                active: if view.active == 0 {
                    managerhub_save_session::MatchdayPlanKey::A
                } else {
                    managerhub_save_session::MatchdayPlanKey::B
                },
                scenario: plan.clone(),
            },
            view.tactical.is_none(),
            cx,
        ));
        panel = panel
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children([true, false].into_iter().enumerate().map(|(i, attacking)| {
                        choice(
                            Button::new(("tac-phase", i))
                                .label(if attacking {
                                    self.t("In possession", "Có bóng")
                                } else {
                                    self.t("Out of possession", "Không bóng")
                                })
                                .disabled(self.busy || view.attacking == attacking)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(v) = this.squad_controls.tactical.as_mut() {
                                        v.attacking = attacking;
                                    }
                                    cx.notify();
                                })),
                            view.attacking == attacking,
                        )
                    }))
                    .child(
                        Button::new("tac-undo")
                            .outline()
                            .label(self.t("Undo", "Hoàn tác"))
                            .disabled(self.busy || view.history[view.active].is_empty())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(v) = this.squad_controls.tactical.as_mut()
                                    && let Some(prev) = v.history[v.active].pop()
                                {
                                    v.scenarios[v.active] = prev;
                                    this.calculate_tactical(cx);
                                }
                            })),
                    )
                    .child(
                        Button::new("tac-reset")
                            .outline()
                            .label(self.t("Reset tactics", "Đặt lại chiến thuật"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.change_tactical(|s| *s = Scenario::new(s.formation), cx)
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(self.pitch(view, cx))
                    .child(self.tactical_controls(view, cx)),
            );
        panel = panel.child(self.tactical_library_panel(view, cx));
        let Some(result) = view.tactical.as_ref() else {
            return panel.child(
                Button::new("tac-retry")
                    .outline()
                    .label(self.t("Calculate diagnostics", "Tính đánh giá"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| this.calculate_tactical(cx))),
            );
        };
        let report = result.report();
        panel=panel.child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(self.t("Shape & role diagnostics","Chẩn đoán sơ đồ và vai trò")))
            .when(!report.complete,|d|d.child(div().text_sm().text_color(cx.theme().danger).child(self.t("A complete, eligible XI is required for collective diagnostics. Placement remains a manual hypothesis.","Cần đủ XI hợp lệ để chẩn đoán tập thể. Bố trí vẫn chỉ là giả định."))))
            .children(report.shape.iter().map(|s|div().text_sm().child(shape_label(*s,self.vi()))))
            .children(report.roles.iter().map(|r|div().text_sm().child(format!("{} · {}",role_label(r.id,self.vi()),r.slot_ids.join(" / ").to_uppercase()))))
            .when(report.complete&&report.shape.is_empty()&&report.roles.is_empty(),|d|d.child(div().text_sm().child(self.t("No findings under the current rules.","Không có phát hiện theo quy tắc hiện tại."))))
            .when(!report.alternatives.is_empty(),|d|d.child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Selected-finding alternatives","Phương án chỉnh từng phát hiện"))));
        for (index, alternative) in report.alternatives.iter().enumerate() {
            let next = alternative.adjusted.clone();
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_3()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(finding_label(&alternative.finding, self.vi())),
                    )
                    .child(div().text_sm().child(format!(
                        "{}: {} · {}: {} · {}: {}",
                        self.t("Remaining cautions", "Cảnh báo còn lại"),
                        alternative.caution_count,
                        self.t("Resolved", "Đã xử lý"),
                        alternative.resolved.len(),
                        self.t("Introduced", "Phát sinh"),
                        alternative.introduced.len()
                    )))
                    .children(
                        self.tactical_changes(plan, &next)
                            .into_iter()
                            .map(|change| div().text_sm().child(change)),
                    )
                    .children(alternative.introduced.iter().map(|f| {
                        div()
                            .text_xs()
                            .text_color(cx.theme().danger)
                            .child(finding_label(f, self.vi()))
                    }))
                    .child(
                        Button::new(("tac-alt", index))
                            .outline()
                            .label(self.t("Apply this hypothesis only", "Chỉ áp dụng giả định này"))
                            .disabled(self.busy || !alternative.target_resolved || next == *plan)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.change_tactical(|s| *s = next.clone(), cx)
                            })),
                    ),
            );
        }
        panel
    }
    fn tactical_changes(&self, before: &Scenario, after: &Scenario) -> Vec<String> {
        let mut changes = Vec::new();
        for attacking in [true, false] {
            for slot in slots(before.formation) {
                if let (Some(a), Some(b)) = (
                    before.position(attacking, &slot.id),
                    after.position(attacking, &slot.id),
                ) && a != b
                {
                    changes.push(format!(
                        "{} · {}: X{} Y{} → X{} Y{}",
                        if attacking {
                            self.t("In possession", "Có bóng")
                        } else {
                            self.t("Out of possession", "Không bóng")
                        },
                        slot.label(),
                        a.x,
                        a.y,
                        b.x,
                        b.y
                    ));
                }
            }
        }
        if before.instructions.width != after.instructions.width {
            changes.push(format!(
                "{}: {} → {}",
                self.t("Width", "Chiều rộng"),
                width_label(before.instructions.width, self.vi()),
                width_label(after.instructions.width, self.vi())
            ));
        }
        for (label, a, b) in [
            (
                self.t("Tempo", "Nhịp độ"),
                before.instructions.tempo,
                after.instructions.tempo,
            ),
            (
                self.t("Pressing", "Áp sát"),
                before.instructions.pressing,
                after.instructions.pressing,
            ),
            (
                self.t("Defensive line", "Hàng phòng ngự"),
                before.instructions.defensive_line,
                after.instructions.defensive_line,
            ),
        ] {
            if a != b {
                changes.push(format!(
                    "{label}: {} → {}",
                    level_label(a, self.vi()),
                    level_label(b, self.vi())
                ));
            }
        }
        changes
    }
    fn pitch(&self, view: &TacticalView, cx: &mut Context<Self>) -> impl IntoElement {
        let plan = &view.scenarios[view.active];
        let green = rgb(0x204e3c);
        let line = rgb(0x719b83);
        let bounds = std::rc::Rc::new(std::cell::Cell::new(None::<Bounds<Pixels>>));
        let measured = bounds.clone();
        div()
            .id("tactical-pitch")
            .on_drop(cx.listener(move |this, drag: &PitchDrag, window, cx| {
                if this.busy
                    || !this.squad_controls.tactical_visible
                    || this.id().as_ref() != Some(&drag.selection_id)
                {
                    return;
                }
                let Some(view) = this.squad_controls.tactical.as_mut() else {
                    return;
                };
                if view.active != drag.plan || view.attacking != drag.attacking || view.set_piece {
                    return;
                }
                let Some(bounds) = bounds.get() else {
                    return;
                };
                let mouse = window.mouse_position();
                if !bounds.contains(&mouse) {
                    return;
                }
                let point = Point {
                    x: (f32::from(mouse.x - bounds.origin.x) / 20.)
                        .round()
                        .clamp(1., 19.) as u8,
                    y: (f32::from(mouse.y - bounds.origin.y) / 20.)
                        .round()
                        .clamp(1., 19.) as u8,
                };
                view.selected_slot = drag.slot.clone();
                this.change_tactical(
                    |s| {
                        s.set_position(drag.attacking, &drag.slot, point);
                    },
                    cx,
                );
            }))
            .child(
                canvas(
                    move |bounds, _, _| measured.set(Some(bounds)),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .relative()
            .w(px(420.))
            .h(px(400.))
            .flex_none()
            .bg(green)
            .border_1()
            .border_color(line)
            .rounded(cx.theme().radius)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(200.))
                    .h(px(1.))
                    .bg(line),
            )
            .child(
                div()
                    .absolute()
                    .left(px(170.))
                    .top(px(160.))
                    .w(px(80.))
                    .h(px(80.))
                    .rounded_full()
                    .border_1()
                    .border_color(line),
            )
            .child(
                div()
                    .absolute()
                    .left(px(120.))
                    .top_0()
                    .w(px(180.))
                    .h(px(62.))
                    .border_1()
                    .border_color(line),
            )
            .child(
                div()
                    .absolute()
                    .left(px(120.))
                    .bottom_0()
                    .w(px(180.))
                    .h(px(62.))
                    .border_1()
                    .border_color(line),
            )
            .children(
                slots(plan.formation)
                    .iter()
                    .enumerate()
                    .map(|(index, slot)| {
                        let p = plan
                            .position(view.attacking, &slot.id)
                            .expect("canonical slot");
                        let id = slot.id.clone();
                        div()
                            .id(("pitch-drag", index))
                            .when(!self.busy, |d| {
                                d.on_drag(
                                    PitchDrag {
                                        selection_id: self.id().unwrap_or_default(),
                                        plan: view.active,
                                        attacking: view.attacking,
                                        slot: slot.id.clone(),
                                        label: slot.label().into(),
                                    },
                                    |drag, _, _, cx| {
                                        cx.stop_propagation();
                                        cx.new(|_| drag.clone())
                                    },
                                )
                            })
                            .absolute()
                            .left(px(f32::from(p.x) * 20. - 10.))
                            .top(px(f32::from(p.y) * 20. - 10.))
                            .child(choice(
                                Button::new(("pitch-slot", index))
                                    .small()
                                    .label(slot.label().to_owned())
                                    .disabled(self.busy)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(v) = this.squad_controls.tactical.as_mut() {
                                            v.selected_slot = id.clone();
                                        }
                                        cx.notify();
                                    })),
                                view.selected_slot == slot.id,
                            ))
                    }),
            )
    }
    fn tactical_controls(&self, view: &TacticalView, cx: &mut Context<Self>) -> impl IntoElement {
        let plan = &view.scenarios[view.active];
        let point = plan
            .position(view.attacking, &view.selected_slot)
            .expect("selected canonical slot");
        let mut panel = div()
            .flex_1()
            .min_w(px(280.))
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{} · {}",
                    view.selected_slot.to_uppercase(),
                    view.names[view.active]
                        .get(&view.selected_slot)
                        .map(String::as_str)
                        .unwrap_or("—")
                )))
            .child(div().flex().flex_wrap().gap_1().children(
                slots(plan.formation).iter().enumerate().map(|(i, slot)| {
                    let id = slot.id.clone();
                    choice(
                        Button::new(("tac-slot-choice", i))
                            .small()
                            .label(slot.label().to_owned())
                            .disabled(self.busy || view.selected_slot == slot.id)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(v) = this.squad_controls.tactical.as_mut() {
                                    v.selected_slot = id.clone();
                                }
                                cx.notify();
                            })),
                        view.selected_slot == slot.id,
                    )
                }),
            ))
            .child(div().text_sm().child(format!(
                "{} X{} Y{}",
                self.t("Position", "Tọa độ"),
                point.x,
                point.y
            )))
            .child(
                div().flex().gap_1().flex_wrap().children(
                    [(-1, 0, "←"), (1, 0, "→"), (0, -1, "↑"), (0, 1, "↓")]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (dx, dy, label))| {
                            Button::new(("pitch-nudge", i))
                                .small()
                                .label(label)
                                .disabled(
                                    self.busy
                                        || (dx < 0 && point.x == 1)
                                        || (dx > 0 && point.x == 19)
                                        || (dy < 0 && point.y == 1)
                                        || (dy > 0 && point.y == 19),
                                )
                                .on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.adjust_point(dx, dy, cx)
                                    }),
                                )
                        }),
                ),
            )
            .child(
                Button::new("pitch-reset")
                    .small()
                    .outline()
                    .label(self.t("Reset selected position", "Đặt lại vị trí đang chọn"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(v) = this.squad_controls.tactical.as_ref() {
                            let phase = v.attacking;
                            let id = v.selected_slot.clone();
                            this.change_tactical(|s| s.reset_position(phase, &id), cx);
                        }
                    })),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Width", "Chiều rộng")),
            )
            .child(
                div().flex().flex_wrap().gap_1().children(
                    [Width::Narrow, Width::Balanced, Width::Wide]
                        .into_iter()
                        .enumerate()
                        .map(|(i, width)| {
                            choice(
                                Button::new(("tac-width", i))
                                    .small()
                                    .label(width_label(width, self.vi()))
                                    .disabled(self.busy || plan.instructions.width == width)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.change_tactical(|s| s.instructions.width = width, cx)
                                    })),
                                plan.instructions.width == width,
                            )
                        }),
                ),
            );
        for (idx, label, current) in [
            (0, self.t("Tempo", "Nhịp độ"), plan.instructions.tempo),
            (1, self.t("Pressing", "Áp sát"), plan.instructions.pressing),
            (
                2,
                self.t("Defensive line", "Hàng phòng ngự"),
                plan.instructions.defensive_line,
            ),
        ] {
            panel = panel
                .child(div().font_weight(FontWeight::MEDIUM).child(label))
                .child(
                    div().flex().flex_wrap().gap_1().children(
                        [Level::Low, Level::Balanced, Level::High]
                            .into_iter()
                            .enumerate()
                            .map(|(i, level)| {
                                choice(
                                    Button::new(("tac-level", idx * 3 + i))
                                        .small()
                                        .label(level_label(level, self.vi()))
                                        .disabled(self.busy || current == level)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.change_tactical(
                                                |s| match idx {
                                                    0 => s.instructions.tempo = level,
                                                    1 => s.instructions.pressing = level,
                                                    _ => s.instructions.defensive_line = level,
                                                },
                                                cx,
                                            )
                                        })),
                                    current == level,
                                )
                            }),
                    ),
                );
        }
        panel
    }
    fn set_piece_panel(&self, view: &TacticalView, cx: &mut Context<Self>) -> impl IntoElement {
        let mut panel=div().flex().flex_col().gap_2()
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Three distinct outfield specialists, based only on complete observed role evidence. Preferences reset if the player leaves the XI.","Ba cầu thủ ngoài thủ môn khác nhau; chỉ dùng dữ liệu vai trò đầy đủ. Bỏ ưu tiên khi cầu thủ rời XI.")))
            .child(div().flex().flex_wrap().gap_2().children(routine_choices().enumerate().map(|(index,(id,label))|choice(
                Button::new(("sp-routine",index)).label(routine_label(id,label,self.vi())).disabled(self.busy||view.routine==id)
                    .on_click(cx.listener(move|this,_,_,cx|{if let Some(v)=this.squad_controls.tactical.as_mut(){v.routine=id.into();v.role_index=0;}this.calculate_tactical(cx);})),view.routine==id))));
        let Some(result) = view.pieces.as_ref() else {
            return panel.child(
                Button::new("sp-retry")
                    .label(self.t("Calculate specialists", "Tính cầu thủ chuyên trách"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| this.calculate_tactical(cx))),
            );
        };
        let Some(report) = result.report() else {
            return panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(self.t("Complete XI required.", "Cần đủ XI hợp lệ.")),
            );
        };
        panel =
            panel
                .child(div().text_sm().child(if report.complete {
                    self.t("All specialist roles assigned", "Đã phân công đủ vai trò")
                } else {
                    self.t(
                        "Missing specialist assignments",
                        "Còn vai trò chưa phân công",
                    )
                }))
                .child(div().flex().gap_2().flex_wrap().children(
                    report.roles.iter().enumerate().map(|(i, role)| {
                        let assigned = role
                            .assignment_id
                            .as_ref()
                            .and_then(|id| role.candidates.iter().find(|c| &c.player_id == id));
                        choice(
                            Button::new(("sp-role", i))
                                .label(format!(
                                    "{} · {}",
                                    specialist_label(role.role_id, self.vi()),
                                    assigned.map_or("—", |p| p.name.as_str())
                                ))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(v) = this.squad_controls.tactical.as_mut() {
                                        v.role_index = i;
                                    }
                                    cx.notify();
                                })),
                            view.role_index == i,
                        )
                    }),
                ));
        let role = &report.roles[view.role_index];
        let role_id = role.role_id;
        panel = panel.child(
            Button::new("sp-auto")
                .outline()
                .label(self.t("Automatic choice", "Tự động chọn"))
                .disabled(self.busy || !result.preferences().contains_key(role_id))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(v) = this.squad_controls.tactical.as_mut() {
                        v.preferences[v.active]
                            .entry(v.routine.clone())
                            .or_default()
                            .remove(role_id);
                    }
                    this.calculate_tactical(cx);
                })),
        );
        for candidate in &role.candidates {
            let player = candidate.player_id.clone();
            let assigned = role.assignment_id.as_ref() == Some(&player);
            let preferred = result.preferences().get(role_id) == Some(&player);
            let taken = result
                .preferences()
                .iter()
                .any(|(id, p)| id != role_id && p == &player);
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .py_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .font_weight(if assigned {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .child(format!(
                                        "{} · {}{}",
                                        candidate.name,
                                        candidate.score,
                                        if assigned {
                                            self.t(" · assigned", " · đã chọn")
                                        } else {
                                            ""
                                        }
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(
                                        candidate
                                            .evidence
                                            .iter()
                                            .map(|e| {
                                                format!(
                                                    "{} {} × {}",
                                                    self.field_label(
                                                        DraftEntity::Player,
                                                        &format!("attributes.{}", e.attribute())
                                                    ),
                                                    e.value(),
                                                    e.weight()
                                                )
                                            })
                                            .collect::<Vec<_>>()
                                            .join(" · "),
                                    ),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("sp-prefer-{player}")))
                            .small()
                            .outline()
                            .label(if preferred {
                                self.t("Preferred", "Ưu tiên")
                            } else {
                                self.t("Prefer", "Chọn ưu tiên")
                            })
                            .disabled(self.busy || taken || preferred)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(v) = this.squad_controls.tactical.as_mut() {
                                    v.preferences[v.active]
                                        .entry(v.routine.clone())
                                        .or_default()
                                        .insert(role_id.into(), player.clone());
                                }
                                this.calculate_tactical(cx);
                            })),
                    ),
            );
        }
        panel
    }
}
