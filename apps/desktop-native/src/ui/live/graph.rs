//! Observed Nation, Competition, and Team explorers (single-pass read-only graph).
use super::*;

impl AppView {
    pub(super) fn live_nations(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let search = self.live.nation_search.read(cx).value().to_string();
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
                    .child(self.t("Nations", "Quốc gia")),
            )
            .child(Input::new(&self.live.nation_search).disabled(self.busy));
        if let Some(page) = roster.browse_nations(&search, self.live.nation_offset, LIVE_PAGE_SIZE)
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
                        .id("live-nation-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|nation| {
                            let uid = nation.uid();
                            Self::entity_list_row(
                                ("live-nation", uid as usize),
                                nation.name().to_owned(),
                                uid.to_string(),
                                self.live.nation_selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.nation_selected = Some(uid);
                                    this.live.compact_detail = true;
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
                            Button::new("live-nation-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.nation_offset = offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-nation-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.nation_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .nation_selected
            .and_then(|uid| roster.nation(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select a nation to view its competitions.",
                            "Chọn một quốc gia để xem các giải đấu trực thuộc.",
                        ))
                        .into_any_element()
                },
                |nation| {
                    let uid = nation.uid();
                    let domestic_comps: Vec<_> = roster
                        .competitions()
                        .iter()
                        .filter(|c| c.nation_uid() == Some(uid))
                        .collect();
                    let mut comp_list = div()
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
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(format!(
                                    "{} ({})",
                                    self.t("DOMESTIC COMPETITIONS", "GIẢI ĐẤU QUỐC NỘI"),
                                    domestic_comps.len()
                                )),
                        );
                    if domestic_comps.is_empty() {
                        comp_list = comp_list.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("No competitions listed.", "Không có giải đấu nào.")),
                        );
                    } else {
                        for comp in domestic_comps.into_iter().take(25) {
                            let c_uid = comp.uid();
                            comp_list = comp_list.child(
                                div()
                                    .id(("nation-comp", c_uid as usize))
                                    .px_2()
                                    .py(px(3.))
                                    .rounded_sm()
                                    .border_b_1()
                                    .border_color(cx.theme().border.opacity(0.5))
                                    .hover(|s| s.bg(cx.theme().accent))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.object = LiveObject::Competition;
                                        this.live.comp_selected = Some(c_uid);
                                        this.live.compact_detail = true;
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
                                            .child(comp.name().to_owned()),
                                    )
                                    .child(
                                        div()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!("#{c_uid}")),
                                    ),
                            );
                        }
                    }
                    div()
                        .id(("nation-detail", uid as usize))
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            profiles::identity_surface(cx)
                                .child(
                                    div()
                                        .text_xl()
                                        .font_weight(FontWeight::BOLD)
                                        .child(nation.name().to_owned()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("UID #{uid}")),
                                ),
                        )
                        .child(comp_list)
                        .into_any_element()
                },
            );
        self.live_split(list, detail, compact, cx)
    }

    pub(super) fn live_competitions(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let search = self.live.comp_search.read(cx).value().to_string();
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
                    .child(self.t("Competitions", "Giải đấu")),
            )
            .child(Input::new(&self.live.comp_search).disabled(self.busy));
        if let Some(page) =
            roster.browse_competitions(&search, self.live.comp_offset, LIVE_PAGE_SIZE)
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
                        .id("live-comp-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|comp| {
                            let uid = comp.uid();
                            Self::entity_list_row(
                                ("live-comp", uid as usize),
                                comp.name().to_owned(),
                                uid.to_string(),
                                self.live.comp_selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.comp_selected = Some(uid);
                                    this.live.compact_detail = true;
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
                            Button::new("live-comp-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.comp_offset = offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-comp-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.comp_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .comp_selected
            .and_then(|uid| roster.competition(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select an observed competition to inspect.",
                            "Chọn một giải đấu quan sát được để xem hồ sơ.",
                        ))
                        .into_any_element()
                },
                |comp| {
                    let uid = comp.uid();
                    let nation_label = comp
                        .nation_uid()
                        .map(|n_uid| {
                            roster
                                .nation(n_uid)
                                .map(|n| format!("{} · UID {n_uid}", n.name()))
                                .unwrap_or_else(|| format!("UID {n_uid}"))
                        })
                        .unwrap_or_else(|| {
                            self.t("International / Continental", "Quốc tế / Châu lục")
                                .into()
                        });
                    let mut detail = div()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(comp.name().to_owned()),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "UID {uid} · {}",
                                    self.t("Provisional · Read-only", "Tạm thời · Chỉ đọc")
                                )),
                        )
                        .child(property("UID".into(), uid.to_string(), cx))
                        .child(property(
                            self.t("Short name", "Tên ngắn").into(),
                            comp.short_name()
                                .map(str::to_owned)
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t("Nation", "Quốc gia").into(),
                            nation_label,
                            cx,
                        ));
                    if let Some(n_uid) = comp.nation_uid()
                        && roster.nation(n_uid).is_some()
                    {
                        detail = detail.child(
                            div().flex().child(
                                Button::new("live-comp-open-nation")
                                    .small()
                                    .outline()
                                    .label(self.t("Open nation", "Mở quốc gia"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.open_nation(n_uid);
                                        cx.notify();
                                    })),
                            ),
                        );
                    }
                    detail
                        .child(property(
                            self.t(
                                "Reputation / Level / Standings",
                                "Danh tiếng / Hạng / Bảng xếp hạng",
                            )
                            .into(),
                            self.missing_live().into(),
                            cx,
                        ))
                        .into_any_element()
                },
            );
        self.live_split(list, detail, compact, cx)
    }

    pub(super) fn live_teams(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let search = self.live.team_search.read(cx).value().to_string();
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
                    .child(self.t("Teams", "Đội bóng")),
            )
            .child(Input::new(&self.live.team_search).disabled(self.busy));
        if let Some(page) = roster.browse_teams(&search, self.live.team_offset, LIVE_PAGE_SIZE) {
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
                        .id("live-team-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|team| {
                            let uid = team.uid();
                            let club_uid = team.club_uid();
                            let club_label = roster
                                .clubs()
                                .club(club_uid)
                                .map(|c| c.club().name().to_owned())
                                .unwrap_or_else(|| format!("Club {club_uid}"));
                            Self::entity_list_row(
                                ("live-team", uid as usize),
                                club_label,
                                format!("Team {uid}"),
                                self.live.team_selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.team_selected = Some(uid);
                                    this.live.compact_detail = true;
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
                            Button::new("live-team-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.team_offset = offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-team-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.team_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .team_selected
            .and_then(|uid| roster.team(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select a team to view its parent club.",
                            "Chọn một đội bóng để xem CLB chủ quản.",
                        ))
                        .into_any_element()
                },
                |team| {
                    let uid = team.uid();
                    let club_uid = team.club_uid();
                    let club_name = roster
                        .clubs()
                        .club(club_uid)
                        .map(|c| c.club().name().to_owned())
                        .unwrap_or_else(|| format!("Club #{club_uid}"));
                    let sibling_teams = roster.club_teams(club_uid).len();
                    let mut detail = div()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            profiles::identity_surface(cx)
                                .child(
                                    div()
                                        .text_xl()
                                        .font_weight(FontWeight::BOLD)
                                        .child(format!("{club_name} · Team #{uid}")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "{}: {sibling_teams}",
                                            self.t("Teams in club", "Số đội thuộc CLB")
                                        )),
                                ),
                        );
                    if roster.clubs().club(club_uid).is_some() {
                        detail = detail.child(
                            Button::new("live-team-open-club")
                                .small()
                                .primary()
                                .label(format!("{} {club_name} ↗", self.t("Open", "Mở")))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_club(club_uid);
                                    cx.notify();
                                })),
                        );
                    }
                    detail.into_any_element()
                },
            );
        self.live_split(list, detail, compact, cx)
    }
}
