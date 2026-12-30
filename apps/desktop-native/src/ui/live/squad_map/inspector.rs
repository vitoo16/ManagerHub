//! Selected-Slot Tactical Depth Inspector Panel:
//! - Crisp header with verdict pill & 1-click `Scout Upgrade ↗` launcher
//! - Transparent 3-stat strip (Dedicated · Shared Bench Rotation · XI Shift Cover)
//! - Compact Criteria Checklist (zero redundant prose)
//! - Two clean ability-ranked sections separating:
//!   1) **Starters & Bench Options** (`Starter`, `Co-Starter`, `Rotation`, `SharedRotation`, `Backup/Youth`, `Surplus`)
//!   2) **Starters Elsewhere (Can Shift Here)** (e.g. Cunha starting ST with AML 17/20, 1-click `Shift XI`)
//! - Strict `.flex_none().whitespace_nowrap()` on all ranks (`#10`), CA/PA, ages, and badges.

use super::{fmt_value_compact, status_accent, status_badge_text};
use crate::ui::AppView;
use crate::ui::live::{LiveObject, LiveTab, scout_table::PlayerViewMode};
use gpui_kit::component::{
    ActiveTheme, Sizable,
    button::{Button, ButtonVariants},
};
use gpui_kit::gpui::{
    Context, Div, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px,
};
use gpui_kit::prelude::FluentBuilder;
use managerhub_domain::tactical_depth::{
    CriterionGrade, DepthStatus, RankedSlotCandidate, SlotDepthReport, SquadRoleTier,
    TacticalDepthReport,
};

fn fam_color(fam: u8, dark: bool) -> Hsla {
    if fam >= 18 {
        crate::theme::emerald_accent(dark)
    } else if fam >= 15 {
        crate::theme::sky_accent(dark)
    } else if fam >= 10 {
        crate::theme::amber_accent(dark)
    } else {
        crate::theme::rose_accent(dark)
    }
}

fn tier_style(tier: SquadRoleTier, dark: bool, vi: bool) -> (&'static str, Hsla) {
    match tier {
        SquadRoleTier::Starter => (
            if vi { "Đá chính" } else { "Starter" },
            crate::theme::emerald_accent(dark),
        ),
        SquadRoleTier::CoStarter => (
            if vi {
                "Đá chính cặp"
            } else {
                "Co-Starter"
            },
            crate::theme::emerald_accent(dark),
        ),
        SquadRoleTier::Rotation => (
            if vi { "Xoay tua" } else { "Rotation" },
            crate::theme::sky_accent(dark),
        ),
        SquadRoleTier::SharedRotation => (
            if vi {
                "Dự bị đa năng"
            } else {
                "Bench Cover"
            },
            crate::theme::sky_accent(dark),
        ),
        SquadRoleTier::BackupYouth => (
            if vi {
                "Dự bị / Trẻ"
            } else {
                "Backup / Youth"
            },
            crate::theme::amber_accent(dark),
        ),
        SquadRoleTier::Surplus => (
            if vi { "Thừa nhân sự" } else { "Surplus" },
            crate::theme::rose_accent(dark),
        ),
        SquadRoleTier::VersatileCover => (
            if vi {
                "Vá tạm (dự bị)"
            } else {
                "Emergency Cover"
            },
            crate::theme::amber_accent(dark),
        ),
    }
}

impl AppView {
    pub(super) fn render_slot_inspector(
        &self,
        club_uid: u32,
        report: &TacticalDepthReport,
        active_slot_id: &str,
        transfer_budget: Option<i32>,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(slot) = report
            .slots
            .iter()
            .find(|s| s.spec.slot_id == active_slot_id)
            .or_else(|| report.slots.first())
        else {
            return div()
                .flex_1()
                .min_w(px(380.))
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(self.t(
                    "No squad players loaded for this club.",
                    "Không có dữ liệu cầu thủ cho CLB này.",
                ));
        };

        let vi = self.vi();
        let accent = status_accent(slot.status, self.dark);
        let (icon, status_label) = status_badge_text(slot.status, vi);
        let slot_title = if vi {
            slot.spec.display_vi
        } else {
            slot.spec.display_en
        };
        let pos_code = slot.spec.position_code;
        let rec_min_ca = slot.recommended_min_ca;
        let starter_uid = slot.starter.as_ref().map(|s| s.uid);

        // ── Header + Status Verdict + Scout CTA ──
        let header = div()
            .pb_2()
            .border_b_1()
            .border_color(cx.theme().border)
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
                            .flex_none()
                            .whitespace_nowrap()
                            .px_2()
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(accent.opacity(0.18))
                            .border_1()
                            .border_color(accent.opacity(0.45))
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(accent)
                            .child(pos_code),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(slot_title),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .px_2()
                            .py(px(2.))
                            .rounded_full()
                            .bg(accent.opacity(0.18))
                            .border_1()
                            .border_color(accent.opacity(0.5))
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(accent)
                            .child(format!("{icon} {status_label}")),
                    )
                    .when(is_editor, |row| {
                        let need_upgrade =
                            matches!(slot.status, DepthStatus::Shortage | DepthStatus::QualityGap);
                        row.child(
                            Button::new(("sqmap-scout-upgrade", club_uid as usize))
                                .xsmall()
                                .map(|b| {
                                    if need_upgrade {
                                        b.primary()
                                    } else {
                                        b.outline()
                                    }
                                })
                                .label(if need_upgrade {
                                    self.t("Scout Upgrade ↗", "Tìm nâng cấp ↗")
                                } else {
                                    self.t("Scout ↗", "Quét ↗")
                                })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.launch_scout_for_position(
                                        pos_code,
                                        rec_min_ca,
                                        transfer_budget,
                                        club_uid,
                                        window,
                                        cx,
                                    );
                                })),
                        )
                    }),
            );

        // ── 3-Stat Depth Strip (Dedicated · Shared Bench · XI Shift) ──
        let depth_counts = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(self.depth_kpi_chip(
                self.t("Dedicated", "Chuyên trách"),
                format!(
                    "{} ({}–{})",
                    slot.first_team_count, slot.ideal_min, slot.ideal_max
                ),
                accent,
                cx,
            ))
            .child(self.depth_kpi_chip(
                self.t("Bench Cover", "Dự bị đa năng"),
                slot.shared_rotation_count.to_string(),
                if slot.shared_rotation_count > 0 {
                    crate::theme::sky_accent(self.dark)
                } else {
                    cx.theme().muted_foreground
                },
                cx,
            ))
            .child(self.depth_kpi_chip(
                self.t("XI Shift", "Đảo từ XI"),
                slot.xi_shift_cover_count.to_string(),
                cx.theme().muted_foreground,
                cx,
            ));

        // ── Compact Verdict + Criteria Card (single cohesive block, zero redundant copy) ──
        let mut criteria_box = div()
            .p_2()
            .rounded(px(8.))
            .bg(accent.opacity(if self.dark { 0.08 } else { 0.06 }))
            .border_1()
            .border_color(accent.opacity(0.35))
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .pb_1()
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.5))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(accent)
                    .child(format!(
                        "→ {}",
                        if vi { &slot.action_vi } else { &slot.action_en }
                    )),
            );

        for c in &slot.criteria {
            let (c_icon, c_col) = match c.grade {
                CriterionGrade::Pass => ("✓", crate::theme::emerald_accent(self.dark)),
                CriterionGrade::Warn => ("▲", crate::theme::amber_accent(self.dark)),
                CriterionGrade::Fail => ("✕", crate::theme::rose_accent(self.dark)),
            };
            criteria_box = criteria_box.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .flex_none()
                            .whitespace_nowrap()
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(c_col)
                                    .child(c_icon),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().foreground)
                                    .child(if vi {
                                        c.label_vi.clone()
                                    } else {
                                        c.label_en.clone()
                                    }),
                            ),
                    )
                    .child(div().text_color(cx.theme().muted_foreground).child(if vi {
                        c.detail_vi.clone()
                    } else {
                        c.detail_en.clone()
                    })),
            );
        }

        // ── Split Candidates cleanly into: (1) Starters & Bench Options vs (2) Starters Elsewhere ──
        let (primary_cands, shift_cands): (Vec<&RankedSlotCandidate>, Vec<&RankedSlotCandidate>) =
            slot.candidates.iter().partition(|c| {
                !matches!(c.tier, SquadRoleTier::VersatileCover) || c.starter_slot_label.is_none()
            });

        let mut roster_list = div().flex().flex_col().gap(px(5.)).child(
            div()
                .pt_1()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_1()
                .child(
                    div()
                        .text_size(px(11.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().foreground)
                        .child(format!(
                            "{} ({})",
                            self.t("STARTERS & BENCH OPTIONS", "ĐÁ CHÍNH & DỰ BỊ VỊ TRÍ NÀY"),
                            primary_cands.len()
                        )),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Click name to edit · Set XI to swap",
                            "Bấm tên để sửa · Đá chính để đổi",
                        )),
                ),
        );

        if primary_cands.is_empty() {
            roster_list = roster_list.child(
                div()
                    .p_2()
                    .rounded(px(7.))
                    .bg(cx.theme().muted.opacity(0.4))
                    .text_xs()
                    .text_color(crate::theme::rose_accent(self.dark))
                    .child(self.t(
                        "No dedicated or bench players available here.",
                        "Không có cầu thủ chuyên trách hay dự bị sẵn sàng ở vị trí này.",
                    )),
            );
        } else {
            for (idx, cand) in primary_cands.iter().take(12).enumerate() {
                roster_list = roster_list.child(self.render_candidate_row(
                    club_uid,
                    slot,
                    idx + 1,
                    cand,
                    starter_uid,
                    is_editor,
                    false,
                    cx,
                ));
            }
        }

        // Section 2: Multi-position starters assigned to OTHER XI slots (e.g. Cunha at ST!)
        if !shift_cands.is_empty() {
            roster_list = roster_list.child(
                div()
                    .pt_2()
                    .mt_1()
                    .border_t_1()
                    .border_color(cx.theme().border.opacity(0.7))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "{} ({})",
                                self.t(
                                    "STARTERS ELSEWHERE (CAN SHIFT HERE)",
                                    "ĐA NĂNG ĐANG ĐÁ CHÍNH VỊ TRÍ KHÁC"
                                ),
                                shift_cands.len()
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "Shifting rebalances XI automatically",
                                "Kéo sang sẽ tự cân bằng lại XI",
                            )),
                    ),
            );
            for (idx, cand) in shift_cands.iter().take(8).enumerate() {
                roster_list = roster_list.child(self.render_candidate_row(
                    club_uid,
                    slot,
                    idx + 1,
                    cand,
                    starter_uid,
                    is_editor,
                    true,
                    cx,
                ));
            }
        }

        div()
            .flex_1()
            .min_w(px(410.))
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2()
            .child(header)
            .child(depth_counts)
            .child(criteria_box)
            .child(roster_list)
    }

    fn depth_kpi_chip(
        &self,
        label: &'static str,
        value: String,
        value_color: Hsla,
        cx: &Context<Self>,
    ) -> Div {
        div()
            .flex_none()
            .whitespace_nowrap()
            .px_2()
            .py(px(3.))
            .rounded(px(6.))
            .bg(cx.theme().muted.opacity(0.5))
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{label}:")),
            )
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(value_color)
                    .child(value),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_candidate_row(
        &self,
        club_uid: u32,
        slot: &SlotDepthReport,
        rank: usize,
        cand: &RankedSlotCandidate,
        starter_uid: Option<u32>,
        is_editor: bool,
        is_shift_section: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let vi = self.vi();
        let (tier_label, tier_col) = tier_style(cand.tier, self.dark, vi);
        let uid = cand.uid;
        let slot_id = slot.spec.slot_id;
        let is_starter = cand.tier == SquadRoleTier::Starter;
        let is_pinned = cand.is_pinned_starter;

        let tier_text = match (cand.tier, cand.starter_slot_label, cand.shared_bench_home) {
            (SquadRoleTier::VersatileCover, Some(other), _) => format!("{tier_label} {other}"),
            (SquadRoleTier::SharedRotation, _, Some(home)) => {
                if vi {
                    format!("{tier_label} (chung {home})")
                } else {
                    format!("{tier_label} ({home})")
                }
            }
            (SquadRoleTier::Starter, _, _) if is_pinned => format!("● {tier_label}"),
            _ => tier_label.to_owned(),
        };

        let ca_pa = if is_editor {
            match (cand.ca, cand.pa) {
                (Some(c), Some(p)) => format!("{c}/{p}"),
                (Some(c), None) => c.to_string(),
                _ => "—".into(),
            }
        } else {
            "—".into()
        };

        let age_str = cand
            .age
            .map_or_else(|| "—".into(), |a| format!("{a}{}", self.t("y", "t")));
        let cond_str = cand
            .condition_pct
            .map_or_else(|| "—".into(), |c| format!("{c}%"));
        let val_str = fmt_value_compact(cand.market_value_gbp);
        let fam_col = fam_color(cand.familiarity, self.dark);
        let other_pos_str = if cand.secondary_positions.is_empty() {
            None
        } else {
            Some(
                cand.secondary_positions
                    .iter()
                    .map(|(p, v)| format!("{p} {v}"))
                    .collect::<Vec<_>>()
                    .join(" · "),
            )
        };

        div()
            .id(("sqmap-cand-row", uid as usize))
            .px_2()
            .py(px(6.))
            .rounded(px(7.))
            .bg(if is_starter {
                tier_col.opacity(if self.dark { 0.11 } else { 0.08 })
            } else {
                cx.theme().muted.opacity(0.35)
            })
            .border_1()
            .border_color(if is_starter {
                tier_col.opacity(0.45)
            } else {
                cx.theme().border.opacity(0.7)
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.open_entity_context_menu(
                        super::super::context_menu::ContextMenuTarget::Player(uid),
                        ev,
                        cx,
                    );
                }),
            )
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            // Left: Rank + Name + Tier + Compact meta
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .min_w(px(28.))
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("#{rank}")),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!(
                                        "sqmap-open-{club_uid}-{slot_id}-{uid}-{is_shift_section}"
                                    )))
                                    .cursor_pointer()
                                    .truncate()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .hover(|s| s.text_color(cx.theme().primary))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.open_player(uid);
                                        cx.notify();
                                    }))
                                    .child(cand.name.clone()),
                            )
                            .child(self.copy_name_button(
                                SharedString::from(format!(
                                    "sqmap-copy-{club_uid}-{slot_id}-{uid}-{is_shift_section}"
                                )),
                                cand.name.clone(),
                                cx,
                            ))
                            .child(
                                div()
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .px(px(6.))
                                    .py(px(1.))
                                    .rounded_full()
                                    .bg(tier_col.opacity(0.18))
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(tier_col)
                                    .child(tier_text),
                            ),
                    )
                    .child(
                        div()
                            .pl(px(32.))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .text_size(px(10.5))
                            .text_color(cx.theme().muted_foreground)
                            .child(div().flex_none().whitespace_nowrap().child(age_str))
                            .child(
                                div()
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(fam_col)
                                    .child(format!(
                                        "{} {}/20",
                                        self.t("Fam", "Quen"),
                                        cand.familiarity
                                    )),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .child(format!("{} {cond_str}", self.t("Cond", "TL"))),
                            )
                            .when_some(other_pos_str, |r, ops| {
                                r.child(
                                    div()
                                        .flex_none()
                                        .whitespace_nowrap()
                                        .text_color(cx.theme().foreground.opacity(0.72))
                                        .child(format!("{}: {ops}", self.t("Also", "Kiêm"))),
                                )
                            })
                            .child(div().flex_none().whitespace_nowrap().child(val_str)),
                    ),
            )
            // Right: CA/PA + Interactive Actions (never wraps!)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(is_editor, |r| {
                        r.child(
                            div()
                                .flex_none()
                                .whitespace_nowrap()
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(5.))
                                .bg(cx.theme().sidebar)
                                .border_1()
                                .border_color(cx.theme().border)
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().foreground)
                                .child(ca_pa),
                        )
                    })
                    .when(!is_starter, |r| {
                        let pin_id = (club_uid as usize)
                            ^ (uid as usize)
                            ^ (rank << 4)
                            ^ usize::from(is_shift_section);
                        r.child(
                            Button::new(("sqmap-pin", pin_id))
                                .xsmall()
                                .outline()
                                .label(if is_shift_section {
                                    self.t("Shift XI", "Kéo sang XI")
                                } else {
                                    self.t("Set XI", "Đá chính")
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.squad_map.pin_starter(club_uid, slot_id, uid);
                                    cx.notify();
                                })),
                        )
                    })
                    .when(is_starter && is_pinned, |r| {
                        r.child(
                            Button::new(("sqmap-unpin", (club_uid as usize) ^ (uid as usize)))
                                .xsmall()
                                .ghost()
                                .label(self.t("Unpin", "Bỏ ghim"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.squad_map.unpin_slot(club_uid, slot_id);
                                    cx.notify();
                                })),
                        )
                    })
                    .when_some(starter_uid.filter(|&st_uid| st_uid != uid), |r, st_uid| {
                        r.child(
                            Button::new((
                                "sqmap-cmp",
                                (club_uid as usize) ^ (uid as usize) ^ 0x55AA,
                            ))
                            .xsmall()
                            .ghost()
                            .label("⇄")
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.open_player(st_uid);
                                    this.live.analysis.compare_uid = Some(uid);
                                    this.live.tab = LiveTab::Compare;
                                    cx.notify();
                                },
                            )),
                        )
                    }),
            )
    }

    fn launch_scout_for_position(
        &mut self,
        pos_code: &str,
        recommended_min_ca: Option<i16>,
        transfer_budget: Option<i32>,
        club_uid: u32,
        window: &mut gpui_kit::gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.live.scout_table.clear_filters();
        self.live.scout_table.set_exact_position_code(pos_code);
        self.live.scout_table.min_ca = recommended_min_ca;
        self.live.scout_table.max_value_gbp = transfer_budget;
        self.live.scout_table.exclude_club_uid = Some(club_uid);
        self.live.scout_table.sync_inputs_from_fields(window, cx);
        self.live.object = LiveObject::Player;
        self.live.player_view_mode = PlayerViewMode::ScoutTable;
        self.ensure_scout_index(cx);
        cx.notify();
    }
}
