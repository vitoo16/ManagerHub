//! Two independent what-if XI plans over the same imported export.
use super::{Action, AppView, PlayerLibraryView, property};
use crate::ui::scout::{choice, delta, formation_label};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};
use managerhub_domain::squad::{
    Formation, Plan, Solution, declared_positions, rotation_selected_exclusions, slots,
};
use managerhub_save_session::{
    MatchdayPlanKey,
    player_library::{
        ImportedReserveTrial, ImportedReserves, ImportedSquad, ImportedSquadCandidates,
        ImportedSquadStorage, ImportedSquadStorageAction as StorageAction,
    },
};
use std::collections::HashSet;

use crate::{
    imported_squad_drafts::ScopeDrafts,
    squad_rotation::{RotationControls, RotationEdit},
    ui::squad::rotation::RotationActions,
};
const PAGE: usize = 20;
mod candidates;
mod files;
use files::FileOperation;

#[derive(Default)]
pub(super) struct Controls {
    pub(super) visible: bool,
    pub(super) result: Option<ImportedSquad>,
    reserves: Option<ImportedReserves>,
    reserve_trial: Option<ImportedReserveTrial>,
    pub(super) confirm_forget: bool,
    storage: Option<ImportedSquadStorage>,
    candidates: Option<ImportedSquadCandidates>,
    candidate_offset: usize,
    show_candidates: bool,
    scopes: ScopeDrafts,
    slot: Option<String>,
    offset: usize,
    rotation: RotationControls,
}

impl Controls {
    fn select_scope(&mut self, club: Option<String>) {
        if !self.scopes.select_scope(club) {
            return;
        }
        self.slot = None;
        self.offset = 0;
        self.show_candidates = false;
        self.clear_candidates();
        self.result = None;
        self.reserves = None;
        self.reserve_trial = None;
        self.invalidate_review();
    }
    pub(super) fn accept_reserves(&mut self, result: ImportedReserves) {
        if result.club == self.scopes.club
            && result.active == self.active_key()
            && result.formation == self.scopes.drafts.plans[self.scopes.drafts.active].formation
        {
            self.reserves = Some(result);
            self.reserve_trial = None;
        }
    }
    pub(super) fn accept_reserve_trial(&mut self, result: ImportedReserveTrial) {
        if self.reserves.is_some()
            && result.club == self.scopes.club
            && result.active == self.active_key()
            && result.formation == self.scopes.drafts.plans[self.scopes.drafts.active].formation
        {
            self.reserve_trial = Some(result);
        }
    }
    pub(super) fn accept_result(&mut self, result: ImportedSquad) {
        if self.scopes.club == result.club {
            self.result = Some(result);
            self.rotation = Default::default();
        }
    }
    pub(super) fn invalidate_review(&mut self) {
        self.confirm_forget = false;
        if let Some(storage) = self.storage.as_mut() {
            storage.preview = None;
        }
    }
    fn clear_candidates(&mut self) {
        self.candidates = None;
        self.candidate_offset = 0;
    }
    pub(super) fn accept_candidates(&mut self, result: ImportedSquadCandidates) {
        if self.scopes.club == result.club
            && self.scopes.drafts.plans[self.scopes.drafts.active].formation == result.formation
            && self.slot.as_deref() == Some(&result.slot_id)
        {
            self.candidates = Some(result);
            self.candidate_offset = 0;
        }
    }

    fn active_key(&self) -> MatchdayPlanKey {
        if self.scopes.drafts.active == 0 {
            MatchdayPlanKey::A
        } else {
            MatchdayPlanKey::B
        }
    }
    pub(super) fn accept_storage(&mut self, mut storage: ImportedSquadStorage) {
        if self.scopes.club.is_none()
            && let (Some(names), Some(saved)) =
                (storage.restored_names.take(), storage.saved.as_ref())
        {
            self.scopes.drafts.plans = saved.plans.clone();
            self.scopes.drafts.active = usize::from(saved.active == MatchdayPlanKey::B);
            self.scopes.drafts.names = std::array::from_fn(|i| {
                self.scopes.drafts.plans[i]
                    .locked_slots
                    .values()
                    .chain(&self.scopes.drafts.plans[i].excluded_player_ids)
                    .filter_map(|id| names.get(id).map(|name| (id.clone(), name.clone())))
                    .collect()
            });
            self.slot = None;
            self.clear_candidates();
            self.show_candidates = false;
            self.offset = 0;
            self.result = None;
            self.reserves = None;
            self.reserve_trial = None;
        }
        self.storage = Some(storage);
        self.confirm_forget = false;
    }
    fn edit(&mut self, update: impl FnOnce(&mut Plan)) {
        update(&mut self.scopes.drafts.plans[self.scopes.drafts.active]);
        let plan = &self.scopes.drafts.plans[self.scopes.drafts.active];
        let used: HashSet<_> = plan
            .locked_slots
            .values()
            .chain(&plan.excluded_player_ids)
            .collect();
        self.scopes.drafts.names[self.scopes.drafts.active].retain(|id, _| used.contains(id));
        self.offset = self
            .offset
            .min(plan.excluded_player_ids.len().saturating_sub(1) / PAGE * PAGE);
        self.result = None;
        self.reserves = None;
        self.reserve_trial = None;
        self.invalidate_review();
    }

    fn name(&self, id: &str) -> String {
        self.scopes.drafts.names[self.scopes.drafts.active]
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.to_owned())
    }

    fn pin(&mut self, slot: String, id: String, name: String) {
        self.scopes.drafts.names[self.scopes.drafts.active].insert(id.clone(), name);
        self.edit(|plan| {
            plan.excluded_player_ids.retain(|p| p != &id);
            plan.locked_slots.retain(|_, p| p != &id);
            plan.locked_slots.insert(slot, id);
        });
    }

    fn exclude(&mut self, id: String, name: String) {
        self.scopes.drafts.names[self.scopes.drafts.active].insert(id.clone(), name);
        self.edit(|plan| {
            plan.locked_slots.retain(|_, p| p != &id);
            if !plan.excluded_player_ids.contains(&id) {
                plan.excluded_player_ids.push(id);
            }
        });
    }
}

impl AppView {
    pub(super) fn request_roster_squad_storage(
        &mut self,
        action: StorageAction,
        cx: &mut Context<Self>,
    ) {
        if self.player_library.squad.scopes.club.is_some() && !matches!(action, StorageAction::Read)
        {
            return;
        }
        let Some((page, snapshot)) = self
            .player_library
            .view
            .as_ref()
            .and_then(|v| v.page.as_ref().zip(v.snapshot.as_ref()))
        else {
            return;
        };
        self.player_library_action(
            Action::SquadStorage {
                id: page.summary.id.clone(),
                expected: snapshot.token.clone(),
                action,
            },
            cx,
        );
    }

    fn evaluate_roster_squad(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.player_library.view.as_ref() else {
            return;
        };
        let (Some(page), Some(snapshot)) = (&view.page, &view.snapshot) else {
            return;
        };
        self.player_library_action(
            Action::Squad {
                id: page.summary.id.clone(),
                expected: snapshot.token.clone(),
                plans: Box::new(self.player_library.squad.scopes.drafts.plans.clone()),
                club: self.player_library.squad.scopes.club.clone(),
            },
            cx,
        );
    }

    fn request_roster_reserves(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some((page, snapshot)) = self
            .player_library
            .view
            .as_ref()
            .and_then(|v| v.page.as_ref().zip(v.snapshot.as_ref()))
        else {
            return;
        };
        let state = &self.player_library.squad;
        let action = Action::Reserves {
            id: page.summary.id.clone(),
            expected: snapshot.token.clone(),
            club: state.scopes.club.clone(),
            active: state.active_key(),
            plan: Box::new(state.scopes.drafts.plans[state.scopes.drafts.active].clone()),
        };
        self.player_library.squad.reserves = None;
        self.player_library.squad.reserve_trial = None;
        self.player_library.squad.invalidate_review();
        self.player_library_action(action, cx);
    }

    fn try_imported_reserve(
        &mut self,
        slot_id: String,
        reserve_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        let Some((page, snapshot)) = self
            .player_library
            .view
            .as_ref()
            .and_then(|v| v.page.as_ref().zip(v.snapshot.as_ref()))
        else {
            return;
        };
        let state = &self.player_library.squad;
        if !state
            .reserves
            .as_ref()
            .and_then(|r| r.depth.as_ref())
            .is_some_and(|depth| {
                depth.rows.iter().any(|row| {
                    row.starter.slot.id == slot_id
                        && row.candidates.iter().any(|p| p.player_id == reserve_id)
                })
            })
        {
            return;
        }
        let action = Action::ReserveTrial {
            id: page.summary.id.clone(),
            expected: snapshot.token.clone(),
            club: state.scopes.club.clone(),
            active: state.active_key(),
            plan: Box::new(state.scopes.drafts.plans[state.scopes.drafts.active].clone()),
            slot_id,
            reserve_id,
        };
        self.player_library.squad.reserve_trial = None;
        self.player_library_action(action, cx);
    }
    fn close_imported_trial(&mut self, cx: &mut Context<Self>) {
        self.player_library.squad.reserve_trial = None;
        cx.notify();
    }

    fn edit_imported_rotation(&mut self, edit: RotationEdit, cx: &mut Context<Self>) {
        if !self.busy && self.player_library.squad.result.is_some() {
            self.player_library.squad.rotation.edit(edit);
            cx.notify();
        }
    }
    fn rotate_imported_squad(&mut self, selected: Vec<String>, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let state = &mut self.player_library.squad;
        let Some(result) = state.result.as_ref() else {
            return;
        };
        if result.club != state.scopes.club {
            return;
        }
        let Ok(added) = rotation_selected_exclusions(
            &result.solutions[0],
            &state.scopes.drafts.plans[1],
            &selected,
        ) else {
            return;
        };
        if added.is_empty() {
            return;
        }
        let records: Vec<_> = added
            .iter()
            .map(|a| (a.player_id.clone(), a.name.clone()))
            .collect();
        state.scopes.drafts.active = 1;
        state.scopes.drafts.names[1].extend(records.iter().cloned());
        state.edit(|plan| {
            plan.excluded_player_ids
                .extend(records.into_iter().map(|(id, _)| id))
        });
        state.slot = None;
        state.offset = 0;
        state.show_candidates = false;
        state.clear_candidates();
        self.evaluate_roster_squad(cx);
    }

    pub(super) fn roster_squad_panel(
        &self,
        view: &PlayerLibraryView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let state = &self.player_library.squad;
        let plan_label = if state.active_key() == MatchdayPlanKey::A {
            "A"
        } else {
            "B"
        };
        // Show the optional report as a focused subview rather than appending
        // eleven more slot rows beneath both XIs and all the control panels.
        if let Some(reserves) = &state.reserves {
            let scope = reserves
                .club
                .as_deref()
                .unwrap_or(self.t("Whole export", "Toàn bộ file xuất"));
            return div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("export-plan-back-reserves")
                                .small()
                                .outline()
                                .label(self.t("Back to squad plans", "Về phương án đội hình"))
                                .disabled(self.busy)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.player_library.squad.reserves = None;
                                    this.player_library.squad.reserve_trial = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{scope} · {} {plan_label} · {}",
                                    self.t("Plan", "Phương án"),
                                    formation_label(reserves.formation)
                                )),
                        ),
                )
                .child(if let Some(trial) = &state.reserve_trial {
                    self.reserve_trial_panel(
                        trial.report.as_deref(),
                        Self::close_imported_trial,
                        cx,
                    )
                } else {
                    self.reserve_depth_panel(
                        reserves.depth.as_ref(),
                        Self::try_imported_reserve,
                        cx,
                    )
                });
        }
        let plan = &state.scopes.drafts.plans[state.scopes.drafts.active];
        let detail = view.detail.as_ref();
        let selected_club = detail.and_then(|d| d.row.club.clone());
        let in_scope = detail.is_some_and(|d| {
            state
                .scopes
                .club
                .as_ref()
                .is_none_or(|club| d.row.club.as_ref() == Some(club))
        });
        let selected = detail
            .filter(|_| in_scope)
            .map(|d| (d.row.id.clone(), d.row.name.clone()));
        let club_changes = selected_club.as_ref().is_some_and(|new| {
            state
                .scopes
                .club
                .as_ref()
                .or(state.scopes.parked_club.as_ref().map(|(old, _)| old))
                .is_some_and(|old| old != new)
        });

        let selected_slot = state
            .slot
            .as_ref()
            .and_then(|slot| slots(plan.formation).iter().find(|s| &s.id == slot));
        let eligible = in_scope
            && detail.zip(selected_slot).is_some_and(|(d, s)| {
                declared_positions(d.row.position.as_deref().unwrap_or_default())
                    .contains(s.position.as_str())
            });
        let can_pin = eligible
            && state
                .slot
                .as_ref()
                .zip(selected.as_ref())
                .is_some_and(|(slot, (id, _))| plan.locked_slots.get(slot) != Some(id));
        let can_exclude = selected
            .as_ref()
            .is_some_and(|(id, _)| !plan.excluded_player_ids.contains(id));
        let mut panel = div().flex().flex_col().gap_3()
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Two independent hypothetical XIs · observed player exports only. No source edits. Find candidates here, or inspect a player in Players to pin or exclude them.",
                "Hai XI giả định độc lập · chỉ dữ liệu cầu thủ quan sát từ file xuất. Không sửa nguồn. Tìm ứng viên tại đây hoặc chọn cầu thủ ở tab Cầu thủ để khóa hoặc loại."
            )))
            .child(div().flex().flex_col().gap_1().p_2().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
                .child(property(self.t("Evaluation scope", "Phạm vi đội hình").into(), state.scopes.club.as_ref().map_or_else(|| self.t("Entire export", "Toàn bộ file xuất").into(), |club| format!("{}: {club}", self.t("Observed club", "CLB quan sát"))), cx))
                .child(div().flex().flex_wrap().gap_2()
                    .child(Button::new("export-plan-entire-scope").small().outline().label(self.t("Entire export", "Toàn bộ file xuất")).disabled(self.busy || state.scopes.club.is_none())
                        .on_click(cx.listener(|this, _, _, cx| { this.player_library.squad.select_scope(None); cx.notify(); })))
                    .child(Button::new("export-plan-observed-club-scope").small().outline()
                        .label(if club_changes { self.t("Start new club drafts", "Tạo bản nháp CLB mới") } else { self.t("Use selected player's club", "Dùng CLB của cầu thủ đã chọn") })
                        .disabled(self.busy || selected_club.is_none() || selected_club == state.scopes.club)
                        .on_click(cx.listener({ let club = selected_club.clone(); move |this, _, _, cx| { if club.is_some() { this.player_library.squad.select_scope(club.clone()); cx.notify(); } } })))
                    .when_some(state.scopes.parked_club.as_ref().map(|(club, _)| club.clone()).filter(|_| state.scopes.club.is_none()), |row, club| row.child(
                        Button::new("export-plan-last-club").small().outline().label(format!("{}: {club}", self.t("Resume club", "Quay lại CLB"))).disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| { this.player_library.squad.select_scope(Some(club.clone())); cx.notify(); })))))
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                    "Groups match the exact observed Club field, not verified membership. Whole-export drafts are preserved; changing to a different club replaces the previous temporary club draft pair.",
                    "Nhóm CLB khớp chính xác trường Club quan sát, không xác minh thành viên. Giữ nguyên bản nháp toàn bộ file; đổi sang CLB khác sẽ thay cặp bản nháp CLB tạm thời trước đó."))))
            .child(div().flex().flex_wrap().items_center().gap_2()
                .children(["A", "B"].into_iter().enumerate().map(|(index, name)| {
                    choice(Button::new(("export-plan", index)).small().label(name), index == state.scopes.drafts.active)
                        .disabled(self.busy || index == state.scopes.drafts.active)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let state = &mut this.player_library.squad;
                            state.scopes.drafts.active = index;
                            state.reserves = None;
                            state.reserve_trial = None;
                            state.slot = None;
                            state.clear_candidates();
                            state.show_candidates = false;
                            state.offset = 0;
                            state.invalidate_review();
                            cx.notify();
                        }))
                }))
                .children([Formation::FourThreeThree, Formation::FourTwoThreeOne].into_iter().enumerate().map(|(index, formation)| {
                    choice(Button::new(("export-plan-formation", index)).small().label(formation_label(formation)), formation == plan.formation)
                        .disabled(self.busy || formation == plan.formation)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let state = &mut this.player_library.squad;
                            state.edit(|plan| { plan.formation = formation; plan.locked_slots.clear(); });
                            state.slot = None;
                            state.clear_candidates();
                            state.show_candidates = false;
                            cx.notify();
                        }))
                }))
                .child(Button::new("export-plan-reset").small().outline().label(self.t("Clear active constraints", "Xóa ràng buộc phương án này"))
                    .disabled(self.busy || (plan.locked_slots.is_empty() && plan.excluded_player_ids.is_empty()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.player_library.squad.edit(|plan| { plan.locked_slots.clear(); plan.excluded_player_ids.clear(); });
                        cx.notify();
                    }))))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t("Changing formation clears pins in this plan only; exclusions remain. Pinning a player moves their existing pin and removes their exclusion; excluding removes their pin.", "Đổi sơ đồ chỉ xóa khóa của phương án này; giữ danh sách loại. Khóa cầu thủ sẽ chuyển khóa cũ và bỏ loại; loại cầu thủ sẽ bỏ khóa.")))
            .child(property(self.t("Selected player", "Cầu thủ đã chọn").into(), detail.map_or_else(|| "—".into(), |d| format!("{} · {} · {}", d.row.name, d.row.position.as_deref().unwrap_or("—"), d.row.club.as_deref().unwrap_or("—"))), cx))
            .when(detail.is_some() && !in_scope && selected_slot.is_none(), |panel| panel.child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Selected player is outside this observed club group.",
                "Cầu thủ đã chọn không thuộc nhóm CLB quan sát này."
            ))))
            .child(div().flex().flex_wrap().gap_2()
                .children(slots(plan.formation).iter().enumerate().map(|(index, slot)| {
                    let id = slot.id.clone();
                    choice(Button::new(("export-plan-slot", index)).small().label(format!("{}{}", slot.label(), if plan.locked_slots.contains_key(&id) { " •" } else { "" })), state.slot.as_deref() == Some(id.as_str()))
                        .disabled(self.busy)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let state = &mut this.player_library.squad;
                            state.slot = Some(id.clone());
                            state.clear_candidates();
                            state.invalidate_review();
                            cx.notify();
                        }))
                })))
            .child(div().flex().flex_wrap().gap_2()
                .child(Button::new("export-plan-pin").small().primary().label(self.t("Pin selected player to slot", "Khóa cầu thủ vào vị trí"))
                    .disabled(self.busy || !can_pin)
                    .on_click(cx.listener({
                        let selected = selected.clone();
                        move |this, _, _, cx| {
                            if let (Some(slot), Some((id, name))) = (this.player_library.squad.slot.clone(), selected.clone()) {
                                this.player_library.squad.pin(slot, id, name);
                                cx.notify();
                            }
                        }
                    })))
                .child(Button::new("export-plan-exclude").small().outline().label(self.t("Exclude selected player", "Loại cầu thủ đã chọn"))
                    .disabled(self.busy || !can_exclude)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some((id, name)) = selected.clone() {
                            this.player_library.squad.exclude(id, name);
                            cx.notify();
                        }
                    }))));
        if let Some((d, slot)) = detail.zip(selected_slot) {
            let text = if !in_scope {
                self.t(
                    "Selected player is outside this observed club group.",
                    "Cầu thủ đã chọn nằm ngoài nhóm CLB quan sát.",
                )
                .to_owned()
            } else if !eligible {
                self.t(
                    "Not eligible: this slot is not among the player's declared positions.",
                    "Không hợp lệ: vị trí này không có trong khai báo của cầu thủ.",
                )
                .to_owned()
            } else {
                d.roles.iter().find(|r| r.id == slot.role_id).map_or_else(
                    || self.t("No role evidence", "Chưa có dữ liệu vai trò").into(),
                    |r| {
                        format!(
                            "{} · {} · {} · {:.0}%",
                            slot.label(),
                            r.title,
                            r.score.map_or_else(
                                || self.t("Insufficient attributes", "Thiếu chỉ số").into(),
                                |score| format!("{score}/100")
                            ),
                            r.coverage * 100.0
                        )
                    },
                )
            };
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(text),
            );
        }
        panel = panel.child(self.roster_squad_candidates_panel(cx));
        panel = panel.child(div().font_weight(FontWeight::MEDIUM).child(format!(
            "{} ({})",
            self.t("Pins", "Khóa vị trí"),
            plan.locked_slots.len()
        )));
        for (index, slot) in slots(plan.formation).iter().enumerate() {
            if let Some(id) = plan.locked_slots.get(&slot.id) {
                let slot_id = slot.id.clone();
                panel = panel.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().child(format!(
                            "{} · {}",
                            slot.label(),
                            state.name(id)
                        )))
                        .child(
                            Button::new(("export-plan-unpin", index))
                                .small()
                                .outline()
                                .label(self.t("Unpin", "Bỏ khóa"))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.player_library.squad.edit(|plan| {
                                        plan.locked_slots.remove(&slot_id);
                                    });
                                    cx.notify();
                                })),
                        ),
                );
            }
        }
        let count = plan.excluded_player_ids.len();
        panel = panel.child(div().font_weight(FontWeight::MEDIUM).child(format!(
            "{} ({count})",
            self.t("Exclusions", "Danh sách loại")
        )));
        for (i, id) in plan
            .excluded_player_ids
            .iter()
            .enumerate()
            .skip(state.offset)
            .take(PAGE)
        {
            let player = id.clone();
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(state.name(id)))
                    .child(
                        Button::new(("export-plan-include", i))
                            .small()
                            .outline()
                            .label(self.t("Include again", "Cho phép lại"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.player_library
                                    .squad
                                    .edit(|plan| plan.excluded_player_ids.retain(|p| p != &player));
                                cx.notify();
                            })),
                    ),
            );
        }
        if count > PAGE {
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("export-plan-exclusions-prev")
                            .small()
                            .outline()
                            .label(self.t("Previous", "Trước"))
                            .disabled(self.busy || state.offset == 0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player_library.squad.offset =
                                    this.player_library.squad.offset.saturating_sub(PAGE);
                                cx.notify();
                            })),
                    )
                    .child(div().child(format!(
                        "{}–{} / {}",
                        state.offset + 1,
                        (state.offset + PAGE).min(count),
                        count
                    )))
                    .child(
                        Button::new("export-plan-exclusions-next")
                            .small()
                            .outline()
                            .label(self.t("Next", "Sau"))
                            .disabled(self.busy || state.offset + PAGE >= count)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player_library.squad.offset += PAGE;
                                cx.notify();
                            })),
                    ),
            );
        }
        panel = panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("export-plan-solve")
                        .small()
                        .primary()
                        .label(self.t("Optimize both XIs", "Tối ưu cả hai XI"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| this.evaluate_roster_squad(cx))),
                )
                .child(
                    Button::new("export-plan-reserves")
                        .small()
                        .outline()
                        .label(format!(
                            "{} · {plan_label}",
                            self.t("Reserve depth", "Chiều sâu dự bị")
                        ))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| this.request_roster_reserves(cx))),
                )
                .child(
                    Button::new("export-plan-csv")
                        .small()
                        .outline()
                        .label(self.t("Export A/B CSV", "Xuất CSV A/B"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.squad_file(
                                FileOperation::Csv(
                                    Box::new(this.player_library.squad.scopes.drafts.plans.clone()),
                                    this.player_library.squad.scopes.club.clone(),
                                ),
                                w,
                                cx,
                            )
                        })),
                ),
        );
        if let Some(result) = &state.result {
            panel = panel
                .child(self.roster_squad_result(result, cx))
                .child(self.rotation_panel(
                    &result.solutions,
                    &state.scopes.drafts.plans[1],
                    &state.rotation,
                    RotationActions {
                        edit: Self::edit_imported_rotation,
                        apply: Self::rotate_imported_squad,
                    },
                    cx,
                ));
        } else {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Optimize to see current results. Edits invalidate both previous results.",
                        "Tối ưu để xem kết quả hiện tại. Chỉnh sửa sẽ xóa kết quả cũ.",
                    )),
            );
        }
        panel.child(self.roster_squad_storage_panel(cx))
    }

    fn roster_squad_result(
        &self,
        result: &ImportedSquad,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let [a, b] = &result.solutions;
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .child(property(
                self.t("Players in selected scope", "Cầu thủ trong phạm vi")
                    .into(),
                result.player_count.to_string(),
                cx,
            ))
            .child(self.solution_summary(
                &format!("A · {}", formation_label(a.formation)),
                Some(a),
                cx,
            ))
            .child(self.solution_summary(
                &format!("B · {}", formation_label(b.formation)),
                Some(b),
                cx,
            ))
            .child(property(
                self.t("Role-fit change B − A", "Chênh lệch độ hợp B − A")
                    .into(),
                delta(result.comparison.role_fit_delta),
                cx,
            ))
            .child(property(
                self.t("Changed slots", "Vị trí thay đổi").into(),
                result
                    .comparison
                    .changed_slots
                    .map_or_else(|| "—".into(), |v| v.to_string()),
                cx,
            ));
        panel = panel.child(property(
            self.t("New players in B", "Cầu thủ mới trong B").into(),
            result
                .comparison
                .changed_players
                .map_or_else(|| "—".into(), |v| v.to_string()),
            cx,
        ));
        if !a.complete || !b.complete {
            panel = panel.child(div().text_sm().child(self.t("At least one XI is incomplete. Check pins, exclusions and slot coverage. No partial lineup or comparative score is fabricated.", "Ít nhất một XI chưa đủ. Kiểm tra khóa, danh sách loại và độ phủ vị trí. Không tạo đội hình thiếu hay điểm so sánh giả.")));
        } else if a.formation != b.formation {
            panel = panel.child(div().text_sm().child(self.t(
                "Different role demands: compare selections separately, not average scores.",
                "Yêu cầu vai trò khác nhau: so sánh lựa chọn riêng, không so điểm trung bình.",
            )));
        }
        if a.formation == b.formation {
            panel = panel.child(self.roster_lineup_comparison(a, b, a.formation, "A", "B", cx));
        } else {
            panel = panel
                .child(self.roster_squad_single("A", a, cx))
                .child(self.roster_squad_single("B", b, cx));
        }
        panel.child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t("FM2013 reference heuristic: declared positions, at least 65% weighted attribute coverage. Unknown values are not imputed. Not CA/PA, transfer value, fitness or predicted match performance.", "Chỉ số tham chiếu FM2013: vị trí khai báo, độ phủ thuộc tính có trọng số ít nhất 65%. Không suy diễn dữ liệu thiếu. Không phải CA/PA, giá chuyển nhượng, thể lực hay dự báo trận đấu.")))
    }

    fn roster_squad_single(&self, label: &str, solution: &Solution, cx: &App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(format!("{label} · {}", formation_label(solution.formation))),
            )
            .children(solution.diagnostics.iter().map(|d| {
                let value = solution
                    .lineup
                    .iter()
                    .find(|row| row.slot.id == d.slot().id)
                    .map_or_else(
                        || {
                            format!(
                                "{} / {} {}",
                                d.scored_candidates(),
                                d.eligible_candidates(),
                                self.t("scored", "có điểm")
                            )
                        },
                        |row| {
                            format!(
                                "{} · {}/100 · {:.0}%",
                                row.name,
                                row.role_score,
                                row.coverage * 100.0
                            )
                        },
                    );
                property(d.slot().label().into(), value, cx)
            }))
    }
}
