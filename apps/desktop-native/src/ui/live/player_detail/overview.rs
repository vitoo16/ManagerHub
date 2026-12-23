//! Live Player Overview tab: clean, scannable FM2013 dashboard (CA/PA/RCA KPI strip,
//! 7-tier colored Strengths & Weaknesses, Editable Body & International, Visual Reputation bars,
//! and Positions & Contract snapshot — zero technical noise).
use super::*;

impl AppView {
    pub(super) fn live_player_overview_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let roster = observation.roster();
        let editor = player.editor_values();
        let p_uid = player.uid();
        let mut overview = div().flex().flex_col().gap_3();

        if let Some(values) = editor {
            let rca_snapshot = analysis::inspect_live_ability(roster, player, observation.build());
            let sw = analysis::strengths_and_weaknesses(roster, player);

            // --- Row 1: 4 Crisp Ability KPI Cards ---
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
                            let cov = (snap.rca_diagnostics.observed_weight_coverage * 100.0)
                                .round() as u32;
                            let delta = snap
                                .ca_minus_advisory_rca
                                .map(|d| format!(" · Δ {:+}", d))
                                .unwrap_or_default();
                            (rca.to_string(), format!("{pos} · {cov}%{delta}"))
                        })
                    })
                    .unwrap_or_else(|| ("—".into(), String::new()));

                let step_btn = |id: &'static str,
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
                            this.live
                                .set_draft_value(p_uid, field.into(), base, next, 1, 200);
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
                                .min_w(px(155.))
                                .px_3()
                                .py_2()
                                .rounded(cx.theme().radius)
                                .bg(cx.theme().sidebar)
                                .border_1()
                                .border_color(cx.theme().primary.opacity(0.65))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t("Current Ability (CA)", "Năng lực (CA)")),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_2xl()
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
                                            "1–200".into()
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(155.))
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
                                                .text_2xl()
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
                                            self.t("Ceiling", "Trần tiềm năng").into()
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(110.))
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
                                        .child(self.t("Headroom", "Còn phát triển")),
                                )
                                .child(div().text_2xl().font_weight(FontWeight::BOLD).child(rem))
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
                                        .child(self.t("Estimated RCA", "RCA ước tính")),
                                )
                                .child(
                                    div()
                                        .text_2xl()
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

            // --- Row 2: Clean 2-Column Football Dashboard ---
            // Left Column: (A) Strengths & Weaknesses pills + (B) Body & International editable
            let mut left_col = div().flex_1().min_w(px(280.)).flex().flex_col().gap_3();

            if let Some((strengths, weaknesses)) = sw {
                let pill_row = |items: Vec<(&str, &str, u8)>, cx: &App| {
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .children(items.into_iter().map(|(k, src, v)| {
                            let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
                            let color: Hsla = attribute_tier(i64::from(v), false)
                                .map(|tier| rgb(palette[tier]).into())
                                .unwrap_or(cx.theme().foreground);
                            div()
                                .px_2()
                                .py(px(3.))
                                .rounded_sm()
                                .bg(cx.theme().muted)
                                .border_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_xs()
                                .child(
                                    div()
                                        .text_color(cx.theme().foreground)
                                        .child(self.live_attribute_label(k, src)),
                                )
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(color)
                                        .child(v.to_string()),
                                )
                        }))
                };
                left_col = left_col.child(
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
                            self.t("Key Strengths & Weaknesses", "Điểm mạnh & Điểm yếu nổi bật"),
                        ))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("Top Attributes", "Chỉ số nổi trội")),
                        )
                        .child(pill_row(strengths, cx))
                        .child(
                            div()
                                .pt_1()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("Areas to Watch", "Điểm hạn chế")),
                        )
                        .child(pill_row(weaknesses, cx)),
                );
            }

            let stepper = |id: &'static str,
                           key: &'static str,
                           label: &'static str,
                           base: i32,
                           step: i32,
                           min: i32,
                           max: i32,
                           suffix: &'static str,
                           cx: &mut Context<Self>| {
                let cur = self.live.draft_value(p_uid, key, base);
                let modified = cur != base;
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .py(px(2.))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(label),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new((id, 0usize))
                                    .xsmall()
                                    .ghost()
                                    .label("−")
                                    .disabled(cur <= min)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let next = (cur - step).clamp(min, max);
                                        this.live.set_draft_value(
                                            p_uid,
                                            key.into(),
                                            base,
                                            next,
                                            min,
                                            max,
                                        );
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .min_w(px(62.))
                                    .text_center()
                                    .text_xs()
                                    .font_weight(if modified {
                                        FontWeight::BOLD
                                    } else {
                                        FontWeight::SEMIBOLD
                                    })
                                    .text_color(if modified {
                                        cx.theme().primary
                                    } else {
                                        cx.theme().foreground
                                    })
                                    .child(if suffix.is_empty() {
                                        format!("{cur}")
                                    } else {
                                        format!("{cur}{suffix}")
                                    }),
                            )
                            .child(
                                Button::new((id, 1usize))
                                    .xsmall()
                                    .ghost()
                                    .label("+")
                                    .disabled(cur >= max)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let next = (cur + step).clamp(min, max);
                                        this.live.set_draft_value(
                                            p_uid,
                                            key.into(),
                                            base,
                                            next,
                                            min,
                                            max,
                                        );
                                        cx.notify();
                                    })),
                            ),
                    )
            };

            if let Some(v) = values.vitals() {
                left_col = left_col.child(
                    div()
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
                                    "Body & International (Editable)",
                                    "Thể hình & ĐTQG (Chỉnh trực tiếp)",
                                )),
                        )
                        .child(stepper(
                            "live-height",
                            "height_cm",
                            self.t("Height", "Chiều cao"),
                            i32::from(v.height_cm),
                            1,
                            0,
                            250,
                            " cm",
                            cx,
                        ))
                        .child(stepper(
                            "live-weight",
                            "weight_kg",
                            self.t("Weight", "Cân nặng"),
                            i32::from(v.weight_kg),
                            1,
                            0,
                            200,
                            " kg",
                            cx,
                        ))
                        .child(stepper(
                            "live-int-caps",
                            "int_caps",
                            self.t("Senior Caps", "Trận ĐTQG"),
                            i32::from(v.int_caps),
                            1,
                            0,
                            255,
                            "",
                            cx,
                        ))
                        .child(stepper(
                            "live-int-goals",
                            "int_goals",
                            self.t("Senior Goals", "Bàn ĐTQG"),
                            i32::from(v.int_goals),
                            1,
                            0,
                            255,
                            "",
                            cx,
                        ))
                        .child(stepper(
                            "live-u21-caps",
                            "u21_caps",
                            self.t("U21 Caps", "Trận U21"),
                            i32::from(v.u21_caps),
                            1,
                            0,
                            255,
                            "",
                            cx,
                        ))
                        .child(stepper(
                            "live-u21-goals",
                            "u21_goals",
                            self.t("U21 Goals", "Bàn U21"),
                            i32::from(v.u21_goals),
                            1,
                            0,
                            255,
                            "",
                            cx,
                        )),
                );
            }

            // Right Column: (A) Reputation visual bar card + (B) Positions & Contract snapshot
            let mut right_col = div().flex_1().min_w(px(280.)).flex().flex_col().gap_3();

            if let Some(v) = values.vitals() {
                let rep_row = |id: &'static str,
                               key: &'static str,
                               label: &'static str,
                               base: i32,
                               cx: &mut Context<Self>| {
                    let cur = self.live.draft_value(p_uid, key, base);
                    let pct = (f32::from(cur.clamp(0, 10_000) as i16) / 10_000.0).clamp(0.0, 1.0);
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(stepper(id, key, label, base, 100, 0, 10_000, "", cx))
                        .child(
                            div()
                                .w_full()
                                .h(px(5.))
                                .rounded_full()
                                .bg(cx.theme().muted)
                                .overflow_hidden()
                                .child(div().h_full().w(relative(pct)).bg(cx.theme().primary)),
                        )
                };
                right_col =
                    right_col.child(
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
                                self.t("Reputation (0 – 10,000)", "Danh tiếng (0 – 10.000)"),
                            ))
                            .child(rep_row(
                                "live-rep-cur",
                                "current_reputation",
                                self.t("Current Reputation", "Danh tiếng hiện tại"),
                                i32::from(v.current_reputation),
                                cx,
                            ))
                            .child(rep_row(
                                "live-rep-home",
                                "home_reputation",
                                self.t("Home Reputation", "Danh tiếng quốc nội"),
                                i32::from(v.home_reputation),
                                cx,
                            ))
                            .child(rep_row(
                                "live-rep-world",
                                "world_reputation",
                                self.t("World Reputation", "Danh tiếng thế giới"),
                                i32::from(v.world_reputation),
                                cx,
                            )),
                    );
            }

            // Positions & Quick Navigation Card
            let mut playable: Vec<(String, u8)> = roster
                .familiarity(p_uid)
                .map(|iter| {
                    iter.filter(|(_, val)| *val >= 10)
                        .map(|(def, val)| (def.native_code().to_owned(), val))
                        .collect()
                })
                .unwrap_or_default();
            playable.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

            let mut summary_card = div()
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
                        .child(self.t("Positions & Contract", "Vị trí & Hợp đồng")),
                );
            if !playable.is_empty() {
                summary_card = summary_card.child(div().flex().flex_wrap().gap_1().children(
                    playable.into_iter().map(|(code, val)| {
                        let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
                        let color: Hsla = attribute_tier(i64::from(val), true)
                            .map(|tier| rgb(palette[tier]).into())
                            .unwrap_or(cx.theme().foreground);
                        div()
                            .px_2()
                            .py(px(2.))
                            .rounded_sm()
                            .bg(cx.theme().muted)
                            .border_1()
                            .border_color(cx.theme().border)
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_xs()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(code))
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(color)
                                    .child(val.to_string()),
                            )
                    }),
                ));
            }
            summary_card = summary_card
                .child(property(
                    self.t("Club", "Câu lạc bộ").into(),
                    player
                        .club()
                        .map(|c| c.club().name().to_owned())
                        .unwrap_or_else(|| self.t("Free Agent / Unlinked", "Tự do").into()),
                    cx,
                ))
                .child(property(
                    self.t("Birth Date", "Ngày sinh").into(),
                    values
                        .birth_date()
                        .map(|d| d.to_string())
                        .unwrap_or_else(|| self.missing_live().into()),
                    cx,
                ))
                .child(property(
                    self.t("Nationality", "Quốc tịch").into(),
                    values
                        .primary_nation()
                        .map(|n| n.name().to_owned())
                        .unwrap_or_else(|| self.missing_live().into()),
                    cx,
                ))
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("overview-go-attributes")
                                .xsmall()
                                .primary()
                                .label(self.t("Edit All Attributes →", "Chỉnh toàn bộ chỉ số →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.tab = LiveTab::Attributes;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("overview-go-tactics")
                                .xsmall()
                                .outline()
                                .label(self.t("Roles & Pitch →", "Vai trò & Vị trí →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.tab = LiveTab::Tactics;
                                    if let Some(Admission::Observed(obs)) = &this.live_admission
                                        && let Some(uid) = this.live.selected
                                    {
                                        this.live.analysis.sync_dev_player(
                                            analysis::analysis_key(obs),
                                            obs.roster(),
                                            uid,
                                        );
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("overview-go-contract")
                                .xsmall()
                                .outline()
                                .label(self.t("Contract Details →", "Chi tiết hợp đồng →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.tab = LiveTab::Contract;
                                    this.sync_live_queries(cx);
                                    cx.notify();
                                })),
                        ),
                );
            right_col = right_col.child(summary_card);

            overview = overview.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .child(left_col)
                    .child(right_col),
            );
        } else {
            // Realism (Public) mode — strictly preserves mode isolation.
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
                        .child(property(
                            self.t("Club", "Câu lạc bộ").into(),
                            player
                                .club()
                                .map(|c| c.club().name().to_owned())
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property("UID".into(), player.uid().to_string(), cx)),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Exact biography, vitals, and ratings are hidden in Realism mode. Switch to Editor mode in the top bar to view & edit.",
                            "Tiểu sử, thể hình và chỉ số chính xác được ẩn ở chế độ Công khai. Chuyển sang Chế độ Editor trên thanh công cụ để xem & chỉnh sửa.",
                        )),
                );
        }

        overview.into_any_element()
    }
}
