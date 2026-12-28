//! Live Player public season statistics view.
use super::super::*;

impl AppView {
    pub(in crate::ui::live) fn live_player_season_stats(
        &self,
        player: &CandidatePlayer,
        cx: &App,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap_3();
        let Some(stats) = player.season_stats() else {
            return panel.child(
                div()
                    .p_4()
                    .rounded(px(10.))
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.75))
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Current-season statistics are loading or unavailable for this player.",
                        "Đang tải hoặc chưa có dữ liệu thống kê mùa giải hiện tại cho cầu thủ này.",
                    )),
            );
        };

        let comp = stats.competitive.unwrap_or_default();
        let kpi_tile = |label: &'static str, value: String, accent: bool, cx: &App| {
            div()
                .flex_1()
                .min_w(px(96.))
                .px_3()
                .py_2()
                .rounded(px(8.))
                .bg(if accent {
                    cx.theme()
                        .primary
                        .opacity(if self.dark { 0.14 } else { 0.10 })
                } else {
                    cx.theme().muted.opacity(0.65)
                })
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if accent {
                            cx.theme().primary
                        } else {
                            cx.theme().foreground
                        })
                        .child(value),
                )
        };

        let apps_str = if comp.subs > 0 {
            format!("{} ({})", comp.starts, comp.subs)
        } else {
            format!("{}", comp.starts)
        };
        let avg_str = comp
            .average_rating()
            .map_or_else(|| "—".to_owned(), |r| format!("{r:.2}"));

        let mut kpi_row = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(kpi_tile(
                self.t("Competitive Apps", "Trận chính thức"),
                apps_str,
                false,
                cx,
            ))
            .child(kpi_tile(
                self.t("Goals", "Bàn thắng"),
                comp.goals.to_string(),
                comp.goals > 0,
                cx,
            ))
            .child(kpi_tile(
                self.t("Assists", "Kiến tạo"),
                comp.assists.to_string(),
                comp.assists > 0,
                cx,
            ))
            .child(kpi_tile(
                self.t("Avg Rating", "Điểm TB"),
                avg_str,
                comp.average_rating().is_some_and(|r| r >= 7.0),
                cx,
            ))
            .child(kpi_tile(
                self.t("Minutes", "Phút thi đấu"),
                comp.minutes.to_string(),
                false,
                cx,
            ))
            .child(kpi_tile(
                self.t("PoM", "Hay nhất trận"),
                comp.player_of_match.to_string(),
                comp.player_of_match > 0,
                cx,
            ));
        if comp.clean_sheets > 0 || comp.goals_conceded > 0 {
            kpi_row = kpi_row.child(kpi_tile(
                self.t("CS / Conc", "Sạch lưới / Thủng"),
                format!("{} / {}", comp.clean_sheets, comp.goals_conceded),
                false,
                cx,
            ));
        }

        panel = panel.child(kpi_row);

        let scopes = [
            (
                self.t("Competitive Club Total", "Tổng CLB chính thức"),
                stats.competitive,
            ),
            (self.t("League", "Giải VĐQG"), stats.league),
            (self.t("Domestic Cup", "Cúp quốc nội"), stats.cup),
            (self.t("Continental", "Cúp châu lục"), stats.continental),
            (
                self.t("International (Season)", "ĐTQG (Mùa này)"),
                stats.international,
            ),
            (self.t("Friendlies", "Giao hữu"), stats.friendlies),
        ];

        let header = div()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().muted_foreground)
            .child(
                div()
                    .flex_1()
                    .min_w(px(140.))
                    .child(self.t("Competition Scope", "Đấu trường")),
            )
            .child(
                div()
                    .w(px(64.))
                    .flex_none()
                    .text_right()
                    .child(self.t("Apps", "Trận")),
            )
            .child(
                div()
                    .w(px(46.))
                    .flex_none()
                    .text_right()
                    .child(self.t("Gls", "Bàn")),
            )
            .child(
                div()
                    .w(px(46.))
                    .flex_none()
                    .text_right()
                    .child(self.t("Ast", "KT")),
            )
            .child(
                div()
                    .w(px(56.))
                    .flex_none()
                    .text_right()
                    .child(self.t("Min", "Phút")),
            )
            .child(
                div()
                    .w(px(52.))
                    .flex_none()
                    .text_right()
                    .child(self.t("Avg", "ĐTB")),
            )
            .child(div().w(px(44.)).flex_none().text_right().child("PoM"))
            .child(
                div()
                    .w(px(56.))
                    .flex_none()
                    .text_right()
                    .child(self.t("YC/RC", "Thẻ")),
            )
            .child(
                div()
                    .w(px(54.))
                    .flex_none()
                    .text_right()
                    .child(self.t("Pens", "Pen")),
            )
            .child(
                div()
                    .w(px(64.))
                    .flex_none()
                    .text_right()
                    .child(self.t("CS/Con", "SL/TL")),
            );

        let mut table = div()
            .rounded(px(10.))
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border.opacity(0.75))
            .flex()
            .flex_col()
            .child(header);

        let mut any = false;
        for (idx, (label, line)) in scopes.into_iter().enumerate() {
            let Some(s) = line else {
                continue;
            };
            any = true;
            let apps = if s.subs > 0 {
                format!("{} ({})", s.starts, s.subs)
            } else {
                format!("{}", s.starts)
            };
            let avg = s
                .average_rating()
                .map_or_else(|| "—".to_owned(), |r| format!("{r:.2}"));
            let row_bg = if idx % 2 == 1 {
                cx.theme().muted.opacity(0.35)
            } else {
                Hsla::transparent_black()
            };
            let is_total = idx == 0;
            table = table.child(
                div()
                    .px_3()
                    .py(px(6.))
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(140.))
                            .font_weight(if is_total {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .child(label),
                    )
                    .child(div().w(px(64.)).flex_none().text_right().child(apps))
                    .child(
                        div()
                            .w(px(46.))
                            .flex_none()
                            .text_right()
                            .font_weight(if s.goals > 0 {
                                FontWeight::BOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if s.goals > 0 {
                                cx.theme().primary
                            } else {
                                cx.theme().foreground
                            })
                            .child(s.goals.to_string()),
                    )
                    .child(
                        div()
                            .w(px(46.))
                            .flex_none()
                            .text_right()
                            .font_weight(if s.assists > 0 {
                                FontWeight::BOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if s.assists > 0 {
                                cx.theme().primary
                            } else {
                                cx.theme().foreground
                            })
                            .child(s.assists.to_string()),
                    )
                    .child(
                        div()
                            .w(px(56.))
                            .flex_none()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(s.minutes.to_string()),
                    )
                    .child(
                        div()
                            .w(px(52.))
                            .flex_none()
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(match s.average_rating() {
                                Some(r) if r >= 7.0 => cx.theme().primary,
                                Some(r) if r < 6.4 => cx.theme().danger,
                                _ => cx.theme().foreground,
                            })
                            .child(avg),
                    )
                    .child(
                        div()
                            .w(px(44.))
                            .flex_none()
                            .text_right()
                            .child(s.player_of_match.to_string()),
                    )
                    .child(
                        div()
                            .w(px(56.))
                            .flex_none()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{} / {}", s.yellow_cards, s.red_cards)),
                    )
                    .child(
                        div()
                            .w(px(54.))
                            .flex_none()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{}/{}", s.penalties_scored, s.penalties_taken)),
                    )
                    .child(
                        div()
                            .w(px(64.))
                            .flex_none()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(if s.clean_sheets > 0 || s.goals_conceded > 0 {
                                format!("{} / {}", s.clean_sheets, s.goals_conceded)
                            } else {
                                "—".to_owned()
                            }),
                    ),
            );
        }

        if !any {
            table = table.child(
                div()
                    .p_3()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "0 appearances recorded across all current-season competitions so far.",
                        "Chưa có trận ra sân nào ở các đấu trường mùa giải hiện tại (đầu mùa hoặc chưa thi đấu).",
                    )),
            );
        }

        panel.child(table)
    }
}
