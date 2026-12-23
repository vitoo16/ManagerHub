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
            .py(px(6.))
            .rounded_sm()
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.6))
            .hover(|s| s.bg(cx.theme().accent.opacity(0.65)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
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
            .gap_2()
            .px_2()
            .py(px(6.))
            .rounded_sm()
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.6))
            .hover(|s| s.bg(cx.theme().accent.opacity(0.65)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(if modified {
                        cx.theme().primary
                    } else {
                        cx.theme().muted_foreground
                    })
                    .font_weight(if modified {
                        FontWeight::MEDIUM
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

    pub(super) fn live_link_description(&self, player: &CandidatePlayer) -> String {
        player.club().map_or_else(
            || self.missing_live().into(),
            |link| {
                match link.relation() {
                    ClubRelation::PlayerTeam => self.t(
                        "Observed team → club link",
                        "Liên kết đội → CLB quan sát được",
                    ),
                    ClubRelation::FirstContractTeam => self.t(
                        "First contract's team → club (role not verified)",
                        "Đội từ hợp đồng đầu tiên → CLB (chưa xác minh vai trò)",
                    ),
                }
                .into()
            },
        )
    }

    pub(super) fn live_contract_slots(
        &self,
        contracts: Option<&ContractObservation>,
        cx: &App,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap_3()
            .child(div().text_sm().child(self.t(
                "A native contract slot is not proof of employment, loan status or expiry status. Wage units and roles remain unverified.",
                "Vị trí bản ghi hợp đồng không chứng minh quan hệ lao động, cho mượn hay tình trạng hết hạn. Chưa xác minh đơn vị lương và vai trò.")));
        match contracts {
            None => {
                panel = panel.child(self.t(
                    "No editor contract observation in this view.",
                    "Không có quan sát hợp đồng Editor trong chế độ này.",
                ));
            }
            Some(ContractObservation::Unavailable) => {
                panel = panel.child(self.t("Contract vector unreadable, invalid or changed. No contract conclusion.", "Vector hợp đồng không đọc được, không hợp lệ hoặc thay đổi. Không kết luận tình trạng hợp đồng."));
            }
            Some(ContractObservation::EmptyVector) => {
                panel = panel.child(self.t(
                    "Observed empty vector; not proof of employment status.",
                    "Quan sát thấy vector rỗng; không chứng minh tình trạng lao động.",
                ));
            }
            Some(ContractObservation::Observed(records)) => {
                panel = panel.child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                    format!(
                        "{}: {}",
                        self.t("Observed native slots", "Số vị trí quan sát được"),
                        records.len()
                    ),
                ));
                for (i, contract) in records.iter().enumerate() {
                    panel = panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                                "{} {}",
                                self.t("Contract slot", "Bản ghi hợp đồng"),
                                i + 1
                            )))
                            .child(property(
                                self.t("Team → club link", "Liên kết đội → CLB").into(),
                                contract
                                    .club()
                                    .map(|club| format!("{} · UID {}", club.name(), club.uid()))
                                    .unwrap_or_else(|| self.missing_live().into()),
                                cx,
                            ))
                            .child(property(
                                self.t(
                                    "Weekly wage field (native GBP, provisional)",
                                    "Trường lương tuần (GBP gốc, tạm thời)",
                                )
                                .into(),
                                self.live_contract_wage_text(contract.weekly_wage_gbp()),
                                cx,
                            ))
                            .child(property(
                                self.t("Start date (candidate)", "Ngày bắt đầu (tạm thời)")
                                    .into(),
                                contract_date_text(contract.start_date(), self.missing_live()),
                                cx,
                            ))
                            .child(property(
                                self.t("Expiry date (candidate)", "Ngày hết hạn (tạm thời)")
                                    .into(),
                                contract_date_text(contract.expiry_date(), self.missing_live()),
                                cx,
                            )),
                    );
                }
            }
        }
        panel
    }

    pub(super) fn live_contract_wage_text(&self, wage: Option<i32>) -> String {
        match wage {
            Some(wage) if wage > 0 => format!("£{wage} / wk"),
            Some(0) => self
                .t(
                    "0 recorded · wage applicability unverified",
                    "Ghi nhận 0 · chưa rõ trường lương có áp dụng",
                )
                .into(),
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
        let mut panel =
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Observed Current-Season Statistics (Public)",
                    "Thống kê mùa giải hiện tại quan sát được (Công khai)",
                )));
        let Some(stats) = player.season_stats() else {
            return panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Current-season stats container unavailable in this snapshot.",
                        "Không đọc được bảng thống kê mùa giải hiện tại trong bản chụp này.",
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
        div()
            .flex()
            .flex_col()
            .gap_3()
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
                self.t("Observed club link", "Liên kết CLB quan sát được")
                    .into(),
                self.live_club_text(player),
                cx,
            ))
            .child(
                self.live_contract_slots(player.editor_values().map(|value| value.contracts()), cx),
            )
            .children(
                [
                    self.t("Employer / parent club", "Đơn vị ký / CLB chủ quản"),
                    self.t("Contract / loan type", "Loại hợp đồng / cho mượn"),
                    self.t("Role / status", "Vai trò / trạng thái"),
                    self.t("Verified pay terms", "Điều khoản trả lương đã xác minh"),
                    self.t(
                        "Bonuses / clauses / options",
                        "Thưởng / điều khoản / tùy chọn",
                    ),
                ]
                .into_iter()
                .map(|label| property(label.into(), self.missing_live().into(), cx)),
            )
    }
}
