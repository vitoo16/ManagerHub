//! Unified Live Club Browser & Multi-Tab Club Workspace (`CLUB = PLAYERS + STAFF + STADIUM`).
//!
//! Every club in FM2013 — whether the user's managed club or any AI-controlled club —
//! shares the exact same rich Squad Table (`live_unified_squad_table`), Club Staff tab,
//! embedded Home Stadium editor, Finance, Facilities, Best XI & Set Pieces, and Season Stats.

mod staff_tab;

pub(in crate::ui::live) use staff_tab::staff_best_specialty;

use super::super::*;
use staff_tab::count_club_staff;

impl AppView {
    fn live_club_tab_label(&self, tab: ClubTab) -> &'static str {
        match tab {
            ClubTab::LinkedPlayers => self.t("Squad", "Đội hình"),
            ClubTab::Staff => self.t("Staff", "Nhân sự"),
            ClubTab::Stadium => self.t("Stadium", "Sân vận động"),
            ClubTab::Overview => self.t("Information", "Thông tin"),
            ClubTab::Squad => self.t("Set Pieces & Youth", "Cố định & Tuyển trẻ"),
            ClubTab::Finance => self.t("Finance", "Tài chính"),
            ClubTab::Facilities => self.t("Facilities", "Cơ sở vật chất"),
            ClubTab::Season => self.t("Season Stats", "Thống kê mùa"),
            ClubTab::Contracts => self.t("Contracts", "Hợp đồng"),
        }
    }

    fn live_club_stadium_tab(
        &self,
        roster: &managerhub_fm_live::RosterObservation,
        club: &ObservedClub,
        cx: &mut Context<Self>,
    ) -> Div {
        let stadium = club
            .details()
            .and_then(|d| d.stadium_uid)
            .and_then(|s_uid| roster.stadium(s_uid));
        let Some(st) = stadium else {
            return div()
                .p_4()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(self.t(
                    "No home stadium linked to this club in the current save.",
                    "CLB này chưa có dữ liệu sân nhà trong bản save hiện tại.",
                ));
        };
        let st_uid = st.uid();
        let cap_text = st
            .details()
            .map(|d| format!(" · {} {}", d.capacity, self.t("capacity", "sức chứa")))
            .unwrap_or_default();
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
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .child(st.name().to_owned()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{} · UID #{st_uid}{cap_text}",
                                        self.t("Home Stadium", "Sân nhà")
                                    )),
                            ),
                    )
                    .child(
                        Button::new(("club-stadium-open-full", st_uid as usize))
                            .xsmall()
                            .outline()
                            .label(self.t("Open in Stadiums ↗", "Mở trong Sân VĐ ↗"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.open_stadium(st_uid);
                                cx.notify();
                            })),
                    ),
            )
            .child(self.live_stadium_editor(roster, st, cx))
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
        let is_editor = roster.mode() == ObservationMode::EditorPreview;
        let staff_count = count_club_staff(roster, uid);
        let details = club.details();
        let stadium_info = details
            .and_then(|d| d.stadium_uid)
            .and_then(|s_uid| roster.stadium(s_uid));
        let is_my_club = roster
            .human_managers()
            .iter()
            .any(|h| h.club().is_some_and(|c| c.club().uid() == uid))
            || self.live.personal_club_override == Some(uid);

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
                            "No finance or facility data available for this club (inactive league).",
                            "Không có dữ liệu tài chính/CSVC cho CLB này (giải đấu chưa mở).",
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
            ClubTab::LinkedPlayers => self
                .live_unified_squad_table(observation, club, false, cx)
                .into_any_element(),
            ClubTab::Staff => self
                .live_club_staff_tab(observation, club, cx)
                .into_any_element(),
            ClubTab::Stadium => self
                .live_club_stadium_tab(roster, club, cx)
                .into_any_element(),
            ClubTab::Overview => {
                let managed_by = roster
                    .human_managers()
                    .iter()
                    .find(|h| h.club().is_some_and(|c| c.club().uid() == uid))
                    .map(|h| h.name().to_owned());
                let sample_players = roster.club_players(uid, 0, 12);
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
                        self.t("Squad / Staff", "Quân số / Nhân sự").into(),
                        format!(
                            "{} {} · {staff_count} {}",
                            club.observed_links(),
                            self.t("players", "cầu thủ"),
                            self.t("staff", "nhân sự")
                        ),
                        cx,
                    ));
                if let Some(st) = stadium_info {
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
                                Button::new("club-ov-stadium-tab")
                                    .xsmall()
                                    .ghost()
                                    .label(format!("{}{cap} →", st.name()))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.club_tab = ClubTab::Stadium;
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
                            Button::new("club-ov-players")
                                .xsmall()
                                .primary()
                                .label(self.t("Squad →", "Đội hình →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.club_tab = ClubTab::LinkedPlayers;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("club-ov-staff")
                                .xsmall()
                                .outline()
                                .label(self.t("Staff →", "Nhân sự →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.club_tab = ClubTab::Staff;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("club-ov-stadium")
                                .xsmall()
                                .outline()
                                .label(self.t("Stadium →", "Sân vận động →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.club_tab = ClubTab::Stadium;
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
                                    .label(self.t("Full Squad →", "Đội hình đầy đủ →"))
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
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .gap_3()
                            .child(left)
                            .child(right),
                    )
                    .child(self.live_club_affiliations_card(observation, club, cx))
                    .into_any_element()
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

        let club_name_owned = club.club().name().to_owned();
        let guard_active =
            self.live.freeze.guard.enabled && self.live.freeze.guard.club_uid == Some(uid);
        let stadium_meta = stadium_info
            .map(|st| format!(" · {}", st.name()))
            .unwrap_or_default();

        let header = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                profiles::identity_surface(cx)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xl()
                                            .font_weight(FontWeight::BOLD)
                                            .cursor_context_menu()
                                            .on_mouse_down(
                                                gpui::MouseButton::Right,
                                                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                                    cx.stop_propagation();
                                                    this.open_entity_context_menu(
                                                        super::super::context_menu::ContextMenuTarget::Club(uid),
                                                        ev,
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child(club_name_owned.clone()),
                                    )
                                    .child(self.copy_name_button(
                                        ("club-hdr-copy-nm", uid as usize),
                                        club_name_owned.clone(),
                                        cx,
                                    ))
                                    .when(is_my_club, |r| {
                                        r.child(
                                            div()
                                                .px_2()
                                                .py(px(1.))
                                                .rounded_sm()
                                                .bg(cx.theme().primary.opacity(if self.dark {
                                                    0.18
                                                } else {
                                                    0.12
                                                }))
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(cx.theme().primary)
                                                .child(self.t("My Club", "CLB của tôi")),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "UID #{uid} · {} {} · {staff_count} {}{stadium_meta}",
                                        club.observed_links(),
                                        self.t("players", "cầu thủ"),
                                        self.t("staff", "nhân sự"),
                                    )),
                            ),
                    )
                    .when(is_editor, |hdr| {
                        let guard_name = club_name_owned.clone();
                        hdr.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new("club-hdr-heal-squad")
                                        .small()
                                        .primary()
                                        .icon(IconName::Heart)
                                        .disabled(self.busy)
                                        .label(self.t("Heal Whole Squad", "Hồi 100% cả đội"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.heal_and_inspire_whole_squad(uid, cx);
                                        })),
                                )
                                .child({
                                    let btn = Button::new("club-hdr-matchday-guard")
                                        .small()
                                        .disabled(self.busy)
                                        .label(if guard_active {
                                            self.t("Guard: ON ●", "Tự giữ 100%: BẬT ●")
                                        } else {
                                            self.t("Matchday Guard", "Tự giữ 100%")
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let enabled = this
                                                .live
                                                .freeze
                                                .toggle_guard(uid, guard_name.clone());
                                            cx.notify();
                                            if enabled {
                                                this.enforce_live_freezes(cx);
                                            }
                                        }));
                                    if guard_active {
                                        btn.primary()
                                    } else {
                                        btn.outline()
                                    }
                                }),
                        )
                    }),
            )
            .child(
                div().flex().flex_wrap().gap_1().children(
                    [
                        ClubTab::LinkedPlayers,
                        ClubTab::Staff,
                        ClubTab::Stadium,
                        ClubTab::Overview,
                        ClubTab::Squad,
                        ClubTab::Finance,
                        ClubTab::Facilities,
                        ClubTab::Season,
                        ClubTab::Contracts,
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
                            .on_mouse_down(
                                gpui::MouseButton::Right,
                                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.open_entity_context_menu(
                                        super::super::context_menu::ContextMenuTarget::Club(uid),
                                        ev,
                                        cx,
                                    );
                                }),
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
                            "Select a club to view its unified Squad, Staff, Stadium, and Finance workspace.",
                            "Chọn một câu lạc bộ để mở đầy đủ Đội hình, Nhân sự, Sân vận động và Tài chính.",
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
