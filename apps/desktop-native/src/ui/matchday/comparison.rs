//! Compare only reviewed, current assumptions with the same opposing XI.
use super::{AppView, MatchdayView, Request, Tab, choice, delta, value};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};
use managerhub_domain::opposition::{LaneMatchup, Priority};
use managerhub_save_session::{
    ComparedOpponentTrial, DraftEntity, MAX_COMPARED_OPPONENT_TRIALS, OpponentTrialAssumption,
    SavedOpponentTrialComparison, SavedWorkbenchRecord, WorkbenchKind, WorkbenchRequest,
    WorkbenchValue,
};

impl MatchdayView {
    pub(super) fn clear_opponent_comparison(&mut self) {
        self.compare_ids.clear();
        self.comparison = None;
    }

    fn compare_scenario(&self, id: &str) -> Option<&OpponentTrialAssumption> {
        let record = self
            .library
            .as_ref()?
            .records
            .iter()
            .find(|r| r.current && r.id == id)?;
        match &record.value {
            WorkbenchValue::Opposition(scenario) => Some(scenario),
            _ => None,
        }
    }

    fn compare_allowed(&self, id: &str) -> bool {
        let Some(scenario) = self.compare_scenario(id) else {
            return false;
        };
        if self.compare_ids.iter().any(|selected| selected == id) {
            return true;
        }
        self.compare_ids.len() < MAX_COMPARED_OPPONENT_TRIALS
            && self.compare_ids.first().is_none_or(|first| {
                self.compare_scenario(first).is_some_and(|first| {
                    first.opponent_uid == scenario.opponent_uid
                        && first.formation == scenario.formation
                })
            })
    }

    pub(in crate::ui) fn receive_opponent_comparison(
        &mut self,
        result: Box<SavedOpponentTrialComparison>,
    ) {
        if self.tab == Tab::Opposition
            && self.opposition_library_open
            && self.key() == result.baseline.active
            && self
                .compare_ids
                .iter()
                .map(String::as_str)
                .eq(result.trials.iter().map(|r| r.record_id.as_str()))
        {
            self.comparison = Some(result);
            self.confirm_remove = None;
        }
    }
}

fn table_row(label: String, cells: impl IntoIterator<Item = String>, cx: &App) -> Div {
    div()
        .flex()
        .items_start()
        .gap_2()
        .py_1()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .w(px(150.))
                .flex_shrink_0()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .children(
            cells
                .into_iter()
                .map(|text| div().flex_1().min_w_0().text_sm().child(text)),
        )
}

fn metric_row(
    label: &str,
    base: String,
    trials: &[ComparedOpponentTrial],
    cell: impl FnMut(&ComparedOpponentTrial) -> String,
    cx: &App,
) -> Div {
    table_row(
        label.into(),
        std::iter::once(base).chain(trials.iter().map(cell)),
        cx,
    )
}

fn lane_difference(lanes: &[LaneMatchup], priority: &Priority) -> Option<f64> {
    lanes
        .iter()
        .find(|r| r.lane == priority.lane)?
        .attributes
        .iter()
        .find(|a| a.key == priority.attribute)?
        .difference
}

impl AppView {
    fn compare_saved_opponents(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(v) = self.matchday.as_ref() else {
            return;
        };
        if v.tab != Tab::Opposition
            || !v.opposition_library_open
            || v.compare_ids.len() < 2
            || v.compare_ids.len() > MAX_COMPARED_OPPONENT_TRIALS
        {
            return;
        }
        let Some(lib) = v.library.as_ref() else {
            return;
        };
        let Some(expected) = lib.snapshot.token() else {
            return;
        };
        self.start(
            Request::CompareOpponentTrials {
                id: lib.snapshot.id().into(),
                request: WorkbenchRequest {
                    kind: WorkbenchKind::Opposition,
                    active: v.key(),
                    plan: self.squad_controls.plans()[v.plan_index].clone(),
                },
                revision: lib.snapshot.revision().into(),
                expected: expected.into(),
                record_ids: v.compare_ids.clone(),
            },
            cx,
        );
    }

    pub(super) fn opponent_compare_choice(
        &self,
        v: &MatchdayView,
        r: &SavedWorkbenchRecord,
        index: usize,
        cx: &mut Context<Self>,
    ) -> Div {
        let selected = v.compare_ids.iter().position(|id| id == &r.id);
        let id = r.id.clone();
        div().child(choice(
            Button::new(("opponent-compare-pick", index))
                .small()
                .label(selected.map_or_else(
                    || self.t("Compare", "So sánh").to_owned(),
                    |i| format!("{} {}", self.t("Selected", "Đã chọn"), i + 1),
                ))
                .disabled(self.busy || !v.compare_allowed(&r.id))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.busy
                        && let Some(v) = this.matchday.as_mut()
                        && v.compare_allowed(&id)
                    {
                        if let Some(i) = v.compare_ids.iter().position(|r| r == &id) {
                            v.compare_ids.remove(i);
                        } else {
                            v.compare_ids.push(id.clone());
                        }
                        v.comparison = None;
                        v.confirm_remove = None;
                        cx.notify();
                    }
                })),
            selected.is_some(),
        ))
    }

    pub(super) fn opponent_comparison_controls(
        &self,
        v: &MatchdayView,
        cx: &mut Context<Self>,
    ) -> Div {
        div().flex().flex_col().gap_1().p_2().bg(cx.theme().muted).rounded(cx.theme().radius)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Compare saved XIs", "So sánh XI đã lưu")))
            .child(div().text_sm().child(self.t("Select 2–3 current trials of the same opponent and formation. Results are recalculated, never ranked as predicted outcomes.", "Chọn 2–3 XI thử hiện tại của cùng đối thủ và sơ đồ. Tính lại kết quả, không xếp hạng dự báo trận đấu.")))
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().text_sm().child(format!("{}/{} {}", v.compare_ids.len(), MAX_COMPARED_OPPONENT_TRIALS, self.t("selected", "đã chọn"))))
                .child(Button::new("compare-opponents-clear").small().outline().label(self.t("Clear", "Bỏ chọn")).disabled(self.busy || v.compare_ids.is_empty()).on_click(cx.listener(|this, _, _, cx| { if let Some(v)=this.matchday.as_mut() {v.clear_opponent_comparison();} cx.notify(); })))
                .child(Button::new("compare-opponents-run").small().primary().label(self.t("Compare XIs", "So sánh XI")).disabled(self.busy || v.compare_ids.len()<2).on_click(cx.listener(|this, _, _, cx| this.compare_saved_opponents(cx)))))
    }

    pub(super) fn opponent_comparison_panel(
        &self,
        report: &SavedOpponentTrialComparison,
        cx: &mut Context<Self>,
    ) -> Div {
        let base = &report.baseline;
        let trials = &report.trials;
        let number = |n: Option<f64>| n.map_or_else(|| "—".into(), |v| format!("{v:.1}"));
        let plan = if base.active == managerhub_save_session::MatchdayPlanKey::A {
            "A"
        } else {
            "B"
        };
        let formation = crate::ui::scout::formation_label;
        let mut panel = div()
            .flex().flex_col().gap_2().p_3()
            .border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Saved XI comparison", "So sánh XI đã lưu")))
                .child(Button::new("compare-opponents-back").small().outline()
                    .label(self.t("Back to library", "Về thư viện"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this,_,_,cx| {
                        if let Some(v) = this.matchday.as_mut() { v.comparison = None; }
                        cx.notify();
                    }))))
            .child(div().text_sm().child(format!(
                "{} {plan} · {} | {} · {}",
                self.t("Plan", "Phương án"),
                formation(base.own.formation),
                base.opposition.club.full_name,
                formation(base.opposition.solution.formation)
            )))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "One shared baseline and opponent. Same 0–100 role-fit scale; each selected lane attribute is compared across every XI on the original 1–20 scale. — means incomplete evidence. No forecast or plan change.",
                "Chung XI gốc và đối thủ. Điểm vai trò 0–100; so từng thuộc tính ưu tiên giữa mọi XI trên thang gốc 1–20. — là thiếu dữ liệu. Không dự báo hay đổi kế hoạch."
            )));
        let headings = trials.iter().enumerate().map(|(i, r)| {
            let p = &r.scenario.priority;
            format!(
                "{}. {} · {}\n{}",
                i + 1,
                self.lane_label(p.lane),
                self.field_label(DraftEntity::Player, &format!("attributes.{}", p.attribute)),
                r.saved_at
            )
        });
        panel = panel
            .child(table_row(
                self.t("Variant", "Phương án thử").into(),
                std::iter::once(self.t("Baseline", "XI gốc").into()).chain(headings),
                cx,
            ))
            .child(metric_row(
                self.t("Mean role fit (0–100)", "TB vai trò (0–100)"),
                number(base.own.average_role_score),
                trials,
                |r| number(r.evaluation.alternative.average_role_score),
                cx,
            ))
            .child(metric_row(
                self.t("Role-fit Δ vs base", "Đổi vai trò so XI gốc"),
                "0.0".into(),
                trials,
                |r| delta(r.evaluation.comparison.role_fit_delta),
                cx,
            ))
            .child(metric_row(
                self.t("Changed slots / players", "Đổi vị trí / cầu thủ"),
                "0 / 0".into(),
                trials,
                |r| {
                    format!(
                        "{} / {}",
                        value(r.evaluation.comparison.changed_slots),
                        value(r.evaluation.comparison.changed_players)
                    )
                },
                cx,
            ))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Lane differences (own − opponent)",
                "Chênh lệch khu vực (ta − đối thủ)",
            )));
        let mut seen = Vec::new();
        for r in trials {
            let p = &r.scenario.priority;
            if seen.contains(&(p.lane, p.attribute.as_str())) {
                continue;
            }
            seen.push((p.lane, p.attribute.as_str()));
            panel = panel.child(table_row(
                format!(
                    "{} · {}",
                    self.lane_label(p.lane),
                    self.field_label(DraftEntity::Player, &format!("attributes.{}", p.attribute))
                ),
                std::iter::once(delta(
                    base.lanes
                        .as_ref()
                        .and_then(|lanes| lane_difference(lanes, p)),
                ))
                .chain(
                    trials
                        .iter()
                        .map(|r| delta(lane_difference(&r.evaluation.lanes, p))),
                ),
                cx,
            ));
        }
        panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
            "Starting XI · individual role fit",
            "XI chính · điểm phù hợp vai trò",
        )));
        for starter in &base.own.lineup {
            panel = panel.child(table_row(
                starter.slot.label().into(),
                std::iter::once(format!("{} · {}", starter.name, starter.role_score)).chain(
                    trials.iter().map(|r| {
                        r.evaluation
                            .alternative
                            .lineup
                            .iter()
                            .find(|a| a.slot.id == starter.slot.id)
                            .map_or_else(
                                || "—".into(),
                                |a| format!("{} · {}", a.name, a.role_score),
                            )
                    }),
                ),
                cx,
            ));
        }
        panel
    }
}
