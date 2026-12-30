//! Visual Preferred-Foot card (Left / Right footprints) with dedicated L/R editors.
//!
//! Replaces the old practice of listing `Left Foot` / `Right Foot` as two plain rows inside the
//! Physical attribute block. The card shows two mirrored footprints filled by rating (1–20),
//! an FM-style preference verdict (`Right` / `Left Only` / `Either`), the weaker-foot band, and
//! dedicated `− value +` editors plus quick actions (`Two-footed 20/20`, `Swap L ↔ R`).
//! All edits go through the standard player draft (`edit_player_rating` / quick preset) so
//! CAS + `Ctrl+S` + Undo stay identical to every other attribute.

use super::*;

/// FM-style preferred-foot verdict derived from Left/Right foot ratings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FootPreference {
    LeftOnly,
    Left,
    Either,
    Right,
    RightOnly,
}

impl FootPreference {
    pub(super) fn from_ratings(left: i32, right: i32) -> Self {
        let weaker = left.min(right);
        if weaker >= 15 || left == right {
            return Self::Either;
        }
        match (left > right, weaker <= 5) {
            (true, true) => Self::LeftOnly,
            (true, false) => Self::Left,
            (false, true) => Self::RightOnly,
            (false, false) => Self::Right,
        }
    }

    pub(super) const fn label(self, vi: bool) -> &'static str {
        match (self, vi) {
            (Self::LeftOnly, false) => "Left only",
            (Self::LeftOnly, true) => "Chỉ chân trái",
            (Self::Left, false) => "Left-footed",
            (Self::Left, true) => "Thuận chân trái",
            (Self::Either, false) => "Two-footed",
            (Self::Either, true) => "Thuận hai chân",
            (Self::Right, false) => "Right-footed",
            (Self::Right, true) => "Thuận chân phải",
            (Self::RightOnly, false) => "Right only",
            (Self::RightOnly, true) => "Chỉ chân phải",
        }
    }
}

/// FM weaker-foot strength band for a 1–20 foot rating.
pub(super) const fn foot_strength_band(value: i32, vi: bool) -> &'static str {
    match (value, vi) {
        (..=5, false) => "Very weak",
        (..=5, true) => "Rất yếu",
        (6..=8, false) => "Weak",
        (6..=8, true) => "Yếu",
        (9..=11, false) => "Reasonable",
        (9..=11, true) => "Tạm được",
        (12..=14, false) => "Fairly strong",
        (12..=14, true) => "Khá",
        (15..=17, false) => "Strong",
        (15..=17, true) => "Tốt",
        (_, false) => "Very strong",
        (_, true) => "Rất tốt",
    }
}

impl AppView {
    fn foot_tier_color(&self, value: i32, cx: &App) -> Hsla {
        let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
        attribute_tier(i64::from(value), false)
            .map(|tier| rgb(palette[tier]).into())
            .unwrap_or(cx.theme().foreground)
    }

    /// One mirrored footprint: 5 toes (big toe on the inner side) + a sole filled by rating.
    fn footprint(&self, is_left: bool, value: i32, compact: bool, cx: &App) -> Div {
        let color = self.foot_tier_color(value, cx);
        let ratio = (value.clamp(0, 20) as f32) / 20.0;
        let scale = if compact { 0.78 } else { 1.0 };
        let mut toe_sizes = [5.0_f32, 6.0, 7.0, 8.0, 11.0];
        if !is_left {
            toe_sizes.reverse();
        }
        let toes = toe_sizes.iter().fold(
            div()
                .flex()
                .items_end()
                .justify_center()
                .gap(px(2. * scale)),
            |row, &size| {
                row.child(
                    div()
                        .flex_none()
                        .w(px(size * scale))
                        .h(px(size * scale * 1.15))
                        .rounded_full()
                        .bg(color.opacity(0.35 + 0.65 * ratio)),
                )
            },
        );
        let sole = div()
            .flex_none()
            .w(px(34. * scale))
            .h(px(54. * scale))
            .rounded_full()
            .bg(cx.theme().muted)
            .border_1()
            .border_color(color.opacity(0.55))
            .overflow_hidden()
            .flex()
            .flex_col()
            .justify_end()
            .child(div().w_full().h(relative(ratio)).bg(color.opacity(0.85)));
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(3. * scale))
            .child(toes)
            .child(sole)
    }

    /// Dedicated `− value +` editor for a single foot rating (1–20).
    fn foot_stepper(
        &self,
        p_uid: u32,
        key: &'static str,
        base: i32,
        cx: &mut Context<Self>,
    ) -> Div {
        let current = self.live.draft_value(p_uid, key, base);
        let modified = current != base;
        let color = self.foot_tier_color(current, cx);
        let step = |id: &'static str,
                    sym: &'static str,
                    next: i32,
                    enabled: bool,
                    cx: &mut Context<Self>| {
            div()
                .id(SharedString::from(format!("foot-{p_uid}-{key}-{id}")))
                .flex_none()
                .w(px(22.))
                .h(px(22.))
                .rounded_sm()
                .bg(cx.theme().muted)
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(if enabled {
                    cx.theme().foreground
                } else {
                    cx.theme().muted_foreground.opacity(0.4)
                })
                .when(enabled, |el| {
                    el.cursor_pointer()
                        .hover(|s| s.bg(cx.theme().accent))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_player_rating(p_uid, key.to_owned(), base, next, 1);
                            cx.notify();
                        }))
                })
                .child(sym)
        };
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(step("dec", "−", current - 1, current > 1, cx))
            .child(
                div()
                    .flex_none()
                    .min_w(px(34.))
                    .h(px(24.))
                    .px_1()
                    .rounded_sm()
                    .bg(color.opacity(if self.dark { 0.18 } else { 0.13 }))
                    .border_1()
                    .border_color(if modified {
                        cx.theme().primary
                    } else {
                        Hsla::transparent_black()
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .whitespace_nowrap()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(color)
                    .child(current.to_string()),
            )
            .child(step("inc", "+", current + 1, current < 20, cx))
    }

    /// Visual Preferred-Foot card shared by `Overview` (compact) and `Attributes` (full).
    pub(super) fn live_player_foot_card(
        &self,
        p_uid: u32,
        left_base: i32,
        right_base: i32,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let vi = self.vi();
        let left = self.live.draft_value(p_uid, "leftFoot", left_base);
        let right = self.live.draft_value(p_uid, "rightFoot", right_base);
        let pref = FootPreference::from_ratings(left, right);
        let weaker = left.min(right);
        let pref_color = match pref {
            FootPreference::Either => crate::theme::emerald_accent(self.dark),
            FootPreference::LeftOnly | FootPreference::RightOnly => {
                crate::theme::amber_accent(self.dark)
            }
            _ => cx.theme().primary,
        };

        let side = |is_left: bool, value: i32, base: i32, cx: &mut Context<Self>| {
            let key = if is_left { "leftFoot" } else { "rightFoot" };
            let strong = if is_left { left > right } else { right > left };
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .child(self.footprint(is_left, value, compact, cx))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .whitespace_nowrap()
                        .text_xs()
                        .font_weight(if strong {
                            FontWeight::BOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if strong {
                            cx.theme().foreground
                        } else {
                            cx.theme().muted_foreground
                        })
                        .child(if is_left {
                            self.t("Left (L)", "Trái (L)")
                        } else {
                            self.t("Right (R)", "Phải (R)")
                        }),
                )
                .child(self.foot_stepper(p_uid, key, base, cx))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(foot_strength_band(value, vi)),
                )
        };

        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .pb_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().primary)
                    .child(self.t("PREFERRED FOOT", "CHÂN THUẬN")),
            )
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .px(px(7.))
                    .py(px(1.))
                    .rounded(px(5.))
                    .bg(pref_color.opacity(0.16))
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(pref_color)
                    .child(pref.label(vi)),
            );

        let feet = div()
            .flex()
            .items_start()
            .justify_center()
            .gap(px(if compact { 18. } else { 28. }))
            .py_1()
            .child(side(true, left, left_base, cx))
            .child(side(false, right, right_base, cx));

        let summary = div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(format!(
                "{}: {weaker} · {}",
                self.t("Weaker foot", "Chân không thuận"),
                foot_strength_band(weaker, vi)
            ));

        let swap_edits = vec![
            ("leftFoot".to_owned(), left_base, right),
            ("rightFoot".to_owned(), right_base, left),
        ];
        let both_edits: Vec<(String, i32, i32)> =
            [("leftFoot", left_base), ("rightFoot", right_base)]
                .into_iter()
                .filter(|&(k, b)| self.live.draft_value(p_uid, k, b) != 20)
                .map(|(k, b)| (k.to_owned(), b, 20))
                .collect();
        let actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap_1()
            .child(
                Button::new(SharedString::from(format!("foot-both-{p_uid}")))
                    .xsmall()
                    .outline()
                    .disabled(both_edits.is_empty())
                    .label(self.t("Two-footed 20/20", "Hai chân 20/20"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.apply_player_quick_preset(p_uid, &both_edits);
                        cx.notify();
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("foot-swap-{p_uid}")))
                    .xsmall()
                    .ghost()
                    .disabled(left == right)
                    .label(self.t("Swap L ↔ R", "Đổi L ↔ R"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.apply_player_quick_preset(p_uid, &swap_edits);
                        cx.notify();
                    })),
            );

        div()
            .when(!compact, |d| d.flex_1().min_w(px(210.)))
            .p_2()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2()
            .child(header)
            .child(feet)
            .child(summary)
            .child(actions)
    }
}

#[cfg(test)]
mod tests {
    use super::{FootPreference, foot_strength_band};

    #[test]
    fn preference_follows_fm_conventions() {
        assert_eq!(FootPreference::from_ratings(7, 20), FootPreference::Right);
        assert_eq!(
            FootPreference::from_ratings(20, 4),
            FootPreference::LeftOnly
        );
        assert_eq!(FootPreference::from_ratings(16, 20), FootPreference::Either);
        assert_eq!(FootPreference::from_ratings(10, 10), FootPreference::Either);
        assert_eq!(
            FootPreference::from_ratings(3, 18),
            FootPreference::RightOnly
        );
    }

    #[test]
    fn weaker_foot_bands_cover_full_scale() {
        assert_eq!(foot_strength_band(1, false), "Very weak");
        assert_eq!(foot_strength_band(7, false), "Weak");
        assert_eq!(foot_strength_band(10, false), "Reasonable");
        assert_eq!(foot_strength_band(13, true), "Khá");
        assert_eq!(foot_strength_band(16, false), "Strong");
        assert_eq!(foot_strength_band(20, false), "Very strong");
    }
}
