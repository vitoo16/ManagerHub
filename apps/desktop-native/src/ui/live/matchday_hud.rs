//! Compact Matchday HUD Mode (MiniFMRTE-inspired live matchday strip).
//!
//! Collapses the full desktop chrome into a focused squad-readiness dashboard showing live
//! Condition %, Match Sharpness %, Morale, Active Injuries/Bans sorted by urgency, with
//! 1-click Whole Squad Heal & Inspire, per-player Heal, and live Fitness Freeze toggles.

use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HudRowMetrics {
    pub uid: u32,
    pub name: String,
    pub pos_code: String,
    pub cond_pct: u8,
    pub sharp_pct: u8,
    pub morale: u8,
    pub injury_days: Option<i16>,
    pub injury_name: Option<String>,
    pub ban_count: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct HudSquadSummary {
    pub total_players: usize,
    pub avg_cond_pct: u8,
    pub avg_sharp_pct: u8,
    pub tired_count: usize,
    pub injured_count: usize,
    pub banned_count: usize,
}

pub(super) fn compute_hud_summary(rows: &[HudRowMetrics]) -> HudSquadSummary {
    if rows.is_empty() {
        return HudSquadSummary::default();
    }
    let total_players = rows.len();
    let cond_sum: usize = rows.iter().map(|r| usize::from(r.cond_pct)).sum();
    let sharp_sum: usize = rows.iter().map(|r| usize::from(r.sharp_pct)).sum();
    let tired_count = rows.iter().filter(|r| r.cond_pct < 85).count();
    let injured_count = rows.iter().filter(|r| r.injury_days.is_some()).count();
    let banned_count = rows.iter().filter(|r| r.ban_count > 0).count();
    HudSquadSummary {
        total_players,
        avg_cond_pct: (cond_sum / total_players) as u8,
        avg_sharp_pct: (sharp_sum / total_players) as u8,
        tired_count,
        injured_count,
        banned_count,
    }
}

pub(super) fn sort_hud_rows_by_urgency(rows: &mut [HudRowMetrics]) {
    rows.sort_by(|a, b| {
        b.injury_days
            .is_some()
            .cmp(&a.injury_days.is_some())
            .then_with(|| (b.ban_count > 0).cmp(&(a.ban_count > 0)))
            .then_with(|| a.cond_pct.cmp(&b.cond_pct))
            .then_with(|| a.name.cmp(&b.name))
    });
}

impl AppView {
    /// Focused live matchday strip rendering only the managed squad's condition, sharpness,
    /// morale, injuries/bans, and 1-click matchday actions.
    pub(super) fn live_matchday_hud_panel(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let is_editor = roster.mode() == ObservationMode::EditorPreview;
        let humans = roster.human_managers();
        let active_idx = self
            .live
            .personal_manager_index
            .min(humans.len().saturating_sub(1));
        let detected_club_uid = humans
            .get(active_idx)
            .and_then(|h| h.club())
            .map(|c| c.club().uid());
        let active_club = self
            .live
            .personal_club_override
            .or(detected_club_uid)
            .and_then(|uid| roster.clubs().club(uid))
            .or_else(|| roster.clubs().rows().first());

        let emerald = crate::theme::emerald_accent(self.dark);
        let amber = crate::theme::amber_accent(self.dark);
        let rose = crate::theme::rose_accent(self.dark);
        let sky = crate::theme::sky_accent(self.dark);

        let Some(club) = active_club else {
            return div()
                .flex_1()
                .p_6()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "No club detected yet for Matchday HUD.",
                            "Chưa nhận diện được CLB cho chế độ Matchday HUD.",
                        )),
                )
                .child(
                    Button::new("hud-exit-empty")
                        .small()
                        .primary()
                        .label(self.t("Return to Full Editor", "Quay lại trình chỉnh sửa đầy đủ"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.matchday_hud = false;
                            cx.notify();
                        })),
                );
        };

        let c_uid = club.club().uid();
        let c_name = club.club().name().to_owned();
        let squad_page = roster.club_players(c_uid, 0, 100);

        let mut rows: Vec<HudRowMetrics> = squad_page
            .as_ref()
            .map(|page| {
                page.rows
                    .iter()
                    .filter_map(|p| {
                        let cached = self.live.squad_cache.get(&p.uid()).unwrap_or(p);
                        let ev = cached.editor_values()?;
                        let dyn_i = ev.dynamic()?;
                        let pos_code = roster
                            .familiarity_for(cached)
                            .and_then(|iter| iter.max_by_key(|(_, v)| *v))
                            .map(|(d, _)| d.native_code().to_owned())
                            .unwrap_or_else(|| "—".to_owned());
                        let primary_inj = ev
                            .active_injuries()
                            .first()
                            .filter(|inj| !inj.is_recovered());
                        Some(HudRowMetrics {
                            uid: p.uid(),
                            name: p.name().to_owned(),
                            pos_code,
                            cond_pct: (dyn_i.condition_x100.clamp(0, 10_000) / 100) as u8,
                            sharp_pct: (dyn_i.match_sharpness_x100.clamp(0, 10_000) / 100) as u8,
                            morale: dyn_i.morale,
                            injury_days: primary_inj.map(|i| i.minimum_days.max(i.extra_days)),
                            injury_name: primary_inj.map(|i| i.name.clone()),
                            ban_count: dyn_i.ban_count,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        sort_hud_rows_by_urgency(&mut rows);
        let summary = compute_hud_summary(&rows);
        let ticket = observation.ticket().clone();

        let stat_pill = |label: &'static str, value: String, color: Hsla, cx: &App| {
            div()
                .px_3()
                .py(px(6.))
                .rounded(px(8.))
                .bg(cx.theme().muted.opacity(0.55))
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .items_baseline()
                .gap_2()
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
                        .text_color(color)
                        .child(value),
                )
        };

        let header =
            div()
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().primary.opacity(0.5))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Icon::new(IconName::Heart)
                                        .size(px(16.))
                                        .text_color(cx.theme().primary),
                                )
                                .child(div().text_base().font_weight(FontWeight::BOLD).child(
                                    format!(
                                        "{c_name} · {}",
                                        self.t("Matchday HUD", "Bảng trận đấu nhanh")
                                    ),
                                )),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "FM2013 · {} · {} {}",
                                    observation.candidate_game_date(),
                                    summary.total_players,
                                    self.t("squad players monitored", "cầu thủ đang theo dõi")
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("hud-heal-whole-squad")
                                .small()
                                .primary()
                                .icon(IconName::Heart)
                                .disabled(self.busy || !is_editor)
                                .label(self.t("Heal & Inspire Squad 100%", "Hồi 100% cả đội"))
                                .tooltip(self.t(
                                    "Applies directly to FM2013 immediately (no Ctrl+S needed) · 1-click Undo ready",
                                    "Ghi trực tiếp vào FM2013 ngay lập tức (không cần Ctrl+S) · Có sẵn Hoàn tác 1 chạm",
                                ))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.heal_and_inspire_whole_squad(c_uid, cx);
                                })),
                        )
                        .child(
                            Button::new("hud-refresh-now")
                                .small()
                                .outline()
                                .icon(IconName::RefreshCw)
                                .disabled(self.busy)
                                .label(self.t("Sync Live", "Đồng bộ ngay"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.squad_cache_key = None;
                                    this.start(Request::RefreshLive(ticket.clone()), cx);
                                })),
                        )
                        .child(
                            Button::new("hud-exit-btn")
                                .small()
                                .ghost()
                                .label(self.t("Full Editor", "Giao diện đầy đủ"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.matchday_hud = false;
                                    cx.notify();
                                })),
                        ),
                );

        let kpis = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(stat_pill(
                self.t("Avg Condition", "Thể lực TB"),
                format!("{}%", summary.avg_cond_pct),
                if summary.avg_cond_pct >= 90 {
                    emerald
                } else if summary.avg_cond_pct >= 80 {
                    amber
                } else {
                    rose
                },
                cx,
            ))
            .child(stat_pill(
                self.t("Avg Sharpness", "Cảm giác bóng TB"),
                format!("{}%", summary.avg_sharp_pct),
                cx.theme().primary,
                cx,
            ))
            .child(stat_pill(
                self.t("Tired (<85%)", "Mệt (<85%)"),
                summary.tired_count.to_string(),
                if summary.tired_count > 0 {
                    amber
                } else {
                    emerald
                },
                cx,
            ))
            .child(stat_pill(
                self.t("Injured", "Chấn thương"),
                summary.injured_count.to_string(),
                if summary.injured_count > 0 {
                    rose
                } else {
                    emerald
                },
                cx,
            ))
            .child(stat_pill(
                self.t("Suspended", "Treo giò"),
                summary.banned_count.to_string(),
                if summary.banned_count > 0 {
                    amber
                } else {
                    cx.theme().muted_foreground
                },
                cx,
            ));

        let list_rows: Vec<Div> =
            rows.into_iter()
                .map(|r| {
                    let uid = r.uid;
                    let frozen = self.live.freeze.is_fitness_frozen(uid);
                    let cond_color = if r.cond_pct >= 88 {
                        emerald
                    } else if r.cond_pct >= 75 {
                        amber
                    } else {
                        rose
                    };
                    let pos_color = match r.pos_code.as_str() {
                        "GK" => amber,
                        "SW" | "DL" | "DC" | "DR" | "WBL" | "WBR" => sky,
                        "DM" | "ML" | "MC" | "MR" => emerald,
                        _ => rose,
                    };
                    div()
                        .px_3()
                        .py(px(7.))
                        .rounded(px(6.))
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(if r.injury_days.is_some() {
                            rose.opacity(0.55)
                        } else if r.cond_pct < 80 {
                            amber.opacity(0.45)
                        } else {
                            cx.theme().border
                        })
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
                                .min_w(px(210.))
                                .flex_1()
                                .child(
                                    div()
                                        .w(px(34.))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(pos_color.opacity(if self.dark { 0.18 } else { 0.12 }))
                                        .text_center()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(pos_color)
                                        .child(r.pos_code.clone()),
                                )
                                .child(
                                    Button::new(("hud-open-player", uid as usize))
                                        .xsmall()
                                        .ghost()
                                        .label(r.name.clone())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.matchday_hud = false;
                                            this.live.open_player(uid);
                                            cx.notify();
                                        })),
                                )
                                .when_some(r.injury_days, |row, days| {
                                    let label = r
                                        .injury_name
                                        .as_deref()
                                        .map(|n| format!("INJ {days}d · {n}"))
                                        .unwrap_or_else(|| format!("INJ {days}d"));
                                    row.child(
                                        div()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded_sm()
                                            .bg(rose.opacity(0.18))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rose)
                                            .child(label),
                                    )
                                })
                                .when(r.ban_count > 0, |row| {
                                    row.child(
                                        div()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded_sm()
                                            .bg(amber.opacity(0.18))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(amber)
                                            .child(format!("BAN ×{}", r.ban_count)),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .text_xs()
                                .child(
                                    div()
                                        .w(px(68.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(cond_color)
                                        .child(format!("{} {}%", self.t("Cond", "TL"), r.cond_pct)),
                                )
                                .child(
                                    div().w(px(68.)).text_color(cx.theme().foreground).child(
                                        format!("{} {}%", self.t("Sharp", "CB"), r.sharp_pct),
                                    ),
                                )
                                .child(
                                    div()
                                        .w(px(58.))
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("{} {}", self.t("Mor", "TT"), r.morale)),
                                )
                                .child(
                                    Button::new(("hud-heal-one", uid as usize))
                                        .xsmall()
                                        .outline()
                                        .disabled(self.busy || !is_editor)
                                        .label(self.t("Heal", "Hồi 100%"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.heal_single_player_live(uid, cx);
                                        })),
                                )
                                .child({
                                    let btn = Button::new(("hud-freeze-one", uid as usize))
                                        .xsmall()
                                        .disabled(self.busy || !is_editor)
                                        .label(if frozen {
                                            self.t("Frozen ●", "Đang khóa ●")
                                        } else {
                                            self.t("Freeze", "Khóa TL")
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.toggle_freeze_player_fitness(uid, cx);
                                        }));
                                    if frozen { btn.primary() } else { btn.ghost() }
                                }),
                        )
                })
                .collect();

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("matchday-hud-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(header)
                    .child(kpis)
                    .when(list_rows.is_empty(), |box_el| {
                        box_el.child(
                            div()
                                .p_4()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t(
                                    "Loading live squad fitness & morale telemetry…",
                                    "Đang tải dữ liệu thể lực & tinh thần đội hình…",
                                )),
                        )
                    })
                    .child(div().flex().flex_col().gap(px(4.)).children(list_rows)),
            )
            .when_some(self.live_apply_dock(cx), |root, dock| root.child(dock))
    }
}

#[cfg(test)]
mod tests {
    use super::{HudRowMetrics, compute_hud_summary, sort_hud_rows_by_urgency};

    #[test]
    fn hud_summary_and_urgency_sort_prioritize_injured_banned_and_tired() {
        let mut rows = vec![
            HudRowMetrics {
                uid: 1,
                name: "Fit Player".into(),
                pos_code: "MC".into(),
                cond_pct: 98,
                sharp_pct: 96,
                morale: 18,
                injury_days: None,
                injury_name: None,
                ban_count: 0,
            },
            HudRowMetrics {
                uid: 2,
                name: "Tired Mid".into(),
                pos_code: "DM".into(),
                cond_pct: 72,
                sharp_pct: 84,
                morale: 14,
                injury_days: None,
                injury_name: None,
                ban_count: 0,
            },
            HudRowMetrics {
                uid: 3,
                name: "Injured Striker".into(),
                pos_code: "ST".into(),
                cond_pct: 64,
                sharp_pct: 70,
                morale: 10,
                injury_days: Some(14),
                injury_name: Some("pulled hamstring".into()),
                ban_count: 0,
            },
            HudRowMetrics {
                uid: 4,
                name: "Banned CB".into(),
                pos_code: "DC".into(),
                cond_pct: 94,
                sharp_pct: 90,
                morale: 16,
                injury_days: None,
                injury_name: None,
                ban_count: 1,
            },
        ];
        let sum = compute_hud_summary(&rows);
        assert_eq!(sum.total_players, 4);
        assert_eq!(sum.avg_cond_pct, 82);
        assert_eq!(sum.avg_sharp_pct, 85);
        assert_eq!(sum.tired_count, 2);
        assert_eq!(sum.injured_count, 1);
        assert_eq!(sum.banned_count, 1);

        sort_hud_rows_by_urgency(&mut rows);
        assert_eq!(rows[0].uid, 3); // Injured first
        assert_eq!(rows[1].uid, 4); // Banned second
        assert_eq!(rows[2].uid, 2); // Tired third
        assert_eq!(rows[3].uid, 1); // Fit last
    }
}
