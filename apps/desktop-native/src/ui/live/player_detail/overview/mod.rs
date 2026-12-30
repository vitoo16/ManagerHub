//! Live Player Overview ("Information") tab — FMRTE-inspired 3-column spatial layout
//! in ManagerHub's native GPUI Kit design system. Every core player fact (Bio, Positions,
//! Height/Weight, CA/PA/RCA, 3 Reputations, Contract, Int'l Caps, Strengths) is scannable
//! at a single glance without scrolling.
mod pitch_map;
mod summary_col;
use super::super::direct_inputs::NumericParseMode;
use super::*;

impl AppView {
    pub(in crate::ui::live::player_detail) fn live_player_overview_tab(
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

        let pos_int = NumericParseMode::Integer {
            allow_negative: false,
        };
        let signed_int = NumericParseMode::Integer {
            allow_negative: true,
        };
        let pct_x100 = NumericParseMode::PercentScaled { scale: 100.0 };

        let card_shell = |title: &'static str, cx: &App| {
            div()
                .px_3()
                .py_2()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap(px(4.))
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
            .when_some(
                values
                    .birth_date()
                    .filter(|d| (1940..=2025).contains(&d.year())),
                |card, dob| {
                    let base_dob =
                        dob.year() * 10_000 + dob.month() as i32 * 100 + dob.day() as i32;
                    let cur_dob = self.live.draft_value(p_uid, "birth_date", base_dob);
                    let fmt_d = format!(
                        "{:04}-{:02}-{:02}",
                        cur_dob / 10_000,
                        (cur_dob / 100) % 100,
                        cur_dob % 100
                    );
                    card.child(self.player_direct_input_row(
                        "live-dob-set",
                        p_uid,
                        "birth_date",
                        self.t("Edit DOB", "Đổi ngày sinh"),
                        base_dob,
                        19_400_101,
                        20_251_231,
                        NumericParseMode::IsoDateYyyymmdd,
                        fmt_d,
                        self.live.direct_inputs.birth_date.clone(),
                        96.0,
                        cx,
                    ))
                },
            )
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
            let cur_h = self
                .live
                .draft_value(p_uid, "height_cm", i32::from(v.height_cm));
            col1_info = col1_info.child(self.player_direct_input_row(
                "live-height",
                p_uid,
                "height_cm",
                self.t("Height", "Chiều cao"),
                i32::from(v.height_cm),
                0,
                250,
                pos_int,
                format!("{cur_h} cm"),
                self.live.direct_inputs.height_cm.clone(),
                66.0,
                cx,
            ));
            if observation.capabilities().has_player_weight {
                let cur_w = self
                    .live
                    .draft_value(p_uid, "weight_kg", i32::from(v.weight_kg));
                col1_info = col1_info.child(self.player_direct_input_row(
                    "live-weight",
                    p_uid,
                    "weight_kg",
                    self.t("Weight", "Cân nặng"),
                    i32::from(v.weight_kg),
                    0,
                    200,
                    pos_int,
                    format!("{cur_w} kg"),
                    self.live.direct_inputs.weight_kg.clone(),
                    66.0,
                    cx,
                ));
            }
        }

        let col1 = div()
            .flex_1()
            .min_w(px(230.))
            .flex()
            .flex_col()
            .gap_2()
            .child(col1_info)
            .when_some(
                self.live_player_overview_pitch_map(observation, player, cx),
                |col, pitch| col.child(pitch),
            );

        // =========================================================================
        // COLUMN 2 — ABILITY (CA / PA / RCA) & REPUTATIONS (FMRTE Center Column)
        // =========================================================================
        let mut col2 = div().flex_1().min_w(px(250.)).flex().flex_col().gap_2();

        if let Some(ability) = values.ability() {
            let base_ca = i32::from(ability.current_ability);
            let base_pa = i32::from(ability.potential_ability);
            let cur_ca = self.live.draft_value(p_uid, "CA", base_ca);
            let cur_pa = self.live.draft_value(p_uid, "PA", base_pa);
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

            let ability_card = card_shell(
                self.t("ABILITY (CA / PA / RCA)", "NĂNG LỰC (CA / PA / RCA)"),
                cx,
            )
            .child(self.player_direct_input_row(
                "live-ov-ca",
                p_uid,
                "CA",
                self.t("Current Ability (CA)", "Năng lực (CA)"),
                base_ca,
                1,
                200,
                pos_int,
                cur_ca.to_string(),
                self.live.direct_inputs.ca.clone(),
                68.0,
                cx,
            ))
            .child(self.player_direct_input_row(
                "live-ov-pa",
                p_uid,
                "PA",
                self.t("Potential Ability (PA)", "Tiềm năng (PA)"),
                base_pa,
                1,
                200,
                pos_int,
                cur_pa.to_string(),
                self.live.direct_inputs.pa.clone(),
                68.0,
                cx,
            ))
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
                           input: Entity<InputState>,
                           cx: &mut Context<Self>| {
                let cur = self.live.draft_value(p_uid, key, base);
                let pct = (f32::from(cur.clamp(0, 10_000) as i16) / 10_000.0).clamp(0.0, 1.0);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(self.player_direct_input_row(
                        id,
                        p_uid,
                        key,
                        label,
                        base,
                        0,
                        10_000,
                        pos_int,
                        cur.to_string(),
                        input,
                        76.0,
                        cx,
                    ))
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
                    self.live.direct_inputs.cur_rep.clone(),
                    cx,
                ))
                .child(rep_row(
                    "live-rep-home",
                    "home_reputation",
                    self.t("Home Reputation", "Quốc nội"),
                    i32::from(v.home_reputation),
                    self.live.direct_inputs.home_rep.clone(),
                    cx,
                ))
                .child(rep_row(
                    "live-rep-world",
                    "world_reputation",
                    self.t("World Reputation", "Thế giới"),
                    i32::from(v.world_reputation),
                    self.live.direct_inputs.world_rep.clone(),
                    cx,
                )),
            );
        }

        // Dynamic Status Card (Direct inputs for %, Jadedness, Market Value; −/+ kept ONLY for Morale 1..=20)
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
            let base_morale = i32::from(d.morale);
            let cur_morale = self.live.draft_value(p_uid, "morale", base_morale);
            let morale_modified = cur_morale != base_morale;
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
            let morale_row = div()
                .flex()
                .items_center()
                .justify_between()
                .gap_1()
                .py(px(3.))
                .border_b_1()
                .border_color(cx.theme().border.opacity(0.45))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t("Morale (1–20)", "Tinh thần (1–20)")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("live-dyn-morale-dec")
                                .xsmall()
                                .ghost()
                                .disabled(self.busy || cur_morale <= 1)
                                .label("−")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.set_draft_value(
                                        p_uid,
                                        "morale".into(),
                                        base_morale,
                                        cur_morale.saturating_sub(1),
                                        1,
                                        20,
                                    );
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(if morale_modified {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::SEMIBOLD
                                })
                                .text_color(if morale_modified {
                                    cx.theme().primary
                                } else {
                                    cx.theme().foreground
                                })
                                .child(format!("{cur_morale}/20 ({morale_label})")),
                        )
                        .child(
                            Button::new("live-dyn-morale-inc")
                                .xsmall()
                                .ghost()
                                .disabled(self.busy || cur_morale >= 20)
                                .label("+")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.set_draft_value(
                                        p_uid,
                                        "morale".into(),
                                        base_morale,
                                        cur_morale.saturating_add(1),
                                        1,
                                        20,
                                    );
                                    cx.notify();
                                })),
                        ),
                );
            col2 = col2.child(
                card_shell(
                    self.t("CONDITION, MORALE & VALUE", "THỂ LỰC, TINH THẦN & GIÁ TRỊ"),
                    cx,
                )
                .child(self.player_direct_input_row(
                    "live-dyn-cond",
                    p_uid,
                    "condition",
                    self.t("Match Condition", "Thể lực thi đấu"),
                    i32::from(d.condition_x100),
                    0,
                    10_000,
                    pct_x100,
                    format!("{:.1}%", f32::from(cur_cond as i16) / 100.0),
                    self.live.direct_inputs.condition.clone(),
                    72.0,
                    cx,
                ))
                .child(self.player_direct_input_row(
                    "live-dyn-sharp",
                    p_uid,
                    "match_sharpness",
                    self.t("Match Sharpness", "Cảm giác bóng"),
                    i32::from(d.match_sharpness_x100),
                    0,
                    10_000,
                    pct_x100,
                    format!("{:.1}%", f32::from(cur_sharp as i16) / 100.0),
                    self.live.direct_inputs.sharpness.clone(),
                    72.0,
                    cx,
                ))
                .child(morale_row)
                .child(self.player_direct_input_row(
                    "live-dyn-jade",
                    p_uid,
                    "jadedness",
                    self.t("Jadedness", "Độ mệt mỏi"),
                    i32::from(d.jadedness),
                    -10_000,
                    10_000,
                    signed_int,
                    cur_jade.to_string(),
                    self.live.direct_inputs.jadedness.clone(),
                    78.0,
                    cx,
                ))
                .child(self.player_direct_input_row(
                    "live-dyn-val",
                    p_uid,
                    "market_value",
                    self.t("Market Value", "Giá trị thị trường"),
                    d.market_value_gbp,
                    0,
                    2_000_000_000,
                    pos_int,
                    fmt_gbp(cur_val),
                    self.live.direct_inputs.market_value.clone(),
                    92.0,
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
                ))
                .when_some(values.active_injuries().first(), |card, first_inj| {
                    let base_min = i32::from(first_inj.minimum_days);
                    let base_ext = i32::from(first_inj.extra_days);
                    let cur_min = self.live.draft_value(p_uid, "injury_min_days", base_min);
                    let cur_ext = self.live.draft_value(p_uid, "injury_extra_days", base_ext);
                    let inj_name = {
                        let mut chars = first_inj.name.chars();
                        match chars.next() {
                            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                            None => self.t("Active Injury", "Chấn thương hiện tại").to_owned(),
                        }
                    };
                    let treatment = if first_inj.treated_by_specialist() {
                        self.t("Specialist", "Chuyên gia")
                    } else if first_inj.treated_by_injection() {
                        self.t("Injection", "Tiêm giảm đau")
                    } else if first_inj.treated_by_isolation() {
                        self.t("Isolation", "Cách ly")
                    } else {
                        self.t("Physio", "Bác sĩ CLB")
                    };
                    let already_cleared = cur_min == 0 && cur_ext == 0;
                    let danger = cx.theme().danger;
                    card.child(
                        div()
                            .mt_1()
                            .p_2()
                            .rounded(px(8.))
                            .bg(danger.opacity(if self.dark { 0.16 } else { 0.09 }))
                            .border_1()
                            .border_color(danger.opacity(0.45))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(danger)
                                            .child(inj_name),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!(
                                                "{cur_min}–{cur_ext} {} · {treatment}",
                                                self.t("days", "ngày")
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(if already_cleared {
                                                self.t(
                                                    "0 days remaining — clears safely on next game day.",
                                                    "Còn 0 ngày — tự khỏi an toàn vào ngày game tới.",
                                                )
                                            } else {
                                                self.t(
                                                    "Safe in-place CAS heal (no vector mutation).",
                                                    "Chữa chấn thương CAS tại chỗ an toàn (không sửa vector).",
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                Button::new("live-safe-heal-injury-only")
                                                    .xsmall()
                                                    .primary()
                                                    .disabled(self.busy || already_cleared)
                                                    .label(self.t(
                                                        "Heal Injury Only",
                                                        "Chỉ chữa chấn thương",
                                                    ))
                                                    .tooltip(self.t(
                                                        "Clears injury days immediately without changing fitness or morale",
                                                        "Xóa ngày chấn thương ngay mà không đổi thể lực hay tinh thần",
                                                    ))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.heal_player_injury_only_live(
                                                            p_uid, cx,
                                                        );
                                                    })),
                                            )
                                            .child(
                                                Button::new("live-safe-heal-injury-full")
                                                    .xsmall()
                                                    .outline()
                                                    .disabled(self.busy)
                                                    .label(self.t("+ Fit 100%", "+ Hồi 100%"))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.heal_single_player_live(p_uid, cx);
                                                    })),
                                            ),
                                    ),
                            ),
                    )
                })
                .when(d.ban_count > 0, |card| {
                    let ban_count = d.ban_count;
                    let ban_summary = if let Some(first_ban) = values.active_bans().first() {
                        let comp = first_ban
                            .competition_name
                            .as_deref()
                            .unwrap_or(self.t("Competition Ban", "Án treo giò"));
                        match first_ban.matches_remaining {
                            Some(m) => format!("{comp} · {m} {}", self.t("match(es)", "trận")),
                            None => comp.to_owned(),
                        }
                    } else {
                        format!(
                            "{ban_count} {}",
                            self.t("active suspension(s)", "án treo giò")
                        )
                    };
                    let warn: Hsla = rgb(0xf59e0b).into();
                    card.child(
                        div()
                            .mt_1()
                            .p_2()
                            .rounded(px(8.))
                            .bg(warn.opacity(if self.dark { 0.16 } else { 0.10 }))
                            .border_1()
                            .border_color(warn.opacity(0.45))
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
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(warn)
                                            .child(format!(
                                                "{} ({ban_count})",
                                                self.t("Active Suspension", "Đang bị treo giò")
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(ban_summary),
                                    ),
                            )
                            .child(
                                Button::new("live-safe-remove-bans")
                                    .xsmall()
                                    .primary()
                                    .disabled(self.busy)
                                    .label(self.t("Remove Bans", "Xóa treo giò"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.remove_player_bans_live(p_uid, cx);
                                    })),
                            ),
                    )
                }),
            );
        }

        let col3 = self.live_player_overview_col3(roster, player, values, sw, cx);
        let meta_cards = self.live_person_meta_cards(
            roster,
            values.spoken_languages(),
            values.relations(),
            super::super::person_meta_panel::PersonMetaTarget::Player(p_uid),
            roster.mode() == ObservationMode::EditorPreview,
            cx,
        );

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .child(col1)
                    .child(col2)
                    .child(col3),
            )
            .child(meta_cards)
            .into_any_element()
    }
}

pub(super) fn overview_card_shell(title: &'static str, cx: &App) -> Div {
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
}

pub(super) fn overview_kv_row(label: &'static str, value: String, bold: bool, cx: &App) -> Div {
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
}
