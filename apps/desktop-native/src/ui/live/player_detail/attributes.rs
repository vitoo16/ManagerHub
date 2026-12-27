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

        // Compact Live Ability & RCA Strip right above the Attributes matrix (FMRTE-style!)
        if let Some(values) = editor
            && let Some(ability) = values.ability()
        {
            let base_ca = i32::from(ability.current_ability);
            let base_pa = i32::from(ability.potential_ability);
            let cur_ca = self.live.draft_value(p_uid, "CA", base_ca);
            let cur_pa = self.live.draft_value(p_uid, "PA", base_pa);
            let live_rca = self
                .live
                .preview_ability(observation, player)
                .map(|(snap, _)| snap)
                .or_else(|| analysis::inspect_live_ability(roster, player, observation.build()));
            let rca_text = live_rca
                .as_ref()
                .and_then(|s| s.advisory_rca)
                .map_or_else(|| "—".to_owned(), |r| r.to_string());
            let rca_pos = live_rca
                .as_ref()
                .and_then(|s| s.rca_diagnostics.selected_position)
                .unwrap_or("—");

            let mini_step = |id: &'static str,
                             label: &'static str,
                             field: &'static str,
                             base: i32,
                             next: i32,
                             cx: &mut Context<Self>| {
                div()
                    .id(id)
                    .px_1()
                    .py(px(1.))
                    .rounded_sm()
                    .cursor_pointer()
                    .bg(cx.theme().muted)
                    .hover(|s| s.bg(cx.theme().accent))
                    .text_xs()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live
                            .set_draft_value(p_uid, field.into(), base, next, 1, 200);
                        cx.notify();
                    }))
                    .child(label)
            };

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
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div().text_color(cx.theme().muted_foreground).child("CA"),
                                    )
                                    .child(mini_step(
                                        "attr-ca-m",
                                        "−",
                                        "CA",
                                        base_ca,
                                        cur_ca - 1,
                                        cx,
                                    ))
                                    .child(
                                        div()
                                            .min_w(px(28.))
                                            .text_center()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(cx.theme().primary)
                                            .child(cur_ca.to_string()),
                                    )
                                    .child(mini_step(
                                        "attr-ca-p",
                                        "+",
                                        "CA",
                                        base_ca,
                                        cur_ca + 1,
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div().text_color(cx.theme().muted_foreground).child("PA"),
                                    )
                                    .child(mini_step(
                                        "attr-pa-m",
                                        "−",
                                        "PA",
                                        base_pa,
                                        cur_pa - 1,
                                        cx,
                                    ))
                                    .child(
                                        div()
                                            .min_w(px(28.))
                                            .text_center()
                                            .font_weight(FontWeight::BOLD)
                                            .child(cur_pa.to_string()),
                                    )
                                    .child(mini_step(
                                        "attr-pa-p",
                                        "+",
                                        "PA",
                                        base_pa,
                                        cur_pa + 1,
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div().text_color(cx.theme().muted_foreground).child("RCA"),
                                    )
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .child(format!("{rca_text} ({rca_pos})")),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .w(px(74.))
                                    .child(Input::new(&self.live.direct_ca_input).xsmall()),
                            )
                            .child(
                                Button::new("attr-ca-set")
                                    .xsmall()
                                    .outline()
                                    .label(self.t("Set CA", "Đặt CA"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let raw = this.live.direct_ca_input.read(cx).value();
                                        if let Ok(v) = raw.trim().parse::<i32>() {
                                            this.live.set_draft_value(
                                                p_uid,
                                                "CA".into(),
                                                base_ca,
                                                v.clamp(1, 200),
                                                1,
                                                200,
                                            );
                                            this.live.direct_ca_input.update(cx, |s, cx| {
                                                s.set_value("", window, cx);
                                            });
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                div()
                                    .w(px(74.))
                                    .child(Input::new(&self.live.direct_pa_input).xsmall()),
                            )
                            .child(
                                Button::new("attr-pa-set")
                                    .xsmall()
                                    .outline()
                                    .label(self.t("Set PA", "Đặt PA"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let raw = this.live.direct_pa_input.read(cx).value();
                                        if let Ok(v) = raw.trim().parse::<i32>() {
                                            this.live.set_draft_value(
                                                p_uid,
                                                "PA".into(),
                                                base_pa,
                                                v.clamp(1, 200),
                                                1,
                                                200,
                                            );
                                            this.live.direct_pa_input.update(cx, |s, cx| {
                                                s.set_value("", window, cx);
                                            });
                                            cx.notify();
                                        }
                                    })),
                            ),
                    ),
            );
        }

        if let Some(ratings) = roster.ratings(p_uid) {
            let ratings: Vec<_> = ratings.collect();
            let category_card = |category: AttributeCategory, cx: &mut Context<Self>| {
                let items: Vec<_> = ratings
                    .iter()
                    .filter(|(field, _)| field.category() == category)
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
                                let b1 = cat_items_for_boost.clone();
                                let b16 = cat_items_for_boost.clone();
                                let b20 = cat_items_for_boost;
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(2.))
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

            // Row 2: Goalkeeping | Hidden (5) | Personality (8)
            let mut secondary_row = div().flex().flex_wrap().items_start().gap_2().child(gk);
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
