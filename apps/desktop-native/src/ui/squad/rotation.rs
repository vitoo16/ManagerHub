//! Bounded manual rest controls shared by decoded and imported A/B plans.
use super::{AppView, choice, property};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};
use managerhub_domain::squad::{
    Plan, RotationBlocked, Solution, rotation_exclusions, rotation_selected_exclusions,
    rotation_usage,
};

use crate::squad_rotation::{RotationControls, RotationEdit};

#[derive(Clone, Copy)]
pub(in crate::ui) struct RotationActions {
    pub edit: fn(&mut AppView, RotationEdit, &mut Context<AppView>),
    pub apply: fn(&mut AppView, Vec<String>, &mut Context<AppView>),
}

impl AppView {
    fn rotation_hint(
        &self,
        result: Result<Vec<&managerhub_domain::squad::Assignment>, RotationBlocked>,
    ) -> (bool, String) {
        match result {
            Ok(added) if added.is_empty() => (false, self.t("Selected players are already excluded in B.", "Các cầu thủ đã chọn đã được loại khỏi B.").into()),
            Ok(added) => (true, format!("{}: {} · {}", self.t("Additional B exclusions", "Loại thêm ở B"), added.len(), self.t(
                "B's formation and pins stay unchanged. A complete alternative is not guaranteed.",
                "Giữ sơ đồ và khóa của B. Không bảo đảm đủ XI thay thế."
            ))),
            Err(RotationBlocked::IncompleteSource) => (false, self.t("Optimize a complete, unique XI A first.", "Cần tối ưu XI A đủ 11 cầu thủ khác nhau trước.").into()),
            Err(RotationBlocked::InvalidSelection) => (false,self.t("Choose starters from the current XI A.", "Chọn cầu thủ từ XI A hiện tại.").into()),
            Err(RotationBlocked::ConflictingPins) => (false, self.t("B pins a selected starter. Unpin manually or leave them unselected.", "B đang khóa cầu thủ đã chọn. Hãy mở khóa thủ công hoặc không chọn cầu thủ đó.").into()),
            Err(RotationBlocked::ExclusionLimit) => (false, self.t("B would exceed the supported exclusion limit.", "B sẽ vượt giới hạn loại trừ cho phép.").into()),
        }
    }

    pub(in crate::ui) fn rotation_panel(
        &self,
        solutions: &[Solution; 2],
        target: &Plan,
        controls: &RotationControls,
        actions: RotationActions,
        cx: &mut Context<Self>,
    ) -> Div {
        let [a, b] = solutions;
        let full = rotation_exclusions(a, target);
        let source_ready = !matches!(full, Err(RotationBlocked::IncompleteSource));
        let (all_enabled, all_hint) = self.rotation_hint(full);
        let all_ids: Vec<_> = a.lineup.iter().map(|row| row.player_id.clone()).collect();
        let mut panel = div().flex().flex_col().gap_2().p_3()
            .border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Two-plan rotation", "Xoay tua hai phương án")))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Treat A/B as two hypothetical starts. These are not actual minutes, fixtures, fatigue or availability.",
                "Xem A/B như hai lượt đá chính giả định; không phải phút thi đấu, lịch đấu, thể lực hay tình trạng sẵn sàng thực tế."
            )));
        if let Some(usage) = rotation_usage(a, b) {
            panel = panel
                .child(property(
                    self.t("Planned starts twice", "Dự kiến đá chính hai lượt")
                        .into(),
                    usage.two_starts.len().to_string(),
                    cx,
                ))
                .child(property(
                    self.t("A only / B only", "Chỉ A / chỉ B").into(),
                    format!("{} / {}", usage.only_a, usage.only_b),
                    cx,
                ))
                .child(property(
                    self.t("Distinct selected identities", "Số cầu thủ khác nhau")
                        .into(),
                    usage.distinct.to_string(),
                    cx,
                ));
        } else {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Two complete XIs are needed to show planned-start overlap.",
                        "Cần đủ hai XI để tính số cầu thủ đá chính cả hai lượt.",
                    )),
            );
        }
        panel = panel
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("rotation-choose")
                            .small()
                            .outline()
                            .label(if controls.expanded {
                                self.t("Close choices", "Đóng lựa chọn")
                            } else {
                                self.t("Choose starters to rest", "Chọn cầu thủ cần nghỉ")
                            })
                            .disabled(self.busy || !source_ready)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                (actions.edit)(this, RotationEdit::TogglePanel, cx)
                            })),
                    )
                    .child(
                        Button::new("rotation-all")
                            .small()
                            .outline()
                            .label(self.t("Rest all XI A in B", "Cho toàn bộ XI A nghỉ ở B"))
                            .disabled(self.busy || !all_enabled)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                (actions.apply)(this, all_ids.clone(), cx)
                            })),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(all_hint),
            );
        if !controls.expanded || !source_ready {
            return panel;
        }
        for (index, row) in a.lineup.iter().enumerate() {
            let excluded = target.excluded_player_ids.contains(&row.player_id);
            let pinned = target.locked_slots.values().any(|id| id == &row.player_id);
            let selected = controls.selected.contains(&row.player_id);
            let repeated = b.complete
                && b.lineup
                    .iter()
                    .any(|other| other.player_id == row.player_id);
            let hint = if pinned {
                self.t("Pinned in B", "Đã khóa ở B")
            } else if excluded {
                self.t("Already excluded in B", "Đã loại khỏi B")
            } else if repeated {
                self.t("Starting in B", "Đá chính ở B")
            } else if b.complete {
                self.t("Not in XI B", "Không thuộc XI B")
            } else {
                self.t("B incomplete", "B chưa đủ XI")
            };
            let id = row.player_id.clone();
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_sm().child(format!(
                                "{} · {}",
                                row.slot.label(),
                                row.name
                            )))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(hint),
                            ),
                    )
                    .child(choice(
                        Button::new(("rotation-pick", index))
                            .small()
                            .label(if selected {
                                self.t("Selected", "Đã chọn")
                            } else {
                                self.t("Rest", "Nghỉ")
                            })
                            .disabled(self.busy || excluded || pinned)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                (actions.edit)(this, RotationEdit::Toggle(id.clone()), cx)
                            })),
                        selected,
                    )),
            );
        }
        let (enabled, hint) =
            self.rotation_hint(rotation_selected_exclusions(a, target, &controls.selected));
        let selected = controls.selected.clone();
        panel
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(hint),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("rotation-submit")
                            .small()
                            .primary()
                            .label(format!(
                                "{} ({})",
                                self.t("Rest selected in B", "Cho nhóm đã chọn nghỉ ở B"),
                                selected.len()
                            ))
                            .disabled(self.busy || !enabled)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                (actions.apply)(this, selected.clone(), cx)
                            })),
                    )
                    .child(
                        Button::new("rotation-clear")
                            .small()
                            .outline()
                            .label(self.t("Clear choices", "Bỏ chọn"))
                            .disabled(self.busy || controls.selected.is_empty())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                (actions.edit)(this, RotationEdit::Clear, cx)
                            })),
                    ),
            )
    }
}
