//! Unified direct keyboard numeric input widgets for all non-`0..=20` Live Editor fields.
//!
//! Policy:
//! - Only `0..=20` / `1..=20` rating fields (Player Attributes, Hidden, Personality, Position
//!   Familiarity, Morale, Club Facilities, Staff Coaching/Mental/Scouting) use `− / +` steppers.
//! - Every wider numeric field (CA/PA, Reputations, Height/Weight, Caps/Goals, Condition/Sharpness %,
//!   Jadedness, Market Value, Weekly Wage, Squad Number, Club Finances & Reputation, Staff CA/PA &
//!   Reputations, Stadium Capacities & Pitch %) uses direct typed numeric inputs with `Enter` or `✓`.

use super::*;
use managerhub_fm_live::writer::entity_writer::{EntityField, EntityTarget};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum NumericParseMode {
    /// Standard integer parsing. Strips spaces, commas, `£`, `#`, `%`, `_`, and supports `k`/`m`
    /// shorthand (e.g. `50m` -> `50_000_000`, `25k` -> `25_000`, `1.5m` -> `1_500_000`).
    Integer { allow_negative: bool },
    /// Human percentage `0..=100` (optional decimal) scaled into FM's internal integer storage
    /// (e.g. `scale = 100.0` for `0..=10_000` Condition/Sharpness; `scale = 2.0` for `0..=200` Pitch).
    PercentScaled { scale: f64 },
    /// Date input (`YYYY-MM-DD`, `YYYY/MM/DD`, or `YYYYMMDD`) converted to integer `YYYYMMDD`.
    IsoDateYyyymmdd,
}

pub(super) fn parse_direct_number(
    raw: &str,
    mode: NumericParseMode,
    min: i32,
    max: i32,
) -> Option<i32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    match mode {
        NumericParseMode::Integer { allow_negative } => {
            let mut s: String = trimmed
                .chars()
                .filter(|c| !matches!(c, ' ' | ',' | '_' | '£' | '$' | '€' | '#' | '%'))
                .collect();
            if s.is_empty() {
                return None;
            }
            let multiplier: f64 = match s.chars().last() {
                Some('k' | 'K') => {
                    s.pop();
                    1_000.0
                }
                Some('m' | 'M') => {
                    s.pop();
                    1_000_000.0
                }
                _ => 1.0,
            };
            if s.is_empty() || (!allow_negative && s.starts_with('-')) {
                return None;
            }
            let parsed = if multiplier > 1.0 || s.contains('.') {
                let val = s.parse::<f64>().ok()?;
                if !val.is_finite() {
                    return None;
                }
                let scaled = (val * multiplier).round();
                scaled.clamp(f64::from(min), f64::from(max)) as i32
            } else {
                let val = s.parse::<i64>().ok()?;
                val.clamp(i64::from(min), i64::from(max)) as i32
            };
            Some(parsed.clamp(min, max))
        }
        NumericParseMode::PercentScaled { scale } => {
            let cleaned: String = trimmed
                .chars()
                .filter(|c| !matches!(c, ' ' | '%' | ',' | '_'))
                .collect();
            let pct = cleaned.parse::<f64>().ok()?;
            if !pct.is_finite() || pct < 0.0 {
                return None;
            }
            let scaled = (pct.clamp(0.0, 100.0) * scale).round();
            Some((scaled as i32).clamp(min, max))
        }
        NumericParseMode::IsoDateYyyymmdd => {
            let digits: String = trimmed.chars().filter(char::is_ascii_digit).collect();
            if digits.len() != 8 {
                return None;
            }
            let y: i32 = digits[0..4].parse().ok()?;
            let m: u32 = digits[4..6].parse().ok()?;
            let d: u32 = digits[6..8].parse().ok()?;
            chrono::NaiveDate::from_ymd_opt(y, m, d)?;
            let yyyymmdd = y * 10_000 + m as i32 * 100 + d as i32;
            (min..=max).contains(&yyyymmdd).then_some(yyyymmdd)
        }
    }
}

pub(super) struct DirectNumericInputs {
    // Player Overview / Attributes / Contract (17)
    pub(super) ca: Entity<InputState>,
    pub(super) pa: Entity<InputState>,
    pub(super) home_rep: Entity<InputState>,
    pub(super) cur_rep: Entity<InputState>,
    pub(super) world_rep: Entity<InputState>,
    pub(super) height_cm: Entity<InputState>,
    pub(super) weight_kg: Entity<InputState>,
    pub(super) int_caps: Entity<InputState>,
    pub(super) int_goals: Entity<InputState>,
    pub(super) u21_caps: Entity<InputState>,
    pub(super) u21_goals: Entity<InputState>,
    pub(super) condition: Entity<InputState>,
    pub(super) sharpness: Entity<InputState>,
    pub(super) jadedness: Entity<InputState>,
    pub(super) market_value: Entity<InputState>,
    pub(super) weekly_wage: Entity<InputState>,
    pub(super) squad_number: Entity<InputState>,
    pub(super) min_fee_release: Entity<InputState>,
    pub(super) birth_date: Entity<InputState>,
    // Club Finances, Reputation & Attendance (9)
    pub(super) club_balance: Entity<InputState>,
    pub(super) club_rem_xfer: Entity<InputState>,
    pub(super) club_season_xfer: Entity<InputState>,
    pub(super) club_xfer_pct: Entity<InputState>,
    pub(super) club_wage_budget: Entity<InputState>,
    pub(super) club_max_wage: Entity<InputState>,
    pub(super) club_chairman_status: Entity<InputState>,
    pub(super) club_rep: Entity<InputState>,
    pub(super) club_avg_att: Entity<InputState>,
    pub(super) club_min_att: Entity<InputState>,
    pub(super) club_max_att: Entity<InputState>,
    // Staff Ability, Reputations & Contract (6)
    pub(super) staff_ca: Entity<InputState>,
    pub(super) staff_pa: Entity<InputState>,
    pub(super) staff_home_rep: Entity<InputState>,
    pub(super) staff_cur_rep: Entity<InputState>,
    pub(super) staff_world_rep: Entity<InputState>,
    pub(super) staff_wage: Entity<InputState>,
    // Stadium Capacities, Pitch & Decay (5)
    pub(super) stad_cap: Entity<InputState>,
    pub(super) stad_seat: Entity<InputState>,
    pub(super) stad_exp: Entity<InputState>,
    pub(super) stad_pitch: Entity<InputState>,
    pub(super) stad_decay: Entity<InputState>,
    // Nation & Competition (5)
    pub(super) nation_youth_rating: Entity<InputState>,
    pub(super) nation_years_nat: Entity<InputState>,
    pub(super) nation_fifa_pos: Entity<InputState>,
    pub(super) nation_fifa_score: Entity<InputState>,
    pub(super) comp_reputation: Entity<InputState>,
    _subscriptions: Vec<gpui::Subscription>,
}

impl DirectNumericInputs {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let mut subs = Vec::with_capacity(36);
        let mut mk = |window: &mut Window, cx: &mut Context<AppView>| {
            let entity = cx.new(|cx| InputState::new(window, cx));
            subs.push(cx.subscribe(&entity, |_this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }));
            entity
        };
        Self {
            ca: mk(window, cx),
            pa: mk(window, cx),
            home_rep: mk(window, cx),
            cur_rep: mk(window, cx),
            world_rep: mk(window, cx),
            height_cm: mk(window, cx),
            weight_kg: mk(window, cx),
            int_caps: mk(window, cx),
            int_goals: mk(window, cx),
            u21_caps: mk(window, cx),
            u21_goals: mk(window, cx),
            condition: mk(window, cx),
            sharpness: mk(window, cx),
            jadedness: mk(window, cx),
            market_value: mk(window, cx),
            weekly_wage: mk(window, cx),
            squad_number: mk(window, cx),
            min_fee_release: mk(window, cx),
            birth_date: mk(window, cx),
            club_balance: mk(window, cx),
            club_rem_xfer: mk(window, cx),
            club_season_xfer: mk(window, cx),
            club_xfer_pct: mk(window, cx),
            club_wage_budget: mk(window, cx),
            club_max_wage: mk(window, cx),
            club_chairman_status: mk(window, cx),
            club_rep: mk(window, cx),
            club_avg_att: mk(window, cx),
            club_min_att: mk(window, cx),
            club_max_att: mk(window, cx),
            staff_ca: mk(window, cx),
            staff_pa: mk(window, cx),
            staff_home_rep: mk(window, cx),
            staff_cur_rep: mk(window, cx),
            staff_world_rep: mk(window, cx),
            staff_wage: mk(window, cx),
            stad_cap: mk(window, cx),
            stad_seat: mk(window, cx),
            stad_exp: mk(window, cx),
            stad_pitch: mk(window, cx),
            stad_decay: mk(window, cx),
            nation_youth_rating: mk(window, cx),
            nation_years_nat: mk(window, cx),
            nation_fifa_pos: mk(window, cx),
            nation_fifa_score: mk(window, cx),
            comp_reputation: mk(window, cx),
            _subscriptions: subs,
        }
    }

    pub(super) fn localize(
        &self,
        language: Language,
        window: &mut Window,
        cx: &mut Context<AppView>,
    ) {
        let specs: [(&Entity<InputState>, &str, &str); 46] = [
            (&self.ca, "1–200", "1–200"),
            (&self.pa, "1–200", "1–200"),
            (&self.home_rep, "0–10000", "0–10000"),
            (&self.cur_rep, "0–10000", "0–10000"),
            (&self.world_rep, "0–10000", "0–10000"),
            (&self.height_cm, "cm", "cm"),
            (&self.weight_kg, "kg", "kg"),
            (&self.int_caps, "0–255", "0–255"),
            (&self.int_goals, "0–255", "0–255"),
            (&self.u21_caps, "0–255", "0–255"),
            (&self.u21_goals, "0–255", "0–255"),
            (&self.condition, "0–100%", "0–100%"),
            (&self.sharpness, "0–100%", "0–100%"),
            (&self.jadedness, "-10k..10k", "-10k..10k"),
            (&self.market_value, "£ (e.g. 5m)", "£ (vd 5m)"),
            (&self.weekly_wage, "£/wk (e.g. 25k)", "£/tuần (vd 25k)"),
            (&self.squad_number, "1–99", "1–99"),
            (&self.min_fee_release, "£ (e.g. 20m)", "£ (vd 20m)"),
            (&self.birth_date, "YYYY-MM-DD", "YYYY-MM-DD"),
            (&self.club_balance, "£ (e.g. 100m)", "£ (vd 100m)"),
            (&self.club_rem_xfer, "£ (e.g. 50m)", "£ (vd 50m)"),
            (&self.club_season_xfer, "£ (e.g. 50m)", "£ (vd 50m)"),
            (&self.club_xfer_pct, "0–100%", "0–100%"),
            (
                &self.club_wage_budget,
                "£/wk (e.g. 500k)",
                "£/tuần (vd 500k)",
            ),
            (&self.club_max_wage, "£/wk (e.g. 250k)", "£/tuần (vd 250k)"),
            (&self.club_chairman_status, "0–10000", "0–10000"),
            (&self.club_rep, "0–10000", "0–10000"),
            (&self.club_avg_att, "0–250000", "0–250000"),
            (&self.club_min_att, "0–250000", "0–250000"),
            (&self.club_max_att, "0–250000", "0–250000"),
            (&self.staff_ca, "1–200", "1–200"),
            (&self.staff_pa, "1–200", "1–200"),
            (&self.staff_home_rep, "0–10000", "0–10000"),
            (&self.staff_cur_rep, "0–10000", "0–10000"),
            (&self.staff_world_rep, "0–10000", "0–10000"),
            (&self.staff_wage, "£/wk (e.g. 15k)", "£/tuần (vd 15k)"),
            (&self.stad_cap, "e.g. 60000", "vd 60000"),
            (&self.stad_seat, "e.g. 60000", "vd 60000"),
            (&self.stad_exp, "e.g. 80000", "vd 80000"),
            (&self.stad_pitch, "0–100%", "0–100%"),
            (&self.stad_decay, "0–100", "0–100"),
            (&self.nation_youth_rating, "1–200", "1–200"),
            (&self.nation_years_nat, "0–50", "0–50"),
            (&self.nation_fifa_pos, "1–220", "1–220"),
            (&self.nation_fifa_score, "0–2500", "0–2500"),
            (&self.comp_reputation, "1–200", "1–200"),
        ];
        for (input, en, vi) in specs {
            input.update(cx, |state, cx| {
                state.set_placeholder(language.text(en, vi), window, cx);
            });
        }
    }
}

impl AppView {
    /// Direct typed numeric row for Player live fields (`Label | Current Value | [Input] [✓]`).
    /// Commits on either pressing `Enter` inside the input or clicking `✓`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn player_direct_input_row(
        &self,
        id: &'static str,
        p_uid: u32,
        key: &'static str,
        label: &'static str,
        base: i32,
        min: i32,
        max: i32,
        mode: NumericParseMode,
        shown: String,
        input: Entity<InputState>,
        width_px: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let cur = self.live.draft_value(p_uid, key, base);
        let modified = cur != base;
        let parsed_preview = parse_direct_number(input.read(cx).value().as_ref(), mode, min, max);
        let input_enter = input.clone();
        let input_click = input.clone();
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.45))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_xs()
                            .font_weight(if modified {
                                FontWeight::BOLD
                            } else {
                                FontWeight::SEMIBOLD
                            })
                            .text_color(if modified {
                                cx.theme().primary
                            } else {
                                cx.theme().foreground
                            })
                            .child(shown),
                    )
                    .child(
                        div()
                            .w(px(width_px))
                            .capture_key_down(cx.listener(
                                move |this, event: &gpui::KeyDownEvent, window, cx| {
                                    if event.keystroke.key == "enter" {
                                        let raw = input_enter.read(cx).value();
                                        if let Some(val) =
                                            parse_direct_number(raw.as_ref(), mode, min, max)
                                        {
                                            this.live.set_draft_value(
                                                p_uid,
                                                key.into(),
                                                base,
                                                val,
                                                min,
                                                max,
                                            );
                                            input_enter.update(cx, |s, cx| {
                                                s.set_value("", window, cx);
                                            });
                                            cx.stop_propagation();
                                            cx.notify();
                                        }
                                    }
                                },
                            ))
                            .child(Input::new(&input).xsmall()),
                    )
                    .when_some(parsed_preview, |row, val| {
                        row.child(
                            Button::new(id)
                                .xsmall()
                                .primary()
                                .disabled(self.busy)
                                .label("✓")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.live.set_draft_value(
                                        p_uid,
                                        key.into(),
                                        base,
                                        val,
                                        min,
                                        max,
                                    );
                                    input_click.update(cx, |s, cx| {
                                        s.set_value("", window, cx);
                                    });
                                    cx.notify();
                                })),
                        )
                    }),
            )
    }

    /// Compact inline direct numeric input for horizontal toolbars (e.g. CA / PA strip).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn player_direct_inline_input(
        &self,
        id: &'static str,
        p_uid: u32,
        key: &'static str,
        label: &'static str,
        base: i32,
        min: i32,
        max: i32,
        input: Entity<InputState>,
        width_px: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let cur = self.live.draft_value(p_uid, key, base);
        let modified = cur != base;
        let mode = NumericParseMode::Integer {
            allow_negative: min < 0,
        };
        let parsed_preview = parse_direct_number(input.read(cx).value().as_ref(), mode, min, max);
        let input_enter = input.clone();
        let input_click = input.clone();
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(div().text_color(cx.theme().muted_foreground).child(label))
            .child(
                div()
                    .min_w(px(28.))
                    .text_center()
                    .font_weight(FontWeight::BOLD)
                    .text_color(if modified {
                        cx.theme().primary
                    } else {
                        cx.theme().foreground
                    })
                    .child(cur.to_string()),
            )
            .child(
                div()
                    .w(px(width_px))
                    .capture_key_down(cx.listener(
                        move |this, event: &gpui::KeyDownEvent, window, cx| {
                            if event.keystroke.key == "enter" {
                                let raw = input_enter.read(cx).value();
                                if let Some(val) = parse_direct_number(raw.as_ref(), mode, min, max)
                                {
                                    this.live.set_draft_value(
                                        p_uid,
                                        key.into(),
                                        base,
                                        val,
                                        min,
                                        max,
                                    );
                                    input_enter.update(cx, |s, cx| {
                                        s.set_value("", window, cx);
                                    });
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }
                        },
                    ))
                    .child(Input::new(&input).xsmall()),
            )
            .when_some(parsed_preview, |row, val| {
                row.child(
                    Button::new(id)
                        .xsmall()
                        .primary()
                        .disabled(self.busy)
                        .label("✓")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.live
                                .set_draft_value(p_uid, key.into(), base, val, min, max);
                            input_click.update(cx, |s, cx| {
                                s.set_value("", window, cx);
                            });
                            cx.notify();
                        })),
                )
            })
    }

    /// Direct typed numeric row for Club, Staff, and Stadium live fields (`Label | Current | [Input] [✓]`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn entity_direct_input_row(
        &self,
        id: &'static str,
        target: EntityTarget,
        field: EntityField,
        label: &'static str,
        base: i32,
        mode: NumericParseMode,
        display_fn: impl Fn(i32) -> String,
        input: Entity<InputState>,
        width_px: f32,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let cur = self.live.entity_editor.current_value(target, field, base);
        let modified = cur != base;
        let range = field.valid_range();
        let min = *range.start();
        let max = *range.end();
        let busy = self.busy || self.live.entity_editor.busy;
        let row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.45))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            );
        let val_el = div()
            .whitespace_nowrap()
            .text_xs()
            .font_weight(if modified {
                FontWeight::BOLD
            } else {
                FontWeight::SEMIBOLD
            })
            .text_color(if modified {
                cx.theme().primary
            } else {
                cx.theme().foreground
            })
            .child(display_fn(cur));
        if !is_editor {
            return row.child(val_el);
        }
        let parsed_preview = parse_direct_number(input.read(cx).value().as_ref(), mode, min, max);
        let input_enter = input.clone();
        let input_click = input.clone();
        row.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(val_el)
                .child(
                    div()
                        .w(px(width_px))
                        .capture_key_down(cx.listener(
                            move |this, event: &gpui::KeyDownEvent, window, cx| {
                                if event.keystroke.key == "enter" {
                                    let raw = input_enter.read(cx).value();
                                    if let Some(val) =
                                        parse_direct_number(raw.as_ref(), mode, min, max)
                                    {
                                        this.live.entity_editor.stage(target, field, base, val);
                                        input_enter.update(cx, |s, cx| {
                                            s.set_value("", window, cx);
                                        });
                                        cx.stop_propagation();
                                        cx.notify();
                                    }
                                }
                            },
                        ))
                        .child(Input::new(&input).xsmall()),
                )
                .when_some(parsed_preview, |row, val| {
                    row.child(
                        Button::new(id)
                            .xsmall()
                            .primary()
                            .disabled(busy)
                            .label("✓")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.live.entity_editor.stage(target, field, base, val);
                                input_click.update(cx, |s, cx| {
                                    s.set_value("", window, cx);
                                });
                                cx.notify();
                            })),
                    )
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{NumericParseMode, parse_direct_number};

    #[test]
    fn parses_plain_formatted_and_shorthand_integers() {
        let pos = NumericParseMode::Integer {
            allow_negative: false,
        };
        assert_eq!(parse_direct_number("150", pos, 1, 200), Some(150));
        assert_eq!(parse_direct_number(" 250 ", pos, 1, 200), Some(200));
        assert_eq!(
            parse_direct_number("£25,000", pos, 0, 5_000_000),
            Some(25_000)
        );
        assert_eq!(
            parse_direct_number("50m", pos, 0, 2_000_000_000),
            Some(50_000_000)
        );
        assert_eq!(
            parse_direct_number("1.5M", pos, 0, 2_000_000_000),
            Some(1_500_000)
        );
        assert_eq!(parse_direct_number("25k", pos, 0, 5_000_000), Some(25_000));
        assert_eq!(parse_direct_number("#19", pos, 1, 99), Some(19));
        assert_eq!(parse_direct_number("-10", pos, 0, 200), None);
        assert_eq!(parse_direct_number("abc", pos, 0, 200), None);
        assert_eq!(parse_direct_number("", pos, 0, 200), None);

        let signed = NumericParseMode::Integer {
            allow_negative: true,
        };
        assert_eq!(
            parse_direct_number("-150", signed, -10_000, 10_000),
            Some(-150)
        );
        assert_eq!(
            parse_direct_number("-25m", signed, -2_000_000_000, 2_000_000_000),
            Some(-25_000_000)
        );
    }

    #[test]
    fn parses_scaled_percentages_for_condition_and_pitch() {
        let cond = NumericParseMode::PercentScaled { scale: 100.0 };
        assert_eq!(parse_direct_number("100", cond, 0, 10_000), Some(10_000));
        assert_eq!(parse_direct_number("95.5%", cond, 0, 10_000), Some(9_550));
        assert_eq!(parse_direct_number("120", cond, 0, 10_000), Some(10_000));
        assert_eq!(parse_direct_number("-5", cond, 0, 10_000), None);

        let pitch = NumericParseMode::PercentScaled { scale: 2.0 };
        assert_eq!(parse_direct_number("100%", pitch, 0, 200), Some(200));
        assert_eq!(parse_direct_number("75", pitch, 0, 200), Some(150));
    }
}
