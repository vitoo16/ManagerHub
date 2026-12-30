//! Compact interactive tactical Position Pitch Map rendered directly on the Player
//! Overview ("Information") tab, replacing flat text chips with an instant spatial view.
//! Clicking any pitch node jumps directly to `Positions & Roles` with that position selected.

use super::super::*;

fn overview_fam_color(v: i32) -> Hsla {
    if v >= 18 {
        rgb(0x22c55e).into()
    } else if v >= 15 {
        rgb(0x84cc16).into()
    } else if v >= 10 {
        rgb(0xf59e0b).into()
    } else if v >= 5 {
        rgb(0xf97316).into()
    } else {
        rgb(0x64748b).into()
    }
}

impl AppView {
    pub(super) fn live_player_overview_pitch_map(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let roster = observation.roster();
        let p_uid = player.uid();
        let positions = roster.familiarity(p_uid)?;
        let expected_key = analysis::analysis_key(observation);
        let pos_map: std::collections::BTreeMap<String, u8> = positions
            .map(|(field, value)| (field.native_code().to_owned(), value))
            .collect();
        if pos_map.is_empty() {
            return None;
        }

        let pitch_node = |code: &'static str, cx: &mut Context<Self>| {
            let base = pos_map.get(code).copied().unwrap_or(1);
            let val = self
                .live
                .draft_value(p_uid, &format!("pos:{code}"), i32::from(base));
            let col = overview_fam_color(val);
            let playable = val >= 10;
            let natural = val >= 18;
            let node_bg: Hsla = if playable {
                col.opacity(0.94)
            } else {
                Hsla::from(rgb(0x091610)).opacity(0.68)
            };
            let border_col: Hsla = if natural {
                rgb(0xdcfce7).into()
            } else if playable {
                col.opacity(0.9)
            } else {
                Hsla::from(rgb(0xffffff)).opacity(0.14)
            };
            let text_col: Hsla = if playable {
                rgb(0x05110a).into()
            } else {
                Hsla::from(rgb(0x94b8a4)).opacity(0.72)
            };
            let label = if playable {
                format!("{code} {val}")
            } else {
                code.to_owned()
            };
            div()
                .id(SharedString::from(format!("ov-pitch-{p_uid}-{code}")))
                .w(px(50.))
                .py(px(1.))
                .rounded_full()
                .cursor_pointer()
                .bg(node_bg)
                .border_1()
                .border_color(border_col)
                .hover(|s| s.opacity(0.96).border_color(rgb(0xffffff)))
                .flex()
                .items_center()
                .justify_center()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.live.tab = LiveTab::Tactics;
                    this.live.tactics_subtab = TacticsSubTab::PositionsAndRoles;
                    this.dispatch_live_dev_action(
                        expected_key,
                        p_uid,
                        analysis::DevAction::SelectPosition(code.to_owned()),
                        cx,
                    );
                    cx.notify();
                }))
                .child(
                    div()
                        .text_size(px(10.))
                        .font_weight(if playable {
                            FontWeight::BOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(text_col)
                        .child(label),
                )
        };

        let pitch_bg: Hsla = rgb(if self.dark { 0x103020 } else { 0x185737 }).into();
        let line_col: Hsla = rgb(0xffffff).opacity(0.20).into();
        let pitch_row = |nodes: Vec<Stateful<Div>>| {
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_around()
                .gap_1()
                .children(nodes)
        };

        let pitch = div()
            .w_full()
            .px_2()
            .py(px(5.))
            .rounded(px(8.))
            .bg(pitch_bg)
            .border_1()
            .border_color(line_col)
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(
                div()
                    .w_full()
                    .pb(px(3.))
                    .border_b_1()
                    .border_color(line_col)
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(pitch_row(vec![pitch_node("ST", cx)]))
                    .child(pitch_row(vec![
                        pitch_node("AML", cx),
                        pitch_node("AMC", cx),
                        pitch_node("AMR", cx),
                    ])),
            )
            .child(
                div()
                    .w_full()
                    .pb(px(3.))
                    .border_b_1()
                    .border_color(line_col)
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(pitch_row(vec![
                        pitch_node("ML", cx),
                        pitch_node("MC", cx),
                        pitch_node("MR", cx),
                    ]))
                    .child(pitch_row(vec![
                        pitch_node("WBL", cx),
                        pitch_node("DM", cx),
                        pitch_node("WBR", cx),
                    ])),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(pitch_row(vec![
                        pitch_node("DL", cx),
                        pitch_node("DC", cx),
                        pitch_node("DR", cx),
                    ]))
                    .when(observation.capabilities().has_sweeper_position, |col| {
                        col.child(pitch_row(vec![pitch_node("SW", cx)]))
                    })
                    .child(pitch_row(vec![pitch_node("GK", cx)])),
            );

        let legend_dot = |hex: u32, label: &'static str, cx: &App| {
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(div().w(px(7.)).h(px(7.)).rounded_full().bg(rgb(hex)))
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
        };

        Some(
            div()
                .px_3()
                .py_2()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(
                    div()
                        .pb_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(self.t("POSITION MAP", "BẢN ĐỒ VỊ TRÍ")),
                        )
                        .child(
                            Button::new("ov-pitch-open-tactics")
                                .xsmall()
                                .ghost()
                                .label(self.t("Roles & Edit →", "Vai trò & Chỉnh →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.tab = LiveTab::Tactics;
                                    this.live.tactics_subtab = TacticsSubTab::PositionsAndRoles;
                                    cx.notify();
                                })),
                        ),
                )
                .child(pitch)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(legend_dot(
                            0x22c55e,
                            self.t("18–20 Natural", "18–20 Tự nhiên"),
                            cx,
                        ))
                        .child(legend_dot(
                            0x84cc16,
                            self.t("15–17 Accomp.", "15–17 Thành thạo"),
                            cx,
                        ))
                        .child(legend_dot(0xf59e0b, self.t("10–14 Comp.", "10–14 Đạt"), cx)),
                ),
        )
    }
}
