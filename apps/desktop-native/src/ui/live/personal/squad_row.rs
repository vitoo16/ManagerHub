//! Visual Squad Table Row renderer (Facepack avatar, 2-line Player identity cell,
//! semantic Condition/Sharpness progress bars, Morale badge pill, and column visibility).

use super::super::*;
use super::squad::{
    COL_ACT, COL_AGE, COL_CAPA, COL_COND, COL_GA, COL_MOR, COL_NAME_MIN, COL_NUM, COL_POS,
    COL_ROLE, COL_SHARP, COL_VAL,
};
use crate::ui::live::scout_table::columns::{metric_progress_cell, morale_badge_cell};

pub(super) struct SquadRowData<'a> {
    pub base: &'a CandidatePlayer,
    pub rich: &'a CandidatePlayer,
    pub best_pos: String,
    pub pos_rank: u8,
    pub best_role: String,
    pub age: Option<u32>,
    pub ca: i16,
    pub pa: i16,
    pub cond_x100: i16,
    pub sharp_x100: i16,
    pub morale: i16,
    pub goals: i64,
    pub value_gbp: i32,
}

fn fmt_money_compact(gbp: i32) -> String {
    if gbp >= 1_000_000 {
        format!("£{:.1}M", f64::from(gbp) / 1_000_000.0)
    } else if gbp >= 1_000 {
        format!("£{}K", gbp / 1_000)
    } else {
        format!("£{gbp}")
    }
}

impl AppView {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_unified_squad_row(
        &self,
        idx: usize,
        item: &SquadRowData<'_>,
        active_tier: squad_map::SquadTierTab,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let player = item.base;
        let rich = item.rich;
        let p_uid = player.uid();
        let checked = self.live.personal_squad_selected.contains(&p_uid);
        let drafts = self.live.player_draft_count(p_uid);
        let is_dual = player.kind() == CandidateKind::PlayerStaff;
        let ev = rich.editor_values();
        let dyn_info = ev.and_then(|e| e.dynamic());
        let ability = ev.and_then(|e| e.ability());
        let squad_num = ev.and_then(|e| {
            let ContractObservation::Observed(rows) = e.contracts() else {
                return None;
            };
            rows.first().and_then(|r| r.squad_number())
        });

        let cond_pct = dyn_info.map(|d| d.condition_percent());
        let sharp_pct = dyn_info.map(|d| d.sharpness_percent());
        let morale = dyn_info.map(|d| i32::from(d.morale));
        let needs_heal = dyn_info.is_some_and(|d| {
            d.condition_x100 < 10_000
                || d.match_sharpness_x100 < 10_000
                || d.jadedness != 0
                || d.morale < 20
        });
        let cond_color: Hsla = match cond_pct {
            Some(c) if c >= 90.0 => cx.theme().primary,
            Some(c) if c >= 75.0 => rgb(0xf59e0b).into(),
            Some(_) => cx.theme().danger,
            None => cx.theme().muted_foreground,
        };
        let sharp_color: Hsla = match sharp_pct {
            Some(s) if s >= 85.0 => rgb(0x38bdf8).into(),
            Some(s) if s >= 65.0 => rgb(0xf59e0b).into(),
            Some(_) => cx.theme().muted_foreground,
            None => cx.theme().muted_foreground,
        };
        let pos_badge_color: Hsla = match item.pos_rank {
            0 => rgb(0xf59e0b).into(),
            1..=6 => rgb(0x38bdf8).into(),
            7..=13 => cx.theme().primary,
            _ => rgb(0xf43f5e).into(),
        };
        let row_bg = if checked {
            cx.theme()
                .primary
                .opacity(if self.dark { 0.12 } else { 0.08 })
        } else if idx % 2 == 1 {
            cx.theme().muted.opacity(0.35)
        } else {
            Hsla::transparent_black()
        };

        let nation_short = ev
            .and_then(|e| e.primary_nation())
            .map(|n| n.name().to_owned());
        let subtitle = match nation_short {
            Some(nat) => format!("#{p_uid} · {nat}"),
            None => format!("#{p_uid}"),
        };

        let show_role = self.is_table_col_visible("squad.role");
        let show_age = self.is_table_col_visible("squad.age");
        let show_cond = self.is_table_col_visible("squad.cond");
        let show_sharp = self.is_table_col_visible("squad.sharp");
        let show_mor = self.is_table_col_visible("squad.mor");
        let show_capa = self.is_table_col_visible("squad.capa");
        let show_ga = self.is_table_col_visible("squad.ga");
        let show_val = self.is_table_col_visible("squad.val");

        div()
            .id(("unified-squad-row", p_uid as usize))
            .px_3()
            .py_2()
            .rounded(px(5.))
            .bg(row_bg)
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.45))
            .hover(|s| s.bg(cx.theme().accent))
            .cursor_pointer()
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.open_entity_context_menu(
                        super::super::context_menu::ContextMenuTarget::Player(p_uid),
                        ev,
                        cx,
                    );
                }),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.live.open_player(p_uid);
                this.live.tab = LiveTab::Overview;
                cx.notify();
            }))
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .when(is_editor, |row| {
                row.child(
                    div().w(px(24.)).flex_none().child(
                        Button::new(("squad-chk", p_uid as usize))
                            .xsmall()
                            .ghost()
                            .label(if checked { "☑" } else { "☐" })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.live.personal_squad_selected.remove(&p_uid) {
                                    this.live.personal_squad_selected.insert(p_uid);
                                }
                                cx.stop_propagation();
                                cx.notify();
                            })),
                    ),
                )
            })
            .child(
                div()
                    .w(px(COL_NUM))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        squad_num
                            .map(|n| format!("{n}"))
                            .unwrap_or_else(|| "—".to_owned()),
                    ),
            )
            // Visual 2-Line Player Cell with circular Facepack Avatar
            .child(
                div()
                    .flex_1()
                    .min_w(px(COL_NAME_MIN))
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(self.person_avatar(p_uid, player.name(), 26.0, cx))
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
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(player.name().to_owned()),
                                    )
                                    .child(self.copy_name_button(
                                        ("squad-copy-nm", p_uid as usize),
                                        player.name().to_owned(),
                                        cx,
                                    ))
                                    .when_some(
                                        (active_tier == squad_map::SquadTierTab::All)
                                            .then(|| player.team_membership())
                                            .flatten(),
                                        |r, m| {
                                            r.child(
                                                div()
                                                    .flex_none()
                                                    .px(px(4.))
                                                    .rounded_sm()
                                                    .bg(cx.theme().primary.opacity(0.14))
                                                    .text_size(px(10.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(cx.theme().primary)
                                                    .child(m.short_label(self.vi())),
                                            )
                                        },
                                    )
                                    .when(is_dual, |r| {
                                        r.child(
                                            div()
                                                .px_1()
                                                .rounded_sm()
                                                .bg(cx.theme().muted)
                                                .text_color(cx.theme().muted_foreground)
                                                .child(self.t("Staff", "NS")),
                                        )
                                    })
                                    .when(drafts > 0, |r| {
                                        r.child(
                                            div()
                                                .px_1()
                                                .rounded_sm()
                                                .bg(cx.theme().primary.opacity(0.18))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(cx.theme().primary)
                                                .child(format!("*{drafts}")),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(subtitle),
                            ),
                    ),
            )
            .child(
                div()
                    .w(px(COL_POS))
                    .flex_none()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::BOLD)
                    .text_color(pos_badge_color)
                    .child(item.best_pos.clone()),
            )
            .when(show_role, |row| {
                row.child(
                    div()
                        .w(px(COL_ROLE))
                        .flex_none()
                        .min_w_0()
                        .truncate()
                        .text_color(cx.theme().muted_foreground)
                        .child(item.best_role.clone()),
                )
            })
            .when(show_age, |row| {
                row.child(
                    div()
                        .w(px(COL_AGE))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .text_color(cx.theme().muted_foreground)
                        .child(
                            item.age
                                .map(|a| a.to_string())
                                .unwrap_or_else(|| "—".to_owned()),
                        ),
                )
            })
            .when(show_cond, |row| {
                row.child(metric_progress_cell(cond_pct, cond_color, COL_COND, cx))
            })
            .when(show_sharp, |row| {
                row.child(metric_progress_cell(sharp_pct, sharp_color, COL_SHARP, cx))
            })
            .when(show_mor, |row| {
                row.child(
                    div()
                        .w(px(COL_MOR))
                        .flex_none()
                        .whitespace_nowrap()
                        .flex()
                        .justify_end()
                        .child(morale_badge_cell(morale, self.dark, cx)),
                )
            })
            .when(show_capa, |row| {
                row.child(
                    div()
                        .w(px(COL_CAPA))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(
                            ability
                                .map(|a| format!("{} / {}", a.current_ability, a.potential_ability))
                                .unwrap_or_else(|| "…".to_owned()),
                        ),
                )
            })
            .when(show_ga, |row| {
                let comp = rich.season_stats().and_then(|s| s.competitive);
                let ga_text = comp
                    .map(|c| format!("{} / {}", c.goals, c.assists))
                    .unwrap_or_else(|| "0 / 0".to_owned());
                let sub_text = comp.and_then(|c| {
                    let apps = c.appearances();
                    match (apps > 0, c.average_rating()) {
                        (true, Some(r)) => Some(format!("{apps}m · {r:.2}")),
                        (true, None) => Some(format!("{apps}m")),
                        _ => None,
                    }
                });
                row.child(
                    div()
                        .w(px(COL_GA))
                        .flex_none()
                        .whitespace_nowrap()
                        .flex()
                        .flex_col()
                        .items_end()
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(
                                    comp.filter(|c| c.goals > 0 || c.assists > 0)
                                        .map_or(cx.theme().muted_foreground, |_| {
                                            cx.theme().primary
                                        }),
                                )
                                .child(ga_text),
                        )
                        .when_some(sub_text, |col, txt| {
                            col.child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(txt),
                            )
                        }),
                )
            })
            .when(show_val, |row| {
                row.child(
                    div()
                        .w(px(COL_VAL))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .text_color(cx.theme().muted_foreground)
                        .child(
                            dyn_info
                                .map(|d| fmt_money_compact(d.market_value_gbp))
                                .unwrap_or_else(|| "…".to_owned()),
                        ),
                )
            })
            .child(
                div()
                    .w(px(COL_ACT))
                    .flex_none()
                    .whitespace_nowrap()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_1()
                    .when(is_editor && needs_heal, |bar| {
                        bar.child(
                            Button::new(("unified-heal-one", p_uid as usize))
                                .xsmall()
                                .ghost()
                                .icon(IconName::Heart)
                                .tooltip(self.t(
                                    "Heal & Inspire 100% live",
                                    "Hồi 100% thể lực & tinh thần ngay",
                                ))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.heal_single_player_live(p_uid, cx);
                                })),
                        )
                    })
                    .child(
                        Button::new(("unified-compare-one", p_uid as usize))
                            .xsmall()
                            .ghost()
                            .label("⇄")
                            .tooltip(
                                self.t("Quick Compare side-by-side", "So sánh nhanh song song"),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.quick_compare_player(p_uid, cx);
                            })),
                    )
                    .child(
                        Button::new(("unified-edit-attr", p_uid as usize))
                            .xsmall()
                            .outline()
                            .label(self.t("Edit", "Chỉnh"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.open_player(p_uid);
                                this.live.tab = LiveTab::Attributes;
                                cx.notify();
                            })),
                    ),
            )
    }
}
