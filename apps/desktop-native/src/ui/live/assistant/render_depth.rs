//! Best XI & Positional Depth sub-tab: 11-slot starter + internal backup audit
//! with visual fit bars, missing-cover warnings, per-slot upgrade actions, and Set-Piece specialists.

use super::super::*;
use super::AssistantTab;
use super::analysis::{ClubAssistantReport, GapSeverity};

impl AppView {
    pub(super) fn render_assistant_depth(
        &self,
        report: &ClubAssistantReport,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut table = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .pb_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!(
                                "{} · {} {}/100 · {} {}",
                                self.t(
                                    "Starting XI & Positional Depth",
                                    "Đội hình mạnh nhất & Chiều sâu vị trí"
                                ),
                                self.t("Avg Fit", "Fit TB"),
                                report.avg_xi_fit,
                                self.t("Avg CA", "CA TB"),
                                report.avg_xi_ca
                            )),
                    ),
            )
            .child(
                div()
                    .py_1()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(div().w(px(118.)).child(self.t("Slot", "Vị trí")))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(170.))
                            .child(self.t("First-Choice Starter", "Đá chính tốt nhất")),
                    )
                    .child(div().w(px(120.)).child(self.t("Role Fit", "Độ hợp")))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(160.))
                            .child(self.t("Best Internal Cover", "Dự bị tốt nhất")),
                    )
                    .child(div().w(px(110.)).child(self.t("Action", "Thao tác"))),
            );

        let amber = crate::theme::amber_accent(self.dark);
        let rose = crate::theme::rose_accent(self.dark);
        for slot in &report.slots {
            let slot_idx = slot.slot_idx;
            let fit = slot.starter.as_ref().map_or(0, |s| s.fit);
            let fit_ratio = f32::from(fit.min(100)) / 100.0;
            let bar_color: Hsla = match slot.severity {
                GapSeverity::Critical => rose,
                GapSeverity::Watch => amber,
                GapSeverity::Solid => cx.theme().primary,
            };

            let starter_cell = if let Some(st) = &slot.starter {
                let uid = st.uid;
                div()
                    .flex_1()
                    .min_w(px(170.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .child(
                        Button::new(("asst-xi-starter", slot_idx))
                            .xsmall()
                            .ghost()
                            .label(st.name.clone())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.open_player(uid);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "{} {} · {}/{}",
                                st.age.map_or_else(|| "—".into(), |a| a.to_string()),
                                self.t("yo", "t"),
                                st.ca.map_or_else(|| "—".into(), |c| c.to_string()),
                                st.pa.map_or_else(|| "—".into(), |p| p.to_string()),
                            )),
                    )
            } else {
                div()
                    .flex_1()
                    .min_w(px(170.))
                    .text_xs()
                    .text_color(rose)
                    .child(self.t("No natural starter", "Thiếu đá chính"))
            };

            let backup_cell = if let Some(bk) = &slot.backup {
                let uid = bk.uid;
                div()
                    .flex_1()
                    .min_w(px(160.))
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new(("asst-xi-backup", slot_idx))
                            .xsmall()
                            .ghost()
                            .label(bk.name.clone())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.open_player(uid);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{}/100", bk.fit)),
                    )
            } else {
                div().flex_1().min_w(px(160.)).child(
                    div()
                        .px_2()
                        .py(px(1.))
                        .rounded_sm()
                        .bg(rose.opacity(0.15))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rose)
                        .child(self.t("No natural cover", "Thiếu dự bị")),
                )
            };

            table = table.child(
                div()
                    .py(px(5.))
                    .border_t_1()
                    .border_color(cx.theme().border.opacity(0.55))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(118.))
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .px_1()
                                    .rounded_sm()
                                    .bg(bar_color.opacity(0.16))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(bar_color)
                                    .child(slot.position.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(slot.slot_label.clone()),
                            ),
                    )
                    .child(starter_cell)
                    .child(
                        div()
                            .w(px(120.))
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .h(px(6.))
                                    .rounded_full()
                                    .bg(cx.theme().muted)
                                    .overflow_hidden()
                                    .child(div().h_full().w(relative(fit_ratio)).bg(bar_color)),
                            )
                            .child(
                                div()
                                    .min_w(px(34.))
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .text_right()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format!("{fit}")),
                            ),
                    )
                    .child(backup_cell)
                    .child(
                        div().w(px(110.)).child(
                            Button::new(("asst-depth-upgrade", slot_idx))
                                .xsmall()
                                .outline()
                                .label(self.t("Upgrade →", "Nâng cấp →"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.recruitment = Default::default();
                                    this.live.assistant.selected_slot = slot_idx;
                                    this.live.assistant.u23_only = false;
                                    this.live.assistant.tab = AssistantTab::Targets;
                                    this.ensure_scout_index(cx);
                                    cx.notify();
                                })),
                        ),
                    ),
            );
        }

        let mut container = div().flex().flex_col().gap_3().child(table);

        if !report.set_pieces.is_empty() {
            let mut sp = div()
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t(
                            "Recommended Set-Piece Specialists (from Best XI)",
                            "Chuyên gia tình huống cố định (từ đội hình chính)",
                        )),
                );
            let mut grid = div().flex().flex_wrap().gap_2();
            for (routine, takers) in &report.set_pieces {
                let routine_label = match *routine {
                    "Attacking corner" => self.t("Attacking corner", "Phạt góc tấn công"),
                    "Defending corner" => self.t("Defending corner", "Phạt góc phòng ngự"),
                    "Attacking free kick" => self.t("Attacking free kick", "Đá phạt tấn công"),
                    "Defending free kick" => self.t("Defending free kick", "Đá phạt phòng ngự"),
                    "Attacking throw-in" => self.t("Attacking throw-in", "Ném biên tấn công"),
                    "Defending throw-in" => self.t("Defending throw-in", "Ném biên phòng ngự"),
                    other => other,
                };
                let list = takers
                    .iter()
                    .take(3)
                    .map(|(role, name, score)| format!("{role}: {name} ({score})"))
                    .collect::<Vec<_>>()
                    .join(" · ");
                grid = grid.child(
                    div()
                        .flex_1()
                        .min_w(px(300.))
                        .p_2()
                        .rounded(px(6.))
                        .bg(cx.theme().muted.opacity(0.55))
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child(routine_label),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(list),
                        ),
                );
            }
            sp = sp.child(grid);
            container = container.child(sp);
        }

        container
    }
}
