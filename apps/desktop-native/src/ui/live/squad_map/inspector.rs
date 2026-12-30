//! Selected-Slot Tactical Depth Inspector Panel:
//! - Status verdict banner + actionable transfer/loan recommendation
//! - 1-click `Scout Upgrade ↗` launcher pre-filtering Scout Table for this exact position & CA
//! - Explainable Criteria Checklist (Headcount, Starter Quality, Rotation Drop-off, Succession)
//! - Ability-ranked player list with explicit Starter / Co-Starter / Rotation / Youth / Surplus
//!   badges, interactive `Pin Starter` override, and 1-click Starter-vs-Rotation Compare (`⇄`).

use super::{fmt_value_compact, status_accent, status_badge_text};
use crate::ui::AppView;
use crate::ui::live::{LiveObject, LiveTab, scout_table::PlayerViewMode};
use gpui_kit::component::{
    ActiveTheme, Sizable,
    button::{Button, ButtonVariants},
};
use gpui_kit::gpui::{
    Context, Div, FontWeight, Hsla, InteractiveElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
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
            if vi { "Kiêm nhiệm" } else { "Versatile" },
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

        // ── Header + Depth Count Summary Pills ──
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
            );

        let depth_counts = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(self.depth_kpi_chip(
                self.t("First-Team", "Đội 1"),
                format!(
                    "{} ({}–{})",
                    slot.first_team_count, slot.ideal_min, slot.ideal_max
                ),
                accent,
                cx,
            ))
            .child(self.depth_kpi_chip(
                self.t("Youth U20", "Trẻ U20"),
                slot.youth_count.to_string(),
                cx.theme().muted_foreground,
                cx,
            ))
            .child(self.depth_kpi_chip(
                self.t("Versatile Cover", "Đa năng vá"),
                slot.versatile_cover_count.to_string(),
                cx.theme().muted_foreground,
                cx,
            ));

        // ── Actionable Recommendation Box ──
        let verdict_box = div()
            .p_2()
            .rounded(px(8.))
            .bg(accent.opacity(if self.dark { 0.12 } else { 0.08 }))
            .border_1()
            .border_color(accent.opacity(0.42))
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().foreground)
                    .child(if vi {
                        slot.summary_vi.clone()
                    } else {
                        slot.summary_en.clone()
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(accent)
                            .child(format!(
                                "→ {}",
                                if vi { &slot.action_vi } else { &slot.action_en }
                            )),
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
                                    self.t("Scout Position ↗", "Quét vị trí ↗")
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

        // ── Criteria Checklist ──
        let mut criteria_box = div()
            .p_2()
            .rounded(px(8.))
            .bg(cx.theme().muted.opacity(0.45))
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("CRITERIA EVALUATION", "ĐÁNH GIÁ TIÊU CHÍ VỊ TRÍ")),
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
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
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

        // ── Ability-Ranked Player Roster ──
        let mut roster_list = div().flex().flex_col().gap(px(4.)).child(
            div()
                .pt_1()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(11.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "{} ({})",
                            self.t("RANKED BY ABILITY", "XẾP HẠNG THEO NĂNG LỰC"),
                            slot.candidates.len()
                        )),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Click name to edit · Pin to swap Starter",
                            "Bấm tên để chỉnh · Ghim để đổi đá chính",
                        )),
                ),
        );

        if slot.candidates.is_empty() {
            roster_list = roster_list.child(
                div()
                    .p_3()
                    .rounded(px(8.))
                    .bg(cx.theme().muted.opacity(0.4))
                    .text_xs()
                    .text_color(crate::theme::rose_accent(self.dark))
                    .child(self.t(
                        "No players in this club meet the familiarity threshold for this slot.",
                        "Không có cầu thủ nào trong CLB đạt độ quen vị trí cho vị trí này.",
                    )),
            );
        } else {
            for (rank_idx, cand) in slot.candidates.iter().take(16).enumerate() {
                roster_list = roster_list.child(self.render_candidate_row(
                    club_uid,
                    slot,
                    rank_idx + 1,
                    cand,
                    starter_uid,
                    is_editor,
                    cx,
                ));
            }
            if slot.candidates.len() > 16 {
                roster_list = roster_list.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "+{} {}",
                            slot.candidates.len() - 16,
                            self.t("more youth/depth options", "cầu thủ dự bị/trẻ khác")
                        )),
                );
            }
        }

        div()
            .flex_1()
            .min_w(px(400.))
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
            .child(verdict_box)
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
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{label}:")),
            )
            .child(
                div()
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
        cx: &mut Context<Self>,
    ) -> Div {
        let vi = self.vi();
        let (tier_label, tier_col) = tier_style(cand.tier, self.dark, vi);
        let uid = cand.uid;
        let slot_id = slot.spec.slot_id;
        let is_starter = cand.tier == SquadRoleTier::Starter;
        let is_pinned = cand.is_pinned_starter;

        let tier_text = match (cand.tier, cand.starter_slot_label) {
            (SquadRoleTier::VersatileCover, Some(other)) => format!("{tier_label} ({other})"),
            (SquadRoleTier::Starter, _) if is_pinned => format!("● {tier_label}"),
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

        div()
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
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            // Left: Rank + Name + Tier + Best Role
            .child(
                div()
                    .flex_1()
                    .min_w(px(175.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .w(px(20.))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("#{rank}")),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!(
                                        "sqmap-open-{club_uid}-{slot_id}-{uid}"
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
                            .child(
                                div()
                                    .flex_none()
                                    .px(px(5.))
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
                            .pl(px(24.))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .text_size(px(10.5))
                            .text_color(cx.theme().muted_foreground)
                            .child(age_str)
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(fam_col)
                                    .child(format!(
                                        "{} {}/20",
                                        self.t("Fam", "Quen"),
                                        cand.familiarity
                                    )),
                            )
                            .child(format!("{} {cond_str}", self.t("Cond", "TL")))
                            .when(cand.best_role != "—", |r| r.child(cand.best_role.clone()))
                            .child(val_str),
                    ),
            )
            // Right: CA/PA + Interactive Actions (Pin Starter / Compare)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(is_editor, |r| {
                        r.child(
                            div()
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
                        r.child(
                            Button::new(("sqmap-pin", (club_uid as usize) ^ (uid as usize) ^ rank))
                                .xsmall()
                                .outline()
                                .label(self.t("Set XI", "Đá chính"))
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
