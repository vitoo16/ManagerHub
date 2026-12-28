//! Live Player Overview ("Information") tab — FMRTE-inspired 3-column spatial layout
//! in ManagerHub's native GPUI Kit design system. Every core player fact (Bio, Positions,
//! Height/Weight, CA/PA/RCA, 3 Reputations, Contract, Int'l Caps, Strengths) is scannable
//! at a single glance without scrolling.
use super::super::direct_inputs::NumericParseMode;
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

        let pos_int = NumericParseMode::Integer {
            allow_negative: false,
        };
        let signed_int = NumericParseMode::Integer {
            allow_negative: true,
        };
        let pct_x100 = NumericParseMode::PercentScaled { scale: 100.0 };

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
            .when_some(
                values
                    .birth_date()
                    .filter(|d| (1940..=2010).contains(&d.year())),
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
                        20_101_231,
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
            let cur_w = self
                .live
                .draft_value(p_uid, "weight_kg", i32::from(v.weight_kg));
            col1_info = col1_info
                .child(self.player_direct_input_row(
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
                ))
                .child(self.player_direct_input_row(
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
                    let heal_edits_base = (
                        base_min,
                        base_ext,
                        i32::from(d.condition_x100),
                        i32::from(d.match_sharpness_x100),
                        i32::from(d.jadedness),
                        i32::from(d.morale),
                    );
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
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(if already_cleared {
                                                self.t(
                                                    "Staged 0 days — clears safely on next game day.",
                                                    "Đã đặt 0 ngày — tự khỏi an toàn vào ngày game tới.",
                                                )
                                            } else {
                                                self.t(
                                                    "Safe in-place heal (no vector mutation).",
                                                    "Hồi phục an toàn tại chỗ (không sửa vector).",
                                                )
                                            }),
                                    )
                                    .child(
                                        Button::new("live-safe-heal-injury")
                                            .xsmall()
                                            .primary()
                                            .disabled(self.busy || already_cleared)
                                            .label(self.t("Heal Injury (Safe)", "Chữa chấn thương"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let (
                                                    b_min,
                                                    b_ext,
                                                    b_cond,
                                                    b_sharp,
                                                    b_jade,
                                                    b_mor,
                                                ) = heal_edits_base;
                                                let mut edits = Vec::new();
                                                if b_min != 0 {
                                                    edits.push(("injury_min_days".into(), b_min, 0));
                                                }
                                                if b_ext != 0 {
                                                    edits.push((
                                                        "injury_extra_days".into(),
                                                        b_ext,
                                                        0,
                                                    ));
                                                }
                                                if b_cond != 10_000 {
                                                    edits.push(("condition".into(), b_cond, 10_000));
                                                }
                                                if b_sharp != 10_000 {
                                                    edits.push((
                                                        "match_sharpness".into(),
                                                        b_sharp,
                                                        10_000,
                                                    ));
                                                }
                                                if b_jade != 0 {
                                                    edits.push(("jadedness".into(), b_jade, 0));
                                                }
                                                if b_mor != 20 {
                                                    edits.push(("morale".into(), b_mor, 20));
                                                }
                                                this.live.apply_player_quick_preset(p_uid, &edits);
                                                if this.live.review.quick_apply {
                                                    this.check_live_apply(cx);
                                                }
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                }),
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

        // International Record (Direct typed inputs)
        if let Some(v) = values.vitals() {
            let cur_ic = self
                .live
                .draft_value(p_uid, "int_caps", i32::from(v.int_caps));
            let cur_ig = self
                .live
                .draft_value(p_uid, "int_goals", i32::from(v.int_goals));
            let cur_uc = self
                .live
                .draft_value(p_uid, "u21_caps", i32::from(v.u21_caps));
            let cur_ug = self
                .live
                .draft_value(p_uid, "u21_goals", i32::from(v.u21_goals));
            col3 = col3.child(
                card_shell(self.t("INTERNATIONAL RECORD", "THÀNH TÍCH ĐTQG"), cx)
                    .child(self.player_direct_input_row(
                        "live-int-caps",
                        p_uid,
                        "int_caps",
                        self.t("Senior Caps", "Trận ĐTQG"),
                        i32::from(v.int_caps),
                        0,
                        255,
                        pos_int,
                        cur_ic.to_string(),
                        self.live.direct_inputs.int_caps.clone(),
                        66.0,
                        cx,
                    ))
                    .child(self.player_direct_input_row(
                        "live-int-goals",
                        p_uid,
                        "int_goals",
                        self.t("Senior Goals", "Bàn ĐTQG"),
                        i32::from(v.int_goals),
                        0,
                        255,
                        pos_int,
                        cur_ig.to_string(),
                        self.live.direct_inputs.int_goals.clone(),
                        66.0,
                        cx,
                    ))
                    .child(self.player_direct_input_row(
                        "live-u21-caps",
                        p_uid,
                        "u21_caps",
                        self.t("U21 Caps", "Trận U21"),
                        i32::from(v.u21_caps),
                        0,
                        255,
                        pos_int,
                        cur_uc.to_string(),
                        self.live.direct_inputs.u21_caps.clone(),
                        66.0,
                        cx,
                    ))
                    .child(self.player_direct_input_row(
                        "live-u21-goals",
                        p_uid,
                        "u21_goals",
                        self.t("U21 Goals", "Bàn U21"),
                        i32::from(v.u21_goals),
                        0,
                        255,
                        pos_int,
                        cur_ug.to_string(),
                        self.live.direct_inputs.u21_goals.clone(),
                        66.0,
                        cx,
                    )),
            );
        }

        // 8-Axis Attribute Radar Card (GPUI native vector canvas)
        if let Some(radar_card) = self.live_player_radar_card(roster, player, cx) {
            col3 = col3.child(radar_card);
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
