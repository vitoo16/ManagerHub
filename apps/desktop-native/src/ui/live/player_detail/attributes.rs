//! Live Player Attributes tab (Technical, Mental, Physical, Goalkeeping 1–20 interactive draft editor).
use super::*;

impl AppView {
    pub(super) fn live_player_attributes_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let roster = observation.roster();
        let editor = player.editor_values();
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
                    card =
                        card.child(self.live_rating_editable(p_uid, key, label, value, false, cx));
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
}
