//! Live Player attribute cells, contract widgets, and public season statistics.
use super::*;

mod contracts;
mod season;

impl AppView {
    pub(super) fn live_rating(
        &self,
        label: String,
        value: u8,
        allow_zero: bool,
        cx: &App,
    ) -> impl IntoElement {
        let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
        let tier_color: Hsla = attribute_tier(i64::from(value), allow_zero)
            .map(|tier| rgb(palette[tier]).into())
            .unwrap_or(cx.theme().foreground);
        let badge_bg = tier_color.opacity(if self.dark { 0.18 } else { 0.13 });
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py(px(3.))
            .rounded_sm()
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.55))
            .hover(|s| s.bg(cx.theme().accent.opacity(0.65)))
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
                    .w(px(30.))
                    .h(px(22.))
                    .rounded_sm()
                    .bg(badge_bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tier_color)
                    .child(value.to_string()),
            )
    }

    pub(super) fn live_rating_editable(
        &self,
        uid: u32,
        key: String,
        label: String,
        base_value: u8,
        allow_zero: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let min = if allow_zero { 0 } else { 1 };
        let current = self.live.draft_value(uid, &key, i32::from(base_value));
        let modified = current != i32::from(base_value);
        let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
        let tier_color: Hsla = attribute_tier(i64::from(current), allow_zero)
            .map(|tier| rgb(palette[tier]).into())
            .unwrap_or(cx.theme().foreground);
        let badge_bg = tier_color.opacity(if self.dark { 0.18 } else { 0.13 });
        let dec_key = key.clone();
        let inc_key = key.clone();
        let id_base = format!("attr-{uid}-{key}");
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_1()
            .px_2()
            .py(px(3.))
            .rounded_sm()
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.55))
            .hover(|s| s.bg(cx.theme().accent.opacity(0.65)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(if modified {
                        cx.theme().primary
                    } else {
                        cx.theme().muted_foreground
                    })
                    .font_weight(if modified {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(label),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(modified, |r| {
                        let delta = current - i32::from(base_value);
                        r.child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().primary)
                                .child(format!("{delta:+}")),
                        )
                    })
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_base}-dec")))
                            .w(px(20.))
                            .h(px(20.))
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(cx.theme().muted)
                            .hover(|s| s.bg(cx.theme().accent))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.edit_player_rating(
                                    uid,
                                    dec_key.clone(),
                                    i32::from(base_value),
                                    current - 1,
                                    min,
                                );
                                cx.notify();
                            }))
                            .child("−"),
                    )
                    .child(
                        div()
                            .w(px(30.))
                            .h(px(22.))
                            .rounded_sm()
                            .bg(badge_bg)
                            .border_1()
                            .border_color(if modified {
                                cx.theme().primary
                            } else {
                                Hsla::transparent_black()
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tier_color)
                            .child(current.to_string()),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_base}-inc")))
                            .w(px(20.))
                            .h(px(20.))
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(cx.theme().muted)
                            .hover(|s| s.bg(cx.theme().accent))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.edit_player_rating(
                                    uid,
                                    inc_key.clone(),
                                    i32::from(base_value),
                                    current + 1,
                                    min,
                                );
                                cx.notify();
                            }))
                            .child("+"),
                    ),
            )
    }

    pub(super) fn live_club_text(&self, player: &CandidatePlayer) -> String {
        player.club().map_or_else(
            || self.missing_live().into(),
            |link| format!("{} · UID {}", link.club().name(), link.club().uid()),
        )
    }
}
