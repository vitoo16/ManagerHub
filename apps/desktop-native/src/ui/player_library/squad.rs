//! Two independent what-if XI plans over the same imported export.
use super::{Action, AppView, PlayerLibraryView, property};
use crate::ui::scout::{choice, delta, formation_label};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};
use managerhub_domain::squad::{Formation, Plan, Solution, declared_positions, slots};
use managerhub_save_session::{
    MatchdayPlanKey, SquadPlanInput,
    player_library::{
        ImportedSquad, ImportedSquadStorage, ImportedSquadStorageAction as StorageAction,
    },
};
use std::collections::{BTreeMap, HashSet};

fn empty_plan(formation: Formation) -> Plan {
    Plan {
        formation,
        locked_slots: BTreeMap::new(),
        excluded_player_ids: Vec::new(),
    }
}

const PAGE: usize = 20;

pub(super) struct Controls {
    pub(super) visible: bool,
    pub(super) result: Option<ImportedSquad>,
    pub(super) confirm_forget: bool,
    storage: Option<ImportedSquadStorage>,
    plans: [Plan; 2],
    names: [BTreeMap<String, String>; 2],
    active: usize,
    slot: Option<String>,
    offset: usize,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            visible: false,
            result: None,
            confirm_forget: false,
            storage: None,
            plans: [
                empty_plan(Formation::FourThreeThree),
                empty_plan(Formation::FourThreeThree),
            ],
            names: Default::default(),
            active: 0,
            slot: None,
            offset: 0,
        }
    }
}

impl Controls {
    fn active_key(&self) -> MatchdayPlanKey {
        if self.active == 0 {
            MatchdayPlanKey::A
        } else {
            MatchdayPlanKey::B
        }
    }
    pub(super) fn accept_storage(&mut self, mut storage: ImportedSquadStorage) {
        if let (Some(names), Some(saved)) = (storage.restored_names.take(), storage.saved.as_ref())
        {
            self.plans = saved.plans.clone();
            self.active = usize::from(saved.active == MatchdayPlanKey::B);
            self.names = std::array::from_fn(|i| {
                self.plans[i]
                    .locked_slots
                    .values()
                    .chain(&self.plans[i].excluded_player_ids)
                    .filter_map(|id| names.get(id).map(|name| (id.clone(), name.clone())))
                    .collect()
            });
            self.slot = None;
            self.offset = 0;
            self.result = None;
        }
        self.storage = Some(storage);
        self.confirm_forget = false;
    }
    fn edit(&mut self, update: impl FnOnce(&mut Plan)) {
        update(&mut self.plans[self.active]);
        let plan = &self.plans[self.active];
        let used: HashSet<_> = plan
            .locked_slots
            .values()
            .chain(&plan.excluded_player_ids)
            .collect();
        self.names[self.active].retain(|id, _| used.contains(id));
        self.offset = self
            .offset
            .min(plan.excluded_player_ids.len().saturating_sub(1) / PAGE * PAGE);
        self.result = None;
        self.confirm_forget = false;
    }

    fn name(&self, id: &str) -> String {
        self.names[self.active]
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.to_owned())
    }

    fn pin(&mut self, slot: String, id: String, name: String) {
        self.names[self.active].insert(id.clone(), name);
        self.edit(|plan| {
            plan.excluded_player_ids.retain(|p| p != &id);
            plan.locked_slots.retain(|_, p| p != &id);
            plan.locked_slots.insert(slot, id);
        });
    }

    fn exclude(&mut self, id: String, name: String) {
        self.names[self.active].insert(id.clone(), name);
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

    fn roster_squad_storage_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = &self.player_library.squad;
        let mut panel = div().flex().flex_col().gap_2().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Saved plans", "Phương án đã lưu")))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t("Explicit local save · only formation and player IDs, bound to this exact export. Restore replaces the current two drafts. Maximum saved record: 12 KB.", "Lưu cục bộ rõ ràng · chỉ sơ đồ và ID cầu thủ, gắn với đúng file xuất này. Khôi phục thay thế hai bản nháp hiện tại. Bản lưu tối đa 12 KB.")))
            .child(Button::new("export-plan-refresh-storage").small().outline().label(self.t("Refresh saved status", "Làm mới trạng thái lưu")).disabled(self.busy).on_click(cx.listener(|this, _, _, cx| this.request_roster_squad_storage(StorageAction::Read, cx))));
        let Some(storage) = &state.storage else {
            return panel;
        };
        if !storage.can_persist || storage.storage_blocked {
            return panel.child(div().text_sm().child(if storage.storage_blocked {
                self.t(
                    "Saved record cannot be read or validated. It will not be overwritten.",
                    "Không thể đọc hoặc xác minh bản lưu. Không ghi đè.",
                )
            } else {
                self.t(
                    "This export exceeds the supported fingerprint limit. Plans remain temporary.",
                    "File xuất vượt giới hạn tạo dấu vân tay. Phương án chỉ dùng tạm thời.",
                )
            }));
        }
        let saved = storage.saved.as_ref();
        let changed = saved
            .is_none_or(|saved| saved.plans != state.plans || saved.active != state.active_key());
        let raw = saved.map(|s| s.raw.clone());
        let expected = raw.clone();
        panel = panel
            .child(property(
                self.t("Last saved", "Lưu lần cuối").into(),
                saved.map_or_else(|| self.t("None", "Chưa có").into(), |s| s.saved_at.clone()),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("export-plan-save")
                            .small()
                            .primary()
                            .label(if saved.is_some() {
                                self.t("Update saved plans", "Cập nhật phương án đã lưu")
                            } else {
                                self.t("Save both plans", "Lưu cả hai phương án")
                            })
                            .disabled(self.busy || !changed)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let state = &this.player_library.squad;
                                let input = Box::new(SquadPlanInput {
                                    plans: state.plans.clone(),
                                    active: state.active_key(),
                                    saved_at: chrono::Utc::now()
                                        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                                });
                                this.request_roster_squad_storage(
                                    StorageAction::Save {
                                        input,
                                        expected: expected.clone(),
                                    },
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("export-plan-restore")
                            .small()
                            .outline()
                            .label(self.t("Restore both plans", "Khôi phục cả hai phương án"))
                            .disabled(self.busy || raw.is_none() || !changed)
                            .on_click(cx.listener({
                                let raw = raw.clone();
                                move |this, _, _, cx| {
                                    if let Some(expected) = raw.clone() {
                                        this.request_roster_squad_storage(
                                            StorageAction::Restore { expected },
                                            cx,
                                        );
                                    }
                                }
                            })),
                    )
                    .child(
                        Button::new("export-plan-forget")
                            .small()
                            .outline()
                            .label(self.t("Forget saved", "Xóa bản đã lưu"))
                            .disabled(self.busy || raw.is_none() || state.confirm_forget)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player_library.squad.confirm_forget = true;
                                cx.notify();
                            })),
                    ),
            );
        if changed {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                    "Current drafts are not saved. Closing this roster discards unsaved changes.",
                    "Các bản nháp hiện tại chưa được lưu. Đóng roster sẽ bỏ thay đổi chưa lưu.",
                )),
            );
        }
        if state.confirm_forget {
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(self.t(
                        "Forget only the saved plans? Current drafts stay.",
                        "Chỉ xóa bản đã lưu? Các bản nháp hiện tại vẫn giữ.",
                    ))
                    .child(
                        Button::new("export-plan-confirm-forget")
                            .small()
                            .danger()
                            .label(self.t("Confirm forget", "Xác nhận xóa"))
                            .disabled(self.busy || raw.is_none())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(expected) = raw.clone() {
                                    this.request_roster_squad_storage(
                                        StorageAction::Forget { expected },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("export-plan-keep")
                            .small()
                            .label(self.t("Keep", "Giữ"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player_library.squad.confirm_forget = false;
                                cx.notify();
                            })),
                    ),
            );
        }
        panel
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
                plans: Box::new(self.player_library.squad.plans.clone()),
            },
            cx,
        );
    }

    pub(super) fn roster_squad_panel(
        &self,
        view: &PlayerLibraryView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let state = &self.player_library.squad;
        let plan = &state.plans[state.active];
        let detail = view.detail.as_ref();
        let selected = detail.map(|d| (d.row.id.clone(), d.row.name.clone()));
        let selected_slot = state
            .slot
            .as_ref()
            .and_then(|slot| slots(plan.formation).iter().find(|s| &s.id == slot));
        let eligible = detail.zip(selected_slot).is_some_and(|(d, s)| {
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
                "Two independent hypothetical XIs · entire observed export (not a verified club squad). No source edits. Select a player in Players, then return here to pin or exclude them.",
                "Hai XI giả định độc lập · toàn bộ file xuất quan sát (không phải đội CLB đã xác minh). Không sửa nguồn. Chọn cầu thủ ở tab Cầu thủ rồi quay lại đây để khóa hoặc loại."
            )))
            .child(div().flex().flex_wrap().items_center().gap_2()
                .children(["A", "B"].into_iter().enumerate().map(|(index, name)| {
                    choice(Button::new(("export-plan", index)).small().label(name), index == state.active)
                        .disabled(self.busy || index == state.active)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let state = &mut this.player_library.squad;
                            state.active = index;
                            state.slot = None;
                            state.offset = 0;
                            state.confirm_forget = false;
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
            .child(div().flex().flex_wrap().gap_2()
                .children(slots(plan.formation).iter().enumerate().map(|(index, slot)| {
                    let id = slot.id.clone();
                    choice(Button::new(("export-plan-slot", index)).small().label(format!("{}{}", slot.label(), if plan.locked_slots.contains_key(&id) { " •" } else { "" })), state.slot.as_deref() == Some(id.as_str()))
                        .disabled(self.busy)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.player_library.squad.slot = Some(id.clone());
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
            let text = if !eligible {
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
            Button::new("export-plan-solve")
                .small()
                .primary()
                .label(self.t("Optimize both XIs", "Tối ưu cả hai XI"))
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, _, cx| this.evaluate_roster_squad(cx))),
        );
        if let Some(result) = &state.result {
            panel = panel.child(self.roster_squad_result(result, cx));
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
                self.t("Observed export players", "Cầu thủ trong file xuất")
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
