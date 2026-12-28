//! Live Club list and multi-tab Club detail browser.
use super::super::*;

impl AppView {
    fn live_club_tab_label(&self, tab: ClubTab) -> &'static str {
        match tab {
            ClubTab::Overview => self.t("Information", "Thông tin"),
            ClubTab::LinkedPlayers => self.t("Players", "Cầu thủ"),
            ClubTab::Squad => self.t("Best XI & Set Pieces", "Đội hình & Cố định"),
            ClubTab::Season => self.t("Season Stats", "Thống kê mùa"),
            ClubTab::Contracts => self.t("Contracts", "Hợp đồng"),
            ClubTab::Finance => self.t("Finance", "Tài chính"),
            ClubTab::Facilities => self.t("Facilities", "Cơ sở vật chất"),
        }
    }

    fn live_club_detail(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let uid = club.club().uid();
        let roster = observation.roster();
        let unavailable = |labels: &[&'static str], cx: &App| {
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
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Not present in FM2013 memory for this club (non-playable league or club without an active finance block).",
                            "Không có dữ liệu tài chính/CSVC trong bộ nhớ FM2013 cho CLB này (giải không mở hoặc CLB không có khối tài chính).",
                        )),
                )
                .children(
                    labels
                        .iter()
                        .map(|label| property((*label).into(), self.missing_live().into(), cx)),
                )
                .into_any_element()
        };
        let content = match self.live.club_tab {
            _ if self.live.queries.projection_pending() => div().into_any_element(),
            ClubTab::Overview => {
                let managed_by = roster
                    .human_managers()
                    .iter()
                    .find(|h| h.club().is_some_and(|c| c.club().uid() == uid))
                    .map(|h| h.name().to_owned());
                let sample_players = roster.club_players(uid, 0, 12);
                let details = club.details();
                let fmt_gbp = |amount: i32| -> String {
                    let s = amount.unsigned_abs().to_string();
                    let mut out = String::new();
                    for (idx, ch) in s.chars().rev().enumerate() {
                        if idx > 0 && idx % 3 == 0 {
                            out.push(',');
                        }
                        out.push(ch);
                    }
                    let formatted: String = out.chars().rev().collect();
                    if amount < 0 {
                        format!("-£{formatted}")
                    } else {
                        format!("£{formatted}")
                    }
                };
                let nation_name = details
                    .and_then(|d| d.nation_uid)
                    .and_then(|n_uid| roster.nation(n_uid))
                    .map(|n| n.name().to_owned());
                let stadium_info = details
                    .and_then(|d| d.stadium_uid)
                    .and_then(|s_uid| roster.stadium(s_uid));
                let mut left = div()
                    .flex_1()
                    .min_w(px(260.))
                    .p_3()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Club Information", "Thông tin Câu lạc bộ")),
                    )
                    .child(property(
                        self.t("Club Name", "Tên CLB").into(),
                        club.club().name().to_owned(),
                        cx,
                    ))
                    .when_some(details.and_then(|d| d.short_name.clone()), |card, short| {
                        card.child(property(
                            self.t("Short Name", "Tên viết tắt").into(),
                            short,
                            cx,
                        ))
                    })
                    .child(property("UID".into(), uid.to_string(), cx))
                    .when_some(nation_name, |card, nat| {
                        card.child(property(self.t("Nation", "Quốc gia").into(), nat, cx))
                    })
                    .when_some(details.and_then(|d| d.year_founded), |card, year| {
                        card.child(property(
                            self.t("Year Founded", "Năm thành lập").into(),
                            year.to_string(),
                            cx,
                        ))
                    })
                    .when_some(details.and_then(|d| d.reputation), |card, rep| {
                        card.child(property(
                            self.t("Reputation", "Danh tiếng").into(),
                            format!("{rep} / 10,000"),
                            cx,
                        ))
                    })
                    .child(property(
                        self.t("Active Manager", "HLV trưởng (Người chơi)").into(),
                        managed_by.unwrap_or_else(|| self.missing_live().into()),
                        cx,
                    ))
                    .child(property(
                        self.t("Squad Size", "Quân số đội bóng").into(),
                        club.observed_links().to_string(),
                        cx,
                    ));
                if let Some(st) = stadium_info {
                    let st_uid = st.uid();
                    let cap = st
                        .details()
                        .map(|d| format!(" ({})", d.capacity))
                        .unwrap_or_default();
                    left = left.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Home Stadium", "Sân nhà")),
                            )
                            .child(
                                Button::new(("club-ov-stadium", st_uid as usize))
                                    .xsmall()
                                    .ghost()
                                    .label(format!("{}{cap} ↗", st.name()))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.open_stadium(st_uid);
                                        cx.notify();
                                    })),
                            ),
                    );
                }
                if let Some(fin) = details.and_then(|d| d.finance) {
                    left = left
                        .child(property(
                            self.t("Cash Balance", "Số dư quỹ").into(),
                            fmt_gbp(fin.balance_gbp),
                            cx,
                        ))
                        .child(property(
                            self.t("Transfer Budget", "Ngân sách chuyển nhượng").into(),
                            fmt_gbp(fin.remaining_transfer_budget_gbp),
                            cx,
                        ))
                        .child(property(
                            self.t("Weekly Wage Budget", "Ngân sách lương tuần").into(),
                            format!(
                                "{} ({} {})",
                                fmt_gbp(fin.weekly_wage_budget_gbp),
                                self.t("used", "đang dùng"),
                                fmt_gbp(fin.weekly_wage_used_gbp)
                            ),
                            cx,
                        ));
                }
                if let Some(fac) = details.and_then(|d| d.facilities) {
                    left = left.child(property(
                        self.t("Training / Youth", "Tập luyện / Đào tạo trẻ").into(),
                        format!(
                            "{}/20 · {}/20 ({} {}/20)",
                            fac.training_facilities,
                            fac.youth_facilities,
                            self.t("Recruit", "Tuyển trẻ"),
                            fac.youth_recruitment
                        ),
                        cx,
                    ));
                }
                left = left.child(
                    div()
                        .pt_2()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("club-ov-squad")
                                .xsmall()
                                .primary()
                                .label(self.t("Best XI & Squad →", "Đội hình & Best XI →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.club_tab = ClubTab::Squad;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("club-ov-finance")
                                .xsmall()
                                .outline()
                                .label(self.t("Finance →", "Tài chính →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.club_tab = ClubTab::Finance;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("club-ov-contracts")
                                .xsmall()
                                .outline()
                                .label(self.t("Contracts →", "Hợp đồng →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.club_tab = ClubTab::Contracts;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("club-ov-season")
                                .xsmall()
                                .outline()
                                .label(self.t("Season Stats →", "Thống kê mùa →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.club_tab = ClubTab::Season;
                                    this.ensure_live_layouts(cx);
                                    cx.notify();
                                })),
                        ),
                );
                let mut right = div()
                    .flex_1()
                    .min_w(px(280.))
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
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                self.t("Squad Quick Access", "Cầu thủ CLB (Truy cập nhanh)"),
                            ))
                            .child(
                                Button::new("club-ov-all-players")
                                    .xsmall()
                                    .ghost()
                                    .label(self.t("View All →", "Xem tất cả →"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.club_tab = ClubTab::LinkedPlayers;
                                        cx.notify();
                                    })),
                            ),
                    );
                if let Some(page) = sample_players {
                    for p in page.rows {
                        let p_uid = p.uid();
                        right = right.child(
                            div()
                                .id(("club-ov-player", p_uid as usize))
                                .px_2()
                                .py(px(3.))
                                .rounded_sm()
                                .border_b_1()
                                .border_color(cx.theme().border.opacity(0.6))
                                .hover(|s| s.bg(cx.theme().accent))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_player(p_uid);
                                    cx.notify();
                                }))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .text_xs()
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(p.name().to_owned()),
                                )
                                .child(
                                    div()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("#{p_uid}")),
                                ),
                        );
                    }
                }
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .child(left)
                    .child(right)
                    .into_any_element()
            }
            ClubTab::LinkedPlayers => {
                let mut panel = div().flex().flex_col().gap_2().child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Players currently linked to this club in the running FM2013 career.",
                            "Danh sách cầu thủ đang thuộc câu lạc bộ trong save FM2013 hiện hành.",
                        )),
                );
                if let Some(page) =
                    roster.club_players(uid, self.live.club_players_offset, LIVE_PAGE_SIZE)
                {
                    let total = page.total;
                    let offset = page.offset;
                    panel = panel
                        .child(div().text_sm().child(format!(
                            "{}–{} / {total}",
                            if total == 0 { 0 } else { offset + 1 },
                            (offset + LIVE_PAGE_SIZE).min(total)
                        )))
                        .children(page.rows.into_iter().map(|player| {
                            let player_uid = player.uid();
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .gap_2()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .child(
                                    Button::new(("club-linked-player", player_uid as usize))
                                        .small()
                                        .ghost()
                                        .label(format!("{} · {}", player.name(), player_uid))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.open_player(player_uid);
                                            cx.notify();
                                        })),
                                )
                                .when(roster.staff(player_uid).is_some(), |row| {
                                    row.child(
                                        Button::new((
                                            "club-linked-dual-staff",
                                            player_uid as usize,
                                        ))
                                        .small()
                                        .ghost()
                                        .label(self.t("Staff facet", "Hồ sơ nhân sự"))
                                        .disabled(self.busy)
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.live.open_staff(player_uid);
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                })
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(player.club().map_or(self.missing_live(), |link| {
                                            match link.relation() {
                                                ClubRelation::PlayerTeam => {
                                                    self.t("Squad", "Đội hình")
                                                }
                                                ClubRelation::FirstContractTeam => {
                                                    self.t("Contracted", "Hợp đồng")
                                                }
                                            }
                                        })),
                                )
                        }))
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    Button::new("club-members-prev")
                                        .small()
                                        .label(self.t("Previous", "Trước"))
                                        .disabled(offset == 0)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.club_players_offset =
                                                offset.saturating_sub(LIVE_PAGE_SIZE);
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("club-members-next")
                                        .small()
                                        .label(self.t("Next", "Sau"))
                                        .disabled(offset + LIVE_PAGE_SIZE >= total)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.club_players_offset = offset + LIVE_PAGE_SIZE;
                                            cx.notify();
                                        })),
                                ),
                        );
                }
                panel.into_any_element()
            }
            ClubTab::Squad => self
                .live_club_squad_tab(observation, club, cx)
                .into_any_element(),
            ClubTab::Season => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.live_club_season_summary(roster, club, cx))
                .child(self.live_season_stats(StatKind::Club, cx))
                .into_any_element(),
            ClubTab::Contracts => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.live_club_contracts_and_finance(observation, club, false, cx))
                .child(unavailable(
                    &[
                        self.t("Transfers / loans", "Chuyển nhượng / cho mượn"),
                        self.t("Clauses / bonuses", "Điều khoản / thưởng"),
                    ],
                    cx,
                ))
                .into_any_element(),
            ClubTab::Finance => self
                .live_club_finance_editor(observation, club, cx)
                .into_any_element(),
            ClubTab::Facilities => self
                .live_club_facilities_editor(roster, club, cx)
                .into_any_element(),
        };
        let header = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                profiles::identity_surface(cx)
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .child(club.club().name().to_owned()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "UID #{uid} · {} {}",
                                club.observed_links(),
                                self.t("players", "cầu thủ")
                            )),
                    ),
            )
            .child(
                div().flex().flex_wrap().gap_1().children(
                    [
                        ClubTab::Overview,
                        ClubTab::LinkedPlayers,
                        ClubTab::Squad,
                        ClubTab::Season,
                        ClubTab::Contracts,
                        ClubTab::Finance,
                        ClubTab::Facilities,
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, tab)| {
                        let button = Button::new(("live-club-tab", i))
                            .small()
                            .label(self.live_club_tab_label(tab))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.stats.cancel();
                                this.live.club_tab = tab;
                                if tab == ClubTab::Season {
                                    this.ensure_live_layouts(cx);
                                }
                                cx.notify();
                            }));
                        profiles::section_button(button, self.live.club_tab == tab, cx)
                    }),
                ),
            );
        profiles::profile_frame(
            "live-club-profile",
            uid,
            self.live.club_tab as usize,
            compact,
            header,
            content,
        )
    }

    pub(super) fn live_clubs(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let index = observation.roster().clubs();
        let search = self.live.club_search.read(cx).value().to_string();
        let mut list = div()
            .min_h_0()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Clubs", "Câu lạc bộ")),
            )
            .child(Input::new(&self.live.club_search).disabled(self.busy));
        if let Some(page) = index.browse(&search, self.live.club_offset, LIVE_PAGE_SIZE) {
            let total = page.total;
            let offset = page.offset;
            list = list
                .child(div().text_sm().child(format!(
                    "{}–{} / {total}",
                    if total == 0 { 0 } else { offset + 1 },
                    (offset + LIVE_PAGE_SIZE).min(total)
                )))
                .child(
                    div()
                        .id("live-club-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|club| {
                            let uid = club.club().uid();
                            Self::entity_list_row(
                                ("live-club", uid as usize),
                                club.club().name().to_owned(),
                                format!("{uid} · {}", club.observed_links()),
                                self.live.club_selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.open_club(uid);
                                    cx.notify();
                                },
                            ))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("live-club-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.club_offset = offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-club-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.club_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .club_selected
            .and_then(|uid| index.club(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select a club to view its squad and details.",
                            "Chọn một câu lạc bộ để xem đội hình và chi tiết.",
                        ))
                        .into_any_element()
                },
                |club| {
                    self.live_club_detail(observation, club, compact, cx)
                        .into_any_element()
                },
            );
        self.live_split(list, detail, compact, cx)
    }
}
