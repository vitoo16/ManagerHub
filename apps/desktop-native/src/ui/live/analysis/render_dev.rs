//! GPUI rendering for the Live Player Development Simulator right-hand pane.
//!
//! Visually synchronized with `render_roles.rs` (`Positions & Best Roles`) beside the shared
//! Left Tactical Pitch (`tactics.rs`): identical heading, score-sorted `small()` Role pills,
//! Duty pills + fit badge, and primary-accented Spotlight card containing the Target/Budget
//! controls + 3-Season Outlook, followed by the 2-column Target Attributes grid.

use super::super::*;
use super::guide;
use super::scoring::{build_rca_input, concrete_role_duties_for_position, inspect_live_ability};
use super::state::{
    BENCHMARK_PRESETS, BUDGET_PRESETS, DevAction, FeasibilityWarning, analysis_key,
};
use managerhub_domain::development;
use managerhub_domain::roles::RoleTarget;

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
            return panel.child(
                div()
                    .p_3()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Development simulation requires Editor mode.",
                        "Mô phỏng phát triển cần chế độ Editor.",
                    )),
            );
        };

        let uid = player.uid();
        let expected_key = analysis_key(observation);
        let dev_view = self.live.analysis.dev_view_for_player(&input, uid);
        let cur_pos = dev_view.position.clone();
        let cur_role = dev_view.role_id.clone();
        let cur_duty = dev_view.duty.clone();
        let cur_benchmark = dev_view.benchmark;
        let cur_budget = dev_view.budget;

        let concrete = concrete_role_duties_for_position(&input, &cur_pos);
        let active_eval = concrete
            .iter()
            .find(|r| r.role_id == cur_role && r.duty == cur_duty)
            .or_else(|| concrete.first());
        let active_role_title = active_eval
            .map(|e| self.t(e.role_title, guide::role(e.role_id).0))
            .unwrap_or_else(|| self.t("Role", "Vai trò"));

        let score_badge = |score: Option<u8>| {
            let Some(s) = score else {
                return div()
                    .flex_none()
                    .px_2()
                    .py(px(2.))
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("—");
            };
            let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
            let scaled = i64::from((u16::from(s) / 5).clamp(1, 20));
            let tier_color: Hsla = attribute_tier(scaled, false)
                .map(|tier| rgb(palette[tier]).into())
                .unwrap_or(cx.theme().foreground);
            div()
                .flex_none()
                .px_2()
                .py(px(2.))
                .rounded_sm()
                .bg(tier_color.opacity(if self.dark { 0.16 } else { 0.12 }))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tier_color)
                .child(format!("{s}/100"))
        };

        // =========================================================================
        // TOP HEADER + ROLE PILLS + DUTY PILLS (100% synced with render_roles.rs)
        // =========================================================================
        panel = panel.child(div().text_sm().font_weight(FontWeight::BOLD).child(format!(
            "{} · {cur_pos}",
            self.t("Development Plan", "Kế hoạch phát triển")
        )));

        let mut seen = std::collections::BTreeSet::new();
        let mut role_pills = div().flex().flex_wrap().gap_2();
        let mut duty_pills = div().flex().flex_wrap().items_center().gap_2();
        for (idx, item) in concrete.iter().enumerate() {
            let role_selected = item.role_id == cur_role && item.position == cur_pos;
            if seen.insert((item.position, item.role_id)) {
                let role = item.role_id;
                let pos = item.position;
                let duty = item.duty.clone();
                let title = self.t(item.role_title, guide::role(role).0);
                let label = item
                    .fit_score
                    .map_or_else(|| title.to_owned(), |score| format!("{title} · {score}"));
                let btn = Button::new(("live-dev-role", idx))
                    .small()
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if role_selected {
                            return;
                        }
                        if let Some(target) = RoleTarget::new(pos, role, &duty) {
                            this.dispatch_live_dev_action(
                                expected_key,
                                uid,
                                DevAction::SelectTarget(target),
                                cx,
                            );
                        }
                    }));
                role_pills = role_pills.child(if role_selected {
                    btn.primary()
                } else {
                    btn.outline()
                });
            }
            if role_selected {
                let duty = item.duty.clone();
                let duty_active = duty == cur_duty;
                let btn = Button::new(("live-dev-duty", idx))
                    .small()
                    .label(guide::duty(&duty, self.vi()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch_live_dev_action(
                            expected_key,
                            uid,
                            DevAction::SelectDuty(duty.clone()),
                            cx,
                        );
                    }));
                duty_pills = duty_pills
                    .child(if duty_active {
                        btn.primary()
                    } else {
                        btn.outline()
                    })
                    .child(score_badge(item.fit_score));
            }
        }
        panel = panel.child(role_pills).child(duty_pills);

        // Evaluate both 3-season pathway & attribute-target simulation once up front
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
        let eval_result = dev_view.evaluate(&input, observation.build());
        let ability_snap = inspect_live_ability(roster, player, observation.build());

        let kpi_tile = |label: &'static str, value: String, sub: String, accent: bool, cx: &App| {
            div()
                .flex_1()
                .min_w(px(110.))
                .px_2()
                .py(px(6.))
                .rounded(px(8.))
                .bg(if accent {
                    cx.theme()
                        .primary
                        .opacity(if self.dark { 0.14 } else { 0.09 })
                } else {
                    cx.theme().muted.opacity(0.55)
                })
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if accent {
                            cx.theme().primary
                        } else {
                            cx.theme().foreground
                        })
                        .child(value),
                )
                .when(!sub.is_empty(), |tile| {
                    tile.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(sub),
                    )
                })
        };

        // =========================================================================
        // CARD 1 — SPOTLIGHT OUTLOOK CARD (matches role_spotlight border & header)
        // =========================================================================
        let mut spotlight = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().primary.opacity(0.55))
            .flex()
            .flex_col()
            .gap_3()
            // Header row: Solid MC badge + Role Title (left) · Auto-Allocate / Reset (right)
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
                                    .rounded_sm()
                                    .bg(cx.theme().primary)
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary_foreground)
                                    .child(cur_pos.clone()),
                            )
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .child(active_role_title),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("live-dev-allocate")
                                    .xsmall()
                                    .primary()
                                    .label(self.t("Auto-Allocate", "Tự phân bổ"))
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
                                    .xsmall()
                                    .outline()
                                    .label(self.t("Reset", "Đặt lại"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.dispatch_live_dev_action(
                                            expected_key,
                                            uid,
                                            DevAction::ResetScenario,
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            )
            // Target & Budget selector bar (unified outline/primary pills)
            .child(
                div()
                    .pb_2()
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.55))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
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
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Target", "Mục tiêu")),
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
                                    btn.outline()
                                }
                            })),
                    )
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
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Budget", "Điểm")),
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
                                    btn.outline()
                                }
                            })),
                    ),
            );

        if let Some(seasons) = pathway
            && let Some(last) = seasons.last()
            && let (Some(ca), Some(pa)) = (input.actual_ca, input.potential_ability)
        {
            let used = cur_budget.saturating_sub(last.remaining);
            let gain = f64::from(last.virtual_ca) - ca;
            let rem_pa = ability_snap
                .as_ref()
                .and_then(|s| s.remaining_potential)
                .map_or_else(
                    || "—".into(),
                    |rp| format!("{} {rp:+}", self.t("Room", "Dư")),
                );
            let (fit_val, fit_sub, fit_gain) = {
                let before = eval_result
                    .as_ref()
                    .and_then(|(res, _)| res.before.score)
                    .or_else(|| active_eval.and_then(|e| e.fit_score));
                let after = last
                    .fit
                    .or_else(|| eval_result.as_ref().and_then(|(res, _)| res.after.score));
                let adv = eval_result
                    .as_ref()
                    .and_then(|(res, _)| res.editor.as_ref())
                    .and_then(|e| e.advisory_rca_after.map(|r| format!("RCA {r}")))
                    .unwrap_or_default();
                let b_str = before.map_or("—".into(), |v| v.to_string());
                let a_str = after.map_or("—".into(), |v| v.to_string());
                let grew = matches!((before, after), (Some(b), Some(a)) if a > b);
                (format!("{b_str} → {a_str}/100"), adv, grew)
            };

            let kpi_row = div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(kpi_tile(
                    self.t("3-Season CA", "CA sau 3 mùa"),
                    format!("{ca:.0} → {} ({gain:+.0})", last.virtual_ca),
                    format!("PA {pa:.0} · {rem_pa}"),
                    gain > 0.0,
                    cx,
                ))
                .child(kpi_tile(
                    self.t("3-Season Fit", "Hợp vai trò (3 mùa)"),
                    fit_val,
                    fit_sub,
                    fit_gain,
                    cx,
                ))
                .child(kpi_tile(
                    self.t("Points Used", "Điểm đã dùng"),
                    format!("{used} / {cur_budget}"),
                    format!("{} {}", dev_view.locked.len(), self.t("locked", "đã khóa")),
                    false,
                    cx,
                ));

            let mut prev_ca = ca;
            let season_cards =
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(seasons.iter().enumerate().map(|(index, season)| {
                        let delta = f64::from(season.virtual_ca) - prev_ca;
                        prev_ca = f64::from(season.virtual_ca);
                        let fit = season
                            .fit
                            .map_or_else(|| "—".to_owned(), |n| format!("{n}"));
                        let badge = if season.at_potential {
                            Some(self.t("PA cap", "Chạm PA"))
                        } else if season.retraining {
                            Some(self.t("Retraining", "Tập vị trí"))
                        } else if season.remaining == 0 {
                            Some(self.t("Budget full", "Hết điểm"))
                        } else if season.changes.is_empty() {
                            Some(self.t("No gain", "Không tăng"))
                        } else {
                            None
                        };

                        div()
                            .flex_1()
                            .min_w(px(155.))
                            .p_2()
                            .rounded(px(8.))
                            .bg(cx.theme().background)
                            .border_1()
                            .border_color(cx.theme().border.opacity(0.75))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_1()
                                    .child(div().text_xs().font_weight(FontWeight::BOLD).child(
                                        format!(
                                            "{}{} · {} {}",
                                            self.t("S", "M"),
                                            index + 1,
                                            self.t("Age", "T"),
                                            season.age
                                        ),
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if delta > 0.0 {
                                                cx.theme().primary
                                            } else {
                                                cx.theme().muted_foreground
                                            })
                                            .child(format!(
                                                "CA {} ({delta:+.0}) · {fit}",
                                                season.virtual_ca
                                            )),
                                    ),
                            )
                            .when(!season.changes.is_empty(), |card| {
                                card.child(div().flex().flex_wrap().gap_1().children(
                                    season.changes.iter().map(|&(key, from, to)| {
                                        div()
                                            .px(px(5.))
                                            .py(px(1.))
                                            .rounded(px(4.))
                                            .bg(cx.theme().muted.opacity(0.7))
                                            .text_xs()
                                            .child(format!(
                                                "{} {from}→{to}",
                                                self.live_attribute_label(key, key)
                                            ))
                                    }),
                                ))
                            })
                            .when_some(badge, |card, note| {
                                card.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(note),
                                )
                            })
                    }));

            spotlight = spotlight.child(kpi_row).child(season_cards);

            if !last.gaps.is_empty() {
                spotlight = spotlight.child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(cx.theme().border.opacity(0.55))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{} ({}):",
                                    self.t("Open gaps", "Chưa đạt"),
                                    last.gaps.len()
                                )),
                        )
                        .children(last.gaps.iter().take(4).map(|gap| {
                            div()
                                .px_2()
                                .py(px(1.))
                                .rounded(px(5.))
                                .bg(cx.theme().muted.opacity(0.65))
                                .text_xs()
                                .child(format!(
                                    "{} {}→{}/{}",
                                    self.live_attribute_label(gap.key, gap.key),
                                    gap.initial,
                                    gap.projected,
                                    gap.target
                                ))
                        })),
                );
            }

            let mut flags: Vec<&'static str> = Vec::new();
            if seasons.iter().any(|s| s.maintenance) {
                flags.push(self.t("Age maintenance", "Ưu tiên giữ thể lực theo tuổi"));
            }
            if last.reduced_load {
                flags.push(self.t("Injury-prone load cap", "Giảm tải do dễ chấn thương"));
            }
            if matches!(last.familiarity, Some(0..=9)) {
                flags.push(self.t("New-position retraining", "Cần thời gian tập vị trí mới"));
            }
            if !flags.is_empty() {
                spotlight = spotlight.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(flags.join(" · ")),
                );
            }
        } else {
            spotlight = spotlight.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Insufficient age, CA, PA or role data for a 3-season projection.",
                        "Chưa đủ tuổi, CA, PA hoặc dữ liệu vai trò để dự phóng 3 mùa.",
                    )),
            );
        }

        panel = panel.child(spotlight);

        // =========================================================================
        // CARD 2 — TARGET ATTRIBUTES (Compact 2-Column Interactive Grid)
        // =========================================================================
        if let Some((res, warnings)) = eval_result {
            let warn_chips: Vec<String> = warnings
                .iter()
                .filter_map(|w| match w {
                    FeasibilityWarning::ExceedsPotentialAbility { advisory_after, pa } => {
                        Some(format!(
                            "{} ({advisory_after} > PA {pa})",
                            self.t("RCA > PA", "RCA vượt PA")
                        ))
                    }
                    FeasibilityWarning::PositionalRetraining {
                        position,
                        familiarity,
                    } => Some(format!(
                        "{} {position} ({}/20)",
                        self.t("Retrain", "Tập vị trí"),
                        familiarity.unwrap_or(0)
                    )),
                    FeasibilityWarning::BudgetUnused { used, budget } => {
                        Some(format!("{} {used}/{budget}", self.t("Budget", "Điểm")))
                    }
                    FeasibilityWarning::RejectedOverrides(_) => None,
                })
                .collect();

            let mid = res.rows.len().div_ceil(2);
            let build_col = |range: std::ops::Range<usize>, cx: &mut Context<Self>| {
                let mut col = div().flex_1().min_w(px(235.)).flex().flex_col().gap(px(2.));
                for idx in range {
                    let row = &res.rows[idx];
                    let key = row.key;
                    let cur_val = row.current;
                    let cur = cur_val.map_or("—".into(), |v| v.to_string());
                    let prop = row.proposed.map_or("—".into(), |v| v.to_string());
                    let delta = row.change.unwrap_or(0);
                    let locked = row.locked;
                    let is_key = row.weight >= 2;
                    col = col.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_2()
                            .py(px(3.))
                            .rounded(px(5.))
                            .border_b_1()
                            .border_color(cx.theme().border.opacity(0.45))
                            .hover(|s| s.bg(cx.theme().accent.opacity(0.5)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .when(is_key, |r| {
                                        r.child(
                                            div()
                                                .w(px(5.))
                                                .h(px(5.))
                                                .rounded_full()
                                                .bg(cx.theme().primary),
                                        )
                                    })
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .font_weight(if delta > 0 {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if locked {
                                                cx.theme().muted_foreground
                                            } else {
                                                cx.theme().foreground
                                            })
                                            .child(self.live_attribute_label(key, key)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .min_w(px(56.))
                                            .text_right()
                                            .text_xs()
                                            .font_weight(if delta > 0 {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(if delta > 0 {
                                                cx.theme().primary
                                            } else {
                                                cx.theme().muted_foreground
                                            })
                                            .child(if delta > 0 {
                                                format!("{cur}→{prop} (+{delta})")
                                            } else {
                                                cur
                                            }),
                                    )
                                    .when_some(cur_val, |bar, _| {
                                        bar.child(
                                            Button::new(("live-dev-dec", idx))
                                                .xsmall()
                                                .ghost()
                                                .disabled(locked)
                                                .label("−")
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
                                                .label("+")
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
                                    })
                                    .child(
                                        Button::new(("live-dev-lock", idx))
                                            .xsmall()
                                            .ghost()
                                            .label(if locked {
                                                self.t("Unlock", "Mở")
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
                                    ),
                            ),
                    );
                }
                col
            };

            let total_rows = res.rows.len();
            let split = mid.min(total_rows);

            let mut attr_card = div()
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border.opacity(0.8))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .pb_1()
                        .border_b_1()
                        .border_color(cx.theme().border.opacity(0.6))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(
                                    self.t("TARGET ATTRIBUTES (1–20)", "CHỈ SỐ MỤC TIÊU (1–20)"),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t(
                                    "● Key role attribute · Simulation only (no game write)",
                                    "● Chỉ số trọng tâm · Chỉ mô phỏng (không ghi vào game)",
                                )),
                        ),
                );

            if !warn_chips.is_empty() {
                attr_card = attr_card.child(div().flex().flex_wrap().gap_1().children(
                    warn_chips.into_iter().map(|w| {
                        div()
                            .px_2()
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(cx.theme().muted.opacity(0.75))
                            .text_xs()
                            .text_color(cx.theme().warning_foreground)
                            .child(w)
                    }),
                ));
            }

            attr_card = attr_card.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .child(build_col(0..split, cx))
                    .when(split < total_rows, |grid| {
                        grid.child(build_col(split..total_rows, cx))
                    }),
            );

            panel = panel.child(attr_card);
        }

        panel
    }
}
