//! Live Player attribute cells, contract slots, and public season statistics widgets.
use super::*;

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

    pub(super) fn live_contract_slots(
        &self,
        contracts: Option<&ContractObservation>,
        cx: &App,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap_2();
        match contracts {
            None => {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Switch to Editor mode to view contract details.",
                            "Chuyển sang Chế độ Editor để xem chi tiết hợp đồng.",
                        )),
                );
            }
            Some(ContractObservation::Unavailable) => {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Contract details are currently unavailable. Click Refresh to retry.",
                            "Chưa đọc được thông tin hợp đồng. Bấm Làm mới để thử lại.",
                        )),
                );
            }
            Some(ContractObservation::EmptyVector) => {
                panel = panel.child(
                    div()
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(cx.theme().border)
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Free Agent / No active contract.",
                            "Cầu thủ tự do / Chưa có hợp đồng đang hiệu lực.",
                        )),
                );
            }
            Some(ContractObservation::Observed(records)) => {
                for (i, contract) in records.iter().enumerate() {
                    let heading = if records.len() == 1 {
                        self.t("Active Contract", "Hợp đồng hiện tại").to_owned()
                    } else {
                        format!("{} #{}", self.t("Contract", "Hợp đồng"), i + 1)
                    };
                    panel = panel.child(
                        div()
                            .p_3()
                            .rounded(cx.theme().radius)
                            .bg(cx.theme().sidebar)
                            .border_1()
                            .border_color(cx.theme().border)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .pb_1()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(heading),
                            )
                            .child(property(
                                self.t("Club", "Câu lạc bộ").into(),
                                contract
                                    .club()
                                    .map(|club| club.name().to_owned())
                                    .unwrap_or_else(|| self.missing_live().into()),
                                cx,
                            ))
                            .when_some(contract.squad_number(), |card, num| {
                                card.child(property(
                                    self.t("Squad Number", "Số áo").into(),
                                    format!("#{num}"),
                                    cx,
                                ))
                            })
                            .child(property(
                                self.t("Weekly Wage", "Lương tuần").into(),
                                self.live_contract_wage_text(contract.weekly_wage_gbp()),
                                cx,
                            ))
                            .child(property(
                                self.t("Start Date", "Ngày bắt đầu").into(),
                                contract_date_text(contract.start_date(), self.missing_live()),
                                cx,
                            ))
                            .child(property(
                                self.t("Expiry Date", "Ngày hết hạn").into(),
                                contract_date_text(contract.expiry_date(), self.missing_live()),
                                cx,
                            )),
                    );
                }
                panel = panel.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Read live from FM2013 (weekly wage in GBP). Bonus/clause details are not yet supported in Live mode.",
                            "Đọc trực tiếp từ FM2013 (lương tính theo GBP/tuần). Chi tiết điều khoản & tiền thưởng chưa hỗ trợ trong chế độ Live.",
                        )),
                );
            }
        }
        panel
    }

    pub(super) fn live_contract_wage_text(&self, wage: Option<i32>) -> String {
        match wage {
            Some(wage) if wage >= 0 => format!("£{wage} / {}", self.t("wk", "tuần")),
            _ => self.missing_live().into(),
        }
    }

    pub(super) fn live_player_season_stats(&self, player: &CandidatePlayer, cx: &App) -> Div {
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

    pub(super) fn live_player_contracts(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Div {
        let p_uid = player.uid();
        let expiry = single_linked_expiry(
            player.editor_values().map(|values| values.contracts()),
            player.club(),
            observation.candidate_game_date(),
        );
        let date_to_i32 =
            |d: NaiveDate| d.year() * 10_000 + d.month() as i32 * 100 + d.day() as i32;
        let fmt_yyyymmdd =
            |v: i32| format!("{:04}-{:02}-{:02}", v / 10_000, (v / 100) % 100, v % 100);
        let extend = |years: u32| {
            expiry.and_then(|date| date.checked_add_months(chrono::Months::new(years * 12)))
        };
        let one_y = extend(1);
        let three = extend(3);
        let five = extend(5);
        let primary_contract = player.editor_values().and_then(|v| match v.contracts() {
            ContractObservation::Observed(rows) => rows.first(),
            _ => None,
        });
        let primary_wage = primary_contract.and_then(|c| c.weekly_wage_gbp());
        let primary_num = primary_contract.and_then(|c| c.squad_number());
        let primary_expiry_i32 = primary_contract
            .and_then(|c| c.expiry_date())
            .filter(|d| !contract_date_is_unset(*d))
            .map(date_to_i32);
        let live_contract_editor = if primary_wage.is_some() || primary_num.is_some() {
            let mut card = div()
                .p_3()
                .rounded(px(10.))
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border.opacity(0.75))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div().flex().items_center().justify_between().child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(self.t(
                                "LIVE CONTRACT EDITOR (CTRL+S TO APPLY)",
                                "CHỈNH HỢP ĐỒNG TRỰC TIẾP (CTRL+S ĐỂ GHI)",
                            )),
                    ),
                );
            if let Some(base_wage) = primary_wage {
                let cur = self.live.draft_value(p_uid, "weekly_wage", base_wage);
                let modified = cur != base_wage;
                card = card.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .py(px(3.))
                        .border_b_1()
                        .border_color(cx.theme().border.opacity(0.45))
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("Weekly Wage (GBP)", "Lương tuần (GBP)")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new("contract-wage-m10k")
                                        .xsmall()
                                        .ghost()
                                        .label("-10K")
                                        .disabled(cur <= 0)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let next = (cur - 10_000).clamp(0, 5_000_000);
                                            this.live.set_draft_value(
                                                p_uid,
                                                "weekly_wage".into(),
                                                base_wage,
                                                next,
                                                0,
                                                5_000_000,
                                            );
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("contract-wage-m1k")
                                        .xsmall()
                                        .ghost()
                                        .label("-1K")
                                        .disabled(cur <= 0)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let next = (cur - 1_000).clamp(0, 5_000_000);
                                            this.live.set_draft_value(
                                                p_uid,
                                                "weekly_wage".into(),
                                                base_wage,
                                                next,
                                                0,
                                                5_000_000,
                                            );
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .min_w(px(90.))
                                        .text_center()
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
                                        .child(format!("£{cur}/wk")),
                                )
                                .child(
                                    Button::new("contract-wage-p1k")
                                        .xsmall()
                                        .ghost()
                                        .label("+1K")
                                        .disabled(cur >= 5_000_000)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let next = (cur + 1_000).clamp(0, 5_000_000);
                                            this.live.set_draft_value(
                                                p_uid,
                                                "weekly_wage".into(),
                                                base_wage,
                                                next,
                                                0,
                                                5_000_000,
                                            );
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("contract-wage-p10k")
                                        .xsmall()
                                        .ghost()
                                        .label("+10K")
                                        .disabled(cur >= 5_000_000)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let next = (cur + 10_000).clamp(0, 5_000_000);
                                            this.live.set_draft_value(
                                                p_uid,
                                                "weekly_wage".into(),
                                                base_wage,
                                                next,
                                                0,
                                                5_000_000,
                                            );
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .w(px(92.))
                                        .child(Input::new(&self.live.direct_wage_input).xsmall()),
                                )
                                .child(
                                    Button::new("contract-wage-set")
                                        .xsmall()
                                        .outline()
                                        .label(self.t("Set", "Đặt"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            let raw = this.live.direct_wage_input.read(cx).value();
                                            let cleaned: String = raw
                                                .chars()
                                                .filter(|c| c.is_ascii_digit())
                                                .collect();
                                            if let Ok(v) = cleaned.parse::<i32>() {
                                                this.live.set_draft_value(
                                                    p_uid,
                                                    "weekly_wage".into(),
                                                    base_wage,
                                                    v.clamp(0, 5_000_000),
                                                    0,
                                                    5_000_000,
                                                );
                                                this.live.direct_wage_input.update(cx, |s, cx| {
                                                    s.set_value("", window, cx);
                                                });
                                                cx.notify();
                                            }
                                        })),
                                ),
                        ),
                );
            }
            if let Some(base_num) = primary_num {
                let base_i = i32::from(base_num);
                let cur = self.live.draft_value(p_uid, "squad_number", base_i);
                let modified = cur != base_i;
                card = card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .py(px(3.))
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("Squad Number", "Số áo")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new("contract-num-dec")
                                        .xsmall()
                                        .ghost()
                                        .label("−")
                                        .disabled(cur <= 1)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let next = (cur - 1).clamp(1, 99);
                                            this.live.set_draft_value(
                                                p_uid,
                                                "squad_number".into(),
                                                base_i,
                                                next,
                                                1,
                                                99,
                                            );
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .min_w(px(44.))
                                        .text_center()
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
                                        .child(format!("#{cur}")),
                                )
                                .child(
                                    Button::new("contract-num-inc")
                                        .xsmall()
                                        .ghost()
                                        .label("+")
                                        .disabled(cur >= 99)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let next = (cur + 1).clamp(1, 99);
                                            this.live.set_draft_value(
                                                p_uid,
                                                "squad_number".into(),
                                                base_i,
                                                next,
                                                1,
                                                99,
                                            );
                                            cx.notify();
                                        })),
                                ),
                        ),
                );
            }
            Some(card)
        } else {
            None
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .when_some(live_contract_editor, |root, card| root.child(card))
            .child(
                div()
                    .p_3()
                    .rounded(px(10.))
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.75))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                self.t(
                                    "Live Contract Renewal (Ctrl+S to apply)",
                                    "Gia hạn hợp đồng trực tiếp (Ctrl+S để ghi FM)",
                                ),
                            ))
                            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                                match primary_expiry_i32 {
                                    Some(base_exp) => {
                                        let cur_exp = self.live.draft_value(
                                            p_uid,
                                            "contract_expiry_date",
                                            base_exp,
                                        );
                                        if cur_exp != base_exp {
                                            format!(
                                                "{}: {} → {}",
                                                self.t("Expiry", "Hết hạn"),
                                                fmt_yyyymmdd(base_exp),
                                                fmt_yyyymmdd(cur_exp)
                                            )
                                        } else {
                                            format!(
                                                "{}: {}",
                                                self.t("Current expiry", "Ngày hết hạn hiện tại"),
                                                fmt_yyyymmdd(base_exp)
                                            )
                                        }
                                    }
                                    None => self
                                        .t(
                                            "Requires an active club contract with a valid expiry date.",
                                            "Cần hợp đồng CLB đang hiệu lực có ngày hết hạn hợp lệ.",
                                        )
                                        .to_owned(),
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                Button::new("player-renew-1y")
                                    .xsmall()
                                    .outline()
                                    .disabled(one_y.is_none() || primary_expiry_i32.is_none())
                                    .label(self.t("+1 Year", "+1 năm"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let (Some(base_exp), Some(date)) = (primary_expiry_i32, one_y) {
                                            this.live.set_draft_value(
                                                p_uid,
                                                "contract_expiry_date".into(),
                                                base_exp,
                                                date_to_i32(date),
                                                19_010_101,
                                                22_001_231,
                                            );
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new("player-renew-3y")
                                    .xsmall()
                                    .outline()
                                    .disabled(three.is_none() || primary_expiry_i32.is_none())
                                    .label(self.t("+3 Years", "+3 năm"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let (Some(base_exp), Some(date)) = (primary_expiry_i32, three) {
                                            this.live.set_draft_value(
                                                p_uid,
                                                "contract_expiry_date".into(),
                                                base_exp,
                                                date_to_i32(date),
                                                19_010_101,
                                                22_001_231,
                                            );
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new("player-renew-5y")
                                    .xsmall()
                                    .primary()
                                    .disabled(five.is_none() || primary_expiry_i32.is_none())
                                    .label(self.t("+5 Years", "+5 năm"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let (Some(base_exp), Some(date)) = (primary_expiry_i32, five) {
                                            this.live.set_draft_value(
                                                p_uid,
                                                "contract_expiry_date".into(),
                                                base_exp,
                                                date_to_i32(date),
                                                19_010_101,
                                                22_001_231,
                                            );
                                            cx.notify();
                                        }
                                    })),
                            ),
                    ),
            )
            .child(property(
                self.t("Current Club", "Câu lạc bộ hiện tại").into(),
                self.live_club_text(player),
                cx,
            ))
            .child(
                self.live_contract_slots(player.editor_values().map(|value| value.contracts()), cx),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Detailed contract bonuses, release clauses, and squad status are not yet decoded in Live mode.",
                        "Các điều khoản thưởng, phí phá vỡ hợp đồng và vai trò đội hình hiện chưa đọc ở chế độ Live.",
                    )),
            )
    }
}
