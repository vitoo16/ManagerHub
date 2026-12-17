//! Bounded in-slot candidate discovery over the selected observed roster.
use super::{Action, AppView, slots};
use gpui_kit::{
    component::{ActiveTheme, Disableable, Sizable, button::Button, input::Input},
    *,
};
const CANDIDATE_PAGE: usize = 10;

impl AppView {
    pub(in crate::ui::player_library) fn request_roster_squad_candidates(
        &mut self,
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
        let state = &mut self.player_library.squad;
        if !state.show_candidates {
            return;
        }
        let Some(slot_id) = state.slot.clone() else {
            return;
        };
        let formation = state.scopes.drafts.plans[state.scopes.drafts.active].formation;
        let club = state.scopes.club.clone();
        state.clear_candidates();
        self.player_library_action(
            Action::SquadCandidates {
                id: page.summary.id.clone(),
                expected: snapshot.token.clone(),
                formation,
                club,
                slot_id,
                query: self
                    .player_library
                    .squad_search
                    .read(cx)
                    .value()
                    .to_string(),
            },
            cx,
        );
    }

    pub(super) fn roster_squad_candidates_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = &self.player_library.squad;
        let plan = &state.scopes.drafts.plans[state.scopes.drafts.active];
        let selected_slot = state
            .slot
            .as_ref()
            .and_then(|id| slots(plan.formation).iter().find(|s| &s.id == id));
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Slot candidates", "Ứng viên theo vị trí")),
                    )
                    .child(
                        Button::new("export-plan-candidate-toggle")
                            .small()
                            .outline()
                            .label(if state.show_candidates {
                                self.t("Hide", "Ẩn")
                            } else {
                                self.t("Find candidates", "Tìm ứng viên")
                            })
                            .disabled(self.busy || selected_slot.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player_library.squad.show_candidates =
                                    !this.player_library.squad.show_candidates;
                                this.player_library.squad.invalidate_review();
                                cx.notify();
                            })),
                    ),
            );
        if !state.show_candidates || selected_slot.is_none() {
            return panel;
        }
        panel = panel
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t("Declared position + at least 65% weighted attributes. Top 60 ranked matches. Search by name, club, position or ID; role fit is not CA/PA.", "Đúng vị trí khai báo + ít nhất 65% độ phủ chỉ số có trọng số. Tối đa 60 kết quả xếp hạng. Tìm theo tên, CLB, vị trí hoặc ID; độ hợp vai trò không phải CA/PA.")))
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().min_w_0().child(Input::new(&self.player_library.squad_search)))
                .child(Button::new("export-plan-candidate-search").small().outline().label(self.t("Search", "Tìm"))
                    .disabled(self.busy || selected_slot.is_none()).on_click(cx.listener(|this, _, _, cx| this.request_roster_squad_candidates(cx)))));
        let Some(slot) = selected_slot else {
            return panel.child(
                div()
                    .text_sm()
                    .child(self.t("Select a slot above first.", "Chọn vị trí phía trên trước.")),
            );
        };
        let Some(result) = state.candidates.as_ref().filter(|r| {
            r.club == state.scopes.club && r.formation == plan.formation && r.slot_id == slot.id
        }) else {
            return panel;
        };
        panel = panel.child(div().text_sm().child(format!(
            "{} · {} · {} / {} {}",
            slot.label(),
            if result.query.trim().is_empty() {
                self.t("All", "Tất cả")
            } else {
                &result.query
            },
            result.total,
            result.declared,
            self.t("scored / declared matches", "có điểm / đúng vị trí")
        )));
        if result.records.is_empty() {
            return panel.child(div().text_sm().child(self.t("No scored candidates. Try a different search or inspect sparse player data in Players.", "Không có ứng viên đủ chỉ số. Thử từ khóa khác hoặc xem dữ liệu thiếu ở tab Cầu thủ.")));
        }
        for (index, row) in result
            .records
            .iter()
            .enumerate()
            .skip(state.candidate_offset)
            .take(CANDIDATE_PAGE)
        {
            let candidate = &row.candidate;
            let id = candidate.player_id.clone();
            let name = candidate.name.clone();
            let slot_id = slot.id.clone();
            let current = plan.locked_slots.get(&slot.id) == Some(&id);
            let status = if current {
                self.t("Pinned here", "Đang khóa ở đây")
            } else if plan.excluded_player_ids.contains(&id) {
                self.t(
                    "Excluded · pin includes again",
                    "Đã loại · khóa sẽ cho phép lại",
                )
            } else if plan.locked_slots.values().any(|p| p == &id) {
                self.t(
                    "Pinned elsewhere · pin moves",
                    "Đã khóa vị trí khác · sẽ chuyển",
                )
            } else {
                ""
            };
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .py_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().font_weight(FontWeight::MEDIUM).child(name.clone()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{} · {} · {}/100 · {:.0}% · {}",
                                        row.position.as_deref().unwrap_or("—"),
                                        row.club.as_deref().unwrap_or("—"),
                                        candidate.score,
                                        candidate.coverage * 100.,
                                        status
                                    )),
                            ),
                    )
                    .child(
                        Button::new(("export-plan-candidate-pin", index))
                            .small()
                            .outline()
                            .label(self.t("Pin", "Khóa"))
                            .disabled(self.busy || current)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.player_library.squad.pin(
                                    slot_id.clone(),
                                    id.clone(),
                                    name.clone(),
                                );
                                cx.notify();
                            })),
                    ),
            );
        }
        if result.records.len() > CANDIDATE_PAGE {
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("export-plan-candidate-prev")
                            .small()
                            .outline()
                            .label(self.t("Previous", "Trước"))
                            .disabled(self.busy || state.candidate_offset == 0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player_library.squad.candidate_offset = this
                                    .player_library
                                    .squad
                                    .candidate_offset
                                    .saturating_sub(CANDIDATE_PAGE);
                                cx.notify();
                            })),
                    )
                    .child(div().text_sm().child(format!(
                        "{}–{} / {}",
                        state.candidate_offset + 1,
                        (state.candidate_offset + CANDIDATE_PAGE).min(result.records.len()),
                        result.records.len()
                    )))
                    .child(
                        Button::new("export-plan-candidate-next")
                            .small()
                            .outline()
                            .label(self.t("Next", "Sau"))
                            .disabled(
                                self.busy
                                    || state.candidate_offset + CANDIDATE_PAGE
                                        >= result.records.len(),
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player_library.squad.candidate_offset += CANDIDATE_PAGE;
                                cx.notify();
                            })),
                    ),
            );
        }
        panel
    }
}
