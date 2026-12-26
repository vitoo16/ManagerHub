//! Live Player Overview ("Information") tab — FMRTE-inspired 3-column spatial layout
//! in ManagerHub's native GPUI Kit design system. Every core player fact (Bio, Positions,
//! Height/Weight, CA/PA/RCA, 3 Reputations, Contract, Int'l Caps, Strengths) is scannable
//! at a single glance without scrolling.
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

        let Some(values) = editor else {
            // Realism (Public) mode — strictly preserves mode isolation.
            return div()
                .flex()
                .flex_col()
                .gap_3()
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
                            "Exact biography, vitals, ability, and ratings are hidden in Realism mode. Switch to Editor mode in the top bar to view & edit.",
                            "Tiểu sử, thể hình, CA/PA và chỉ số chính xác được ẩn ở chế độ Công khai. Chuyển sang Chế độ Editor trên thanh công cụ để xem & chỉnh sửa.",
                        )),
                )
                .into_any_element();
        };

        let rca_snapshot = analysis::inspect_live_ability(roster, player, observation.build());
        let sw = analysis::strengths_and_weaknesses(roster, player);
        let club_uid_link = player
            .club()
            .filter(|link| {
                roster
                    .clubs()
                    .club(link.club().uid())
                    .is_some_and(|club| club.club() == link.club())
            })
            .map(|link| link.club().uid());

        // Compact reusable inline stepper row (`label | − value +`)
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
                .border_b_1()
                .border_color(cx.theme().border.opacity(0.45))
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
                                .min_w(px(58.))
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

        let card_shell = |title: &'static str, cx: &App| {
            div()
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
                        .pb_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().primary)
                        .child(title),
                )
        };

        let kv_row = |label: &'static str, value: String, bold: bool, cx: &App| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .py(px(2.))
                .border_b_1()
                .border_color(cx.theme().border.opacity(0.45))
                .text_xs()
                .child(div().text_color(cx.theme().muted_foreground).child(label))
                .child(
                    div()
                        .font_weight(if bold {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(cx.theme().foreground)
                        .child(value),
                )
        };

        // =========================================================================
        // COLUMN 1 — PERSONAL INFORMATION & BIOGRAPHY (FMRTE Left Column)
        // =========================================================================
        let age_dob = match (
            values.calendar_age(observation.candidate_game_date()),
            values.birth_date(),
        ) {
            (Some(a), Some(d)) => format!("{a} {} ({d})", self.t("yo", "tuổi")),
            (Some(a), None) => format!("{a} {}", self.t("yo", "tuổi")),
            (None, Some(d)) => d.to_string(),
            (None, None) => self.missing_live().to_owned(),
        };
        let foot_summary: String = roster
            .ratings(p_uid)
            .and_then(|iter| {
                let mut left = None;
                let mut right = None;
                for (def, val) in iter {
                    match def.key() {
                        "leftFoot" => {
                            left = Some(self.live.draft_value(p_uid, "leftFoot", i32::from(val)))
                        }
                        "rightFoot" => {
                            right = Some(self.live.draft_value(p_uid, "rightFoot", i32::from(val)))
                        }
                        _ => {}
                    }
                }
                match (left, right) {
                    (Some(l), Some(r)) => Some(format!(
                        "{} {l} / {} {r}",
                        self.t("L", "Trái"),
                        self.t("R", "Phải")
                    )),
                    _ => None,
                }
            })
            .unwrap_or_else(|| self.missing_live().into());

        let mut playable: Vec<(String, u8)> = roster
            .familiarity(p_uid)
            .map(|iter| {
                iter.filter(|(_, val)| *val >= 10)
                    .map(|(def, val)| (def.native_code().to_owned(), val))
                    .collect()
            })
            .unwrap_or_default();
        playable.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let mut col1_info = card_shell(self.t("PERSONAL INFORMATION", "THÔNG TIN CÁ NHÂN"), cx)
            .child(kv_row(
                self.t("Full Name", "Họ tên"),
                player.name().to_owned(),
                true,
                cx,
            ))
            .child(kv_row(
                self.t("Age / Birth Date", "Tuổi / Ngày sinh"),
                age_dob,
                true,
                cx,
            ))
            .child(kv_row(
                self.t("Nationality", "Quốc tịch"),
                values
                    .primary_nation()
                    .map(|n| n.name().to_owned())
                    .unwrap_or_else(|| self.missing_live().into()),
                false,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .py(px(2.))
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
                    .text_xs()
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t("Club", "Câu lạc bộ")),
                    )
                    .child(if let Some(c_uid) = club_uid_link {
                        Button::new("info-open-club")
                            .xsmall()
                            .ghost()
                            .label(format!(
                                "{} ↗",
                                player.club().map(|c| c.club().name()).unwrap_or_default()
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.open_club(c_uid);
                                cx.notify();
                            }))
                            .into_any_element()
                    } else {
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(
                                player
                                    .club()
                                    .map(|c| c.club().name().to_owned())
                                    .unwrap_or_else(|| self.t("Free Agent", "Tự do").into()),
                            )
                            .into_any_element()
                    }),
            )
            .child(kv_row(
                self.t("Foot Ability", "Chân thuận"),
                foot_summary,
                false,
                cx,
            ));

        if let Some(v) = values.vitals() {
            col1_info = col1_info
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
                ));
        }

        if !playable.is_empty() {
            let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
            col1_info = col1_info
                .child(
                    div()
                        .pt_1()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t("Positions (Familiarity ≥ 10)", "Vị trí thi đấu (≥ 10)")),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .children(playable.into_iter().map(|(code, val)| {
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
                        })),
                );
        }

        let col1 = div()
            .flex_1()
            .min_w(px(230.))
            .flex()
            .flex_col()
            .gap_2()
            .child(col1_info);

        // =========================================================================
        // COLUMN 2 — ABILITY (CA / PA / RCA) & REPUTATIONS (FMRTE Center Column)
        // =========================================================================
        let mut col2 = div().flex_1().min_w(px(250.)).flex().flex_col().gap_2();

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
            let (rca_num, rca_meta) = rca_snapshot
                .as_ref()
                .and_then(|snap| {
                    snap.advisory_rca.map(|rca| {
                        let pos = snap.rca_diagnostics.selected_position.unwrap_or("—");
                        let delta = snap
                            .ca_minus_advisory_rca
                            .map(|d| format!("Δ{d:+}"))
                            .unwrap_or_default();
                        (rca, format!("{pos} {delta}"))
                    })
                })
                .map_or_else(
                    || ("—".to_owned(), String::new()),
                    |(r, m)| (r.to_string(), m),
                );
            let step_btn = |id: &'static str,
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
                    .text_color(cx.theme().foreground)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live
                            .set_draft_value(p_uid, field.into(), base, next, 1, 200);
                        cx.notify();
                    }))
                    .child(label)
            };

            let ability_card = card_shell(
                self.t("ABILITY (CA / PA / RCA)", "NĂNG LỰC (CA / PA / RCA)"),
                cx,
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .py(px(2.))
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Current Ability", "Năng lực (CA)")),
                            )
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if ca_mod {
                                        cx.theme().primary
                                    } else {
                                        cx.theme().foreground
                                    })
                                    .child(cur_ca.to_string()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(step_btn("ca-m5", "-5", "CA", base_ca, cur_ca - 5, cx))
                            .child(step_btn("ca-m1", "−", "CA", base_ca, cur_ca - 1, cx))
                            .child(step_btn("ca-p1", "+", "CA", base_ca, cur_ca + 1, cx))
                            .child(step_btn("ca-p5", "+5", "CA", base_ca, cur_ca + 5, cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .py(px(2.))
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Potential Ability", "Tiềm năng (PA)")),
                            )
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if pa_mod {
                                        cx.theme().primary
                                    } else {
                                        cx.theme().foreground
                                    })
                                    .child(cur_pa.to_string()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(step_btn("pa-m5", "-5", "PA", base_pa, cur_pa - 5, cx))
                            .child(step_btn("pa-m1", "−", "PA", base_pa, cur_pa - 1, cx))
                            .child(step_btn("pa-p1", "+", "PA", base_pa, cur_pa + 1, cx))
                            .child(step_btn("pa-p5", "+5", "PA", base_pa, cur_pa + 5, cx)),
                    ),
            )
            .child(kv_row(
                self.t("Recommended CA (RCA)", "RCA khuyến nghị"),
                format!("{rca_num}  {rca_meta}"),
                true,
                cx,
            ))
            .child(kv_row(
                self.t("Remaining Growth (PA − CA)", "Tiềm năng còn lại (PA − CA)"),
                rem,
                false,
                cx,
            ));
            col2 = col2.child(ability_card);
        }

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
                    .gap(px(2.))
                    .child(stepper(id, key, label, base, 100, 0, 10_000, "", cx))
                    .child(
                        div()
                            .w_full()
                            .h(px(4.))
                            .rounded_full()
                            .bg(cx.theme().muted)
                            .overflow_hidden()
                            .child(div().h_full().w(relative(pct)).bg(cx.theme().primary)),
                    )
            };
            col2 = col2.child(
                card_shell(
                    self.t("REPUTATION (0 – 10,000)", "DANH TIẾNG (0 – 10.000)"),
                    cx,
                )
                .child(rep_row(
                    "live-rep-cur",
                    "current_reputation",
                    self.t("Current Reputation", "Hiện tại"),
                    i32::from(v.current_reputation),
                    cx,
                ))
                .child(rep_row(
                    "live-rep-home",
                    "home_reputation",
                    self.t("Home Reputation", "Quốc nội"),
                    i32::from(v.home_reputation),
                    cx,
                ))
                .child(rep_row(
                    "live-rep-world",
                    "world_reputation",
                    self.t("World Reputation", "Thế giới"),
                    i32::from(v.world_reputation),
                    cx,
                )),
            );
        }

        // Dynamic Status Card (Live-editable Condition %, Match Sharpness %, Morale, Jadedness, Market Value)
        if let Some(d) = values.dynamic() {
            let cur_cond = self
                .live
                .draft_value(p_uid, "condition", i32::from(d.condition_x100));
            let cur_sharp =
                self.live
                    .draft_value(p_uid, "match_sharpness", i32::from(d.match_sharpness_x100));
            let cur_jade = self
                .live
                .draft_value(p_uid, "jadedness", i32::from(d.jadedness));
            let cur_morale = self.live.draft_value(p_uid, "morale", i32::from(d.morale));
            let cur_val = self
                .live
                .draft_value(p_uid, "market_value", d.market_value_gbp);
            let fmt_gbp = super::super::entity_edit::format_gbp_signed;
            let morale_label = match cur_morale {
                18..=20 => self.t("Superb", "Tuyệt vời"),
                15..=17 => self.t("Very Good", "Rất tốt"),
                12..=14 => self.t("Good", "Tốt"),
                9..=11 => self.t("Okay", "Bình thường"),
                6..=8 => self.t("Fairly Poor", "Hơi thấp"),
                3..=5 => self.t("Poor", "Kém"),
                _ => self.t("Abysmal", "Rất tệ"),
            };
            let status_text = match (d.injury_count, d.ban_count) {
                (0, 0) => self.t("Fit & Available", "Khỏe mạnh & Sẵn sàng").to_owned(),
                (i, 0) => format!("{} ({i})", self.t("Injured", "Đang chấn thương")),
                (0, b) => format!("{} ({b})", self.t("Suspended", "Bị treo giò")),
                (i, b) => format!(
                    "{} ({i}) · {} ({b})",
                    self.t("Injured", "Chấn thương"),
                    self.t("Suspended", "Treo giò")
                ),
            };
            let fmt_stepper = |id: &'static str,
                               key: &'static str,
                               label: &'static str,
                               base: i32,
                               cur: i32,
                               step: i32,
                               min: i32,
                               max: i32,
                               shown: String,
                               cx: &mut Context<Self>| {
                let modified = cur != base;
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .py(px(2.))
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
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
                                Button::new((id, 1usize))
                                    .xsmall()
                                    .ghost()
                                    .disabled(self.busy || cur <= min)
                                    .label("−")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.set_draft_value(
                                            p_uid,
                                            key.into(),
                                            base,
                                            cur.saturating_sub(step),
                                            min,
                                            max,
                                        );
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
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
                                    .child(shown),
                            )
                            .child(
                                Button::new((id, 2usize))
                                    .xsmall()
                                    .ghost()
                                    .disabled(self.busy || cur >= max)
                                    .label("+")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.set_draft_value(
                                            p_uid,
                                            key.into(),
                                            base,
                                            cur.saturating_add(step),
                                            min,
                                            max,
                                        );
                                        cx.notify();
                                    })),
                            ),
                    )
            };
            col2 = col2.child(
                card_shell(
                    self.t("CONDITION, MORALE & VALUE", "THỂ LỰC, TINH THẦN & GIÁ TRỊ"),
                    cx,
                )
                .child(fmt_stepper(
                    "live-dyn-cond",
                    "condition",
                    self.t("Match Condition", "Thể lực thi đấu"),
                    i32::from(d.condition_x100),
                    cur_cond,
                    500,
                    0,
                    10_000,
                    format!("{:.1}%", f32::from(cur_cond as i16) / 100.0),
                    cx,
                ))
                .child(fmt_stepper(
                    "live-dyn-sharp",
                    "match_sharpness",
                    self.t("Match Sharpness", "Cảm giác bóng"),
                    i32::from(d.match_sharpness_x100),
                    cur_sharp,
                    500,
                    0,
                    10_000,
                    format!("{:.1}%", f32::from(cur_sharp as i16) / 100.0),
                    cx,
                ))
                .child(fmt_stepper(
                    "live-dyn-morale",
                    "morale",
                    self.t("Morale", "Tinh thần"),
                    i32::from(d.morale),
                    cur_morale,
                    1,
                    1,
                    20,
                    format!("{cur_morale}/20 ({morale_label})"),
                    cx,
                ))
                .child(fmt_stepper(
                    "live-dyn-jade",
                    "jadedness",
                    self.t("Jadedness", "Độ mệt mỏi"),
                    i32::from(d.jadedness),
                    cur_jade,
                    100,
                    -10_000,
                    10_000,
                    cur_jade.to_string(),
                    cx,
                ))
                .child(fmt_stepper(
                    "live-dyn-val",
                    "market_value",
                    self.t("Market Value", "Giá trị thị trường"),
                    d.market_value_gbp,
                    cur_val,
                    500_000,
                    0,
                    2_000_000_000,
                    fmt_gbp(cur_val),
                    cx,
                ))
                .when_some(d.asking_price_gbp, |card, ask| {
                    card.child(kv_row(
                        self.t("Asking Price", "Giá bán yêu cầu"),
                        fmt_gbp(ask),
                        false,
                        cx,
                    ))
                })
                .child(kv_row(
                    self.t("Availability", "Tình trạng"),
                    status_text,
                    d.injury_count > 0 || d.ban_count > 0,
                    cx,
                )),
            );
        }

        // =========================================================================
        // COLUMN 3 — CONTRACT, INTERNATIONAL & KEY ATTRIBUTES (FMRTE Right Column)
        // =========================================================================
        let mut col3 = div().flex_1().min_w(px(240.)).flex().flex_col().gap_2();

        // Contract Snapshot Card
        let mut contract_card = card_shell(self.t("CONTRACT SUMMARY", "TÓM TẮT HỢP ĐỒNG"), cx);
        if let ContractObservation::Observed(rows) = values.contracts()
            && let Some(first) = rows.first()
        {
            contract_card = contract_card
                .when_some(first.squad_number(), |card, num| {
                    card.child(kv_row(
                        self.t("Squad Number", "Số áo"),
                        format!("#{num}"),
                        true,
                        cx,
                    ))
                })
                .child(kv_row(
                    self.t("Weekly Wage", "Lương tuần"),
                    first
                        .weekly_wage_gbp()
                        .map(|w| format!("£{w}/{}", self.t("wk", "tuần")))
                        .unwrap_or_else(|| self.missing_live().into()),
                    true,
                    cx,
                ))
                .child(kv_row(
                    self.t("Start Date", "Ngày bắt đầu"),
                    contract_date_text(first.start_date(), self.missing_live()),
                    false,
                    cx,
                ))
                .child(kv_row(
                    self.t("Expiry Date", "Ngày hết hạn"),
                    contract_date_text(first.expiry_date(), self.missing_live()),
                    true,
                    cx,
                ));
        } else {
            contract_card = contract_card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("No active contract.", "Chưa có hợp đồng hiện hành.")),
            );
        }
        contract_card = contract_card.child(
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .child(
                    Button::new("overview-go-attributes")
                        .xsmall()
                        .primary()
                        .label(self.t("Attributes →", "Bảng chỉ số →"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.tab = LiveTab::Attributes;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("overview-go-contract")
                        .xsmall()
                        .outline()
                        .label(self.t("Full Contract →", "Chi tiết HĐ →"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.tab = LiveTab::Contract;
                            this.sync_live_queries(cx);
                            cx.notify();
                        })),
                ),
        );
        col3 = col3.child(contract_card);

        // International Record (Editable)
        if let Some(v) = values.vitals() {
            col3 = col3.child(
                card_shell(self.t("INTERNATIONAL RECORD", "THÀNH TÍCH ĐTQG"), cx)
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

        // Strengths & Weaknesses pills
        if let Some((strengths, weaknesses)) = sw {
            let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
            let pill_row = |items: Vec<(&str, &str, u8)>, cx: &App| {
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(items.into_iter().map(|(k, src, v)| {
                        let color: Hsla = attribute_tier(i64::from(v), false)
                            .map(|tier| rgb(palette[tier]).into())
                            .unwrap_or(cx.theme().foreground);
                        div()
                            .px_1()
                            .py(px(2.))
                            .rounded_sm()
                            .bg(cx.theme().muted)
                            .border_1()
                            .border_color(cx.theme().border)
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_xs()
                            .child(self.live_attribute_label(k, src))
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(color)
                                    .child(v.to_string()),
                            )
                    }))
            };
            col3 = col3.child(
                card_shell(self.t("KEY ATTRIBUTES", "CHỈ SỐ NỔI BẬT"), cx)
                    .child(pill_row(strengths, cx))
                    .child(pill_row(weaknesses, cx)),
            );
        }

        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap_3()
            .child(col1)
            .child(col2)
            .child(col3)
            .into_any_element()
    }
}
