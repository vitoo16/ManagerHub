//! Compact, source-bound lane evidence and separate XI tabs.
use super::{AppView, MatchdayView, choice, delta, property, value};
use gpui_kit::{
    component::{ActiveTheme, Disableable, Sizable, button::Button},
    *,
};
use managerhub_domain::{
    opposition::{Lane, LaneMatchup},
    squad::Solution,
};
use managerhub_save_session::{DraftEntity, OpponentMatchupReport};

impl AppView {
    fn lane_label(&self, lane: Lane) -> &'static str {
        match lane {
            Lane::OwnLeftAttack => self.t("Our left attack", "Ta tấn công trái"),
            Lane::OwnRightAttack => self.t("Our right attack", "Ta tấn công phải"),
            Lane::OwnCentralAttack => self.t("Our central attack", "Ta tấn công trung lộ"),
            Lane::Midfield => self.t("Midfield", "Tuyến giữa"),
            Lane::OpponentLeftAttack => self.t("Their left attack", "Địch tấn công trái"),
            Lane::OpponentRightAttack => self.t("Their right attack", "Địch tấn công phải"),
            Lane::OpponentCentralAttack => self.t("Their central attack", "Địch tấn công trung lộ"),
        }
    }

    pub(super) fn opposition_lineup(&self, solution: &Solution, cx: &App) -> Div {
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.matchday_lineup(solution, cx))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Observed slot coverage", "Độ phủ vị trí quan sát")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("Scored / eligible players", "Có điểm / hợp vị trí")),
            );
        for d in &solution.diagnostics {
            panel = panel.child(property(
                d.slot().label().into(),
                format!("{} / {}", d.scored_candidates(), d.eligible_candidates()),
                cx,
            ));
        }
        panel
    }

    pub(super) fn opposition_comparison(
        &self,
        view: &MatchdayView,
        report: &OpponentMatchupReport,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(property(
                self.t("Opponent", "Đối thủ").into(),
                report.opposition.club.full_name.clone(),
                cx,
            ))
            .child(property(
                self.t("Observed opponent roster", "Số cầu thủ đối thủ quan sát")
                    .into(),
                report.opposition.club.player_count.to_string(),
                cx,
            ))
            .child(property(
                self.t(
                    "Hypothetical XI coverage (own / opponent)",
                    "XI giả định (ta / đối thủ)",
                )
                .into(),
                format!(
                    "{}/11 · {}/11",
                    report.own.lineup.len(),
                    report.opposition.solution.lineup.len()
                ),
                cx,
            ))
            .child(
                div().flex().flex_wrap().gap_1().children(
                    [
                        self.t("Lane comparison", "Đối chiếu khu vực"),
                        self.t("Our XI", "XI đội nhà"),
                        self.t("Opponent XI", "XI đối thủ"),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(index, title)| {
                        choice(
                            Button::new(("opposition-page", index))
                                .small()
                                .label(title)
                                .disabled(self.busy || view.opposition_page == index)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(v) = this.matchday.as_mut() {
                                        v.opposition_page = index;
                                    }
                                    cx.notify();
                                })),
                            view.opposition_page == index,
                        )
                    }),
                ),
            );
        match view.opposition_page {
            1 => panel = panel.child(self.opposition_lineup(&report.own, cx)),
            2 => panel = panel.child(self.opposition_lineup(&report.opposition.solution, cx)),
            _ => {
                panel = panel.child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                    "Fixed hypothetical lanes, not observed marking or tactics. Compare the same public attribute (1–20), not role scores or predicted duel winners. A mean is shown only when every player in that group has a known value.",
                    "Khu vực giả định cố định, không phải kèm người hay chiến thuật quan sát. Đối chiếu cùng thuộc tính công khai (1–20), không so điểm vai trò hay dự báo thắng tranh chấp. Chỉ tính trung bình khi biết giá trị của mọi cầu thủ trong nhóm."
                )));
                let Some(lanes) = &report.lanes else {
                    return panel.child(self.matchday_incomplete(cx));
                };
                panel = panel.child(div().flex().flex_wrap().gap_1().children(
                    lanes.iter().enumerate().map(|(index, lane)| {
                        choice(
                            Button::new(("opposition-lane", index))
                                .small()
                                .label(self.lane_label(lane.lane))
                                .disabled(self.busy || view.matchup_lane == index)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(v) = this.matchday.as_mut() {
                                        v.matchup_lane = index;
                                    }
                                    cx.notify();
                                })),
                            view.matchup_lane == index,
                        )
                    }),
                ));
                if let Some(lane) = lanes.get(view.matchup_lane) {
                    panel = panel.child(self.lane_evidence(
                        lane,
                        &report.own,
                        &report.opposition.solution,
                        cx,
                    ));
                }
            }
        }
        panel
    }

    fn lane_evidence(
        &self,
        lane: &LaneMatchup,
        own: &Solution,
        opponent: &Solution,
        cx: &App,
    ) -> Div {
        let names = |solution: &Solution, slots: &[&str]| -> String {
            slots
                .iter()
                .filter_map(|id| solution.lineup.iter().find(|a| a.slot.id == *id))
                .map(|a| format!("{} · {}", a.slot.label(), a.name))
                .collect::<Vec<_>>()
                .join(" / ")
        };
        let fields = |values: &[Option<u8>], mean: Option<f64>| -> String {
            let observed = values
                .iter()
                .map(|v| value(*v))
                .collect::<Vec<_>>()
                .join(" / ");
            format!(
                "{observed} · {}: {}",
                self.t("mean", "TB"),
                mean.map_or_else(|| "—".into(), |m| format!("{m:.1}"))
            )
        };
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.lane_label(lane.lane)),
            )
            .child(property(
                self.t("Our players", "Cầu thủ đội nhà").into(),
                names(own, &lane.own_slots),
                cx,
            ))
            .child(property(
                self.t("Opponent players", "Cầu thủ đối thủ").into(),
                names(opponent, &lane.opponent_slots),
                cx,
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Values follow player order above. Δ = our mean minus opponent mean.",
                        "Giá trị theo thứ tự cầu thủ ở trên. Δ = TB đội nhà trừ TB đối thủ.",
                    )),
            );
        for attr in &lane.attributes {
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(
                        self.field_label(DraftEntity::Player, &format!("attributes.{}", attr.key)),
                    ))
                    .child(property(
                        self.t("Own", "Đội nhà").into(),
                        fields(&attr.own, attr.own_mean),
                        cx,
                    ))
                    .child(property(
                        self.t("Opponent", "Đối thủ").into(),
                        fields(&attr.opponent, attr.opponent_mean),
                        cx,
                    ))
                    .child(property(
                        self.t("Mean difference", "Chênh lệch TB").into(),
                        delta(attr.difference),
                        cx,
                    )),
            );
        }
        panel
    }
}
