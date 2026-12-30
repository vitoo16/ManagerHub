//! Live Player profile view (Overview, Attributes, Tactics, Compare, Season, Contract tabs).
use super::*;

mod attributes;
mod foot_card;
mod overview;
mod tactics;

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
            LiveTab::Traits,
            LiveTab::Tactics,
            LiveTab::Compare,
            LiveTab::Season,
            LiveTab::Contract,
        ];
        let content = match self.live.tab {
            _ if self.live.queries.projection_pending() => div().into_any_element(),
            LiveTab::Overview => self.live_player_overview_tab(observation, player, cx),
            LiveTab::Attributes => self.live_player_attributes_tab(observation, player, cx),
            LiveTab::Traits => self.live_player_traits_tab(player, cx),
            LiveTab::Tactics => self.live_player_tactics_tab(observation, player, cx),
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
                    season_box = season_box.child(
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
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(self.t(
                                        "CAREER INTERNATIONAL RECORD",
                                        "THÀNH TÍCH ĐTQG (SỰ NGHIỆP)",
                                    )),
                            )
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
                season_box.into_any_element()
            }
            LiveTab::Contract => self
                .live_player_contracts(observation, player, cx)
                .into_any_element(),
        };
        let p_uid = player.uid();
        let draft_count = self.live.player_draft_count(p_uid);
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

        // Top natural/accomplished positions (>= 15) for instant visual identity.
        let mut best_positions: Vec<(String, u8)> = roster
            .familiarity(p_uid)
            .map(|iter| {
                iter.filter(|(_, val)| *val >= 15)
                    .map(|(def, val)| (def.native_code().to_owned(), val))
                    .collect()
            })
            .unwrap_or_default();
        best_positions.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        best_positions.truncate(3);

        // Preferred foot summary from leftFoot / rightFoot ratings.
        let preferred_foot_text: Option<String> = roster.ratings(p_uid).and_then(|iter| {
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
                (Some(l), Some(r)) if l >= 18 && r >= 18 => {
                    Some(format!("{} ({l}/{r})", self.t("Both", "Hai chân")))
                }
                (Some(l), Some(r)) if l > r => {
                    Some(format!("{} ({l}/{r})", self.t("Left", "Trái")))
                }
                (Some(l), Some(r)) => Some(format!("{} ({r}/{l})", self.t("Right", "Phải"))),
                _ => None,
            }
        });

        let age_dob_text = editor.and_then(|v| {
            let age = v.calendar_age(observation.candidate_game_date());
            let dob = v.birth_date();
            match (age, dob) {
                (Some(a), Some(d)) => Some(format!("{a} {} · {d}", self.t("yo", "tuổi"))),
                (Some(a), None) => Some(format!("{a} {}", self.t("yo", "tuổi"))),
                (None, Some(d)) => Some(d.to_string()),
                (None, None) => None,
            }
        });
        let nation_name = editor
            .and_then(|v| v.primary_nation())
            .map(|n| n.name().to_owned());
        let has_weight = observation.capabilities().has_player_weight;
        let body_text = editor.and_then(|v| v.vitals()).map(|v| {
            let h = self
                .live
                .draft_value(p_uid, "height_cm", i32::from(v.height_cm));
            if has_weight {
                let w = self
                    .live
                    .draft_value(p_uid, "weight_kg", i32::from(v.weight_kg));
                format!("{h} cm · {w} kg")
            } else {
                format!("{h} cm")
            }
        });
        let intl_text = editor.and_then(|v| v.vitals()).map(|v| {
            let caps = self
                .live
                .draft_value(p_uid, "int_caps", i32::from(v.int_caps));
            let goals = self
                .live
                .draft_value(p_uid, "int_goals", i32::from(v.int_goals));
            format!(
                "{caps} {} · {goals} {}",
                self.t("caps", "trận"),
                self.t("goals", "bàn")
            )
        });
        let contract_brief: Option<String> = editor.and_then(|v| {
            let ContractObservation::Observed(rows) = v.contracts() else {
                return None;
            };
            let first = rows.first()?;
            let wage = first
                .weekly_wage_gbp()
                .map(|w| format!("£{w}/{}", self.t("wk", "tuần")));
            let expiry = first
                .expiry_date()
                .filter(|d| !contract_date_is_unset(*d))
                .map(|d| format!("{} {d}", self.t("Exp", "Hết")));
            match (wage, expiry) {
                (Some(w), Some(e)) => Some(format!("{w} · {e}")),
                (Some(w), None) => Some(w),
                (None, Some(e)) => Some(e),
                (None, None) => None,
            }
        });

        let bio_chip = |label: &'static str, value: String, cx: &App| {
            div()
                .px_2()
                .py(px(4.))
                .rounded(px(6.))
                .bg(cx.theme().muted.opacity(0.65))
                .flex()
                .items_baseline()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                        .child(value),
                )
        };

        let mut bio_strip = div().flex().flex_wrap().gap_2();
        let dyn_info = editor.and_then(|v| v.dynamic());
        let squad_num = editor.and_then(|v| {
            let ContractObservation::Observed(rows) = v.contracts() else {
                return None;
            };
            rows.first().and_then(|r| r.squad_number())
        });
        let has_bio_chips = age_dob_text.is_some()
            || body_text.is_some()
            || preferred_foot_text.is_some()
            || contract_brief.is_some()
            || intl_text.is_some()
            || dyn_info.is_some();
        if let Some(val) = age_dob_text {
            bio_strip = bio_strip.child(bio_chip(
                self.t("Age · Birth Date", "Tuổi · Ngày sinh"),
                val,
                cx,
            ));
        }
        if let Some(val) = body_text {
            bio_strip = bio_strip.child(bio_chip(
                self.t("Height · Weight", "Chiều cao · Cân nặng"),
                val,
                cx,
            ));
        }
        if let Some(d) = dyn_info {
            let fmt_gbp = |amount: i32| -> String {
                let s = amount.unsigned_abs().to_string();
                let mut out = String::new();
                for (idx, ch) in s.chars().rev().enumerate() {
                    if idx > 0 && idx % 3 == 0 {
                        out.push(',');
                    }
                    out.push(ch);
                }
                let formatted: String = out.chars().rev().collect();
                if amount < 0 {
                    format!("-£{formatted}")
                } else {
                    format!("£{formatted}")
                }
            };
            bio_strip = bio_strip
                .child(bio_chip(
                    self.t("Market Value", "Giá trị thị trường"),
                    fmt_gbp(d.market_value_gbp),
                    cx,
                ))
                .child(bio_chip(
                    self.t("Condition · Sharpness", "Thể lực · Cảm giác bóng"),
                    format!(
                        "{:.0}% · {:.0}%",
                        d.condition_percent(),
                        d.sharpness_percent()
                    ),
                    cx,
                ))
                .child(bio_chip(
                    self.t("Morale · Fitness", "Tinh thần · Mệt mỏi"),
                    if d.injury_count > 0 {
                        format!(
                            "{}/20 · {} ({})",
                            d.morale,
                            self.t("Injured", "Chấn thương"),
                            d.injury_count
                        )
                    } else {
                        format!(
                            "{}/20 · {} {}",
                            d.morale,
                            self.t("Jade", "Mệt"),
                            d.jadedness
                        )
                    },
                    cx,
                ));
        }
        if let Some(val) = preferred_foot_text {
            bio_strip = bio_strip.child(bio_chip(self.t("Preferred Foot", "Chân thuận"), val, cx));
        }
        if let Some(val) = contract_brief {
            let val = match squad_num {
                Some(n) => format!("#{n} · {val}"),
                None => val,
            };
            bio_strip = bio_strip.child(bio_chip(self.t("Contract", "Hợp đồng"), val, cx));
        }
        if let Some(val) = intl_text {
            bio_strip = bio_strip.child(bio_chip(self.t("International", "ĐTQG"), val, cx));
        }
        if let Some(comp) = player.season_stats().and_then(|s| s.competitive) {
            let apps = comp.appearances();
            let avg = comp
                .average_rating()
                .map_or_else(|| "—".to_owned(), |r| format!("{r:.2}"));
            bio_strip = bio_strip.child(bio_chip(
                self.t("Season", "Mùa này"),
                format!(
                    "{apps} {} · {}G {}A · {avg}",
                    self.t("apps", "trận"),
                    comp.goals,
                    comp.assists
                ),
                cx,
            ));
        }

        let identity_card = profiles::identity_surface(cx)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id(("player-hdr-name", p_uid as usize))
                                    .cursor_pointer()
                                    .text_2xl()
                                    .font_weight(FontWeight::BOLD)
                                    .on_mouse_down(
                                        gpui::MouseButton::Right,
                                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                            cx.stop_propagation();
                                            this.open_entity_context_menu(
                                                context_menu::ContextMenuTarget::Player(p_uid),
                                                ev,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(player.name().to_owned()),
                            )
                            .child({
                                let copy_name = player.name().to_owned();
                                Button::new(("player-hdr-copy-name", p_uid as usize))
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::Copy)
                                    .tooltip(self.t(
                                        "Copy player name (Right-click name for quick menu)",
                                        "Sao chép tên cầu thủ (Chuột phải vào tên để mở menu nhanh)",
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_text_with_notice(
                                            copy_name.clone(),
                                            "Copied name",
                                            "Đã sao chép tên",
                                            cx,
                                        );
                                    }))
                            })
                            .children(best_positions.into_iter().map(|(code, val)| {
                                div()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded_sm()
                                    .bg(cx.theme().primary.opacity(if val == 20 {
                                        0.24
                                    } else {
                                        0.14
                                    }))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(code)
                            }))
                            .when_some(club_name.clone(), |row, cname| {
                                if let Some(c_uid) = club_uid_link {
                                    row.child(
                                        Button::new("live-hero-club-pill")
                                            .xsmall()
                                            .outline()
                                            .label(format!("{cname} ↗"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.live.open_club(c_uid);
                                                cx.notify();
                                            })),
                                    )
                                } else {
                                    row.child(
                                        div()
                                            .px_2()
                                            .py(px(2.))
                                            .rounded_sm()
                                            .bg(cx.theme().muted)
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(cname),
                                    )
                                }
                            })
                            .when_some(nation_name, |row, nat| {
                                row.child(
                                    div()
                                        .px_2()
                                        .py(px(2.))
                                        .rounded_sm()
                                        .bg(cx.theme().muted)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(nat),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "UID #{p_uid} · {}",
                                if player.kind() == CandidateKind::PlayerStaff {
                                    self.t("Player & Staff", "Cầu thủ kiêm nhân sự")
                                } else {
                                    self.t("Player", "Cầu thủ")
                                }
                            )),
                    ),
            )
            .when(has_bio_chips, |card| card.child(bio_strip))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("player-preset-heal-inspire")
                            .disabled(
                                self.busy
                                    || roster.mode() != ObservationMode::EditorPreview
                                    || editor.and_then(|v| v.dynamic()).is_none(),
                            )
                            .xsmall()
                            .primary()
                            .icon(IconName::Heart)
                            .label(self.t("Heal & Inspire 100%", "Hồi 100% ngay"))
                            .tooltip(self.t(
                                "Applies live to FM2013 immediately (no Ctrl+S needed) · 1-click Undo ready",
                                "Ghi trực tiếp vào FM2013 ngay lập tức (không cần Ctrl+S) · Có sẵn Hoàn tác 1 chạm",
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.heal_single_player_live(p_uid, cx);
                            })),
                    )
                    .when(
                        roster.mode() == ObservationMode::EditorPreview
                            && editor
                                .and_then(|v| v.active_injuries().first())
                                .is_some_and(|inj| inj.minimum_days > 0 || inj.extra_days > 0),
                        |bar| {
                            bar.child(
                                Button::new("player-preset-heal-injury-only")
                                    .disabled(self.busy)
                                    .xsmall()
                                    .outline()
                                    .label(self.t("Heal Injury Only", "Chỉ chữa chấn thương"))
                                    .tooltip(self.t(
                                        "Clears injury days live (leaves Condition, Sharpness & Morale untouched)",
                                        "Xóa ngày chấn thương ngay lập tức (giữ nguyên Thể lực, Cảm giác bóng & Tinh thần)",
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.heal_player_injury_only_live(p_uid, cx);
                                    })),
                            )
                        },
                    )
                    .when(
                        roster.mode() == ObservationMode::EditorPreview
                            && editor
                                .and_then(|v| v.dynamic())
                                .is_some_and(|d| d.ban_count > 0),
                        |bar| {
                            let bc = editor
                                .and_then(|v| v.dynamic())
                                .map_or(0, |d| d.ban_count);
                            bar.child(
                                Button::new("player-preset-remove-bans")
                                    .disabled(self.busy)
                                    .xsmall()
                                    .outline()
                                    .label(format!(
                                        "{} ({bc})",
                                        self.t("Remove Bans", "Xóa treo giò")
                                    ))
                                    .tooltip(self.t(
                                        "Clears active suspensions via safe CAS vector-end reset (preserves heap begin/cap · Undo ready in History)",
                                        "Xóa treo giò qua CAS an toàn (giữ nguyên bộ nhớ gốc · có sẵn Hoàn tác trong Lịch sử)",
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.remove_player_bans_live(p_uid, cx);
                                    })),
                            )
                        },
                    )
                    .child(
                        Button::new("player-preset-model-pro")
                            .disabled(
                                roster.mode() != ObservationMode::EditorPreview
                                    || editor.is_none_or(|v| {
                                        v.personality().is_none() && v.hidden().is_none()
                                    }),
                            )
                            .xsmall()
                            .outline()
                            .label(self.t("Model Professional", "Hình mẫu chuyên nghiệp"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Admission::Observed(obs)) = &this.live_admission
                                    && let Some(p) = obs.roster().player(p_uid)
                                {
                                    let edits = presets::PlayerQuickPreset::ModelProfessional
                                        .build_edits(obs.roster(), p);
                                    let changed =
                                        this.live.apply_player_quick_preset(p_uid, &edits);
                                    this.live.apply_notice = Some(if changed > 0 {
                                        format!(
                                            "UID {p_uid} · {} ({changed}) · {}",
                                            this.t(
                                                "Model Professional draft ready",
                                                "Đã nạp nháp Hình mẫu chuyên nghiệp"
                                            ),
                                            this.t(
                                                "Press Ctrl+S to verify & apply.",
                                                "Nhấn Ctrl+S để kiểm tra & ghi vào FM."
                                            ),
                                        )
                                    } else {
                                        this.t(
                                            "Player already matches Model Professional targets.",
                                            "Cầu thủ đã đạt đủ chỉ số Hình mẫu chuyên nghiệp.",
                                        )
                                        .into()
                                    });
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("player-preset-peak-ca")
                            .disabled(
                                roster.mode() != ObservationMode::EditorPreview
                                    || editor.and_then(|v| v.ability()).is_none_or(|a| {
                                        a.potential_ability <= 0
                                            || a.current_ability >= a.potential_ability
                                    }),
                            )
                            .xsmall()
                            .outline()
                            .label(self.t("Peak CA = PA", "Đạt đỉnh CA = PA"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Admission::Observed(obs)) = &this.live_admission
                                    && let Some(p) = obs.roster().player(p_uid)
                                {
                                    let (edits, plan) =
                                        presets::PlayerQuickPreset::build_peak_growth_edits(
                                            obs.roster(),
                                            p,
                                            obs.edition().short_name(),
                                            obs.build(),
                                        );
                                    let changed =
                                        this.live.apply_player_quick_preset(p_uid, &edits);
                                    if changed > 0 {
                                        let detail = if let Some(plan) = plan {
                                            let attrs = plan.attribute_deltas.len();
                                            if attrs > 0 {
                                                format!(
                                                    "CA {}→{} · +{attrs} {} · RCA {}→{} ({})",
                                                    plan.current_ca,
                                                    plan.target_ca,
                                                    this.t("attrs", "chỉ số"),
                                                    plan.starting_rca,
                                                    plan.projected_rca,
                                                    plan.selected_position
                                                )
                                            } else {
                                                format!(
                                                    "CA {}→{} (RCA {})",
                                                    plan.current_ca,
                                                    plan.target_ca,
                                                    plan.projected_rca
                                                )
                                            }
                                        } else {
                                            this.t(
                                                "CA matched to PA in draft",
                                                "Đã nâng CA = PA trong bản nháp",
                                            )
                                            .to_owned()
                                        };
                                        this.live.apply_notice = Some(format!(
                                            "UID {p_uid} · {detail} · {}",
                                            this.t(
                                                "Press Ctrl+S to verify & apply.",
                                                "Nhấn Ctrl+S để kiểm tra & ghi vào FM."
                                            ),
                                        ));
                                    }
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("player-preset-two-footed")
                            .disabled(
                                roster.mode() != ObservationMode::EditorPreview
                                    || roster.ratings(p_uid).is_none(),
                            )
                            .xsmall()
                            .outline()
                            .label(self.t("Two-Footed 20/20", "Thuận 2 chân 20/20"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Admission::Observed(obs)) = &this.live_admission
                                    && let Some(p) = obs.roster().player(p_uid)
                                {
                                    let edits = presets::PlayerQuickPreset::TwoFooted
                                        .build_edits(obs.roster(), p);
                                    let changed =
                                        this.live.apply_player_quick_preset(p_uid, &edits);
                                    if changed > 0 {
                                        this.live.apply_notice = Some(format!(
                                            "UID {p_uid} · {} ({changed}) · {}",
                                            this.t(
                                                "Both feet set to 20 in draft",
                                                "Đã đặt 2 chân = 20 trong bản nháp"
                                            ),
                                            this.t(
                                                "Press Ctrl+S to verify & apply.",
                                                "Nhấn Ctrl+S để kiểm tra & ghi vào FM."
                                            ),
                                        ));
                                    }
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("player-custom-presets")
                            .disabled(roster.mode() != ObservationMode::EditorPreview)
                            .xsmall()
                            .outline()
                            .icon(IconName::BookOpen)
                            .label(self.t("Custom Presets", "Preset JSON"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.open_custom_presets();
                                cx.notify();
                            })),
                    )
                    .child({
                        let frozen = self.live.freeze.is_attributes_frozen(p_uid);
                        let btn = Button::new("player-freeze-attrs")
                            .disabled(
                                self.busy
                                    || roster.mode() != ObservationMode::EditorPreview
                                    || roster.ratings(p_uid).is_none(),
                            )
                            .xsmall()
                            .label(if frozen {
                                self.t("Frozen Stats ●", "Đang khóa chỉ số ●")
                            } else {
                                self.t("Freeze Stats", "Khóa chỉ số")
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_freeze_player_attributes(p_uid, cx);
                            }));
                        if frozen { btn.primary() } else { btn.outline() }
                    })
                    .child({
                        let frozen = self.live.freeze.is_fitness_frozen(p_uid);
                        let btn = Button::new("player-freeze-fitness")
                            .disabled(
                                self.busy
                                    || roster.mode() != ObservationMode::EditorPreview
                                    || editor.and_then(|v| v.dynamic()).is_none(),
                            )
                            .xsmall()
                            .label(if frozen {
                                self.t("Frozen Fit 100% ●", "Đang khóa TL 100% ●")
                            } else {
                                self.t("Freeze Fit 100%", "Khóa TL 100%")
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_freeze_player_fitness(p_uid, cx);
                            }));
                        if frozen { btn.primary() } else { btn.outline() }
                    })
                    .child({
                        let starred = self.live.scout_table.is_shortlisted(p_uid);
                        let btn = Button::new("player-toggle-shortlist")
                            .xsmall()
                            .label(if starred {
                                self.t("★ Shortlisted", "★ Trong mục tiêu")
                            } else {
                                self.t("☆ Shortlist", "☆ Lưu mục tiêu")
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.scout_table.toggle_shortlist(p_uid);
                                cx.notify();
                            }));
                        if starred {
                            btn.primary()
                        } else {
                            btn.outline()
                        }
                    })
                    .child(
                        Button::new("player-copy-template")
                            .disabled(
                                roster.mode() != ObservationMode::EditorPreview
                                    || roster.ratings(p_uid).is_none(),
                            )
                            .xsmall()
                            .outline()
                            .label(self.t("Copy Template", "Chép mẫu"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_player_template(p_uid, cx);
                            })),
                    )
                    .when_some(
                        self.live
                            .cloned_template
                            .as_ref()
                            .filter(|t| {
                                t.source_uid != p_uid
                                    && roster.mode() == ObservationMode::EditorPreview
                            })
                            .map(|t| t.source_name.clone()),
                        |bar, src_name| {
                            bar.child(
                                Button::new("player-paste-attrs")
                                    .xsmall()
                                    .primary()
                                    .label(format!(
                                        "{} ({src_name})",
                                        self.t("Paste Stats", "Dán chỉ số")
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.paste_player_template(
                                            p_uid,
                                            player_clone::CloneScope::Attributes,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("player-paste-pers")
                                    .xsmall()
                                    .outline()
                                    .label(self.t("Paste Mind", "Dán tính cách"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.paste_player_template(
                                            p_uid,
                                            player_clone::CloneScope::PersonalityAndHidden,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("player-paste-full")
                                    .xsmall()
                                    .outline()
                                    .label(self.t("Paste Full", "Dán toàn bộ"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.paste_player_template(
                                            p_uid,
                                            player_clone::CloneScope::Full,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("player-clear-template")
                                    .xsmall()
                                    .ghost()
                                    .label("×")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.cloned_template = None;
                                        cx.notify();
                                    })),
                            )
                        },
                    )
                    .when(roster.staff(p_uid).is_some(), |bar| {
                        bar.child(
                            Button::new("live-open-staff-facet")
                                .xsmall()
                                .outline()
                                .label(self.t("Staff Profile ↗", "Hồ sơ nhân sự ↗"))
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
            .when(self.live.review.history.has(p_uid), |root| root.child(self.undo_draft_button(cx)))
            .when(draft_count > 0, |root| {
                let can_review = roster.mode() == ObservationMode::EditorPreview
                    && matches!(
                        player.kind(),
                        CandidateKind::Player | CandidateKind::PlayerStaff
                    )
                    && !observation.ticket().expired();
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
