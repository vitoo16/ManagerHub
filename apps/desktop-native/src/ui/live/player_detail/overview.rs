//! Live Player Overview tab (ability summary, RCA, strengths/weaknesses, biography, contract snapshot).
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
                                            self.t("Interactive · 1–200", "Tương tác · 1–200")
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
                                            self.t("Ceiling · 1–200", "Giới hạn · 1–200").into()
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
                                .child(div().text_xl().font_weight(FontWeight::BOLD).child(rem))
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
                                        .child(self.t("Observed profile RCA", "RCA từ chỉ số gốc")),
                                )
                                .child(div().text_xl().font_weight(FontWeight::BOLD).child(rca_val))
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
                );
            if let Some(v) = values.vitals() {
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
                        .py(px(1.))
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
                                        .min_w(px(64.))
                                        .text_center()
                                        .text_xs()
                                        .font_weight(if modified {
                                            FontWeight::BOLD
                                        } else {
                                            FontWeight::MEDIUM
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
                right_card = right_card
                    .child(stepper(
                        "live-rep-cur",
                        "current_reputation",
                        self.t("Current Reputation", "Danh tiếng hiện tại"),
                        i32::from(v.current_reputation),
                        100,
                        0,
                        10_000,
                        "",
                        cx,
                    ))
                    .child(stepper(
                        "live-rep-home",
                        "home_reputation",
                        self.t("Home Reputation", "Danh tiếng quốc nội"),
                        i32::from(v.home_reputation),
                        100,
                        0,
                        10_000,
                        "",
                        cx,
                    ))
                    .child(stepper(
                        "live-rep-world",
                        "world_reputation",
                        self.t("World Reputation", "Danh tiếng thế giới"),
                        i32::from(v.world_reputation),
                        100,
                        0,
                        10_000,
                        "",
                        cx,
                    ))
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
                    ));
            } else {
                right_card = right_card.child(property(
                    self.t("Vitals & Reputation", "Thể chất & Danh tiếng")
                        .into(),
                    self.missing_live().into(),
                    cx,
                ));
            }
            if let Some((strengths, weaknesses)) = sw {
                let fmt_list = |items: Vec<(&str, &str, u8)>| {
                    items
                        .into_iter()
                        .map(|(k, src, v)| format!("{} ({v})", self.live_attribute_label(k, src)))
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
                            self.t("Season summary", "Tổng kết mùa").into(),
                            self.missing_live().into(),
                            cx,
                        )),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Exact biography and ratings are withheld in Realism mode.",
                            "Thông tin tiểu sử và chỉ số chính xác được ẩn trong chế độ Realism.",
                        )),
                );
        }
        overview.into_any_element()
    }
}
