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

    pub(super) fn season_cells(&self, line: SeasonStatLine, scope: &str) -> String {
        use managerhub_save_session::live_stats::{Metric, spec};
        let layouts = self.live.stats.effective();
        let mut cells = Vec::new();
        for &metric in layouts.columns(StatKind::Player) {
            let Some(column) = spec(StatKind::Player, metric) else {
                continue;
            };
            let value = match metric {
                Metric::Competition => scope.to_owned(),
                Metric::Season => self.t("Current", "Hiện tại").to_owned(),
                Metric::Apps => line.appearances().to_string(),
                Metric::Starts => line.starts.to_string(),
                Metric::SubstituteApps => line.subs.to_string(),
                Metric::Goals => line.goals.to_string(),
                Metric::Assists => line.assists.to_string(),
                Metric::Minutes => line.minutes.to_string(),
                Metric::AverageRating => line
                    .average_rating()
                    .map_or_else(|| "—".into(), |v| format!("{v:.2}")),
                Metric::PlayerOfMatch => line.player_of_match.to_string(),
                Metric::YellowCards => line.yellow_cards.to_string(),
                Metric::RedCards => line.red_cards.to_string(),
                Metric::CleanSheets => line.clean_sheets.to_string(),
                Metric::GoalsConceded => line.goals_conceded.to_string(),
                _ => "—".into(),
            };
            cells.push(format!("{} {value}", column.label(self.vi())));
        }
        cells.push(format!(
            "{} {}/{}",
            self.t("Penalties (scored/taken)", "Phạt đền (ghi bàn/lượt sút)"),
            line.penalties_scored,
            line.penalties_taken
        ));
        cells.join(" · ")
    }

    pub(super) fn live_player_season_stats(&self, player: &CandidatePlayer, cx: &App) -> Div {
        let mut panel = div().flex().flex_col().gap_2().child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(self.t("Current-Season Statistics", "Thống kê mùa giải hiện tại")),
        );
        let Some(stats) = player.season_stats() else {
            return panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No current-season statistics available yet.",
                        "Chưa có dữ liệu thống kê mùa giải hiện tại.",
                    )),
            );
        };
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
            (
                self.t("Non-competitive aggregate", "Tổng trận không chính thức"),
                stats.friendlies,
            ),
        ];
        let mut any = false;
        for (label, line) in scopes {
            let Some(s) = line else {
                continue;
            };
            any = true;
            panel = panel.child(property(label.into(), self.season_cells(s, label), cx));
        }
        if !any {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "0 appearances recorded across all current-season scopes.",
                        "0 lần ra sân được ghi nhận ở các đấu trường mùa hiện tại.",
                    )),
            );
        }
        panel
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
        let extend = |years: u32| {
            expiry.and_then(|date| date.checked_add_months(chrono::Months::new(years * 12)))
        };
        let three = extend(3);
        let five = extend(5);
        let renewed = self
            .live
            .draft_text(p_uid, "contract:expiry")
            .map(str::to_owned);
        let primary_contract = player.editor_values().and_then(|v| match v.contracts() {
            ContractObservation::Observed(rows) => rows.first(),
            _ => None,
        });
        let primary_wage = primary_contract.and_then(|c| c.weekly_wage_gbp());
        let primary_num = primary_contract.and_then(|c| c.squad_number());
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
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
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
                                self.t("Contract Renewal Preset", "Preset Gia hạn hợp đồng"),
                            ))
                            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                                match &renewed {
                                    Some(date) => format!(
                                        "{}: {date}",
                                        self.t("Proposed expiry", "Ngày hết hạn dự kiến")
                                    ),
                                    None => self
                                        .t(
                                            "Preview an extension from one active contract with a known expiry.",
                                            "Cần đúng một hợp đồng còn hiệu lực với CLB hiện tại và có ngày hết hạn rõ ràng.",
                                        )
                                        .to_owned(),
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                Button::new("player-renew-3y")
                                    .small()
                                    .disabled(three.is_none())
                                    .label(self.t("Preview +3y", "Thử +3 năm"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(date) = three {
                                            this.live.set_draft_text(p_uid, "contract:expiry".into(), date.to_string());
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new("player-renew-5y")
                                    .small()
                                    .disabled(five.is_none())
                                    .label(self.t("Preview +5y", "Thử +5 năm"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(date) = five {
                                            this.live.set_draft_text(p_uid, "contract:expiry".into(), date.to_string());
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
