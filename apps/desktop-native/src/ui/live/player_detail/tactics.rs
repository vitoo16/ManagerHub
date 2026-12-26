//! Live Player Tactics tab (pitch familiarity editor, role suitability breakdown, development planner).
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
        let mut panel = div().flex().flex_col().gap_4();
        let mut active_pos_for_roles: Option<String> = None;
        if let Some(positions) = roster.familiarity(p_uid)
            && let Some(input) = analysis::build_rca_input(roster, player)
        {
            let pos_map: std::collections::BTreeMap<String, u8> = positions
                .map(|(field, value)| (field.native_code().to_owned(), value))
                .collect();
            let view = self.live.analysis.dev_view_for_player(&input, p_uid);
            let active_code = view.position.clone();
            active_pos_for_roles = Some(active_code.clone());
            let active_base = pos_map.get(&active_code).copied().unwrap_or(1);
            let active_key = format!("pos:{active_code}");
            let active_val = self
                .live
                .draft_value(p_uid, &active_key, i32::from(active_base));
            let active_mod = active_val != i32::from(active_base);

            let pos_full_name = |code: &str| match code {
                "GK" => self.t("Goalkeeper", "Thủ môn"),
                "SW" => self.t("Sweeper", "Trung vệ quét"),
                "DL" => self.t("Defender Left", "Hậu vệ trái"),
                "DC" => self.t("Defender Center", "Trung vệ"),
                "DR" => self.t("Defender Right", "Hậu vệ phải"),
                "WBL" => self.t("Wing Back Left", "Hậu vệ biên công trái"),
                "WBR" => self.t("Wing Back Right", "Hậu vệ biên công phải"),
                "DM" => self.t("Defensive Midfielder", "Tiền vệ phòng ngự"),
                "ML" => self.t("Midfielder Left", "Tiền vệ trái"),
                "MC" => self.t("Midfielder Center", "Tiền vệ trung tâm"),
                "MR" => self.t("Midfielder Right", "Tiền vệ phải"),
                "AML" => self.t("Attacking Midfielder Left", "Tiền vệ công trái"),
                "AMC" => self.t("Attacking Midfielder Center", "Tiền vệ công giữa"),
                "AMR" => self.t("Attacking Midfielder Right", "Tiền vệ công phải"),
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
                    self.t("Unconvincing", "Chưa thuyết phục")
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
                    Hsla::from(rgb(0x0f1f17)).opacity(0.82)
                };
                let text_col: Hsla = if val >= 10 {
                    rgb(0x07140d).into()
                } else {
                    rgb(0xd1fae5).into()
                };
                div()
                    .id(SharedString::from(format!("pitch-node-{p_uid}-{code}")))
                    .w(px(62.))
                    .py_1()
                    .rounded_full()
                    .cursor_pointer()
                    .bg(node_bg)
                    .border_2()
                    .border_color(if is_selected {
                        rgb(0xffffff).into()
                    } else {
                        col.opacity(0.75)
                    })
                    .hover(|s| s.opacity(0.95))
                    .flex()
                    .flex_col()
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
                            .child(format!("{code} · {val}")),
                    )
            };

            let pitch_bg: Hsla = rgb(if self.dark { 0x113624 } else { 0x1a5e3c }).into();
            let line_col: Hsla = rgb(0xffffff).opacity(0.24).into();
            let pitch_row = |nodes: Vec<Stateful<Div>>| {
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_around()
                    .gap_2()
                    .children(nodes)
            };
            let r_st = pitch_row(vec![pitch_node("ST", cx)]);
            let r_am = pitch_row(vec![
                pitch_node("AML", cx),
                pitch_node("AMC", cx),
                pitch_node("AMR", cx),
            ]);
            let r_mid = pitch_row(vec![
                pitch_node("ML", cx),
                pitch_node("MC", cx),
                pitch_node("MR", cx),
            ]);
            let r_dm = pitch_row(vec![
                pitch_node("WBL", cx),
                pitch_node("DM", cx),
                pitch_node("WBR", cx),
            ]);
            let r_def = pitch_row(vec![
                pitch_node("DL", cx),
                pitch_node("DC", cx),
                pitch_node("DR", cx),
            ]);
            let r_sw = pitch_row(vec![pitch_node("SW", cx)]);
            let r_gk = pitch_row(vec![pitch_node("GK", cx)]);

            let pitch_canvas = div()
                .w(px(370.))
                .flex_none()
                .p_3()
                .rounded(cx.theme().radius)
                .bg(pitch_bg)
                .border_2()
                .border_color(line_col)
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .w_full()
                        .pb_2()
                        .border_b_1()
                        .border_color(line_col)
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(r_st)
                        .child(r_am),
                )
                .child(
                    div()
                        .w_full()
                        .py_1()
                        .border_b_1()
                        .border_color(line_col)
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(r_mid)
                        .child(r_dm),
                )
                .child(
                    div()
                        .w_full()
                        .pt_1()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(r_def)
                        .child(r_sw)
                        .child(r_gk),
                );

            let active_col = fam_color(active_val);
            let fill_ratio = (active_val.clamp(0, 20) as f32 / 20.0).clamp(0.0, 1.0);
            let preset_btn = |id: &'static str,
                              label: &'static str,
                              target_val: i32,
                              key: String,
                              base: u8,
                              cx: &mut Context<Self>| {
                Button::new(id)
                    .small()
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
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(col.opacity(if self.dark { 0.18 } else { 0.14 }))
                            .border_1()
                            .border_color(col.opacity(0.6))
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
                            .child(format!("{code} {v}/20")),
                    );
                }
            }

            let inspector = div()
                .flex_1()
                .min_w(px(260.))
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap_3()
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
                                .gap(px(2.))
                                .child(div().text_lg().font_weight(FontWeight::BOLD).child(
                                    format!("{} ({active_code})", pos_full_name(&active_code)),
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(active_col)
                                        .child(format!(
                                            "{} · {active_val}/20{}",
                                            fam_tier_label(active_val),
                                            if active_mod {
                                                format!(" (gốc {active_base})")
                                            } else {
                                                String::new()
                                            }
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .w(px(44.))
                                .h(px(36.))
                                .rounded_md()
                                .bg(active_col.opacity(0.18))
                                .border_1()
                                .border_color(active_col)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_lg()
                                .font_weight(FontWeight::BOLD)
                                .text_color(active_col)
                                .child(active_val.to_string()),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(10.))
                        .rounded_full()
                        .bg(cx.theme().muted)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative(fill_ratio))
                                .rounded_full()
                                .bg(active_col),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(preset_btn(
                            "pos-m5",
                            "-5",
                            active_val - 5,
                            active_key.clone(),
                            active_base,
                            cx,
                        ))
                        .child(preset_btn(
                            "pos-m1",
                            "−1",
                            active_val - 1,
                            active_key.clone(),
                            active_base,
                            cx,
                        ))
                        .child(preset_btn(
                            "pos-p1",
                            "+1",
                            active_val + 1,
                            active_key.clone(),
                            active_base,
                            cx,
                        ))
                        .child(preset_btn(
                            "pos-p5",
                            "+5",
                            active_val + 5,
                            active_key.clone(),
                            active_base,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("Quick presets", "Đặt nhanh mức độ quen")),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .child(preset_btn(
                                    "pos-nat",
                                    self.t("Natural (20)", "Tự nhiên (20)"),
                                    20,
                                    active_key.clone(),
                                    active_base,
                                    cx,
                                ))
                                .child(preset_btn(
                                    "pos-acc",
                                    self.t("Accomplished (16)", "Thành thạo (16)"),
                                    16,
                                    active_key.clone(),
                                    active_base,
                                    cx,
                                ))
                                .child(preset_btn(
                                    "pos-comp",
                                    self.t("Competent (12)", "Đạt (12)"),
                                    12,
                                    active_key.clone(),
                                    active_base,
                                    cx,
                                ))
                                .child(preset_btn(
                                    "pos-clr",
                                    self.t("Ineffectual (1)", "Xóa (1)"),
                                    1,
                                    active_key.clone(),
                                    active_base,
                                    cx,
                                )),
                        ),
                )
                .child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t(
                                    "Playable positions (≥ 10)",
                                    "Các vị trí thi đấu tốt (≥ 10)",
                                )),
                        )
                        .child(div().flex().flex_wrap().gap_2().children(strong_pills)),
                );

            let (pos_strengths, pos_weaknesses) =
                analysis::position_strengths_weaknesses(roster, player, &view);
            let inspector = inspector.when(
                !pos_strengths.is_empty() || !pos_weaknesses.is_empty(),
                |card| {
                    card.child(
                        div()
                            .pt_2()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .flex()
                            .flex_wrap()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(170.))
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
                                                self.t("Strengths at", "Điểm mạnh tại")
                                            )),
                                    )
                                    .child(div().flex().flex_wrap().gap_1().children(
                                        pos_strengths.into_iter().map(|(k, v)| {
                                            div()
                                                .px_2()
                                                .py(px(2.))
                                                .rounded_sm()
                                                .bg(cx.theme().primary.opacity(if self.dark {
                                                    0.2
                                                } else {
                                                    0.12
                                                }))
                                                .text_xs()
                                                .text_color(cx.theme().foreground)
                                                .child(format!(
                                                    "{} ({v})",
                                                    self.live_attribute_label(&k, &k)
                                                ))
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(170.))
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
                                                self.t("Weaknesses at", "Điểm yếu tại")
                                            )),
                                    )
                                    .child(div().flex().flex_wrap().gap_1().children(
                                        pos_weaknesses.into_iter().map(|(k, v)| {
                                            div()
                                                .px_2()
                                                .py(px(2.))
                                                .rounded_sm()
                                                .bg(cx.theme().danger.opacity(if self.dark {
                                                    0.2
                                                } else {
                                                    0.12
                                                }))
                                                .text_xs()
                                                .text_color(cx.theme().foreground)
                                                .child(format!(
                                                    "{} ({v})",
                                                    self.live_attribute_label(&k, &k)
                                                ))
                                        }),
                                    )),
                            ),
                    )
                },
            );

            panel = panel
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t(
                            "1. Interactive Tactics Pitch & Position Strengths",
                            "1. Sân chiến thuật tương tác & Điểm mạnh / Điểm yếu theo vị trí",
                        )),
                )
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                    self.t(
                        "Click any position on the pitch to inspect strengths/weaknesses, filter roles below, and sync Development.",
                        "Bấm trực tiếp vào vị trí trên sân để xem điểm mạnh/yếu, lọc vai trò phù hợp và đồng bộ mô phỏng phát triển bên dưới.",
                    )))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .flex_wrap()
                        .gap_3()
                        .child(pitch_canvas)
                        .child(inspector),
                );
        }
        panel = panel
            .child(
                div()
                    .pt_3()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(self.live_player_roles_tab(
                        observation,
                        player,
                        active_pos_for_roles.as_deref(),
                        cx,
                    )),
            )
            .child(
                div()
                    .pt_3()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                        "3. Development Planner (Synced to Selected Position & Role)",
                        "3. Mô phỏng Phát triển (Đồng bộ theo vị trí & vai trò đang chọn)",
                    )))
                    .child(self.live_player_development_tab(observation, player, cx)),
            );
        panel.into_any_element()
    }
}
