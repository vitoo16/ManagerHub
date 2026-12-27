//! Live object list views (Players, Clubs, Stadiums), split frame, and top-level Live panel.
use super::*;

impl AppView {
    pub(super) fn entity_list_row(
        id: (&'static str, usize),
        primary: String,
        meta: String,
        selected: bool,
        cx: &App,
    ) -> Stateful<Div> {
        let (bg, fg, meta_fg) = if selected {
            (
                cx.theme().primary,
                cx.theme().primary_foreground,
                cx.theme().primary_foreground.opacity(0.85),
            )
        } else {
            (
                Hsla::transparent_black(),
                cx.theme().foreground,
                cx.theme().muted_foreground,
            )
        };
        let hover_bg = if selected {
            cx.theme().primary_hover
        } else {
            cx.theme().accent
        };
        div()
            .id(id)
            .w_full()
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .bg(bg)
            .hover(move |style| style.bg(hover_bg))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(fg)
                    .child(primary),
            )
            .child(div().flex_none().text_xs().text_color(meta_fg).child(meta))
    }

    fn live_roster(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mode_bar = div().flex().items_center().justify_between().gap_2().child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child({
                    let active = self.live.player_view_mode == scout_table::PlayerViewMode::Profile;
                    let btn = Button::new("players-mode-profile")
                        .xsmall()
                        .icon(IconName::User)
                        .label(self.t("Player Profile", "Hồ sơ cầu thủ"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.player_view_mode = scout_table::PlayerViewMode::Profile;
                            cx.notify();
                        }));
                    if active { btn.primary() } else { btn.ghost() }
                })
                .child({
                    let active =
                        self.live.player_view_mode == scout_table::PlayerViewMode::ScoutTable;
                    let btn = Button::new("players-mode-scout")
                        .xsmall()
                        .icon(IconName::Star)
                        .label(self.t("Scout & Wonderkid Table", "Bảng Scout & Tìm Thần đồng"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.player_view_mode = scout_table::PlayerViewMode::ScoutTable;
                            this.ensure_scout_index(cx);
                            cx.notify();
                        }));
                    if active { btn.primary() } else { btn.ghost() }
                }),
        );

        if self.live.player_view_mode == scout_table::PlayerViewMode::ScoutTable {
            return div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(mode_bar)
                .child(self.live_scout_table_view(observation, cx));
        }

        let mode_bar = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child({
                        let active =
                            self.live.player_view_mode == scout_table::PlayerViewMode::Profile;
                        let btn = Button::new("players-mode-profile")
                            .xsmall()
                            .icon(IconName::User)
                            .label(self.t("Player Profile", "Hồ sơ cầu thủ"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.player_view_mode = scout_table::PlayerViewMode::Profile;
                                cx.notify();
                            }));
                        if active { btn.primary() } else { btn.ghost() }
                    })
                    .child({
                        let active =
                            self.live.player_view_mode == scout_table::PlayerViewMode::ScoutTable;
                        let btn = Button::new("players-mode-scout")
                            .xsmall()
                            .icon(IconName::Star)
                            .label(self.t(
                                "Scout & Wonderkid Table",
                                "Bảng Scout & Tìm Thần đồng",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.player_view_mode =
                                    scout_table::PlayerViewMode::ScoutTable;
                                this.ensure_scout_index(cx);
                                cx.notify();
                            }));
                        if active { btn.primary() } else { btn.ghost() }
                    }),
            );

        if self.live.player_view_mode == scout_table::PlayerViewMode::ScoutTable {
            return div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(mode_bar)
                .child(self.live_scout_table_view(observation, cx));
        }

        let roster = observation.roster();
        let page = self
            .live
            .queries
            .player_page(roster, self.live.offset, LIVE_PAGE_SIZE);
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
            .child(self.player_search_bar(cx));
        if let Some(page) = page {
            let total = page.total;
            let offset = page.offset;
            if total == 0 {
                list = list.child(self.no_player_matches());
            } else {
                let end = (offset + page.rows.len()).min(total);
                list = list
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("{}–{end} / {total}", offset + 1)),
                            )
                            .when(total > LIVE_PAGE_SIZE, |bar| {
                                bar.child(
                                    div()
                                        .flex()
                                        .gap_1()
                                        .child(
                                            Button::new("live-prev")
                                                .xsmall()
                                                .label(self.t("Previous", "Trước"))
                                                .disabled(offset == 0 || self.busy)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.live.offset =
                                                        offset.saturating_sub(LIVE_PAGE_SIZE);
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("live-next")
                                                .xsmall()
                                                .label(self.t("Next", "Sau"))
                                                .disabled(end >= total || self.busy)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.live.offset = end;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                            })
                            .when(
                                total == 1
                                    && (self.live.queries.dual_only
                                        || !self.live.search.read(cx).value().trim().is_empty()),
                                |bar| {
                                    bar.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().primary)
                                            .child(self.t("Enter to open", "Enter để mở")),
                                    )
                                },
                            ),
                    )
                    .child(
                        div()
                            .id(("live-player-rows", offset))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .pb_2()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(
                                page.rows
                                    .into_iter()
                                    .map(|player| self.player_result(player, cx)),
                            ),
                    );
            }
        } else {
            list = list.child(self.player_search_status(cx));
        }
        let detail = self
            .live
            .selected
            .and_then(|uid| roster.player(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select a player from the list to inspect.",
                            "Chọn một cầu thủ từ danh sách để xem hồ sơ.",
                        ))
                        .into_any_element()
                },
                |player| {
                    self.live_player_detail(observation, player, compact, cx)
                        .into_any_element()
                },
            );
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(mode_bar)
            .child(self.live_split(list, detail, compact, cx))
    }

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

    fn live_clubs(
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

    fn live_stadiums(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let search = self.live.stadium_search.read(cx).value().to_string();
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
                    .child(self.t("Stadiums", "Sân vận động")),
            )
            .child(Input::new(&self.live.stadium_search).disabled(self.busy));
        if let Some(page) =
            roster.browse_stadiums(&search, self.live.stadium_offset, LIVE_PAGE_SIZE)
        {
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
                        .id("live-stadium-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|stadium| {
                            let uid = stadium.uid();
                            let cap_sub = stadium
                                .details()
                                .filter(|d| d.capacity > 0)
                                .map(|d| {
                                    format!("{} {} · #{uid}", d.capacity, self.t("cap", "chỗ"))
                                })
                                .unwrap_or_else(|| format!("#{uid}"));
                            Self::entity_list_row(
                                ("live-stadium", uid as usize),
                                stadium.name().to_owned(),
                                cap_sub,
                                self.live.stadium_selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.open_stadium(uid);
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
                            Button::new("live-stadium-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.stadium_offset =
                                        offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-stadium-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.stadium_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .stadium_selected
            .and_then(|uid| roster.stadium(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select a stadium to view details.",
                            "Chọn một sân vận động để xem thông tin.",
                        ))
                        .into_any_element()
                },
                |stadium| {
                    div()
                        .id(("stadium-profile", stadium.uid() as usize))
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(
                                    profiles::identity_surface(cx)
                                        .child(
                                            div()
                                                .text_xl()
                                                .font_weight(FontWeight::BOLD)
                                                .child(stadium.name().to_owned()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(format!("UID #{}", stadium.uid())),
                                        ),
                                )
                                .child(self.live_stadium_editor(roster, stadium, cx)),
                        )
                        .into_any_element()
                },
            );
        self.live_split(list, detail, compact, cx)
    }

    pub(super) fn live_split(
        &self,
        list: Div,
        detail: AnyElement,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let container = div().flex_1().min_h_0().min_w_0().flex().gap_3();
        if !compact {
            if self.live.list_collapsed {
                return container.child(detail);
            }
            return container.child(list.w(px(295.)).flex_none()).child(detail);
        }
        if self.live.compact_detail {
            container
                .flex_col()
                .child(
                    Button::new("live-compact-back")
                        .small()
                        .ghost()
                        .label(self.t("Back to list", "Về danh sách"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.compact_detail = false;
                            cx.notify();
                        })),
                )
                .child(detail)
        } else {
            container.child(list.flex_1().min_w_0())
        }
    }

    pub(in crate::ui) fn live_panel(
        &self,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let observed = match &self.live_admission {
            Some(Admission::Observed(observation)) => Some(observation.as_ref()),
            _ => None,
        };
        let expired = observed.is_some_and(|observation| observation.ticket().expired());
        let refresh_ticket = observed.map(Observation::ticket).or_else(|| {
            self.live
                .stale
                .as_ref()
                .and_then(|(ticket, check)| Self::live_refresh_allowed(*check).then_some(ticket))
        });
        let status: String = if self.live_request {
            self.t(
                "Checking running FM2013…",
                "Đang kiểm tra FM2013 đang chạy…",
            )
            .into()
        } else if expired {
            self.live_stale_status(ObservationCheck::Expired)
        } else if let Some((_, check)) = &self.live.stale {
            self.live_stale_status(*check)
        } else {
            match &self.live_admission {
                None => self.t("Start FM2013 and load a career in the game first.", "Khởi động FM2013 và tải career trong game trước."),
                Some(Admission::NoProcess) => self.t("No running fm.exe found.", "Không tìm thấy fm.exe đang chạy."),
                Some(Admission::Choose(_)) => self.t("Multiple FM processes found. Choose an instance.", "Tìm thấy nhiều tiến trình FM. Hãy chọn phiên cần kiểm tra."),
                Some(Admission::Observed(_)) if self.live.check_matched => self.t(
                    "Process, date and save marker matched. Read-only snapshot.",
                    "Tiến trình, ngày và dấu hiệu nhận diện save đều khớp. Dữ liệu chỉ đọc tại thời điểm quan sát."),
                Some(Admission::Observed(_)) => self.t("Point-in-time observation. Loaded career is not verified; writing disabled.",
                    "Quan sát tại một thời điểm. Chưa xác minh career đang tải; khóa quyền ghi."),
                Some(Admission::Rejected(error)) => self.live_error(*error),
            }.into()
        };
        let candidates = match &self.live_admission {
            Some(Admission::Choose(candidates)) => candidates.as_slice(),
            _ => &[],
        };
        let compact_observation = observed.is_some() && !expired;
        if !compact_observation {
            return div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .child(self.live_disconnected_hero(status, candidates, refresh_ticket, cx));
        }

        let observation = observed.expect("observed checked above");
        let roster = observation.roster();
        let workspace_body = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .when(compact, |panel| panel.gap_2().p_2())
            .when_some(self.live_projection_status(), |panel, status| {
                panel.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(status),
                )
            })
            .when_some(self.live.queries.failed_coverage(), |panel, coverage| {
                panel.child(self.live_analysis_coverage(
                    observation.roster().players().len(),
                    coverage,
                    None,
                    cx,
                ))
            })
            .when(self.live.queries.projection_loading(), |panel| {
                panel.child(
                    Button::new("live-projection-cancel")
                        .xsmall()
                        .outline()
                        .label(self.t("Cancel read", "Hủy đọc"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.queries.cancel_projection();
                            cx.notify();
                        })),
                )
            })
            .when(self.live.queries.can_retry_projection(), |panel| {
                panel.child(
                    Button::new("live-projection-retry")
                        .xsmall()
                        .outline()
                        .label(self.t("Retry fields", "Thử đọc lại"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.queries.retry_projection();
                            this.sync_live_queries(cx);
                            cx.notify();
                        })),
                )
            })
            .when(!self.live.open_tabs.is_empty(), |root| {
                root.on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                    let ks = &event.keystroke;
                    if !this.busy
                        && ks.modifiers.control
                        && (ks.key == "pageup" || ks.key == "pagedown")
                    {
                        this.live.cycle_profile(ks.key == "pagedown");
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .child(self.profile_strip(roster, compact, cx))
            })
            .child(match self.live.object {
                LiveObject::Personal => self
                    .live_personal_tab(observation, compact, cx)
                    .into_any_element(),
                LiveObject::Player => self
                    .live_roster(observation, compact, cx)
                    .into_any_element(),
                LiveObject::Staff => self.live_staff(observation, compact, cx).into_any_element(),
                LiveObject::Club => self.live_clubs(observation, compact, cx).into_any_element(),
                LiveObject::Team => self.live_teams(observation, compact, cx).into_any_element(),
                LiveObject::Stadium => self
                    .live_stadiums(observation, compact, cx)
                    .into_any_element(),
                LiveObject::Nation => self
                    .live_nations(observation, compact, cx)
                    .into_any_element(),
                LiveObject::Competition => self
                    .live_competitions(observation, compact, cx)
                    .into_any_element(),
                LiveObject::Recruitment => {
                    self.live_recruitment(observation, cx).into_any_element()
                }
                LiveObject::Dashboard => self
                    .live_dashboard(observation, compact, cx)
                    .into_any_element(),
            });

        let main_column = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .child(workspace_body)
            .when_some(self.live_apply_dock(cx), |col, dock| col.child(dock));

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .child(self.live_nav_rail(observation, compact, cx))
            .child(main_column)
    }
}
