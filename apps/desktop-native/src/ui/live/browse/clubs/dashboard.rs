//! Studio Club Overview Dashboard Strip:
//! - 3 GPU-drawn KPI Rings (`Avg CA`, `Avg PA`, `Ready %` or `Avg Age`)
//! - 4 prominent Financial & Reputation KPI Cards (`Balance`, `Transfer Budget`, `Weekly Wage`, `Reputation`).

use super::super::super::*;
use crate::ui::assets_pack::kpi_ring_badge;

fn fmt_gbp_compact(amount: i32) -> String {
    let sign = if amount < 0 { "-" } else { "" };
    let abs = i64::from(amount).abs();
    if abs >= 1_000_000_000 {
        format!("{sign}£{:.2}B", abs as f64 / 1_000_000_000.0)
    } else if abs >= 1_000_000 {
        format!("{sign}£{:.1}M", abs as f64 / 1_000_000.0)
    } else if abs >= 1_000 {
        format!("{sign}£{}K", abs / 1_000)
    } else {
        format!("{sign}£{abs}")
    }
}

impl AppView {
    pub(super) fn live_club_overview_dashboard(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        cx: &App,
    ) -> Div {
        let roster = observation.roster();
        let c_uid = club.club().uid();
        let cache_matches =
            self.live.squad_cache_key == Some((observation.ticket().generation(), c_uid));
        let partition = squad_map::ClubSquadPartition::build(roster, club, self.vi());
        let first_team =
            partition.uids_for(partition.resolve_tab(squad_map::SquadTierTab::FirstTeam));
        let sample_uids: &[u32] = if first_team.is_empty() {
            partition.uids_for(squad_map::SquadTierTab::All)
        } else {
            first_team
        };

        let mut ca_sum = 0i64;
        let mut ca_cnt = 0i64;
        let mut pa_sum = 0i64;
        let mut pa_cnt = 0i64;
        let mut ready_cnt = 0usize;
        let mut dyn_cnt = 0usize;
        let mut age_sum = 0i64;
        let mut age_cnt = 0i64;
        let game_date = observation.candidate_game_date();

        for &p_uid in sample_uids {
            let Some(base) = roster.player(p_uid) else {
                continue;
            };
            let rich = if cache_matches {
                self.live.squad_cache.get(&p_uid).unwrap_or(base)
            } else {
                base
            };
            if let Some(ev) = rich.editor_values() {
                if let Some(ab) = ev.ability() {
                    if ab.current_ability > 0 {
                        ca_sum += i64::from(ab.current_ability);
                        ca_cnt += 1;
                    }
                    if ab.potential_ability > 0 {
                        pa_sum += i64::from(ab.potential_ability);
                        pa_cnt += 1;
                    }
                }
                if let Some(d) = ev.dynamic() {
                    dyn_cnt += 1;
                    if d.injury_count == 0 && d.condition_percent() >= 85.0 {
                        ready_cnt += 1;
                    }
                }
                if let Some(age) = ev.calendar_age(game_date) {
                    age_sum += i64::from(age);
                    age_cnt += 1;
                }
            }
        }

        let avg_ca = (ca_cnt > 0).then(|| (ca_sum as f32 / ca_cnt as f32).round() as i32);
        let avg_pa = (pa_cnt > 0).then(|| (pa_sum as f32 / pa_cnt as f32).round() as i32);
        let ready_pct =
            (dyn_cnt > 0).then(|| ((ready_cnt as f32 / dyn_cnt as f32) * 100.0).round() as i32);
        let avg_age = (age_cnt > 0).then(|| age_sum as f32 / age_cnt as f32);

        let emerald = cx.theme().primary;
        let sky: Hsla = rgb(0x38bdf8).into();
        let amber: Hsla = rgb(0xf59e0b).into();

        let rings_card = div()
            .flex_none()
            .px_4()
            .py_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .items_center()
            .gap_4()
            .child(kpi_ring_badge(
                avg_ca.map_or_else(|| "—".to_owned(), |v| v.to_string()),
                self.t("Avg CA", "TB CA"),
                avg_ca.map_or(0.0, |v| (v as f32 / 200.0).clamp(0.0, 1.0)),
                emerald,
                self.dark,
                cx,
            ))
            .child(kpi_ring_badge(
                avg_pa.map_or_else(|| "—".to_owned(), |v| v.to_string()),
                self.t("Avg PA", "TB PA"),
                avg_pa.map_or(0.0, |v| (v as f32 / 200.0).clamp(0.0, 1.0)),
                sky,
                self.dark,
                cx,
            ))
            .child(if let Some(pct) = ready_pct {
                let col: Hsla = if pct >= 85 {
                    emerald
                } else if pct >= 65 {
                    amber
                } else {
                    cx.theme().danger
                };
                kpi_ring_badge(
                    format!("{pct}%"),
                    self.t("Match Ready", "Sẵn sàng"),
                    pct as f32 / 100.0,
                    col,
                    self.dark,
                    cx,
                )
            } else {
                kpi_ring_badge(
                    avg_age.map_or_else(|| "—".to_owned(), |a| format!("{a:.1}")),
                    self.t("Avg Age", "Tuổi TB"),
                    avg_age.map_or(0.0, |a| ((a - 16.0) / 20.0).clamp(0.1, 1.0)),
                    amber,
                    self.dark,
                    cx,
                )
            });

        let details = club.details();
        let fin = details.and_then(|d| d.finance);
        let rep = details.and_then(|d| d.reputation);

        let kpi_tile = |title: &'static str, value: String, sub: String, accent: Hsla, cx: &App| {
            div()
                .flex_1()
                .min_w(px(138.))
                .px_3()
                .py(px(10.))
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .justify_between()
                .gap_1()
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().muted_foreground)
                        .child(title),
                )
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::BOLD)
                        .text_color(accent)
                        .child(value),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(cx.theme().muted_foreground)
                        .truncate()
                        .child(sub),
                )
        };

        let mut finance_cards = div().flex_1().min_w(px(320.)).flex().flex_wrap().gap_2();
        if let Some(f) = fin {
            let bal_col = if f.balance_gbp < 0 {
                cx.theme().danger
            } else {
                emerald
            };
            let wage_ratio = if f.weekly_wage_budget_gbp > 0 {
                ((f64::from(f.weekly_wage_used_gbp) / f64::from(f.weekly_wage_budget_gbp)) * 100.0)
                    .round() as i32
            } else {
                0
            };
            let wage_col = if wage_ratio > 100 {
                cx.theme().danger
            } else if wage_ratio >= 90 {
                amber
            } else {
                cx.theme().foreground
            };
            finance_cards = finance_cards
                .child(kpi_tile(
                    self.t("CLUB BALANCE", "SỐ DƯ CLB"),
                    fmt_gbp_compact(f.balance_gbp),
                    if f.balance_gbp >= 0 {
                        self.t("Healthy balance", "Tài chính ổn định").to_owned()
                    } else {
                        self.t("In debt", "Đang âm quỹ").to_owned()
                    },
                    bal_col,
                    cx,
                ))
                .child(kpi_tile(
                    self.t("TRANSFER BUDGET", "QUỸ CHUYỂN NHƯỢNG"),
                    fmt_gbp_compact(f.remaining_transfer_budget_gbp),
                    self.t("Available to spend", "Khả dụng ngay").to_owned(),
                    sky,
                    cx,
                ))
                .child(kpi_tile(
                    self.t("WEEKLY WAGE BUDGET", "QUỸ LƯƠNG TUẦN"),
                    fmt_gbp_compact(f.weekly_wage_budget_gbp),
                    format!(
                        "{} {} ({wage_ratio}%)",
                        self.t("Used", "Dùng"),
                        fmt_gbp_compact(f.weekly_wage_used_gbp)
                    ),
                    wage_col,
                    cx,
                ));
        }
        if let Some(r) = rep {
            let tier_label = if r >= 8500 {
                self.t("Worldwide Elite", "Đẳng cấp Thế giới")
            } else if r >= 7000 {
                self.t("Continental", "Tầm Châu lục")
            } else if r >= 5000 {
                self.t("National", "Cấp Quốc gia")
            } else {
                self.t("Regional / Local", "Khu vực / Địa phương")
            };
            finance_cards = finance_cards.child(kpi_tile(
                self.t("REPUTATION", "DANH TIẾNG"),
                format!("{r} / 10k"),
                tier_label.to_owned(),
                amber,
                cx,
            ));
        } else if fin.is_none() {
            finance_cards = finance_cards.child(kpi_tile(
                self.t("FIRST-TEAM SQUAD", "QUÂN SỐ ĐỘI 1"),
                format!("{}", sample_uids.len()),
                format!(
                    "{} {}",
                    club.observed_links(),
                    self.t("total linked players", "tổng cầu thủ CLB")
                ),
                emerald,
                cx,
            ));
        }

        div()
            .flex()
            .flex_wrap()
            .items_stretch()
            .gap_3()
            .child(rings_card)
            .child(finance_cards)
    }
}
