//! Football Intelligence UI panels on Player Profile:
//! - Peak CA Predictor & PA Trap Risk card (`Tactics → Development Simulator`)
//! - `🔍 Similar Players` / Successor Finder panel (Top 20 cosine+L1 matches, filters, 5 side-by-side diffs).

use super::super::*;
use crate::ui::live::scout_table::filters::{ATTR_FILTER_CATALOG, attr_index_by_key};
use crate::ui::live::scout_table::pos_bit;
use managerhub_domain::peak_ca::{PeakCaInput, PeakCaVerdict, predict_peak_ca};
use managerhub_domain::similarity::{SimilarityCandidate, SimilarityQuery, find_similar_players};

fn fmt_money_short(gbp: Option<i32>) -> String {
    let Some(v) = gbp else {
        return "—".to_owned();
    };
    if v >= 1_000_000 {
        format!("£{:.1}M", f64::from(v) / 1_000_000.0)
    } else if v >= 1_000 {
        format!("£{}K", v / 1_000)
    } else {
        format!("£{v}")
    }
}

impl AppView {
    /// Realistic Peak CA Predictor card rendered in `Tactics → Development Simulator`.
    /// Returns `None` unless verified Editor hidden/personality/ability data is observed.
    pub(super) fn live_player_peak_ca_card(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &App,
    ) -> Option<Div> {
        let roster = observation.roster();
        if roster.mode() != ObservationMode::EditorPreview {
            return None;
        }
        let p_uid = player.uid();
        let ev = player.editor_values()?;
        let ab = ev.ability()?;
        let pers = ev.personality()?;
        let hid = ev.hidden()?;
        let age = ev
            .calendar_age(observation.candidate_game_date())
            .and_then(|a| u8::try_from(a).ok())?;

        let nat_fitness = roster
            .ratings(p_uid)?
            .find(|(d, _)| d.key() == "naturalFitness")
            .map(|(_, v)| v)?;
        let is_gk = roster
            .familiarity(p_uid)
            .and_then(|it| it.max_by_key(|(_, v)| *v))
            .is_some_and(|(d, v)| d.native_code() == "GK" && v >= 15);
        let club_training = player
            .club()
            .and_then(|c| roster.clubs().club(c.club().uid()))
            .and_then(|c| c.details())
            .and_then(|d| d.facilities)
            .map(|f| f.training_facilities);

        let pred = predict_peak_ca(PeakCaInput {
            age,
            ca: ab.current_ability,
            pa: ab.potential_ability,
            is_goalkeeper: is_gk,
            professionalism: pers.professionalism,
            ambition: pers.ambition,
            determination: roster
                .ratings(p_uid)
                .and_then(|mut it| it.find(|(d, _)| d.key() == "determination").map(|(_, v)| v))
                .unwrap_or(10),
            injury_proneness: hid.injury_proneness,
            natural_fitness: nat_fitness,
            club_training_facilities: club_training,
        })?;

        let emerald = crate::theme::emerald_accent(self.dark);
        let sky = crate::theme::sky_accent(self.dark);
        let amber = crate::theme::amber_accent(self.dark);
        let rose = crate::theme::rose_accent(self.dark);
        let verdict_col = match pred.verdict {
            PeakCaVerdict::MustBuy => emerald,
            PeakCaVerdict::Monitor => sky,
            PeakCaVerdict::PaTrap => rose,
            PeakCaVerdict::Peaked => cx.theme().muted_foreground,
            PeakCaVerdict::Declining => amber,
        };
        let vi = self.vi();

        let metric_box = |label: &'static str, value: String, sub: String, col: Hsla| {
            div()
                .flex_1()
                .min_w(px(120.))
                .px_3()
                .py_2()
                .rounded(px(8.))
                .bg(cx.theme().muted.opacity(0.55))
                .border_1()
                .border_color(cx.theme().border.opacity(0.7))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::BOLD)
                        .text_color(col)
                        .child(value),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(cx.theme().muted_foreground)
                        .child(sub),
                )
        };

        Some(
            div()
                .p_3()
                .rounded(px(10.))
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(if pred.verdict == PeakCaVerdict::PaTrap {
                    rose.opacity(0.65)
                } else {
                    cx.theme().border
                })
                .flex()
                .flex_col()
                .gap_3()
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
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(self.t(
                                    "PEAK CA PREDICTOR & PA TRAP RISK",
                                    "DỰ BÁO ĐỈNH CA THỰC TẾ & CẢNH BÁO BẪY PA",
                                )),
                        )
                        .child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded(px(5.))
                                .bg(verdict_col.opacity(if self.dark { 0.20 } else { 0.14 }))
                                .border_1()
                                .border_color(verdict_col.opacity(0.55))
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(verdict_col)
                                .child(if vi {
                                    pred.verdict.label_vi()
                                } else {
                                    pred.verdict.label_en()
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(metric_box(
                            self.t("REALISTIC PEAK CA", "ĐỈNH CA THỰC TẾ"),
                            format!("{} / {}", pred.realistic_peak_ca, ab.potential_ability),
                            if pred.remaining_realistic_gain > 0 {
                                format!(
                                    "+{} {} (CA {})",
                                    pred.remaining_realistic_gain,
                                    self.t("expected gain", "dự kiến tăng"),
                                    ab.current_ability
                                )
                            } else {
                                format!(
                                    "CA {} ({})",
                                    ab.current_ability,
                                    self.t("ceiling", "chạm trần")
                                )
                            },
                            verdict_col,
                        ))
                        .child(metric_box(
                            self.t("REACH PA CHANCE", "XÁC SUẤT CHẠM PA"),
                            format!("{}%", pred.reach_pa_probability),
                            format!(
                                "{} {} · {} {}",
                                self.t("Pro", "CN"),
                                pers.professionalism,
                                self.t("Inj", "CT"),
                                hid.injury_proneness
                            ),
                            if pred.reach_pa_probability >= 65 {
                                emerald
                            } else if pred.reach_pa_probability >= 40 {
                                amber
                            } else {
                                rose
                            },
                        ))
                        .child(metric_box(
                            self.t("PEAK AGE", "ĐỘ TUỔI ĐỈNH CAO"),
                            format!("{} {}", pred.peak_age, self.t("yo", "tuổi")),
                            format!(
                                "{} {} · {} {}",
                                self.t("Now", "Hiện"),
                                age,
                                self.t("NatFit", "Thể chất"),
                                nat_fitness
                            ),
                            sky,
                        )),
                )
                .when(!pred.drivers.is_empty(), |card| {
                    card.child(div().flex().flex_wrap().gap_2().children(
                        pred.drivers.into_iter().map(|d| {
                            let col = if d.positive { emerald } else { rose };
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded(px(5.))
                                .bg(col.opacity(if self.dark { 0.14 } else { 0.10 }))
                                .text_xs()
                                .text_color(col)
                                .child(format!(
                                    "{} {}",
                                    if d.positive { "✓" } else { "⚠" },
                                    if vi { d.vi } else { d.en }
                                ))
                        }),
                    ))
                }),
        )
    }

    /// Interactive `🔍 Similar Players` / Successor Finder panel on Player Profile.
    pub(super) fn live_player_similar_panel(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let p_uid = player.uid();
        if self.live.scout_table.similar_panel_uid != Some(p_uid) {
            return None;
        }
        let roster = observation.roster();
        let st = &self.live.scout_table;
        let vi = self.vi();

        let mut src_attrs = [0u8; 49];
        if let Some(ratings) = roster.ratings(p_uid) {
            for (def, val) in ratings {
                if let Some(idx) = attr_index_by_key(def.key()) {
                    src_attrs[idx] = self
                        .live
                        .draft_value(p_uid, def.key(), i32::from(val))
                        .clamp(1, 20) as u8;
                }
            }
        }
        let mut src_pos_mask = 0u16;
        let mut best_code = "";
        let mut best_fam = 0u8;
        if let Some(fam) = roster.familiarity(p_uid) {
            for (def, val) in fam {
                if val >= 15 {
                    src_pos_mask |= pos_bit(def.native_code());
                }
                if val > best_fam {
                    best_fam = val;
                    best_code = def.native_code();
                }
            }
            if src_pos_mask == 0 && best_fam > 0 {
                src_pos_mask |= pos_bit(best_code);
            }
        }
        let src_is_gk = best_code == "GK" && best_fam >= 15;
        let src_world = player.world();

        let max_age = st.similar_max_age;
        let min_pa = st.similar_min_pa;
        let exp_only = st.similar_expiring_only;

        let matches = if st.rows.is_empty() {
            Vec::new()
        } else {
            let query = SimilarityQuery {
                source_uid: p_uid,
                source_pos_mask: src_pos_mask,
                source_is_gk: src_is_gk,
                source_attrs: src_attrs,
                max_age,
                min_pa,
                expiring_only: exp_only,
                same_position_only: true,
                limit: 20,
            };
            let iter = st
                .rows
                .iter()
                .filter(|r| r.world.available_in(src_world))
                .map(|r| SimilarityCandidate {
                    uid: r.uid,
                    pos_mask: r.pos_mask,
                    is_gk: r.best_pos == "GK",
                    age: r.age,
                    pa: r.pa,
                    expiring_12m: r.expiring_within_12m,
                    attrs: r.attrs,
                });
            find_similar_players(&query, iter)
        };

        let age_chip =
            |id: &'static str, lbl: &'static str, val: Option<u8>, cx: &mut Context<Self>| {
                let active = max_age == val;
                let btn = Button::new(id).xsmall().label(lbl).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.live.scout_table.similar_max_age = val;
                        cx.notify();
                    },
                ));
                if active { btn.primary() } else { btn.outline() }
            };
        let pa_chip =
            |id: &'static str, lbl: &'static str, val: Option<i16>, cx: &mut Context<Self>| {
                let active = min_pa == val;
                let btn = Button::new(id).xsmall().label(lbl).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.live.scout_table.similar_min_pa = val;
                        cx.notify();
                    },
                ));
                if active { btn.primary() } else { btn.outline() }
            };

        let panel = div()
            .p_3()
            .rounded(px(10.))
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().primary.opacity(0.5))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .pb_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(format!(
                                        "🔍 {} — {}",
                                        self.t(
                                            "Similar Players & Successors",
                                            "Tìm Truyền nhân & Bản sao"
                                        ),
                                        player.name()
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("Top {}", matches.len())),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(age_chip(
                                "sim-age-any",
                                self.t("Any Age", "Mọi tuổi"),
                                None,
                                cx,
                            ))
                            .child(age_chip("sim-age-21", "≤21", Some(21), cx))
                            .child(age_chip("sim-age-23", "≤23", Some(23), cx))
                            .child(age_chip("sim-age-25", "≤25", Some(25), cx))
                            .child(pa_chip("sim-pa-any", "PA", None, cx))
                            .child(pa_chip("sim-pa-150", "PA≥150", Some(150), cx))
                            .child(pa_chip("sim-pa-165", "PA≥165", Some(165), cx))
                            .child({
                                let btn = Button::new("sim-exp-12m")
                                    .xsmall()
                                    .label(self.t("Exp ≤12m", "HĐ ≤12T"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.scout_table.similar_expiring_only =
                                            !this.live.scout_table.similar_expiring_only;
                                        cx.notify();
                                    }));
                                if exp_only {
                                    btn.primary()
                                } else {
                                    btn.outline()
                                }
                            })
                            .child(
                                Button::new("sim-close")
                                    .xsmall()
                                    .ghost()
                                    .label("×")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.scout_table.similar_panel_uid = None;
                                        cx.notify();
                                    })),
                            ),
                    ),
            );

        if st.scanning && st.rows.is_empty() {
            return Some(
                panel.child(
                    div()
                        .py_3()
                        .text_xs()
                        .text_color(cx.theme().primary)
                        .child(self.t(
                            "Indexing live player database to compute profile similarity…",
                            "Đang quét cơ sở dữ liệu cầu thủ để tính độ tương đồng…",
                        )),
                ),
            );
        }

        if matches.is_empty() {
            return Some(panel.child(
                div()
                    .py_3()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No similar players match the active Age / PA / Contract filters.",
                        "Chưa có cầu thủ tương đồng nào khớp bộ lọc Tuổi / PA / Hợp đồng hiện tại.",
                    )),
            ));
        }

        let row_map: std::collections::HashMap<u32, usize> = st
            .rows
            .iter()
            .enumerate()
            .map(|(idx, r)| (r.uid, idx))
            .collect();
        let emerald = crate::theme::emerald_accent(self.dark);
        let amber = crate::theme::amber_accent(self.dark);

        let mut list = div()
            .id(("similar-players-list", p_uid as usize))
            .max_h(px(360.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(4.));

        for (rank, m) in matches.iter().enumerate() {
            let Some(&row_idx) = row_map.get(&m.uid) else {
                continue;
            };
            let cand = &st.rows[row_idx];
            let cand_uid = cand.uid;
            let pct_col = if m.match_pct >= 88 {
                emerald
            } else if m.match_pct >= 78 {
                crate::theme::sky_accent(self.dark)
            } else {
                amber
            };

            let diffs_strip = div().flex().flex_wrap().gap(px(4.)).children(
                m.top_diffs
                    .into_iter()
                    .filter(|&(_, sv, _)| sv > 0)
                    .map(|(idx, sv, cv)| {
                        let def = &ATTR_FILTER_CATALOG[idx];
                        let lbl = if vi { def.vi } else { def.en };
                        let diff_col = if cv >= sv {
                            emerald
                        } else if sv.saturating_sub(cv) <= 2 {
                            amber
                        } else {
                            cx.theme().muted_foreground
                        };
                        div()
                            .px(px(5.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(cx.theme().muted.opacity(0.65))
                            .text_size(px(10.))
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .child(div().text_color(cx.theme().muted_foreground).child(lbl))
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(diff_col)
                                    .child(format!("{cv} vs {sv}")),
                            )
                    }),
            );

            list = list.child(
                div()
                    .id(("sim-row", cand_uid as usize))
                    .px_2()
                    .py(px(6.))
                    .rounded(px(6.))
                    .bg(if rank % 2 == 1 {
                        cx.theme().muted.opacity(0.28)
                    } else {
                        Hsla::transparent_black()
                    })
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
                    .hover(|s| s.bg(cx.theme().accent.opacity(0.35)))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(260.))
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_none()
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .bg(pct_col.opacity(0.18))
                                    .border_1()
                                    .border_color(pct_col.opacity(0.5))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(pct_col)
                                    .child(format!("{}%", m.match_pct)),
                            )
                            .child(self.person_avatar(cand_uid, &cand.name, 26.0, cx))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .items_center()
                                            .gap_2()
                                            .text_xs()
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(cand.name.clone()),
                                            )
                                            .child(self.copy_name_button(
                                                ("sim-copy", cand_uid as usize),
                                                cand.name.clone(),
                                                cx,
                                            ))
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(cx.theme().primary)
                                                    .child(cand.best_pos.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(format!(
                                                        "{} · {} · CA {}/{} · {}",
                                                        cand.age.map_or_else(
                                                            || "—".into(),
                                                            |a| format!("{a}{}", self.t("y", "t"))
                                                        ),
                                                        if cand.club.is_empty() {
                                                            self.t("Free Agent", "Tự do")
                                                        } else {
                                                            cand.club.as_str()
                                                        },
                                                        cand.ca.map_or_else(
                                                            || "—".into(),
                                                            |c| c.to_string()
                                                        ),
                                                        cand.pa.map_or_else(
                                                            || "—".into(),
                                                            |p| p.to_string()
                                                        ),
                                                        fmt_money_short(cand.value_gbp),
                                                    )),
                                            ),
                                    )
                                    .child(diffs_strip),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new(("sim-cmp", cand_uid as usize))
                                    .xsmall()
                                    .outline()
                                    .label(self.t("Compare", "So sánh"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.scout_table.similar_panel_uid = None;
                                        this.quick_compare_player(cand_uid, cx);
                                    })),
                            )
                            .child(
                                Button::new(("sim-open", cand_uid as usize))
                                    .xsmall()
                                    .primary()
                                    .label(self.t("Open", "Mở"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.scout_table.similar_panel_uid = None;
                                        this.live.open_player(cand_uid);
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }

        Some(panel.child(list))
    }
}
