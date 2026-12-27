//! GPUI rendering for the Live Player Development workbench tab.
use super::super::*;
use super::guide;
use super::scoring::{build_rca_input, inspect_live_ability};
use super::state::{
    BENCHMARK_PRESETS, BUDGET_PRESETS, DevAction, FeasibilityWarning, analysis_key,
};
use managerhub_domain::{development, roles};

impl AppView {
    pub(in crate::ui::live) fn live_player_development_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let mut panel = div().flex().flex_col().gap_3();
        let Some(input) = build_rca_input(roster, player) else {
            return panel.child(self.t(
                "Development simulation requires Editor Preview mode (withheld in Realism mode).",
                "Mô phỏng phát triển cần chế độ Xem trước Editor (ẩn trong chế độ Realism).",
            ));
        };
        let uid = player.uid();
        let expected_key = analysis_key(observation);
        let dev_view = self.live.analysis.dev_view_for_player(&input, uid);
        let cur_pos = dev_view.position.clone();
        let cur_role = dev_view.role_id.clone();
        let cur_duty = dev_view.duty.clone();
        let cur_benchmark = dev_view.benchmark;
        let cur_budget = dev_view.budget;

        let pos_roles: Vec<_> = roles::role_choices()
            .filter(|c| c.positions.iter().any(|p| p == &cur_pos))
            .collect();
        let role_duties: Vec<String> = pos_roles
            .iter()
            .find(|c| c.id == cur_role)
            .map(|c| {
                c.duties
                    .iter()
                    .filter(|d| d.as_str() != "automatic")
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();

        panel = panel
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
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded(px(6.))
                                    .bg(cx.theme().primary.opacity(if self.dark {
                                        0.18
                                    } else {
                                        0.12
                                    }))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(format!("{} {cur_pos}", self.t("Position", "Vị trí"))),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t(
                                        "Click any position on the pitch map to switch.",
                                        "Bấm vị trí trên sơ đồ sân bên trái để đổi.",
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "Each duty keeps its own plan while open.",
                                "Mỗi nhiệm vụ lưu kế hoạch riêng khi mở.",
                            )),
                    ),
            )
            // Role selector
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Role:", "Vai trò:")),
                    )
                    .children(pos_roles.iter().enumerate().map(|(i, choice)| {
                        let role_id = choice.id;
                        let active = cur_role == role_id;
                        let btn = Button::new(("live-dev-role", i))
                            .xsmall()
                            .label(self.t(choice.title, guide::role(choice.id).0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::SelectRole(role_id.to_owned()),
                                    cx,
                                );
                            }));
                        if active { btn.primary() } else { btn.ghost() }
                    })),
            )
            // Duty selector
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Duty:", "Nhiệm vụ:")),
                    )
                    .children(role_duties.iter().enumerate().map(|(i, duty)| {
                        let duty_val = duty.clone();
                        let active = cur_duty == *duty;
                        let btn = Button::new(("live-dev-duty", i))
                            .xsmall()
                            .label(guide::duty(duty, self.vi()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::SelectDuty(duty_val.clone()),
                                    cx,
                                );
                            }));
                        if active { btn.primary() } else { btn.ghost() }
                    })),
            )
            // Benchmark + Budget + Allocate + Reset controls
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Target:", "Mục tiêu:")),
                    )
                    .children(BENCHMARK_PRESETS.iter().copied().map(|bm| {
                        let btn = Button::new(("live-dev-bm", bm as usize))
                            .xsmall()
                            .label(format!("{bm}"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::SetBenchmark(bm),
                                    cx,
                                );
                            }));
                        if cur_benchmark == bm {
                            btn.primary()
                        } else {
                            btn.ghost()
                        }
                    }))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Budget:", "Điểm:")),
                    )
                    .children(BUDGET_PRESETS.iter().copied().map(|pts| {
                        let btn = Button::new(("live-dev-budget", pts as usize))
                            .xsmall()
                            .label(format!("+{pts}"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::SetBudget(pts),
                                    cx,
                                );
                            }));
                        if cur_budget == pts {
                            btn.primary()
                        } else {
                            btn.ghost()
                        }
                    }))
                    .child(
                        Button::new("live-dev-allocate")
                            .small()
                            .outline()
                            .label(self.t("Allocate budget", "Phân bổ điểm"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::AllocateBudget,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("live-dev-reset")
                            .small()
                            .ghost()
                            .label(self.t("Reset player plans", "Đặt lại mọi kế hoạch của cầu thủ"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::ResetScenario,
                                    cx,
                                );
                            })),
                    ),
            );

        let pathway = player.editor_values().and_then(|values| {
            let context = development::pathway::Context {
                age: values.calendar_age(observation.candidate_game_date())?,
                size: values
                    .vitals()
                    .filter(|v| v.height_cm > 0 && v.weight_kg > 0)
                    .map(|v| (v.height_cm, v.weight_kg)),
                susceptibility: values
                    .hidden()
                    .map(|v| v.injury_proneness)
                    .filter(|v| (1..=20).contains(v)),
                budget: cur_budget,
            };
            development::pathway::project(
                &input,
                &dev_view.scenario()?,
                context,
                observation.build(),
            )
        });
        panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
            "Three-season outlook · simulated CA",
            "Lộ trình ba mùa · CA giả lập",
        )));
        if let Some(seasons) = pathway
            && let Some(last) = seasons.last()
            && let (Some(ca), Some(pa)) = (input.actual_ca, input.potential_ability)
        {
            let used = cur_budget.saturating_sub(last.remaining);
            let gain = f64::from(last.virtual_ca) - ca;
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .text_sm()
                    .child(format!("CA {ca:.0} → {} ({gain:+.0})", last.virtual_ca))
                    .child(format!("PA {pa:.0}"))
                    .child(format!(
                        "{used}/{cur_budget} {}",
                        self.t("attribute points used", "điểm thuộc tính đã dùng")
                    ))
                    .child(format!(
                        "{} {}",
                        dev_view.locked.len(),
                        self.t("locked", "chỉ số đã khóa")
                    )),
            );
            let familiarity = last
                .familiarity
                .map_or_else(|| "—".to_owned(), |n| format!("{n}/20"));
            let transition = match last.familiarity {
                None => self.t(
                    "Unknown familiarity. The plan reserves time for retraining as a precaution.",
                    "Chưa rõ độ quen vị trí. Kế hoạch dự phòng thời gian làm quen trong mùa đầu.",
                ),
                Some(0..=9) => self.t(
                    "New position. First-season practice reduces time available for attribute gains.",
                    "Vị trí mới. Mùa đầu dành một phần thời gian tập để làm quen vị trí.",
                ),
                Some(_) => self.t(
                    "The forecast keeps position familiarity unchanged.",
                    "Dự phóng giữ nguyên độ quen vị trí.",
                ),
            };
            panel = panel.child(div().text_sm().child(format!(
                "{cur_pos} · {} {familiarity} · {transition}",
                self.t("Familiarity", "Độ quen vị trí"),
            )));
            let mut previous = ca;
            for (index, season) in seasons.iter().enumerate() {
                let delta = f64::from(season.virtual_ca) - previous;
                previous = f64::from(season.virtual_ca);
                let fit = season
                    .fit
                    .map_or_else(|| "—".to_owned(), |n| format!("{n}/100"));
                let mut card = div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().sidebar)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!(
                                "{} {} · {} {}",
                                self.t("Season", "Mùa"),
                                index + 1,
                                self.t("Age", "Tuổi"),
                                season.age
                            ))
                            .child(format!("CA {} ({delta:+.0})", season.virtual_ca))
                            .child(format!("{} {fit}", self.t("Fit", "Phù hợp"))),
                    );
                if !season.changes.is_empty() {
                    card = card.child(div().flex().flex_wrap().gap_2().text_xs().children(
                        season.changes.iter().map(|&(key, from, to)| {
                            div().child(format!(
                                "{} {from} → {to}",
                                self.live_attribute_label(key, key)
                            ))
                        }),
                    ));
                }
                let note = if season.at_potential {
                    Some(self.t("PA reached", "Đã chạm trần PA"))
                } else if season.remaining == 0 {
                    Some(self.t("All training points used", "Đã dùng hết điểm tập luyện"))
                } else if season.retraining {
                    Some(self.t(
                        "One workload unit reserved for retraining",
                        "Dành một đơn vị tải tập để làm quen vị trí",
                    ))
                } else if season.changes.is_empty() {
                    Some(self.t(
                        "No further gain within this season’s limits",
                        "Không thể tăng thêm trong giới hạn mùa này",
                    ))
                } else {
                    None
                };
                if let Some(note) = note {
                    card = card.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(note),
                    );
                }
                panel = panel.child(card);
            }
            if !last.gaps.is_empty() {
                panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{} ({})", self.t("Goals still open after three seasons", "Mục tiêu chưa đạt sau ba mùa"), last.gaps.len(),
                )))
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                    "Up to three largest weighted gaps. Current → season three / target.",
                    "Tối đa ba khoảng cách lớn nhất theo trọng số. Hiện tại → mùa ba / mục tiêu.",
                )));
                for gap in last.gaps.iter().take(3) {
                    let mut label = self.live_attribute_label(gap.key, gap.key);
                    if gap.locked {
                        label.push_str(self.t(" · Locked", " · Đã khóa"));
                    }
                    panel = panel.child(property(
                        label,
                        format!("{} → {} / {}", gap.initial, gap.projected, gap.target,),
                        cx,
                    ));
                }
                if last.gaps.iter().any(|gap| gap.target == 20) {
                    panel = panel.child(div().text_xs().child(self.t(
                        "The forecast stops new gains at 19. Existing ratings of 20 are preserved.",
                        "Mô phỏng chỉ tăng đến 19. Chỉ số đã đạt 20 được giữ nguyên.",
                    )));
                }
            } else if last.missing_goals == 0 {
                panel = panel
                    .child(self.t("All attribute targets met.", "Đã đạt mọi mục tiêu chỉ số."));
            }
            if last.missing_goals > 0 {
                panel = panel.child(div().text_xs().child(format!(
                    "{} {}",
                    last.missing_goals,
                    self.t("attributes lack data", "chỉ số chưa đủ dữ liệu")
                )));
            }
            for (condition, en, vi) in [
                (
                    seasons.iter().any(|s| s.maintenance),
                    "Physical maintenance takes priority at older ages.",
                    "Ở tuổi cao hơn, ưu tiên duy trì thể lực.",
                ),
                (
                    seasons.iter().any(|s| s.demanding_build),
                    "High power profile. Avoid stacking strength and speed gains.",
                    "Thể chất mạnh. Hạn chế tăng đồng thời sức mạnh và tốc độ.",
                ),
                (
                    last.reduced_load,
                    "Higher injury proneness. Reduce workload and defer physical gains in season one.",
                    "Chỉ số dễ chấn thương cao. Giảm tải và hoãn tăng thể chất trong mùa đầu.",
                ),
                (
                    last.missing_context,
                    "Missing body measurements or injury proneness. Allow at most one physical gain per season.",
                    "Thiếu số đo thể hình hoặc chỉ số dễ chấn thương. Mỗi mùa chỉ tăng tối đa một điểm thể chất.",
                ),
                (
                    true,
                    "Illustrative estimates from advisory RCA changes, capped by PA. No game changes.",
                    "Ước tính theo thay đổi RCA tham khảo, tối đa bằng PA. Không ghi vào game.",
                ),
            ] {
                if condition {
                    panel = panel.child(div().text_xs().child(self.t(en, vi)));
                }
            }
        } else {
            panel = panel.child(self.t(
                "Insufficient age, CA, PA or reliable role data for a projection.",
                "Chưa đủ tuổi, CA, PA hoặc dữ liệu vai trò đáng tin cậy để dự phóng.",
            ));
        }
        panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
            "Manual targets · the forecast may only reach some of them",
            "Mục tiêu tự đặt · dự phóng có thể chỉ đạt một phần",
        )));
        let ability_snap = inspect_live_ability(roster, player, observation.build());
        if let Some((res, warnings)) = dev_view.evaluate(&input, observation.build()) {
            panel = panel
                .child(property(
                    self.t(
                        "Role Fit (Before → After)",
                        "Độ phù hợp vai trò (Trước → Sau)",
                    )
                    .into(),
                    format!(
                        "{} ({:.0}%) → {} ({:.0}%)",
                        res.before.score.map_or("—".into(), |v| format!("{v}/100")),
                        res.before.coverage * 100.0,
                        res.after.score.map_or("—".into(), |v| format!("{v}/100")),
                        res.after.coverage * 100.0,
                    ),
                    cx,
                ))
                .child(property(
                    self.t("Observed Familiarity", "Độ quen vị trí hiện tại")
                        .into(),
                    res.familiarity.map_or("—".into(), |f| format!("{f}/20")),
                    cx,
                ))
                .child(property(
                    self.t("Remaining Potential", "Tiềm năng còn lại").into(),
                    ability_snap
                        .as_ref()
                        .and_then(|s| s.remaining_potential)
                        .map_or("—".into(), |rp| format!("{rp:+}")),
                    cx,
                ));
            if let Some(adv) = &res.editor {
                panel = panel.child(property(
                    self.t(
                        "Advisory RCA (Before → After)",
                        "RCA tham khảo (Trước → Sau)",
                    )
                    .into(),
                    format!(
                        "{} → {} ({})",
                        adv.advisory_rca_before
                            .map_or("—".into(), |v| v.to_string()),
                        adv.advisory_rca_after.map_or("—".into(), |v| v.to_string()),
                        adv.advisory_rca_delta
                            .map_or("—".into(), |d| format!("{d:+}")),
                    ),
                    cx,
                ));
            }
            for warn in &warnings {
                let text = match warn {
                    FeasibilityWarning::ExceedsPotentialAbility { advisory_after, pa } => format!(
                        "{} ({advisory_after} > PA {pa})",
                        self.t("Projected RCA can exceed PA", "RCA dự kiến có thể vượt PA")
                    ),
                    FeasibilityWarning::PositionalRetraining {
                        position,
                        familiarity,
                    } => format!(
                        "{} ({position}, {} {})",
                        self.t(
                            "Retraining hypothesis: unfamiliar position",
                            "Giả lập tập vị trí mới: vị trí chưa quen"
                        ),
                        self.t("familiarity", "độ quen"),
                        familiarity.map_or("0/20".into(), |f| format!("{f}/20")),
                    ),
                    FeasibilityWarning::BudgetUnused { used, budget } => format!(
                        "{} ({used}/{budget})",
                        self.t(
                            "Budget cap / target reached early",
                            "Đã chạm mục tiêu hoặc giới hạn khóa sớm"
                        )
                    ),
                    FeasibilityWarning::RejectedOverrides(n) => format!(
                        "{} ({n})",
                        self.t(
                            "Rejected invalid attribute targets",
                            "Đã từ chối mục tiêu thuộc tính không hợp lệ"
                        )
                    ),
                };
                panel = panel.child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(
                            if matches!(warn, FeasibilityWarning::ExceedsPotentialAbility { .. }) {
                                cx.theme().muted_foreground
                            } else {
                                cx.theme().warning_foreground
                            },
                        )
                        .child(text),
                );
            }
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Demanded Attributes (Lock / Adjust Target)",
                    "Thuộc tính yêu cầu (Khóa / Điều chỉnh mục tiêu)",
                )))
                .children(res.rows.iter().enumerate().map(|(idx, row)| {
                    let key = row.key;
                    let cur_val = row.current;
                    let cur = cur_val.map_or("—".into(), |v| v.to_string());
                    let prop = row.proposed.map_or("—".into(), |v| v.to_string());
                    let chg = row.change.map_or(String::new(), |c| {
                        if c > 0 {
                            format!(" (+{c})")
                        } else {
                            String::new()
                        }
                    });
                    let locked = row.locked;
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().text_sm().child(format!(
                            "{} · {cur} → {prop}{chg} (w{})",
                            self.live_attribute_label(key, key),
                            row.weight
                        )))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new(("live-dev-lock", idx))
                                        .xsmall()
                                        .label(if locked {
                                            self.t("Unlock", "Mở khóa")
                                        } else {
                                            self.t("Lock", "Khóa")
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.dispatch_live_dev_action(
                                                expected_key,
                                                uid,
                                                DevAction::ToggleLock(key.to_owned()),
                                                cx,
                                            );
                                        })),
                                )
                                .when_some(cur_val, |bar, _c| {
                                    bar.child(
                                        Button::new(("live-dev-dec", idx))
                                            .xsmall()
                                            .ghost()
                                            .disabled(locked)
                                            .label("-1")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.dispatch_live_dev_action(
                                                    expected_key,
                                                    uid,
                                                    DevAction::StepOverride {
                                                        key: key.to_owned(),
                                                        delta: -1,
                                                    },
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new(("live-dev-inc", idx))
                                            .xsmall()
                                            .ghost()
                                            .disabled(locked)
                                            .label("+1")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.dispatch_live_dev_action(
                                                    expected_key,
                                                    uid,
                                                    DevAction::StepOverride {
                                                        key: key.to_owned(),
                                                        delta: 1,
                                                    },
                                                    cx,
                                                );
                                            })),
                                    )
                                }),
                        )
                }));
        }
        panel
    }
}
