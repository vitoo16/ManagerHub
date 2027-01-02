//! Visual Scout Table row renderer (Facepack Avatar, 2-line Name cell, Meta Score pill,
//! Best Role Fit, Bargain Gem, CA/PA, Value, G/A, Avg, and column visibility gating).

use super::super::*;
use super::columns::{
    COL_ACT, COL_AGE, COL_AVG, COL_CA, COL_CLUB, COL_FIT, COL_GA, COL_GEM, COL_META, COL_NAME_MIN,
    COL_PA, COL_POS, COL_ROLE, COL_STAR, COL_VAL,
};
use super::{PlayerViewMode, ScoutRow};
use managerhub_domain::meta_score::MetaTier;

pub(super) struct ScoutColVisibility {
    pub role: bool,
    pub fit: bool,
    pub meta: bool,
    pub gem: bool,
    pub age: bool,
    pub club: bool,
    pub ca: bool,
    pub pa: bool,
    pub val: bool,
    pub ga: bool,
    pub avg: bool,
}

fn fmt_money(gbp: Option<i32>) -> String {
    let Some(v) = gbp else {
        return "—".to_owned();
    };
    if v >= 1_000_000 {
        format!("£{:.1}M", f64::from(v) / 1_000_000.0)
    } else if v >= 1_000 {
        format!("£{}K", v / 1_000)
    } else {
        format!("£{v}")
    }
}

impl AppView {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_scout_table_row(
        &self,
        vis_idx: usize,
        row: &ScoutRow,
        vis: &ScoutColVisibility,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let uid = row.uid;
        let checked = self.live.scout_table.selected_uids.contains(&uid);
        let starred = self.live.scout_table.is_shortlisted(uid);
        let row_bg = if checked {
            cx.theme()
                .primary
                .opacity(if self.dark { 0.12 } else { 0.08 })
        } else if vis_idx % 2 == 1 {
            cx.theme().muted.opacity(0.32)
        } else {
            Hsla::transparent_black()
        };
        let pa_highlight = row.pa.is_some_and(|p| p >= 160);
        let gem_highlight = row.bargain_score >= 75;
        let meta_color: Hsla = match row.meta_tier {
            Some(MetaTier::MetaMonster) => rgb(0xf59e0b).into(),
            Some(MetaTier::Overperformer) => cx.theme().primary,
            Some(MetaTier::CaBloat) => cx.theme().danger,
            _ => cx.theme().muted_foreground,
        };

        div()
            .id(("scout-row", uid as usize))
            .px_3()
            .py_2()
            .bg(row_bg)
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.4))
            .hover(|s| s.bg(cx.theme().accent))
            .cursor_pointer()
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.open_entity_context_menu(
                        super::super::context_menu::ContextMenuTarget::Player(uid),
                        ev,
                        cx,
                    );
                }),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.live.open_player(uid);
                this.live.player_view_mode = PlayerViewMode::Profile;
                cx.notify();
            }))
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .when(is_editor, |r| {
                r.child(
                    div().w(px(24.)).flex_none().child(
                        Button::new(("scout-chk", uid as usize))
                            .xsmall()
                            .ghost()
                            .label(if checked { "☑" } else { "☐" })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.live.scout_table.selected_uids.remove(&uid)
                                    && this.live.scout_table.selected_uids.len()
                                        < super::super::mass_live::MAX_MASS_EDIT_PLAYERS
                                {
                                    this.live.scout_table.selected_uids.insert(uid);
                                }
                                cx.stop_propagation();
                                cx.notify();
                            })),
                    ),
                )
            })
            .child(
                div()
                    .w(px(COL_STAR))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .child(
                        Button::new(("scout-star", uid as usize))
                            .xsmall()
                            .ghost()
                            .label(if starred { "★" } else { "☆" })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.scout_table.toggle_shortlist(uid);
                                cx.stop_propagation();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(COL_NAME_MIN))
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(self.person_avatar(uid, &row.name, 24.0, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(row.name.clone()),
                                    )
                                    .child(self.copy_name_button(
                                        ("scout-copy-nm", uid as usize),
                                        row.name.clone(),
                                        cx,
                                    ))
                                    .when(row.pro_mentality, |r| {
                                        r.child(
                                            div()
                                                .px_1()
                                                .rounded_sm()
                                                .bg(cx.theme().primary.opacity(0.16))
                                                .text_color(cx.theme().primary)
                                                .font_weight(FontWeight::BOLD)
                                                .child("PRO"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(match row.cond_pct {
                                        Some(c) => format!("#{uid} · {c}%"),
                                        None => format!("#{uid}"),
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .w(px(COL_POS))
                    .flex_none()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(cx.theme().primary)
                    .child(row.best_pos.clone()),
            )
            .when(vis.role, |r| {
                r.child(
                    div()
                        .w(px(COL_ROLE))
                        .flex_none()
                        .min_w_0()
                        .truncate()
                        .text_color(cx.theme().foreground.opacity(0.85))
                        .child(if row.best_role_duty.is_empty() {
                            "—".to_owned()
                        } else {
                            row.best_role_duty.clone()
                        }),
                )
            })
            .when(vis.fit, |r| {
                r.child(
                    div()
                        .w(px(COL_FIT))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if row.best_fit.is_some_and(|f| f >= 72) {
                            cx.theme().primary
                        } else {
                            cx.theme().foreground
                        })
                        .child(
                            row.best_fit
                                .map_or_else(|| "—".to_owned(), |f| f.to_string()),
                        ),
                )
            })
            .when(vis.meta, |r| {
                r.child(
                    div()
                        .w(px(COL_META))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .font_weight(
                            if matches!(
                                row.meta_tier,
                                Some(MetaTier::MetaMonster | MetaTier::Overperformer)
                            ) {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            },
                        )
                        .text_color(meta_color)
                        .child(
                            row.meta_score
                                .map_or_else(|| "—".to_owned(), |m| m.to_string()),
                        ),
                )
            })
            .when(vis.gem, |r| {
                r.child(
                    div()
                        .w(px(COL_GEM))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .font_weight(if gem_highlight {
                            FontWeight::BOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if gem_highlight {
                            rgb(0xf59e0b).into()
                        } else {
                            cx.theme().muted_foreground
                        })
                        .child(row.bargain_score.to_string()),
                )
            })
            .when(vis.age, |r| {
                r.child(
                    div()
                        .w(px(COL_AGE))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .text_color(cx.theme().muted_foreground)
                        .child(row.age.map_or_else(|| "—".to_owned(), |a| a.to_string())),
                )
            })
            .when(vis.club, |r| {
                r.child(
                    div()
                        .w(px(COL_CLUB))
                        .flex_none()
                        .min_w_0()
                        .truncate()
                        .text_color(cx.theme().muted_foreground)
                        .child(if row.club.is_empty() {
                            self.t("Free Agent", "Tự do").to_owned()
                        } else {
                            row.club.clone()
                        }),
                )
            })
            .when(vis.ca, |r| {
                r.child(
                    div()
                        .w(px(COL_CA))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(row.ca.map_or_else(|| "—".to_owned(), |c| c.to_string())),
                )
            })
            .when(vis.pa, |r| {
                r.child(
                    div()
                        .w(px(COL_PA))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .font_weight(if pa_highlight {
                            FontWeight::BOLD
                        } else {
                            FontWeight::SEMIBOLD
                        })
                        .text_color(if pa_highlight {
                            cx.theme().primary
                        } else {
                            cx.theme().foreground
                        })
                        .child(row.pa.map_or_else(|| "—".to_owned(), |p| p.to_string())),
                )
            })
            .when(vis.val, |r| {
                r.child(
                    div()
                        .w(px(COL_VAL))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .text_color(cx.theme().muted_foreground)
                        .child(fmt_money(row.value_gbp)),
                )
            })
            .when(vis.ga, |r| {
                r.child(
                    div()
                        .w(px(COL_GA))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .text_color(if row.goals > 0 || row.assists > 0 {
                            cx.theme().primary
                        } else {
                            cx.theme().muted_foreground
                        })
                        .child(format!("{}/{}", row.goals, row.assists)),
                )
            })
            .when(vis.avg, |r| {
                r.child(
                    div()
                        .w(px(COL_AVG))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .font_weight(FontWeight::MEDIUM)
                        .child(row.avg_x100.map_or_else(
                            || "—".to_owned(),
                            |v| format!("{:.2}", f64::from(v) / 100.0),
                        )),
                )
            })
            .child(
                div()
                    .w(px(COL_ACT))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .child(
                        Button::new(("scout-cmp", uid as usize))
                            .xsmall()
                            .ghost()
                            .label("⇄")
                            .tooltip(
                                self.t("Quick Compare side-by-side", "So sánh nhanh song song"),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.quick_compare_player(uid, cx);
                            })),
                    ),
            )
    }
}
