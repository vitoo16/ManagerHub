//! Column 3 of Live Player Overview: Contract Snapshot, International Record, 8-Axis Radar, and Key Attributes.
use super::super::super::direct_inputs::NumericParseMode;
use super::super::*;
use super::{overview_card_shell as card_shell, overview_kv_row as kv_row};
use managerhub_fm_live::{EditorValues, RosterObservation};

type RankedSummary<'a> = (Vec<(&'a str, &'a str, u8)>, Vec<(&'a str, &'a str, u8)>);

impl AppView {
    pub(super) fn live_player_overview_col3(
        &self,
        roster: &RosterObservation,
        player: &CandidatePlayer,
        values: &EditorValues,
        sw: Option<RankedSummary<'_>>,
        cx: &mut Context<Self>,
    ) -> Div {
        let p_uid = player.uid();
        let pos_int = NumericParseMode::Integer {
            allow_negative: false,
        };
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

        col3
    }
}
