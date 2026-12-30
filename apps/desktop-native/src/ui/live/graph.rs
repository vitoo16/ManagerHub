//! Observed Nation, Competition, and Team explorers with live Nation & Competition editors.
use super::direct_inputs::NumericParseMode;
use super::*;
use managerhub_fm_live::writer::entity_writer::{
    CompetitionField, EntityField, EntityTarget, NationField,
};
use std::num::NonZeroU32;

impl AppView {
    pub(super) fn live_nations(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let search = self.live.nation_search.read(cx).value().to_string();
        let mut list = div()
            .min_h_0()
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
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Nations", "Quốc gia")),
            )
            .child(Input::new(&self.live.nation_search).disabled(self.busy));
        if let Some(page) = roster.browse_nations(&search, self.live.nation_offset, LIVE_PAGE_SIZE)
        {
            let total = page.total;
            let offset = page.offset;
            list = list
                .child(div().text_sm().child(format!(
                    "{}–{} / {total}",
                    if total == 0 { 0 } else { offset + 1 },
                    (offset + LIVE_PAGE_SIZE).min(total)
                )))
                .child(
                    div()
                        .id("live-nation-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|nation| {
                            let uid = nation.uid();
                            Self::entity_list_row(
                                ("live-nation", uid as usize),
                                nation.name().to_owned(),
                                uid.to_string(),
                                self.live.nation_selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.nation_selected = Some(uid);
                                    this.live.compact_detail = true;
                                    cx.notify();
                                },
                            ))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("live-nation-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.nation_offset = offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-nation-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.nation_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .nation_selected
            .and_then(|uid| roster.nation(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select a nation to view its competitions.",
                            "Chọn một quốc gia để xem các giải đấu trực thuộc.",
                        ))
                        .into_any_element()
                },
                |nation| {
                    let uid = nation.uid();
                    let domestic_comps: Vec<_> = roster
                        .competitions()
                        .iter()
                        .filter(|c| c.nation_uid() == Some(uid))
                        .collect();
                    let mut comp_list = div()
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
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(format!(
                                    "{} ({})",
                                    self.t("DOMESTIC COMPETITIONS", "GIẢI ĐẤU QUỐC NỘI"),
                                    domestic_comps.len()
                                )),
                        );
                    if domestic_comps.is_empty() {
                        comp_list = comp_list.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("No competitions listed.", "Không có giải đấu nào.")),
                        );
                    } else {
                        for comp in domestic_comps.into_iter().take(25) {
                            let c_uid = comp.uid();
                            comp_list = comp_list.child(
                                div()
                                    .id(("nation-comp", c_uid as usize))
                                    .px_2()
                                    .py(px(3.))
                                    .rounded_sm()
                                    .border_b_1()
                                    .border_color(cx.theme().border.opacity(0.5))
                                    .hover(|s| s.bg(cx.theme().accent))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.object = LiveObject::Competition;
                                        this.live.comp_selected = Some(c_uid);
                                        this.live.compact_detail = true;
                                        cx.notify();
                                    }))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .text_xs()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(comp.name().to_owned()),
                                    )
                                    .child(
                                        div()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!("#{c_uid}")),
                                    ),
                            );
                        }
                    }
                    let nation_editor_card = if let (Some(nd), Some(nz)) =
                        (nation.details(), NonZeroU32::new(uid))
                    {
                        let target = EntityTarget::Nation(nz);
                        let is_editor = roster.mode() == ObservationMode::EditorPreview;
                        let pos_int = NumericParseMode::Integer {
                            allow_negative: false,
                        };
                        let dev_label = match nd.development {
                            1 => self.t("Developed", "Phát triển"),
                            2 => self.t("Developing", "Đang phát triển"),
                            _ => self.t("Emerging", "Mới nổi"),
                        };
                        let yrs_unit = self.t("yrs", "năm");
                        let imp_labels = [
                            self.t("Very Important", "Rất quan trọng"),
                            self.t("Important", "Quan trọng"),
                            self.t("Unimportant", "Ít quan trọng"),
                            self.t("Minimal", "Rất thấp"),
                        ];
                        let dev_base = i32::from(nd.development);
                        let dev_cur = self.live.entity_editor.current_value(
                            target,
                            EntityField::Nation(NationField::Development),
                            dev_base,
                        );
                        let dev_opts: [(i32, &str, &str); 3] = [
                            (1, "Developed", "Phát triển"),
                            (2, "Developing", "Đang phát triển"),
                            (3, "Emerging", "Mới nổi"),
                        ];
                        let card = div()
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
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(cx.theme().primary)
                                            .child(self.t(
                                                "NATION PROFILE & LIVE EDITOR (10 FIELDS)",
                                                "HỒ SƠ QUỐC GIA & CHỈNH TRỰC TIẾP (10 TRƯỜNG)",
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!(
                                                "FIFA #{} ({} pts) · {dev_label}",
                                                nd.fifa_position, nd.fifa_score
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
                                            .child(
                                                self.t("Development State", "Mức độ phát triển"),
                                            ),
                                    )
                                    .child(div().flex().flex_wrap().gap_1().children(
                                        dev_opts.into_iter().map(|(val, en, vi_l)| {
                                            let active = dev_cur == val;
                                            let btn = Button::new(("nat-dev", val as usize))
                                                .xsmall()
                                                .disabled(!is_editor || self.busy)
                                                .label(self.t(en, vi_l))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.live.entity_editor.stage(
                                                        target,
                                                        EntityField::Nation(
                                                            NationField::Development,
                                                        ),
                                                        dev_base,
                                                        val,
                                                    );
                                                    cx.notify();
                                                }));
                                            if active { btn.primary() } else { btn.outline() }
                                        }),
                                    )),
                            )
                            .child(self.entity_direct_input_row(
                                "nation-youth-rating",
                                target,
                                EntityField::Nation(NationField::YouthRating),
                                self.t("Youth Rating (1–200)", "Chỉ số đào tạo trẻ (1–200)"),
                                i32::from(nd.youth_rating),
                                pos_int,
                                |v| format!("{v}/200"),
                                self.live.direct_inputs.nation_youth_rating.clone(),
                                82.0,
                                is_editor,
                                cx,
                            ))
                            .child(self.entity_stepper(
                                "nation-economy",
                                target,
                                EntityField::Nation(NationField::Economy),
                                self.t("Economy (1–20)", "Kinh tế (1–20)"),
                                i32::from(nd.economy.max(1)),
                                1,
                                |v| format!("{v}/20"),
                                is_editor,
                                cx,
                            ))
                            .child(self.entity_stepper(
                                "nation-importance",
                                target,
                                EntityField::Nation(NationField::GameImportance),
                                self.t("Game Importance (1–4)", "Tầm quan trọng bóng đá (1–4)"),
                                i32::from(nd.game_importance),
                                1,
                                move |v| {
                                    let idx = (v.clamp(1, 4) - 1) as usize;
                                    format!("{v} ({})", imp_labels[idx])
                                },
                                is_editor,
                                cx,
                            ))
                            .child(self.entity_stepper(
                                "nation-league-imp",
                                target,
                                EntityField::Nation(NationField::LeagueImportance),
                                self.t("League Standard (1–4)", "Tầm quan trọng giải VĐQG (1–4)"),
                                i32::from(nd.league_importance.clamp(1, 4)),
                                1,
                                move |v| {
                                    let idx = (v.clamp(1, 4) - 1) as usize;
                                    format!("{v} ({})", imp_labels[idx])
                                },
                                is_editor,
                                cx,
                            ))
                            .child(self.entity_stepper(
                                "nation-fa-fin",
                                target,
                                EntityField::Nation(NationField::FaFinancialPower),
                                self.t(
                                    "FA Financial Power (0–20)",
                                    "Tiềm lực tài chính LĐBĐ (0–20)",
                                ),
                                i32::from(nd.fa_financial_power),
                                1,
                                |v| format!("{v}/20"),
                                is_editor,
                                cx,
                            ))
                            .child(self.entity_stepper(
                                "nation-fa-pat",
                                target,
                                EntityField::Nation(NationField::FaPatience),
                                self.t("FA Patience (0–20)", "Độ kiên nhẫn LĐBĐ (0–20)"),
                                i32::from(nd.fa_patience),
                                1,
                                |v| format!("{v}/20"),
                                is_editor,
                                cx,
                            ))
                            .child(self.entity_direct_input_row(
                                "nation-years-nat",
                                target,
                                EntityField::Nation(NationField::YearsToGainNationality),
                                self.t(
                                    "Years to Gain Nationality (0–50)",
                                    "Số năm nhập tịch (0–50)",
                                ),
                                i32::from(nd.years_to_gain_nationality.max(0)),
                                pos_int,
                                move |v| format!("{v} {yrs_unit}"),
                                self.live.direct_inputs.nation_years_nat.clone(),
                                72.0,
                                is_editor,
                                cx,
                            ))
                            .child(self.entity_direct_input_row(
                                "nation-fifa-pos",
                                target,
                                EntityField::Nation(NationField::FifaPosition),
                                self.t("FIFA World Rank (1–220)", "Thứ hạng FIFA (1–220)"),
                                i32::from(nd.fifa_position.clamp(1, 220)),
                                pos_int,
                                |v| format!("#{v}"),
                                self.live.direct_inputs.nation_fifa_pos.clone(),
                                72.0,
                                is_editor,
                                cx,
                            ))
                            .child(self.entity_direct_input_row(
                                "nation-fifa-score",
                                target,
                                EntityField::Nation(NationField::FifaScore),
                                self.t(
                                    "FIFA Ranking Points (0–2,500)",
                                    "Điểm bảng xếp hạng FIFA (0–2,500)",
                                ),
                                i32::from(nd.fifa_score.clamp(0, 2_500)),
                                pos_int,
                                |v| format!("{v} pts"),
                                self.live.direct_inputs.nation_fifa_score.clone(),
                                82.0,
                                is_editor,
                                cx,
                            ))
                            .child(self.entity_action_bar("nation", target, is_editor, cx));
                        Some(card)
                    } else {
                        None
                    };
                    div()
                        .id(("nation-detail", uid as usize))
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            profiles::identity_surface(cx)
                                .child(
                                    div()
                                        .text_xl()
                                        .font_weight(FontWeight::BOLD)
                                        .child(nation.name().to_owned()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("UID #{uid}")),
                                ),
                        )
                        .when_some(nation_editor_card, |root, card| root.child(card))
                        .child(comp_list)
                        .into_any_element()
                },
            );
        self.live_split(list, detail, compact, cx)
    }

    pub(super) fn live_competitions(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let search = self.live.comp_search.read(cx).value().to_string();
        let mut list = div()
            .min_h_0()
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
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Competitions", "Giải đấu")),
            )
            .child(Input::new(&self.live.comp_search).disabled(self.busy));
        if let Some(page) =
            roster.browse_competitions(&search, self.live.comp_offset, LIVE_PAGE_SIZE)
        {
            let total = page.total;
            let offset = page.offset;
            list = list
                .child(div().text_sm().child(format!(
                    "{}–{} / {total}",
                    if total == 0 { 0 } else { offset + 1 },
                    (offset + LIVE_PAGE_SIZE).min(total)
                )))
                .child(
                    div()
                        .id("live-comp-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|comp| {
                            let uid = comp.uid();
                            Self::entity_list_row(
                                ("live-comp", uid as usize),
                                comp.name().to_owned(),
                                uid.to_string(),
                                self.live.comp_selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.comp_selected = Some(uid);
                                    this.live.compact_detail = true;
                                    cx.notify();
                                },
                            ))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("live-comp-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.comp_offset = offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-comp-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.comp_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .comp_selected
            .and_then(|uid| roster.competition(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select an observed competition to inspect.",
                            "Chọn một giải đấu quan sát được để xem hồ sơ.",
                        ))
                        .into_any_element()
                },
                |comp| {
                    let uid = comp.uid();
                    let nation_label = comp
                        .nation_uid()
                        .map(|n_uid| {
                            roster
                                .nation(n_uid)
                                .map(|n| format!("{} · UID {n_uid}", n.name()))
                                .unwrap_or_else(|| format!("UID {n_uid}"))
                        })
                        .unwrap_or_else(|| {
                            self.t("International / Continental", "Quốc tế / Châu lục")
                                .into()
                        });
                    let rgb_hex = |c: [u8; 3]| {
                        ((u32::from(c[0])) << 16) | ((u32::from(c[1])) << 8) | u32::from(c[2])
                    };
                    let comp_colors = comp
                        .details()
                        .and_then(|d| d.bg_rgb.map(|bg| (bg, d.fg_rgb)));
                    let mut detail = div()
                        .id(("comp-detail", uid as usize))
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            profiles::identity_surface(cx)
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .when_some(comp_colors, |row, (bg, fg)| {
                                            let fg_c = fg.map_or(0xffffff, rgb_hex);
                                            row.child(
                                                div()
                                                    .px_2()
                                                    .py(px(2.))
                                                    .rounded_sm()
                                                    .bg(rgb(rgb_hex(bg)))
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(fg_c))
                                                    .child(
                                                        comp.short_name()
                                                            .unwrap_or("COMP")
                                                            .chars()
                                                            .take(8)
                                                            .collect::<String>(),
                                                    ),
                                            )
                                        })
                                        .child(
                                            div()
                                                .text_xl()
                                                .font_weight(FontWeight::BOLD)
                                                .child(comp.name().to_owned()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "UID #{uid} · {nation_label}{}",
                                            comp.short_name()
                                                .map(|s| format!(" · {s}"))
                                                .unwrap_or_default()
                                        )),
                                ),
                        );
                    if let Some(n_uid) = comp.nation_uid()
                        && roster.nation(n_uid).is_some()
                    {
                        detail = detail.child(
                            div().flex().child(
                                Button::new("live-comp-open-nation")
                                    .small()
                                    .outline()
                                    .label(self.t("Open Nation ↗", "Mở quốc gia ↗"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.open_nation(n_uid);
                                        cx.notify();
                                    })),
                            ),
                        );
                    }
                    if let (Some(cd), Some(nz)) = (comp.details(), NonZeroU32::new(uid)) {
                        let target = EntityTarget::Competition(nz);
                        let can_edit = roster.mode() == ObservationMode::EditorPreview
                            && (1..=200).contains(&cd.reputation);
                        let rep_card = div()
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
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(cx.theme().primary)
                                            .child(self.t(
                                                "COMPETITION REPUTATION · LIVE EDITOR",
                                                "DANH TIẾNG GIẢI ĐẤU · CHỈNH TRỰC TIẾP",
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!(
                                                "{}: {}/200",
                                                self.t("Previous", "Mùa trước"),
                                                cd.previous_reputation
                                            )),
                                    ),
                            )
                            .child(self.entity_direct_input_row(
                                "comp-reputation",
                                target,
                                EntityField::Competition(CompetitionField::Reputation),
                                self.t("Reputation (1–200)", "Danh tiếng giải đấu (1–200)"),
                                i32::from(cd.reputation),
                                NumericParseMode::Integer {
                                    allow_negative: false,
                                },
                                |v| format!("{v}/200"),
                                self.live.direct_inputs.comp_reputation.clone(),
                                82.0,
                                can_edit,
                                cx,
                            ))
                            .child(self.entity_stepper(
                                "comp-prev-rep",
                                target,
                                EntityField::Competition(CompetitionField::PreviousReputation),
                                self.t(
                                    "Previous Reputation (0–200)",
                                    "Danh tiếng mùa trước (0–200)",
                                ),
                                i32::from(cd.previous_reputation),
                                1,
                                |v| format!("{v}/200"),
                                roster.mode() == ObservationMode::EditorPreview,
                                cx,
                            ))
                            .child(self.entity_action_bar(
                                "comp",
                                target,
                                roster.mode() == ObservationMode::EditorPreview,
                                cx,
                            ));
                        detail = detail.child(rep_card);
                    }
                    detail.into_any_element()
                },
            );
        self.live_split(list, detail, compact, cx)
    }

    pub(super) fn live_teams(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let search = self.live.team_search.read(cx).value().to_string();
        let mut list = div()
            .min_h_0()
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
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Teams", "Đội bóng")),
            )
            .child(Input::new(&self.live.team_search).disabled(self.busy));
        if let Some(page) = roster.browse_teams(&search, self.live.team_offset, LIVE_PAGE_SIZE) {
            let total = page.total;
            let offset = page.offset;
            list = list
                .child(div().text_sm().child(format!(
                    "{}–{} / {total}",
                    if total == 0 { 0 } else { offset + 1 },
                    (offset + LIVE_PAGE_SIZE).min(total)
                )))
                .child(
                    div()
                        .id("live-team-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|team| {
                            let uid = team.uid();
                            let club_uid = team.club_uid();
                            let club_label = roster
                                .clubs()
                                .club(club_uid)
                                .map(|c| c.club().name().to_owned())
                                .unwrap_or_else(|| format!("Club {club_uid}"));
                            Self::entity_list_row(
                                ("live-team", uid as usize),
                                club_label,
                                format!("Team {uid}"),
                                self.live.team_selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.team_selected = Some(uid);
                                    this.live.compact_detail = true;
                                    cx.notify();
                                },
                            ))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("live-team-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.team_offset = offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-team-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.team_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .team_selected
            .and_then(|uid| roster.team(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select a team to view its parent club.",
                            "Chọn một đội bóng để xem CLB chủ quản.",
                        ))
                        .into_any_element()
                },
                |team| {
                    let uid = team.uid();
                    let club_uid = team.club_uid();
                    let club_name = roster
                        .clubs()
                        .club(club_uid)
                        .map(|c| c.club().name().to_owned())
                        .unwrap_or_else(|| format!("Club #{club_uid}"));
                    let sibling_teams = roster.club_teams(club_uid).len();
                    let mut detail = div()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            profiles::identity_surface(cx)
                                .child(
                                    div()
                                        .text_xl()
                                        .font_weight(FontWeight::BOLD)
                                        .child(format!("{club_name} · Team #{uid}")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "{}: {sibling_teams}",
                                            self.t("Teams in club", "Số đội thuộc CLB")
                                        )),
                                ),
                        );
                    if roster.clubs().club(club_uid).is_some() {
                        detail = detail.child(
                            Button::new("live-team-open-club")
                                .small()
                                .primary()
                                .label(format!("{} {club_name} ↗", self.t("Open", "Mở")))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_club(club_uid);
                                    cx.notify();
                                })),
                        );
                    }
                    detail.into_any_element()
                },
            );
        self.live_split(list, detail, compact, cx)
    }
}
