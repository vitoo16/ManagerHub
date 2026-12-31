//! Live Personal / Active Career Hub:
//! - Detected Human Manager header + Matchday Guard + Active Freezes strip (`mod.rs`)
//! - Managed Club Squad table with Checkbox multi-select Bulk Ops (`squad.rs`)
//! - Full 31-field Live Human Manager Editor (`manager.rs`)

mod manager;
mod squad;
mod squad_row;

pub(in crate::ui::live) use squad::SquadSort;

use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::ui::live) enum PersonalTab {
    #[default]
    Manager,
    MySquad,
    GrowthTracker,
    Shortcuts,
}

impl AppView {
    pub(in crate::ui::live) fn live_personal_tab(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let humans = roster.human_managers();
        let active_idx = self
            .live
            .personal_manager_index
            .min(humans.len().saturating_sub(1));
        let human = humans.get(active_idx);
        let human_facet = human.and_then(|h| roster.staff(h.uid()));
        let is_editor = roster.mode() == ObservationMode::EditorPreview;

        let detected_club_uid = human.and_then(|h| h.club()).map(|c| c.club().uid());
        let active_club_uid = self
            .live
            .personal_club_override
            .or(detected_club_uid)
            .filter(|&uid| roster.clubs().club(uid).is_some());
        let active_club = active_club_uid.and_then(|uid| roster.clubs().club(uid));

        let manager_nation = human_facet.as_ref().and_then(|f| f.primary_nation());
        let manager_dob = human_facet.as_ref().and_then(|f| f.birth_date());
        let manager_age = human_facet
            .as_ref()
            .and_then(|f| f.calendar_age(observation.candidate_game_date()));

        let club_name_display = active_club.map_or_else(
            || self.t("Unemployed", "Tự do").to_owned(),
            |c| format!("{} ({})", c.club().name(), c.observed_links()),
        );
        let age_dob_label = match (manager_age, manager_dob) {
            (Some(a), Some(d)) => format!("{a} {} ({d})", self.t("yo", "tuổi")),
            (Some(a), None) => format!("{a} {}", self.t("yo", "tuổi")),
            (None, Some(d)) => d.to_string(),
            (None, None) => "—".to_owned(),
        };
        let nation_label = manager_nation
            .map(|n| n.name().to_owned())
            .unwrap_or_else(|| "—".to_owned());

        let mut quick_bar = div().flex().flex_wrap().items_center().gap_1();
        if let Some(c_uid) = active_club_uid {
            let guard_club_name = active_club
                .map(|c| c.club().name().to_owned())
                .unwrap_or_default();
            let guard_active =
                self.live.freeze.guard.enabled && self.live.freeze.guard.club_uid == Some(c_uid);
            quick_bar = quick_bar
                .when(is_editor, |bar| {
                    bar.child(
                        Button::new("personal-mass-heal-squad")
                            .small()
                            .primary()
                            .icon(IconName::Heart)
                            .label(self.t(
                                "Heal & Inspire Whole Squad",
                                "Hồi 100% Thể lực & Tinh thần cả đội",
                            ))
                            .tooltip(self.t(
                                "Writes directly to FM2013 immediately (no Ctrl+S needed) · 1-click Undo ready in History & bottom bar",
                                "Ghi trực tiếp vào FM2013 ngay lập tức (không cần Ctrl+S) · Có sẵn Hoàn tác 1 chạm ở Lịch sử & thanh đáy",
                            ))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.heal_and_inspire_whole_squad(c_uid, cx);
                            })),
                    )
                    .child({
                        let cname = guard_club_name.clone();
                        let btn = Button::new("personal-matchday-guard")
                            .small()
                            .label(if guard_active {
                                self.t("Matchday Guard: ON ●", "Tự giữ 100% đội: BẬT ●")
                            } else {
                                self.t("Matchday Guard: OFF", "Tự giữ 100% đội: TẮT")
                            })
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let enabled = this.live.freeze.toggle_guard(c_uid, cname.clone());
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
                    })
                })
                .child(
                    Button::new("personal-jump-tactical-map")
                        .small()
                        .outline()
                        .icon(IconName::Star)
                        .label(self.t("Tactical Map", "Bản đồ chiến thuật"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.personal_tab = PersonalTab::MySquad;
                            this.live.squad_map.view_mode =
                                super::squad_map::SquadViewMode::TacticalMap;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("personal-jump-club-finance")
                        .small()
                        .outline()
                        .icon(IconName::Building2)
                        .label(self.t("Finance", "Tài chính"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.open_club(c_uid);
                            this.live.club_tab = ClubTab::Finance;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("personal-jump-club-season")
                        .small()
                        .ghost()
                        .icon(IconName::ChartPie)
                        .label(self.t("Season Stats", "Thống kê mùa"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.open_club(c_uid);
                            this.live.club_tab = ClubTab::Season;
                            this.ensure_live_layouts(cx);
                            cx.notify();
                        })),
                );
        }
        if let Some(n) = manager_nation {
            let n_uid = n.uid();
            quick_bar = quick_bar.child(
                Button::new("personal-jump-nation")
                    .small()
                    .ghost()
                    .icon(IconName::Globe)
                    .label(n.name().to_owned())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.object = LiveObject::Nation;
                        this.live.nation_selected = Some(n_uid);
                        this.live.compact_detail = true;
                        cx.notify();
                    })),
            );
        }

        let hero =
            div()
                .p_4()
                .rounded(px(10.))
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border.opacity(0.75))
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .when_some(human, |row, h| {
                                    row.child(self.person_avatar(h.uid(), h.name(), 46.0, cx))
                                })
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
                                                        .child(human.map_or_else(
                                                            || {
                                                                self.t(
                                                                    "Active Career",
                                                                    "Sự nghiệp hiện tại",
                                                                )
                                                                .to_owned()
                                                            },
                                                            |h| h.name().to_owned(),
                                                        )),
                                                )
                                                .when_some(human, |row, h| {
                                                    row.child(self.copy_name_button(
                                                        ("personal-copy-mgr", h.uid() as usize),
                                                        h.name().to_owned(),
                                                        cx,
                                                    ))
                                                })
                                                .child(
                                                    div()
                                                        .px_2()
                                                        .py(px(1.))
                                                        .rounded_sm()
                                                        .bg(cx.theme().primary.opacity(
                                                            if self.dark { 0.16 } else { 0.11 },
                                                        ))
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .when_some(active_club, |pill, c| {
                                                            pill.child(self.club_logo(
                                                                c.club().uid(),
                                                                c.club().name(),
                                                                16.0,
                                                                cx,
                                                            ))
                                                        })
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(cx.theme().primary)
                                                                .child(club_name_display),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(format!(
                                                    "{age_dob_label} · {nation_label} · {} {}",
                                                    self.t("In-game", "Ngày game"),
                                                    observation.candidate_game_date()
                                                )),
                                        ),
                                ),
                        )
                        .when(humans.len() > 1, |bar| {
                            bar.child(div().flex().flex_wrap().gap_1().children(
                                humans.iter().enumerate().map(|(i, h)| {
                                    let btn = Button::new(("personal-human-switch", i))
                                        .xsmall()
                                        .label(h.name().to_owned())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.personal_manager_index = i;
                                            this.live.personal_club_override = None;
                                            this.live.personal_squad_offset = 0;
                                            this.live.personal_squad_selected.clear();
                                            this.live.squad_cache_key = None;
                                            cx.notify();
                                        }));
                                    if i == active_idx {
                                        btn.primary()
                                    } else {
                                        btn.outline()
                                    }
                                }),
                            ))
                        }),
                )
                .child(quick_bar)
                .when_some(self.live_freeze_status_strip(cx), |hdr, strip| {
                    hdr.child(strip)
                });

        let sub_tabs = [
            (
                PersonalTab::Manager,
                self.t("Manager Profile & Ratings", "Hồ sơ & Chỉ số HLV"),
            ),
            (
                PersonalTab::MySquad,
                self.t("My Club Squad", "Đội hình CLB của tôi"),
            ),
            (
                PersonalTab::GrowthTracker,
                self.t("Growth Tracker", "Tăng trưởng Mùa"),
            ),
            (
                PersonalTab::Shortcuts,
                self.t("Career & Quick Links", "Sự nghiệp & Lối tắt"),
            ),
        ];
        let active_club_uid_for_tab = active_club_uid;
        let sub_bar = div()
            .flex()
            .flex_wrap()
            .gap_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .children(sub_tabs.into_iter().enumerate().map(|(i, (tab, label))| {
                let active = self.live.personal_tab == tab;
                let btn = Button::new(("personal-subtab", i))
                    .small()
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.personal_tab = tab;
                        if tab == PersonalTab::GrowthTracker
                            && let Some(c_uid) = active_club_uid_for_tab
                        {
                            this.live.growth.ensure_loaded(c_uid);
                        }
                        cx.notify();
                    }));
                profiles::section_button(btn, active, cx)
            }));

        let body = match self.live.personal_tab {
            PersonalTab::MySquad => self
                .live_personal_squad_panel(observation, active_club, cx)
                .into_any_element(),
            PersonalTab::Manager => self
                .live_personal_manager_panel(
                    observation,
                    human,
                    human_facet.as_ref(),
                    is_editor,
                    cx,
                )
                .into_any_element(),
            PersonalTab::GrowthTracker => self
                .live_personal_growth_panel(observation, active_club, cx)
                .into_any_element(),
            PersonalTab::Shortcuts => self
                .live_personal_shortcuts_panel(observation, active_club, manager_nation, cx)
                .into_any_element(),
        };

        div()
            .id("live-personal-scroll")
            .track_scroll(&self.live.personal_scroll)
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .when(compact, |d| d.gap_2())
            .pb_4()
            .child(hero)
            .child(sub_bar)
            .child(body)
    }

    fn live_personal_shortcuts_panel(
        &self,
        observation: &Observation,
        active_club: Option<&ObservedClub>,
        manager_nation: Option<&managerhub_fm_live::LinkedObject>,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        type ShortcutAction = Box<dyn Fn(&mut AppView, &mut Context<AppView>)>;
        let tile = |id: &'static str,
                    title: &'static str,
                    subtitle: String,
                    on_click: ShortcutAction,
                    cx: &mut Context<Self>| {
            div()
                .id(id)
                .flex_1()
                .min_w(px(210.))
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .hover(|s| s.border_color(cx.theme().primary))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    on_click(this, cx);
                    cx.notify();
                }))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().primary)
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(subtitle),
                )
        };

        let mut grid = div().flex().flex_wrap().gap_3();
        if let Some(club) = active_club {
            let c_uid = club.club().uid();
            grid = grid.child(tile(
                "shortcut-club-overview",
                self.t("My Club Overview ↗", "Tổng quan CLB của tôi ↗"),
                format!(
                    "{} · {} {}",
                    club.club().name(),
                    club.observed_links(),
                    self.t("linked players", "cầu thủ liên kết")
                ),
                Box::new(move |this, _| {
                    this.live.open_club(c_uid);
                    this.live.club_tab = ClubTab::Overview;
                }),
                cx,
            ));
        }
        if let Some(nation) = manager_nation {
            let n_uid = nation.uid();
            grid = grid.child(tile(
                "shortcut-my-nation",
                self.t("My Nationality / Nation ↗", "Quốc gia hiện hành ↗"),
                format!("{} · UID #{n_uid}", nation.name()),
                Box::new(move |this, _| {
                    this.live.object = LiveObject::Nation;
                    this.live.nation_selected = Some(n_uid);
                    this.live.compact_detail = true;
                }),
                cx,
            ));
        }
        grid = grid
            .child(tile(
                "shortcut-all-players",
                self.t("Global Player Search ↗", "Tìm kiếm toàn bộ cầu thủ ↗"),
                format!(
                    "{} {}",
                    roster.players().len(),
                    self.t("players indexed", "cầu thủ trong cơ sở dữ liệu")
                ),
                Box::new(|this, _| {
                    this.live.object = LiveObject::Player;
                }),
                cx,
            ))
            .child(tile(
                "shortcut-assistant",
                self.t(
                    "Assistant Manager Hub ↗",
                    "Trợ lý HLV & Nâng cấp đội bóng ↗",
                ),
                self.t(
                    "Priority upgrades, Best XI depth, transfer targets & staff audit",
                    "Vị trí cần nâng cấp, chiều sâu XI, gợi ý chuyển nhượng & ban huấn luyện",
                )
                .into(),
                Box::new(|this, _| {
                    this.live.object = LiveObject::Assistant;
                }),
                cx,
            ))
            .child(tile(
                "shortcut-competitions",
                self.t("Competitions ↗", "Giải đấu ↗"),
                format!(
                    "{} {}",
                    roster.competitions().len(),
                    self.t("competitions", "giải đấu")
                ),
                Box::new(|this, _| {
                    this.live.object = LiveObject::Competition;
                }),
                cx,
            ))
            .child(tile(
                "shortcut-stadiums",
                self.t("Stadiums ↗", "Sân vận động ↗"),
                format!(
                    "{} {}",
                    roster.stadiums().len(),
                    self.t("stadiums", "sân vận động")
                ),
                Box::new(|this, _| {
                    this.live.object = LiveObject::Stadium;
                }),
                cx,
            ));
        grid
    }
}
