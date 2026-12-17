//! Compact, source-bound lane evidence and separate XI tabs.
use super::{AppView, MatchdayRequest, MatchdayView, Request, Tab, choice, delta, property, value};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};
use managerhub_domain::{
    opposition::{Lane, LaneMatchup, PRIORITY_BONUS_MAX, Priority},
    squad::Solution,
};
use managerhub_save_session::{
    DraftEntity, MatchdayData, OpponentMatchupReport, OpponentTrialReport,
};

impl AppView {
    pub(super) fn lane_label(&self, lane: Lane) -> &'static str {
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
                                        v.confirm_adopt = false;
                                    }
                                    cx.notify();
                                })),
                            view.opposition_page == index,
                        )
                    }),
                ),
            );
        if matches!(
            view.result.as_ref().map(|r| r.data()),
            Some(MatchdayData::OpponentTrial(_))
        ) {
            panel = panel.child(
                Button::new("opposition-last-trial")
                    .small()
                    .label(self.t("View last trial", "Xem XI thử gần nhất"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(v) = this.matchday.as_mut() {
                            v.opposition_page = 3;
                            v.confirm_adopt = false;
                        }
                        cx.notify();
                    })),
            );
        }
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
        cx: &mut Context<Self>,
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
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{} {PRIORITY_BONUS_MAX}. {}",
                        self.t(
                            "Optional trial: add a normalized attribute bonus of up to",
                            "Thử tùy chọn: cộng thưởng thuộc tính chuẩn hóa tối đa"
                        ),
                        self.t("No changes to plans A/B.", "Không thay đổi phương án A/B.")
                    )),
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
        for (index, attr) in lane.attributes.iter().enumerate() {
            let priority = Priority {
                lane: lane.lane,
                attribute: attr.key.into(),
            };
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
                    ))
                    .child(
                        Button::new(("opposition-try-priority", index))
                            .small()
                            .label(self.t(
                                "Try prioritizing this attribute",
                                "Thử ưu tiên thuộc tính này",
                            ))
                            .disabled(self.busy || attr.difference.is_none())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.try_opponent_priority(priority.clone(), cx);
                            })),
                    ),
            );
        }
        panel
    }
    fn try_opponent_priority(&mut self, priority: Priority, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(v) = self.matchday.as_mut().filter(|v| v.tab == Tab::Opposition) else {
            return;
        };
        let report = match v.result.as_ref().map(|r| r.data()) {
            Some(MatchdayData::OpponentMatchups(report)) => report.as_ref(),
            Some(MatchdayData::OpponentTrial(report)) => &report.baseline,
            _ => return,
        };
        if !report.lanes.as_ref().is_some_and(|lanes| {
            lanes.iter().any(|lane| {
                lane.lane == priority.lane
                    && lane
                        .attributes
                        .iter()
                        .any(|a| a.key == priority.attribute && a.difference.is_some())
            })
        }) {
            return;
        }
        let request = MatchdayRequest::OpponentTrial {
            uid: report.opposition.club.uid,
            formation: report.opposition.solution.formation,
            plan: self.squad_controls.plans()[v.plan_index].clone(),
            active: v.key(),
            priority,
        };
        v.result = None;
        self.request_matchday(request, cx);
    }

    fn adopt_opponent_trial(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(view) = self.matchday.as_mut() else {
            return;
        };
        if view.tab != Tab::Opposition
            || view.opposition_page != 3
            || view.opposition_library_open
            || !view.confirm_adopt
        {
            return;
        }
        let Some(preview) = view
            .result
            .as_ref()
            .and_then(|r| r.opponent_trial_adoption())
        else {
            return;
        };
        if preview.plan_index() != view.plan_index {
            return;
        }
        view.confirm_adopt = false;
        self.start(
            Request::AdoptOpponentTrial {
                preview: Box::new(preview),
                plans: Box::new(self.squad_controls.plans().clone()),
            },
            cx,
        );
    }

    fn opposition_adoption_panel(&self, cx: &mut Context<Self>) -> Div {
        let Some(view) = self.matchday.as_ref() else {
            return div();
        };
        let available = view
            .result
            .as_ref()
            .is_some_and(|r| r.can_adopt_opponent_trial());
        let target = if view.plan_index == 0 { "A" } else { "B" };
        let mut panel = div().flex().flex_col().gap_2().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("{} {target}", self.t("Adopt into plan", "Áp dụng vào phương án"))))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Pins all 11 trial starters. Other plan, formation, exclusions and tactical instructions are preserved. This is a working-plan edit, not a save-file change or automatic persistence.",
                "Khóa cả 11 cầu thủ thử nghiệm. Giữ nguyên phương án còn lại, sơ đồ, loại trừ và chỉ dẫn chiến thuật. Chỉ sửa phương án làm việc, không ghi hay tự lưu tệp."
            )));
        if !available {
            return panel.child(
                div()
                    .text_sm()
                    .child(self.t("No new pins to adopt.", "Không có khóa mới để áp dụng.")),
            );
        }
        if view.confirm_adopt {
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("confirm-opponent-adoption")
                            .primary()
                            .label(format!(
                                "{} {target}",
                                self.t("Confirm pin XI in", "Xác nhận khóa XI vào")
                            ))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| this.adopt_opponent_trial(cx))),
                    )
                    .child(
                        Button::new("cancel-opponent-adoption")
                            .outline()
                            .label(self.t("Cancel", "Hủy"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(v) = this.matchday.as_mut() {
                                    v.confirm_adopt = false;
                                }
                                cx.notify();
                            })),
                    ),
            );
        } else {
            panel = panel.child(
                Button::new("review-opponent-adoption")
                    .outline()
                    .label(self.t("Adopt trial XI…", "Áp dụng XI thử…"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(v) = this.matchday.as_mut() {
                            v.confirm_adopt = true;
                        }
                        cx.notify();
                    })),
            );
        }
        panel
    }

    pub(super) fn opposition_trial(
        &self,
        report: &OpponentTrialReport,
        cx: &mut Context<Self>,
    ) -> Div {
        let attr_label = self.field_label(
            DraftEntity::Player,
            &format!("attributes.{}", report.priority.attribute),
        );
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Opponent priority trial · Preview", "Thử nghiệm đội hình đối đầu · Xem trước"
            )))
            .child(property(
                self.t("Opponent", "Đối thủ").into(),
                report.baseline.opposition.club.full_name.clone(), cx,
            ))
            .child(property(
                self.t("Priority", "Ưu tiên").into(),
                format!("{} · {}", self.lane_label(report.priority.lane), attr_label), cx,
            ))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!(
                "{} {} × ({} − 1) / 19. {}",
                self.t("Objective: original role-score sum plus, for each targeted slot,", "Mục tiêu: tổng điểm vai trò gốc cộng, ở mỗi vị trí ưu tiên,"),
                report.max_bonus,
                self.t("attribute", "thuộc tính"),
                self.t("All pins, exclusions and position rules remain. Hypothetical only; no match prediction or automatic change to A/B.", "Giữ nguyên khóa, loại trừ và quy tắc vị trí. Chỉ là giả định; không dự báo trận đấu hay tự đổi A/B.")
            )))
            .child(Button::new("opposition-priority-back")
                .small()
                .label(self.t("Back to comparison", "Về đối chiếu khu vực"))
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(v) = this.matchday.as_mut() {
                        v.opposition_page = 0;
                        v.confirm_adopt = false;
                    }
                    cx.notify();
                })));
        let Some(trial) = report.trial.as_ref() else {
            return panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                    "Complete XIs and known selected attribute values on both sides are required.",
                    "Cần hai XI đầy đủ và biết giá trị thuộc tính đã chọn của cả hai đội.",
                )),
            );
        };
        let before = report
            .baseline
            .lanes
            .as_ref()
            .and_then(|lanes| lanes.iter().find(|r| r.lane == report.priority.lane))
            .and_then(|lane| {
                lane.attributes
                    .iter()
                    .find(|a| a.key == report.priority.attribute)
            });
        let after = trial
            .lane
            .attributes
            .iter()
            .find(|a| a.key == report.priority.attribute);
        let means = |a: Option<f64>, b: Option<f64>| {
            format!(
                "{} → {}",
                a.map_or_else(|| "—".into(), |n| format!("{n:.1}")),
                b.map_or_else(|| "—".into(), |n| format!("{n:.1}"))
            )
        };
        panel = panel
            .child(property(
                self.t("Own mean (1–20)", "TB đội nhà (1–20)").into(),
                means(
                    before.and_then(|a| a.own_mean),
                    after.and_then(|a| a.own_mean),
                ),
                cx,
            ))
            .child(property(
                self.t("Opponent mean (unchanged)", "TB đối thủ (không đổi)")
                    .into(),
                after
                    .and_then(|a| a.opponent_mean)
                    .map_or_else(|| "—".into(), |n| format!("{n:.1}")),
                cx,
            ))
            .child(property(
                self.t("Mean difference", "Chênh lệch TB").into(),
                format!(
                    "{} → {}",
                    delta(before.and_then(|a| a.difference)),
                    delta(after.and_then(|a| a.difference))
                ),
                cx,
            ))
            .child(property(
                self.t("Mean role fit (0–100)", "TB phù hợp vai trò (0–100)")
                    .into(),
                means(
                    report.baseline.own.average_role_score,
                    trial.alternative.average_role_score,
                ),
                cx,
            ))
            .child(property(
                self.t("Role fit change", "Đổi điểm vai trò").into(),
                delta(trial.comparison.role_fit_delta),
                cx,
            ))
            .child(property(
                self.t("Changed slots / players", "Đổi vị trí / cầu thủ")
                    .into(),
                format!(
                    "{} / {}",
                    value(trial.comparison.changed_slots),
                    value(trial.comparison.changed_players)
                ),
                cx,
            ));
        for before in &report.baseline.own.lineup {
            if let Some(after) = trial
                .alternative
                .lineup
                .iter()
                .find(|a| a.slot.id == before.slot.id)
                && before.player_id != after.player_id
            {
                panel = panel.child(property(
                    before.slot.label().into(),
                    format!("{} → {}", before.name, after.name),
                    cx,
                ));
            }
        }
        panel
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Trial XI", "XI thử nghiệm")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                    "Scored candidates in targeted slots must also have the selected attribute.",
                    "Ứng viên có điểm ở vị trí ưu tiên phải biết cả thuộc tính đã chọn.",
                )),
            )
            .child(self.opposition_lineup(&trial.alternative, cx))
            .child(self.opposition_adoption_panel(cx))
    }
}
