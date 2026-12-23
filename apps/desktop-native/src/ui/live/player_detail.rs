//! Live Player profile view (Overview, Attributes, Tactics, Compare, Season, Contract tabs).
use super::*;

impl AppView {
    pub(super) fn live_player_detail(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let editor = player.editor_values();
        let tabs = [
            LiveTab::Overview,
            LiveTab::Attributes,
            LiveTab::Tactics,
            LiveTab::Compare,
            LiveTab::Season,
            LiveTab::Contract,
        ];
        let content = match self.live.tab {
            _ if self.live.queries.projection_pending() => div().into_any_element(),
            LiveTab::Overview => {
                let p_uid = player.uid();
                let mut overview = div().flex().flex_col().gap_3();
                if let Some(values) = editor {
                    let rca_snapshot =
                        analysis::inspect_live_ability(roster, player, observation.build());
                    let sw = analysis::strengths_and_weaknesses(roster, player);
                    if let Some(ability) = values.ability() {
                        let base_ca = i32::from(ability.current_ability);
                        let base_pa = i32::from(ability.potential_ability);
                        let cur_ca = self.live.draft_value(p_uid, "CA", base_ca);
                        let cur_pa = self.live.draft_value(p_uid, "PA", base_pa);
                        let ca_mod = cur_ca != base_ca;
                        let pa_mod = cur_pa != base_pa;
                        let rem = if cur_pa > 0 {
                            format!("{:+}", cur_pa - cur_ca)
                        } else {
                            "—".into()
                        };
                        let (rca_val, rca_sub) = rca_snapshot
                            .as_ref()
                            .and_then(|snap| {
                                snap.advisory_rca.map(|rca| {
                                    let pos = snap.rca_diagnostics.selected_position.unwrap_or("—");
                                    let cov =
                                        (snap.rca_diagnostics.observed_weight_coverage * 100.0)
                                            .round() as u32;
                                    let delta = snap
                                        .ca_minus_advisory_rca
                                        .map(|d| format!(" · Δ {:+}", d))
                                        .unwrap_or_default();
                                    (rca.to_string(), format!("{pos} · {cov}%{delta}"))
                                })
                            })
                            .unwrap_or_else(|| ("—".into(), String::new()));
                        let step_btn =
                            |id: &'static str,
                             label: &'static str,
                             field: &'static str,
                             base: i32,
                             next: i32,
                             cx: &mut Context<Self>| {
                                div()
                                    .id(id)
                                    .px_1()
                                    .py(px(2.))
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(cx.theme().muted)
                                    .hover(|s| s.bg(cx.theme().accent))
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.set_draft_value(
                                            p_uid,
                                            field.into(),
                                            base,
                                            next,
                                            1,
                                            200,
                                        );
                                        cx.notify();
                                    }))
                                    .child(label)
                            };
                        overview = overview.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(150.))
                                        .px_3()
                                        .py_2()
                                        .rounded(cx.theme().radius)
                                        .bg(cx.theme().sidebar)
                                        .border_1()
                                        .border_color(cx.theme().primary.opacity(0.6))
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(
                                                    self.t("Current Ability (CA)", "Năng lực (CA)"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_xl()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(cx.theme().primary)
                                                        .child(cur_ca.to_string()),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(step_btn(
                                                            "ca-m5",
                                                            "-5",
                                                            "CA",
                                                            base_ca,
                                                            cur_ca - 5,
                                                            cx,
                                                        ))
                                                        .child(step_btn(
                                                            "ca-m1",
                                                            "−",
                                                            "CA",
                                                            base_ca,
                                                            cur_ca - 1,
                                                            cx,
                                                        ))
                                                        .child(step_btn(
                                                            "ca-p1",
                                                            "+",
                                                            "CA",
                                                            base_ca,
                                                            cur_ca + 1,
                                                            cx,
                                                        ))
                                                        .child(step_btn(
                                                            "ca-p5",
                                                            "+5",
                                                            "CA",
                                                            base_ca,
                                                            cur_ca + 5,
                                                            cx,
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(if ca_mod {
                                                    format!(
                                                        "{} {base_ca} → {cur_ca}",
                                                        self.t("Draft:", "Nháp:")
                                                    )
                                                } else {
                                                    self.t(
                                                        "Interactive · 1–200",
                                                        "Tương tác · 1–200",
                                                    )
                                                    .into()
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(150.))
                                        .px_3()
                                        .py_2()
                                        .rounded(cx.theme().radius)
                                        .bg(cx.theme().sidebar)
                                        .border_1()
                                        .border_color(if pa_mod {
                                            cx.theme().primary
                                        } else {
                                            cx.theme().border
                                        })
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(self.t("Potential (PA)", "Tiềm năng (PA)")),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_xl()
                                                        .font_weight(FontWeight::BOLD)
                                                        .child(cur_pa.to_string()),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(step_btn(
                                                            "pa-m5",
                                                            "-5",
                                                            "PA",
                                                            base_pa,
                                                            cur_pa - 5,
                                                            cx,
                                                        ))
                                                        .child(step_btn(
                                                            "pa-m1",
                                                            "−",
                                                            "PA",
                                                            base_pa,
                                                            cur_pa - 1,
                                                            cx,
                                                        ))
                                                        .child(step_btn(
                                                            "pa-p1",
                                                            "+",
                                                            "PA",
                                                            base_pa,
                                                            cur_pa + 1,
                                                            cx,
                                                        ))
                                                        .child(step_btn(
                                                            "pa-p5",
                                                            "+5",
                                                            "PA",
                                                            base_pa,
                                                            cur_pa + 5,
                                                            cx,
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(if pa_mod {
                                                    format!(
                                                        "{} {base_pa} → {cur_pa}",
                                                        self.t("Draft:", "Nháp:")
                                                    )
                                                } else {
                                                    self.t("Ceiling · 1–200", "Giới hạn · 1–200")
                                                        .into()
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(120.))
                                        .px_3()
                                        .py_2()
                                        .rounded(cx.theme().radius)
                                        .bg(cx.theme().sidebar)
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(self.t("Remaining", "Còn lại")),
                                        )
                                        .child(
                                            div()
                                                .text_xl()
                                                .font_weight(FontWeight::BOLD)
                                                .child(rem),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("PA − CA"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(140.))
                                        .px_3()
                                        .py_2()
                                        .rounded(cx.theme().radius)
                                        .bg(cx.theme().sidebar)
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(self.t(
                                                    "Observed profile RCA",
                                                    "RCA từ chỉ số gốc",
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_xl()
                                                .font_weight(FontWeight::BOLD)
                                                .child(rca_val),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(rca_sub),
                                        ),
                                ),
                        );
                    }
                    let left_card = div()
                        .flex_1()
                        .min_w_0()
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
                                .pb_1()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.t("Profile & Club", "Hồ sơ & CLB")),
                        )
                        .child(property(
                            self.t("Club link", "Liên kết CLB").into(),
                            self.live_club_text(player),
                            cx,
                        ))
                        .child(property(
                            self.t("Relation", "Quan hệ").into(),
                            self.live_link_description(player),
                            cx,
                        ))
                        .child(property(
                            self.t("Birth date", "Ngày sinh").into(),
                            values
                                .birth_date()
                                .map(|d| d.to_string())
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t("Age", "Tuổi").into(),
                            values
                                .calendar_age(observation.candidate_game_date())
                                .map(|a| a.to_string())
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t("Nationality", "Quốc tịch").into(),
                            values
                                .primary_nation()
                                .map(|n| format!("{} · UID {}", n.name(), n.uid()))
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t("Season summary", "Tổng kết mùa").into(),
                            self.missing_live().into(),
                            cx,
                        ));
                    let mut right_card = div()
                        .flex_1()
                        .min_w_0()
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
                                .pb_1()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.t(
                                    "Vitals, Reputation & Analysis",
                                    "Thể chất, Danh tiếng & Phân tích",
                                )),
                        )
                        .child(property(
                            self.t("Height / Weight", "Chiều cao / Cân nặng").into(),
                            values
                                .vitals()
                                .map(|v| format!("{} cm / {} kg", v.height_cm, v.weight_kg))
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t(
                                "Reputation (Cur / Home / World)",
                                "Danh tiếng (HT / QN / TG)",
                            )
                            .into(),
                            values
                                .vitals()
                                .map(|v| {
                                    format!(
                                        "{} / {} / {}",
                                        v.current_reputation, v.home_reputation, v.world_reputation
                                    )
                                })
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t(
                                "Int Caps / Goals (Senior · U21)",
                                "Trận / Bàn ĐTQG (ĐTQG · U21)",
                            )
                            .into(),
                            values
                                .vitals()
                                .map(|v| {
                                    format!(
                                        "{} / {} · U21 {} / {}",
                                        v.int_caps, v.int_goals, v.u21_caps, v.u21_goals
                                    )
                                })
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ));
                    if let Some((strengths, weaknesses)) = sw {
                        let fmt_list = |items: Vec<(&str, &str, u8)>| {
                            items
                                .into_iter()
                                .map(|(k, src, v)| {
                                    format!("{} ({v})", self.live_attribute_label(k, src))
                                })
                                .collect::<Vec<_>>()
                                .join(" · ")
                        };
                        right_card = right_card
                            .child(property(
                                self.t("Top 3 strengths", "3 điểm mạnh nhất").into(),
                                fmt_list(strengths),
                                cx,
                            ))
                            .child(property(
                                self.t("Top 3 weaknesses", "3 điểm yếu nhất").into(),
                                fmt_list(weaknesses),
                                cx,
                            ));
                    }
                    overview = overview.child(
                        div()
                            .flex()
                            .items_start()
                            .gap_3()
                            .child(left_card)
                            .child(right_card),
                    );
                } else {
                    overview = overview
                        .child(
                            div()
                                .p_3()
                                .rounded(cx.theme().radius)
                                .bg(cx.theme().sidebar)
                                .border_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(property("UID".into(), player.uid().to_string(), cx))
                                .child(property(self.t("Club link", "Liên kết CLB").into(), self.live_club_text(player), cx))
                                .child(property(self.t("Relation", "Quan hệ").into(), self.live_link_description(player), cx))
                                .child(property(self.t("Season summary", "Tổng kết mùa").into(), self.missing_live().into(), cx)),
                        )
                        .child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                            self.t("Exact biography and ratings are withheld in Realism mode.", "Thông tin tiểu sử và chỉ số chính xác được ẩn trong chế độ Realism.")));
                }
                overview.into_any_element()
            }
            LiveTab::Attributes => {
                let p_uid = player.uid();
                let mut panel = div().flex().flex_col().gap_3();
                if let Some(ratings) = roster.ratings(p_uid) {
                    let ratings: Vec<_> = ratings.collect();
                    panel = panel.child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                        self.t("Interactive 1–20 attribute editor (draft overlay). Click − / + to adjust any rating.",
                            "Trình chỉnh chỉ số 1–20 tương tác (bản nháp). Bấm − / + để thay đổi trực tiếp bất kỳ chỉ số nào.")));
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
                        let mut card = div()
                            .flex_1()
                            .min_w_0()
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
                                    .pb_1()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.live_category_label(category)),
                            );
                        for (key, label, value) in items {
                            card = card.child(
                                self.live_rating_editable(p_uid, key, label, value, false, cx),
                            );
                        }
                        card
                    };
                    let tech = category_card(AttributeCategory::Technical, cx);
                    let mental = category_card(AttributeCategory::Mental, cx);
                    let physical = category_card(AttributeCategory::Physical, cx);
                    let gk = category_card(AttributeCategory::Goalkeeping, cx);
                    panel = panel.child(
                        div()
                            .flex()
                            .items_start()
                            .gap_3()
                            .child(tech)
                            .child(mental)
                            .child(physical),
                    );
                    let mut secondary_row = div().flex().items_start().gap_3().child(gk);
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
                            .min_w_0()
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
                                    .pb_1()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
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
                            .min_w_0()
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
                                    .pb_1()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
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
            LiveTab::Tactics => {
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
                    let active_val =
                        self.live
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
                        let val =
                            self.live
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
                                this.edit_player_rating(
                                    p_uid,
                                    key.clone(),
                                    i32::from(base),
                                    target_val,
                                    0,
                                );
                                cx.notify();
                            }))
                    };
                    let mut strong_pills = Vec::new();
                    for (code, base) in &pos_map {
                        let v =
                            self.live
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
                                            format!(
                                                "{} ({active_code})",
                                                pos_full_name(&active_code)
                                            ),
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
                                                        .bg(cx.theme().primary.opacity(
                                                            if self.dark { 0.2 } else { 0.12 },
                                                        ))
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
                                                        .bg(cx.theme().danger.opacity(
                                                            if self.dark { 0.2 } else { 0.12 },
                                                        ))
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
            LiveTab::Compare => self
                .live_player_compare_tab(observation, player, cx)
                .into_any_element(),
            LiveTab::Season => {
                let mut season_box = div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.live_player_season_stats(player, cx));
                if let Some(values) = editor
                    && let Some(v) = values.vitals()
                {
                    season_box =
                        season_box.child(
                            div()
                                .p_3()
                                .rounded(cx.theme().radius)
                                .bg(cx.theme().sidebar)
                                .border_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                    self.t(
                                        "Career International Record (Historical)",
                                        "Thành tích ĐTQG (Lịch sử sự nghiệp)",
                                    ),
                                ))
                                .child(property(
                                    self.t("Senior Caps / Goals", "Trận / Bàn ĐTQG").into(),
                                    format!("{} / {}", v.int_caps, v.int_goals),
                                    cx,
                                ))
                                .child(property(
                                    self.t("U21 Caps / Goals", "Trận / Bàn U21").into(),
                                    format!("{} / {}", v.u21_caps, v.u21_goals),
                                    cx,
                                )),
                        );
                }
                season_box
                    .child(self.live_season_stats(StatKind::Player, cx))
                    .into_any_element()
            }
            LiveTab::Contract => self
                .live_player_contracts(observation, player, cx)
                .into_any_element(),
        };
        let p_uid = player.uid();
        let draft_count = self.live.player_draft_count(p_uid);
        let has_fitness_preset = self
            .live
            .draft_edits
            .contains_key(&(p_uid, "fitness:condition".into()));
        let club_name = player.club().map(|c| c.club().name().to_owned());
        let club_uid_link = player
            .club()
            .filter(|link| {
                roster
                    .clubs()
                    .club(link.club().uid())
                    .is_some_and(|club| club.club() == link.club())
            })
            .map(|link| link.club().uid());
        let age_nation = editor.and_then(|v| {
            let age = v.calendar_age(observation.candidate_game_date());
            let nat = v.primary_nation().map(|n| n.name().to_owned());
            match (age, nat) {
                (Some(a), Some(n)) => Some(format!("{a} {} · {n}", self.t("yo", "tuổi"))),
                (Some(a), None) => Some(format!("{a} {}", self.t("yo", "tuổi"))),
                (None, Some(n)) => Some(n),
                (None, None) => None,
            }
        });
        let identity_card = profiles::identity_surface(cx)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .child(player.name().to_owned()),
                    )
                    .when_some(club_name, |row, cname| {
                        row.child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded_sm()
                                .bg(cx
                                    .theme()
                                    .primary
                                    .opacity(if self.dark { 0.18 } else { 0.12 }))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().primary)
                                .child(cname),
                        )
                    })
                    .when_some(age_nation, |row, meta| {
                        row.child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded_sm()
                                .bg(cx.theme().muted)
                                .text_xs()
                                .text_color(cx.theme().foreground)
                                .child(meta),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "UID #{p_uid} · {}",
                                if player.kind() == CandidateKind::PlayerStaff {
                                    self.t("Player & staff", "Cầu thủ kiêm nhân sự")
                                } else {
                                    self.t("Player", "Cầu thủ")
                                }
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("player-preset-max-fitness")
                            .disabled(roster.mode() != ObservationMode::EditorPreview)
                            .small()
                            .outline()
                            .label(self.t("Max Fitness & Sharpness", "Max Thể lực & Phong độ"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.apply_player_fitness_preset(p_uid);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("player-preset-renew-header")
                            .disabled(roster.mode() != ObservationMode::EditorPreview)
                            .small()
                            .outline()
                            .label(self.t("Review renewal", "Xem gia hạn"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.tab = LiveTab::Contract;
                                this.sync_live_queries(cx);
                                cx.notify();
                            })),
                    )
                    .when_some(club_uid_link, |bar, c_uid| {
                        bar.child(
                            Button::new("live-open-linked-club")
                                .small()
                                .outline()
                                .label(self.t("Open Club", "Mở CLB"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_club(c_uid);
                                    cx.notify();
                                })),
                        )
                    })
                    .when(roster.staff(p_uid).is_some(), |bar| {
                        bar.child(
                            Button::new("live-open-staff-facet")
                                .small()
                                .outline()
                                .label(self.t("Staff Profile", "Hồ sơ nhân sự"))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_staff(p_uid);
                                    cx.notify();
                                })),
                        )
                    }),
            );
        let header = div().min_w_0().flex().flex_col().gap_2()
            .child(identity_card)
            .when(has_fitness_preset, |root| {
                let cond = self.live.draft_value(p_uid, "fitness:condition", 100);
                let sharp = self.live.draft_value(p_uid, "fitness:sharpness", 100);
                let morale = self.live.draft_value(p_uid, "fitness:morale", 20);
                let jade = self.live.draft_value(p_uid, "fitness:jadedness", 0);
                root.child(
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
                        .gap_4()
                        .text_xs()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().primary)
                                .child(self.t(
                                    "Condition & Sharpness Preset:",
                                    "Preset Thể lực & Phong độ:",
                                )),
                        )
                        .child(format!("{}: {cond}%", self.t("Condition", "Thể lực")))
                        .child(format!("{}: {sharp}%", self.t("Match Sharpness", "Phong độ trận")))
                        .child(format!("{}: {morale}/20", self.t("Morale", "Tinh thần")))
                        .child(format!("{}: {jade}", self.t("Jadedness", "Mệt mỏi"))),
                )
            })
            .when(self.live.review.history.has(p_uid), |root| root.child(self.undo_draft_button(cx)))
            .when(draft_count > 0, |root| {
                let can_review = roster.mode() == ObservationMode::EditorPreview
                    && player.kind() == CandidateKind::Player && !observation.ticket().expired();
                let root = if can_review && self.live.review.unverified(p_uid) {
                    root.child(div().text_sm().text_color(cx.theme().danger).child(self.t(
                        "CA estimate paused. FM inputs could not be verified, including unrounded values and other fields. Draft kept. Check again with Ctrl+S.",
                        "Tạm dừng ước tính CA vì chưa xác minh được dữ liệu FM, kể cả giá trị chưa làm tròn và các trường khác. Đã giữ bản nháp. Nhấn Ctrl+S để kiểm tra lại.",
                    )))
                } else if can_review && matches!(self.live.tab, LiveTab::Overview | LiveTab::Attributes | LiveTab::Tactics)
                    && let Some((preview,decision)) = self.live.preview_ability(observation, player)
                {
                    root.child(self.ability_preview_card(p_uid, &preview, decision, cx))
                } else {
                    root
                };
                let title = format!("{} ({draft_count})", self.t("Local changes", "Thay đổi cục bộ"));
                let (root, heading) = if can_review && let Some(table) = self.live_field_review(p_uid, cx) {
                    (root.child(table), title)
                } else {
                    let summary = self.local_draft_summary(p_uid, draft_count);
                    (root, format!("{title} · {summary}"))
                };
                root.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().primary.opacity(if self.dark { 0.14 } else { 0.10 }))
                        .border_1()
                        .border_color(cx.theme().primary.opacity(0.6))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().primary)
                                        .child(heading),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t(
                                            "Local draft only. Switching career or disconnecting clears these changes.",
                                            "Bản nháp cục bộ. Khi đổi phiên hoặc ngắt kết nối, các thay đổi này sẽ bị xóa.",
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .when(draft_count > 0, |bar| {
                                    bar.child(
                                        Button::new("save-player-drafts")
                                            .small()
                                            .primary()
                                            .disabled(self.live.review.pending() || self.busy)
                                            .label(self.t("Review (Ctrl+S)", "Kiểm tra (Ctrl+S)"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.check_live_apply(cx);
                                            })),
                                    )
                                })
                                .child(
                                    Button::new("reset-player-drafts")
                                        .small()
                                        .outline()
                                        .label(self.t("Clear local overrides", "Xóa điều chỉnh cục bộ"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.clear_player_all_edits(p_uid);
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(tabs.into_iter().enumerate().map(|(i, tab)| {
                        let button = Button::new(("live-profile-tab", i))
                            .small()
                            .label(self.live_tab_label(tab))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.stats.cancel();
                                this.live.tab = tab;
                                if tab == LiveTab::Season {
                                    this.ensure_live_layouts(cx);
                                } else if tab == LiveTab::Tactics
                                    && let Some(Admission::Observed(obs)) = &this.live_admission
                                    && let Some(uid) = this.live.selected
                                {
                                    this.live.analysis.sync_dev_player(
                                        analysis::analysis_key(obs),
                                        obs.roster(),
                                        uid,
                                    );
                                }
                                cx.notify();
                            }));
                        profiles::section_button(button, self.live.tab == tab, cx)
                    })),
            );
        profiles::profile_frame(
            "live-player-profile",
            p_uid,
            self.live.tab as usize,
            compact || draft_count > 0,
            header,
            content,
        )
    }
}
