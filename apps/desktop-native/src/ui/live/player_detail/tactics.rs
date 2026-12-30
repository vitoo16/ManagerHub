//! Live Player Positions & Roles tab — compact 2-column layout (Interactive Pitch + Position
//! Editor on the left, Best Roles & Key Attributes side-by-side on the right) plus a dedicated
//! Development Simulator sub-tab so the screen stays concise and immediately scannable.
use super::*;

impl AppView {
    pub(super) fn live_player_tactics_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let roster = observation.roster();
        let p_uid = player.uid();
        let expected_key = analysis::analysis_key(observation);

        // Clean 2-mode switcher placed on the right panel so the Left Tactical Pitch stays
        // permanently anchored while switching between Positions & Best Roles and Development Simulator.
        let mode_bar = div()
            .flex()
            .items_center()
            .gap_1()
            .pb_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child({
                let active = self.live.tactics_subtab == TacticsSubTab::PositionsAndRoles;
                let btn = Button::new("tactics-mode-roles")
                    .xsmall()
                    .icon(IconName::Star)
                    .label(self.t("Positions & Best Roles", "Vị trí & Vai trò tối ưu"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.live.tactics_subtab = TacticsSubTab::PositionsAndRoles;
                        cx.notify();
                    }));
                if active { btn.primary() } else { btn.ghost() }
            })
            .child({
                let active = self.live.tactics_subtab == TacticsSubTab::Development;
                let btn = Button::new("tactics-mode-dev")
                    .xsmall()
                    .icon(IconName::ChartPie)
                    .label(self.t("Development Simulator", "Mô phỏng phát triển"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.live.tactics_subtab = TacticsSubTab::Development;
                        cx.notify();
                    }));
                if active { btn.primary() } else { btn.ghost() }
            });

        let Some(positions) = roster.familiarity(p_uid) else {
            let fallback = if self.live.tactics_subtab == TacticsSubTab::Development {
                self.live_player_development_tab(observation, player, cx)
                    .into_any_element()
            } else {
                self.live_player_roles_tab(observation, player, None, cx)
                    .into_any_element()
            };
            return div()
                .flex()
                .flex_col()
                .gap_3()
                .child(mode_bar)
                .child(fallback)
                .into_any_element();
        };
        let Some(input) = analysis::build_rca_input(roster, player) else {
            let fallback = if self.live.tactics_subtab == TacticsSubTab::Development {
                self.live_player_development_tab(observation, player, cx)
                    .into_any_element()
            } else {
                self.live_player_roles_tab(observation, player, None, cx)
                    .into_any_element()
            };
            return div()
                .flex()
                .flex_col()
                .gap_3()
                .child(mode_bar)
                .child(fallback)
                .into_any_element();
        };

        let pos_map: std::collections::BTreeMap<String, u8> = positions
            .map(|(field, value)| (field.native_code().to_owned(), value))
            .collect();
        let view = self.live.analysis.dev_view_for_player(&input, p_uid);
        let active_code = view.position.clone();
        let active_base = pos_map.get(&active_code).copied().unwrap_or(1);
        let active_key = format!("pos:{active_code}");
        let active_val = self
            .live
            .draft_value(p_uid, &active_key, i32::from(active_base));
        let active_mod = active_val != i32::from(active_base);

        let pos_full_name = |code: &str| match code {
            "GK" => self.t("Goalkeeper", "Thủ môn"),
            "SW" => self.t("Sweeper", "Trung vệ quét"),
            "DL" => self.t("Left Back", "Hậu vệ trái"),
            "DC" => self.t("Center Back", "Trung vệ"),
            "DR" => self.t("Right Back", "Hậu vệ phải"),
            "WBL" => self.t("Wing Back Left", "Hậu vệ biên trái"),
            "WBR" => self.t("Wing Back Right", "Hậu vệ biên phải"),
            "DM" => self.t("Defensive Mid", "Tiền vệ phòng ngự"),
            "ML" => self.t("Left Midfielder", "Tiền vệ trái"),
            "MC" => self.t("Central Mid", "Tiền vệ trung tâm"),
            "MR" => self.t("Right Midfielder", "Tiền vệ phải"),
            "AML" => self.t("Left Winger", "Tiền đạo cánh trái"),
            "AMC" => self.t("Attacking Mid", "Tiền vệ công"),
            "AMR" => self.t("Right Winger", "Tiền đạo cánh phải"),
            "ST" => self.t("Striker", "Tiền đạo cắm"),
            _ => self.t("Position", "Vị trí"),
        };
        let fam_tier_label = |v: i32| {
            if v >= 18 {
                self.t("Natural", "Tự nhiên")
            } else if v >= 15 {
                self.t("Accomplished", "Thành thạo")
            } else if v >= 10 {
                self.t("Competent", "Đạt yêu cầu")
            } else if v >= 5 {
                self.t("Unconvincing", "Chưa quen")
            } else {
                self.t("Ineffectual", "Không quen")
            }
        };
        let fam_color = |v: i32| -> Hsla {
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
        };

        let pitch_node = |code: &'static str, cx: &mut Context<Self>| {
            let base = pos_map.get(code).copied().unwrap_or(1);
            let val = self
                .live
                .draft_value(p_uid, &format!("pos:{code}"), i32::from(base));
            let is_selected = active_code == code;
            let col = fam_color(val);
            let node_bg: Hsla = if val >= 10 {
                col.opacity(0.92)
            } else {
                Hsla::from(rgb(0x0c1b14)).opacity(0.84)
            };
            let text_col: Hsla = if val >= 10 {
                rgb(0x06130c).into()
            } else {
                rgb(0xc6f6d5).into()
            };
            div()
                .id(SharedString::from(format!("pitch-node-{p_uid}-{code}")))
                .w(px(58.))
                .py(px(3.))
                .rounded_full()
                .cursor_pointer()
                .bg(node_bg)
                .border_2()
                .border_color(if is_selected {
                    rgb(0xffffff).into()
                } else {
                    col.opacity(0.7)
                })
                .hover(|s| s.opacity(0.95))
                .flex()
                .items_center()
                .justify_center()
                .on_click(cx.listener(move |this, _, _, cx| {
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
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(text_col)
                        .child(format!("{code} {val}")),
                )
        };

        let pitch_bg: Hsla = rgb(if self.dark { 0x103020 } else { 0x185737 }).into();
        let line_col: Hsla = rgb(0xffffff).opacity(0.22).into();
        let pitch_row = |nodes: Vec<Stateful<Div>>| {
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_around()
                .gap_1()
                .children(nodes)
        };
        let pitch_canvas = div()
            .w_full()
            .p_3()
            .rounded(px(10.))
            .bg(pitch_bg)
            .border_1()
            .border_color(line_col)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .w_full()
                    .pb_2()
                    .border_b_1()
                    .border_color(line_col)
                    .flex()
                    .flex_col()
                    .gap_2()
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
                    .py_1()
                    .border_b_1()
                    .border_color(line_col)
                    .flex()
                    .flex_col()
                    .gap_2()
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
                    .pt_1()
                    .flex()
                    .flex_col()
                    .gap_2()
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

        let active_col = fam_color(active_val);
        let quick_set = |id: &'static str,
                         label: &'static str,
                         target_val: i32,
                         key: String,
                         base: u8,
                         cx: &mut Context<Self>| {
            Button::new(id)
                .xsmall()
                .outline()
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_player_rating(p_uid, key.clone(), i32::from(base), target_val, 0);
                    cx.notify();
                }))
        };

        let mut strong_pills = Vec::new();
        for (code, base) in &pos_map {
            let v = self
                .live
                .draft_value(p_uid, &format!("pos:{code}"), i32::from(*base));
            if v >= 10 {
                let c_own = code.clone();
                let col = fam_color(v);
                strong_pills.push(
                    div()
                        .id(SharedString::from(format!("strong-pos-{p_uid}-{code}")))
                        .px_2()
                        .py(px(2.))
                        .rounded(px(5.))
                        .cursor_pointer()
                        .bg(col.opacity(if self.dark { 0.16 } else { 0.12 }))
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(col)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.dispatch_live_dev_action(
                                expected_key,
                                p_uid,
                                analysis::DevAction::SelectPosition(c_own.clone()),
                                cx,
                            );
                        }))
                        .child(format!("{code} {v}")),
                );
            }
        }

        let pos_editor =
            div()
                .p_3()
                .rounded(px(10.))
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border.opacity(0.75))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(div().text_sm().font_weight(FontWeight::BOLD).child(
                                    format!("{} ({active_code})", pos_full_name(&active_code)),
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(active_col)
                                        .child(format!(
                                            "{} · {active_val}/20{}",
                                            fam_tier_label(active_val),
                                            if active_mod {
                                                format!(" ({} {active_base})", self.t("was", "gốc"))
                                            } else {
                                                String::new()
                                            }
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(quick_set(
                                    "pos-m1",
                                    "−1",
                                    active_val - 1,
                                    active_key.clone(),
                                    active_base,
                                    cx,
                                ))
                                .child(quick_set(
                                    "pos-p1",
                                    "+1",
                                    active_val + 1,
                                    active_key.clone(),
                                    active_base,
                                    cx,
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .child(quick_set(
                            "pos-nat",
                            "20",
                            20,
                            active_key.clone(),
                            active_base,
                            cx,
                        ))
                        .child(quick_set(
                            "pos-acc",
                            "16",
                            16,
                            active_key.clone(),
                            active_base,
                            cx,
                        ))
                        .child(quick_set(
                            "pos-comp",
                            "12",
                            12,
                            active_key.clone(),
                            active_base,
                            cx,
                        ))
                        .child(quick_set(
                            "pos-clr",
                            "1",
                            1,
                            active_key.clone(),
                            active_base,
                            cx,
                        )),
                )
                .when(!strong_pills.is_empty(), |card| {
                    card.child(
                        div()
                            .pt_1()
                            .border_t_1()
                            .border_color(cx.theme().border.opacity(0.6))
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .children(strong_pills),
                    )
                });

        let (pos_strengths, pos_weaknesses) =
            analysis::position_strengths_weaknesses(roster, player, &view);
        let sw_strip = (!pos_strengths.is_empty() || !pos_weaknesses.is_empty()).then(|| {
            div()
                .p_3()
                .rounded(px(10.))
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border.opacity(0.75))
                .flex()
                .flex_wrap()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(160.))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().primary)
                                .child(format!(
                                    "{} ({active_code})",
                                    self.t("Strengths", "Điểm mạnh")
                                )),
                        )
                        .child(div().flex().flex_wrap().gap_1().children(
                            pos_strengths.into_iter().map(|(k, v)| {
                                div()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded_sm()
                                    .bg(cx.theme().primary.opacity(if self.dark {
                                        0.16
                                    } else {
                                        0.10
                                    }))
                                    .text_xs()
                                    .child(format!("{} {v}", self.live_attribute_label(&k, &k)))
                            }),
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(160.))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().danger)
                                .child(format!(
                                    "{} ({active_code})",
                                    self.t("Weaknesses", "Điểm yếu")
                                )),
                        )
                        .child(div().flex().flex_wrap().gap_1().children(
                            pos_weaknesses.into_iter().map(|(k, v)| {
                                div()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded_sm()
                                    .bg(cx.theme().danger.opacity(if self.dark {
                                        0.16
                                    } else {
                                        0.10
                                    }))
                                    .text_xs()
                                    .child(format!("{} {v}", self.live_attribute_label(&k, &k)))
                            }),
                        )),
                )
        });

        let left_col = div()
            .w(px(308.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .child(pitch_canvas)
            .child(pos_editor);

        let right_body = match self.live.tactics_subtab {
            TacticsSubTab::PositionsAndRoles => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.live_player_roles_tab(observation, player, Some(&active_code), cx))
                .when_some(sw_strip, |col, strip| col.child(strip)),
            TacticsSubTab::Development => div()
                .flex()
                .flex_col()
                .gap_3()
                .when_some(
                    self.live_player_peak_ca_card(observation, player, cx),
                    |col, card| col.child(card),
                )
                .child(self.live_player_dev_tracker_card(observation, player, cx))
                .child(self.live_player_development_tab(observation, player, cx)),
        };

        let right_col = div()
            .flex_1()
            .min_w(px(340.))
            .flex()
            .flex_col()
            .gap_3()
            .child(mode_bar)
            .child(right_body);

        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap_4()
            .child(left_col)
            .child(right_col)
            .into_any_element()
    }
}
