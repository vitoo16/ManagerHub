//! Live Player Attributes tab — FMRTE-inspired dense 3-column attribute matrix with a live
//! top Ability/RCA strip so CA & RCA feedback is always visible while editing ratings.
use super::*;

impl AppView {
    pub(super) fn live_player_attributes_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let roster = observation.roster();
        let editor = player.editor_values();
        let p_uid = player.uid();
        let mut panel = div().flex().flex_col().gap_2();

        // Compact Live Ability & RCA Strip right above the Attributes matrix (direct typed CA/PA)
        if let Some(values) = editor
            && let Some(ability) = values.ability()
        {
            let base_ca = i32::from(ability.current_ability);
            let base_pa = i32::from(ability.potential_ability);
            let live_rca = self
                .live
                .preview_ability(observation, player)
                .map(|(snap, _)| snap)
                .or_else(|| analysis::inspect_live_ability(roster, player, observation.build()));
            let rca_num = live_rca.as_ref().and_then(|s| s.advisory_rca);
            let rca_text = rca_num.map_or_else(|| "—".to_owned(), |r| r.to_string());
            let rca_pos = live_rca
                .as_ref()
                .and_then(|s| s.rca_diagnostics.selected_position)
                .unwrap_or("—");
            let cur_ca = self.live.draft_value(p_uid, "CA", base_ca);
            let cur_pa = self.live.draft_value(p_uid, "PA", base_pa);
            let rca_target = rca_num.map(|r| i32::from(r).clamp(1, 200));
            let can_match_rca = rca_target.is_some_and(|t| t != cur_ca);
            let rca_delta = rca_target.map(|t| t - cur_ca);

            panel = panel.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .text_xs()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_4()
                            .child(self.player_direct_inline_input(
                                "attr-ca-set",
                                p_uid,
                                "CA",
                                "CA",
                                base_ca,
                                1,
                                200,
                                self.live.direct_inputs.ca.clone(),
                                72.0,
                                cx,
                            ))
                            .child(self.player_direct_inline_input(
                                "attr-pa-set",
                                p_uid,
                                "PA",
                                "PA",
                                base_pa,
                                1,
                                200,
                                self.live.direct_inputs.pa.clone(),
                                72.0,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().text_color(cx.theme().muted_foreground).child("RCA"))
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(match rca_delta {
                                        Some(d) if d != 0 => {
                                            format!("{rca_text} ({rca_pos} · {d:+})")
                                        }
                                        _ => format!("{rca_text} ({rca_pos})"),
                                    }),
                            )
                            .when_some(rca_target, |row, target_ca| {
                                let exceeds_pa = cur_pa > 0 && target_ca > cur_pa;
                                let label = if exceeds_pa {
                                    format!(
                                        "{} ({target_ca} > PA {cur_pa})",
                                        self.t("Match CA = RCA", "Khớp CA = RCA")
                                    )
                                } else {
                                    format!(
                                        "{} ({target_ca})",
                                        self.t("Match CA = RCA", "Khớp CA = RCA")
                                    )
                                };
                                row.child(
                                    Button::new("attr-match-ca-rca")
                                        .xsmall()
                                        .outline()
                                        .disabled(!can_match_rca || self.busy)
                                        .label(label)
                                        .tooltip(self.t(
                                            "Stage CA = Recommended CA so FM2013 keeps your edited attributes balanced (PA stays unchanged). Press Ctrl+S to apply.",
                                            "Nạp bản nháp CA = RCA để FM2013 không tự kéo tụt chỉ số vừa sửa (PA giữ nguyên). Nhấn Ctrl+S để ghi.",
                                        ))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.set_draft_value(
                                                p_uid,
                                                "CA".into(),
                                                base_ca,
                                                target_ca,
                                                1,
                                                200,
                                            );
                                            this.live.apply_notice = Some(if exceeds_pa {
                                                format!(
                                                    "UID {p_uid} · {} CA {cur_ca}→{target_ca} ({} PA {cur_pa}) — {}",
                                                    this.t("Staged", "Đã nạp nháp"),
                                                    this.t("above", "vượt"),
                                                    this.t(
                                                        "raise PA if needed, then press Ctrl+S.",
                                                        "hãy nâng PA nếu muốn, rồi nhấn Ctrl+S."
                                                    )
                                                )
                                            } else {
                                                format!(
                                                    "UID {p_uid} · {} CA {cur_ca}→{target_ca} (RCA) — {}",
                                                    this.t("Staged", "Đã nạp nháp"),
                                                    this.t(
                                                        "press Ctrl+S to apply to FM2013.",
                                                        "nhấn Ctrl+S để ghi vào FM2013."
                                                    )
                                                )
                                            });
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            );
        }

        if let Some(ratings) = roster.ratings(p_uid) {
            let ratings: Vec<_> = ratings.collect();
            let mut left_foot_base: Option<i32> = None;
            let mut right_foot_base: Option<i32> = None;
            for (field, value) in &ratings {
                match field.key() {
                    "leftFoot" => left_foot_base = Some(i32::from(*value)),
                    "rightFoot" => right_foot_base = Some(i32::from(*value)),
                    _ => {}
                }
            }
            let category_card = |category: AttributeCategory, cx: &mut Context<Self>| {
                let items: Vec<_> = ratings
                    .iter()
                    .filter(|(field, _)| {
                        field.category() == category
                            && !matches!(field.key(), "leftFoot" | "rightFoot")
                    })
                    .map(|(field, value)| {
                        (
                            field.key().to_owned(),
                            self.live_attribute_label(field.key(), field.source_name()),
                            *value,
                        )
                    })
                    .collect();
                let cat_items_for_boost: Vec<(String, i32)> = items
                    .iter()
                    .map(|(k, _, v)| (k.clone(), i32::from(*v)))
                    .collect();
                let cat_id = match category {
                    AttributeCategory::Technical => "tech",
                    AttributeCategory::Mental => "ment",
                    AttributeCategory::Physical => "phys",
                    AttributeCategory::Goalkeeping => "gk",
                };
                let mut card = div()
                    .flex_1()
                    .min_w(px(210.))
                    .p_2()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .px_2()
                            .pb_1()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(self.live_category_label(category)),
                            )
                            .child({
                                let bm1 = cat_items_for_boost.clone();
                                let b1 = cat_items_for_boost.clone();
                                let b16 = cat_items_for_boost.clone();
                                let b20 = cat_items_for_boost;
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(2.))
                                    .child(
                                        Button::new(SharedString::from(format!("cat-m1-{cat_id}")))
                                            .xsmall()
                                            .ghost()
                                            .label("−1")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let edits: Vec<_> = bm1
                                                    .iter()
                                                    .filter_map(|(k, base)| {
                                                        let cur =
                                                            this.live.draft_value(p_uid, k, *base);
                                                        let next = (cur - 1).clamp(1, 20);
                                                        (next != cur)
                                                            .then(|| (k.clone(), *base, next))
                                                    })
                                                    .collect();
                                                this.live.apply_player_quick_preset(p_uid, &edits);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("cat-p1-{cat_id}")))
                                            .xsmall()
                                            .ghost()
                                            .label("+1")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let edits: Vec<_> = b1
                                                    .iter()
                                                    .filter_map(|(k, base)| {
                                                        let cur =
                                                            this.live.draft_value(p_uid, k, *base);
                                                        let next = (cur + 1).clamp(1, 20);
                                                        (next != *base)
                                                            .then(|| (k.clone(), *base, next))
                                                    })
                                                    .collect();
                                                this.live.apply_player_quick_preset(p_uid, &edits);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("cat-16-{cat_id}")))
                                            .xsmall()
                                            .ghost()
                                            .label("16")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let edits: Vec<_> = b16
                                                    .iter()
                                                    .filter(|(_, base)| *base != 16)
                                                    .map(|(k, base)| (k.clone(), *base, 16))
                                                    .collect();
                                                this.live.apply_player_quick_preset(p_uid, &edits);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("cat-20-{cat_id}")))
                                            .xsmall()
                                            .ghost()
                                            .label("20")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let edits: Vec<_> = b20
                                                    .iter()
                                                    .filter(|(_, base)| *base != 20)
                                                    .map(|(k, base)| (k.clone(), *base, 20))
                                                    .collect();
                                                this.live.apply_player_quick_preset(p_uid, &edits);
                                                cx.notify();
                                            })),
                                    )
                            }),
                    );
                for (key, label, value) in items {
                    card =
                        card.child(self.live_rating_editable(p_uid, key, label, value, false, cx));
                }
                card
            };

            let tech = category_card(AttributeCategory::Technical, cx);
            let mental = category_card(AttributeCategory::Mental, cx);
            let physical = category_card(AttributeCategory::Physical, cx);
            let gk = category_card(AttributeCategory::Goalkeeping, cx);

            // Row 1: Technical | Mental | Physical (exact FM/FMRTE 3-column layout)
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_2()
                    .child(tech)
                    .child(mental)
                    .child(physical),
            );

            // Row 2: Preferred Foot (Visual L/R) | Goalkeeping | Hidden (5) | Personality (8)
            let mut secondary_row = div().flex().flex_wrap().items_start().gap_2();
            if let (Some(l_base), Some(r_base)) = (left_foot_base, right_foot_base) {
                secondary_row = secondary_row
                    .child(self.live_player_foot_card(p_uid, l_base, r_base, false, cx));
            }
            secondary_row = secondary_row.child(gk);
            if let Some(hidden) = editor.and_then(|values| values.hidden()) {
                let rows = [
                    (
                        "consistency",
                        self.t("Consistency", "Ổn định"),
                        hidden.consistency,
                    ),
                    (
                        "dirtiness",
                        self.t("Dirtiness", "Chơi tiểu xảo"),
                        hidden.dirtiness,
                    ),
                    (
                        "important_matches",
                        self.t("Important Matches", "Trận đấu lớn"),
                        hidden.important_matches,
                    ),
                    (
                        "injury_proneness",
                        self.t("Injury Proneness", "Dễ chấn thương"),
                        hidden.injury_proneness,
                    ),
                    (
                        "versatility",
                        self.t("Versatility", "Đa năng"),
                        hidden.versatility,
                    ),
                ];
                let mut card = div()
                    .flex_1()
                    .min_w(px(210.))
                    .p_2()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .px_2()
                            .pb_1()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(self.t("Hidden Attributes", "Chỉ số ẩn")),
                    );
                for (key, label, value) in rows {
                    card = card.child(self.live_rating_editable(
                        p_uid,
                        key.into(),
                        label.into(),
                        value,
                        false,
                        cx,
                    ));
                }
                secondary_row = secondary_row.child(card);
            }
            if let Some(personality) = editor.and_then(|values| values.personality()) {
                let rows = [
                    (
                        "adaptability",
                        self.t("Adaptability", "Thích nghi"),
                        personality.adaptability,
                    ),
                    (
                        "ambition",
                        self.t("Ambition", "Tham vọng"),
                        personality.ambition,
                    ),
                    (
                        "loyalty",
                        self.t("Loyalty", "Trung thành"),
                        personality.loyalty,
                    ),
                    (
                        "pressure",
                        self.t("Pressure", "Chịu áp lực"),
                        personality.pressure,
                    ),
                    (
                        "professionalism",
                        self.t("Professionalism", "Chuyên nghiệp"),
                        personality.professionalism,
                    ),
                    (
                        "sportsmanship",
                        self.t("Sportsmanship", "Tinh thần thể thao"),
                        personality.sportsmanship,
                    ),
                    (
                        "temperament",
                        self.t("Temperament", "Kiềm chế"),
                        personality.temperament,
                    ),
                    (
                        "controversy",
                        self.t("Controversy", "Gây tranh cãi"),
                        personality.controversy,
                    ),
                ];
                let mut card = div()
                    .flex_1()
                    .min_w(px(210.))
                    .p_2()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .px_2()
                            .pb_1()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(self.t("Personality", "Tính cách")),
                    );
                for (key, label, value) in rows {
                    card = card.child(self.live_rating_editable(
                        p_uid,
                        key.into(),
                        label.into(),
                        value,
                        false,
                        cx,
                    ));
                }
                secondary_row = secondary_row.child(card);
            }
            panel = panel.child(secondary_row);
        } else {
            panel = panel.child(self.t(
                "Exact ratings are not included in Realism mode.",
                "Không có chỉ số chính xác trong chế độ Realism.",
            ));
        }
        panel.into_any_element()
    }
}
