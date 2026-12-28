//! Live Personal / Active Career tab: detected Human Manager, Managed Club Squad quick-edit,
//! Manager Profile & Personality controls, and National Team / Career shortcuts.
use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum PersonalTab {
    #[default]
    MySquad,
    Manager,
    Shortcuts,
}

impl AppView {
    pub(super) fn live_personal_tab(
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

        // --- 1. Compact Modern Career Header (no nested bordered chip soup) ---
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
                    Button::new("personal-jump-club-squad")
                        .small()
                        .outline()
                        .icon(IconName::Star)
                        .label(self.t("Best XI", "Đội hình tối ưu"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.open_club(c_uid);
                            this.live.club_tab = ClubTab::Squad;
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

        let hero = div()
            .px_4()
            .py_3()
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
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_lg().font_weight(FontWeight::BOLD).child(
                                        human.map_or_else(
                                            || {
                                                self.t(
                                                    "No Human Manager Detected",
                                                    "Chưa nhận diện HLV người chơi",
                                                )
                                                .to_owned()
                                            },
                                            |h| h.name().to_owned(),
                                        ),
                                    ))
                                    .child(
                                        div()
                                            .px_2()
                                            .py(px(1.))
                                            .rounded_sm()
                                            .bg(cx.theme().primary.opacity(if self.dark {
                                                0.16
                                            } else {
                                                0.11
                                            }))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().primary)
                                            .child(club_name_display),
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

        // --- 2. Clean Underline Sub-tab Bar ---
        let sub_tabs = [
            (
                PersonalTab::MySquad,
                self.t("My Club Squad", "Đội hình CLB của tôi"),
            ),
            (
                PersonalTab::Manager,
                self.t("Manager Profile & Ratings", "Hồ sơ & Chỉ số HLV"),
            ),
            (
                PersonalTab::Shortcuts,
                self.t("Career & Quick Links", "Sự nghiệp & Lối tắt"),
            ),
        ];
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
                        cx.notify();
                    }));
                profiles::section_button(btn, active, cx)
            }));

        // --- 3. Sub-tab Body ---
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
            PersonalTab::Shortcuts => self
                .live_personal_shortcuts_panel(observation, active_club, manager_nation, cx)
                .into_any_element(),
        };

        div()
            .id("live-personal-scroll")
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

    fn live_personal_squad_panel(
        &self,
        observation: &Observation,
        active_club: Option<&ObservedClub>,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let mut panel = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2();

        let Some(club) = active_club else {
            // Let user pick a club if manager is unemployed or club link wasn't matched.
            let sample_clubs: Vec<_> = roster.clubs().rows().iter().take(12).collect();
            return panel
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t(
                            "Select Your Managed Club",
                            "Chọn CLB bạn đang dẫn dắt",
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "No club contract was linked to the active manager. Pick a club below or open Linked Clubs.",
                            "Không tìm thấy hợp đồng CLB gắn với HLV hiện tại. Chọn nhanh CLB bên dưới hoặc mở tab CLB liên kết.",
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .children(sample_clubs.into_iter().map(|c| {
                            let c_uid = c.club().uid();
                            Button::new(("personal-pick-club", c_uid as usize))
                                .small()
                                .outline()
                                .label(format!("{} ({})", c.club().name(), c.observed_links()))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.personal_club_override = Some(c_uid);
                                    this.live.personal_squad_offset = 0;
                                    cx.notify();
                                }))
                        })),
                );
        };

        let c_uid = club.club().uid();
        let page = roster.club_players(c_uid, self.live.personal_squad_offset, LIVE_PAGE_SIZE);
        let total = page.as_ref().map_or(0, |p| p.total);
        let offset = page.as_ref().map_or(0, |p| p.offset);
        let end = page
            .as_ref()
            .map_or(0, |p| (offset + p.rows.len()).min(total));

        panel =
            panel.child(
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
                            .gap_2()
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                format!(
                                    "{} — {}",
                                    club.club().name(),
                                    self.t("Squad Players", "Danh sách cầu thủ đội bóng")
                                ),
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{}–{end} / {total} · {}",
                                        if total == 0 { 0 } else { offset + 1 },
                                        self.t(
                                            "Click any player to inspect & edit attributes",
                                            "Bấm vào cầu thủ bất kỳ để xem & chỉnh chỉ số ngay"
                                        )
                                    )),
                            ),
                    )
                    .when(total > LIVE_PAGE_SIZE, |bar| {
                        bar.child(
                            div()
                                .flex()
                                .gap_1()
                                .child(
                                    Button::new("personal-squad-prev")
                                        .xsmall()
                                        .outline()
                                        .label(self.t("Prev", "Trước"))
                                        .disabled(offset == 0)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.personal_squad_offset =
                                                offset.saturating_sub(LIVE_PAGE_SIZE);
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("personal-squad-next")
                                        .xsmall()
                                        .outline()
                                        .label(self.t("Next", "Sau"))
                                        .disabled(end >= total)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.personal_squad_offset = end;
                                            cx.notify();
                                        })),
                                ),
                        )
                    }),
            );

        if let Some(page) = page {
            let game_date = observation.candidate_game_date();
            let fmt_money_compact = |gbp: i32| -> String {
                if gbp >= 1_000_000 {
                    format!("£{:.1}M", f64::from(gbp) / 1_000_000.0)
                } else if gbp >= 1_000 {
                    format!("£{}K", gbp / 1_000)
                } else {
                    format!("£{gbp}")
                }
            };
            let table_header = div()
                .px_2()
                .py(px(6.))
                .border_b_1()
                .border_color(cx.theme().border)
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .child(div().w(px(28.)).flex_none().child("#"))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(140.))
                        .child(self.t("Player", "Cầu thủ")),
                )
                .child(div().w(px(46.)).flex_none().child(self.t("Pos", "VT")))
                .child(
                    div()
                        .w(px(34.))
                        .flex_none()
                        .text_right()
                        .child(self.t("Age", "Tuổi")),
                )
                .child(
                    div()
                        .w(px(60.))
                        .flex_none()
                        .text_right()
                        .child(self.t("Cond", "Thể lực")),
                )
                .child(
                    div()
                        .w(px(54.))
                        .flex_none()
                        .text_right()
                        .child(self.t("Sharp", "CGB")),
                )
                .child(
                    div()
                        .w(px(46.))
                        .flex_none()
                        .text_right()
                        .child(self.t("Mor", "TT")),
                )
                .child(div().w(px(68.)).flex_none().text_right().child("CA / PA"))
                .child(
                    div()
                        .w(px(56.))
                        .flex_none()
                        .text_right()
                        .child(self.t("G / A", "B / KT")),
                )
                .child(
                    div()
                        .w(px(64.))
                        .flex_none()
                        .text_right()
                        .child(self.t("Value", "Giá trị")),
                )
                .child(
                    div()
                        .w(px(110.))
                        .flex_none()
                        .text_right()
                        .child(self.t("Actions", "Thao tác")),
                );

            let mut table = div().flex().flex_col().child(table_header);
            for (idx, player) in page.rows.into_iter().enumerate() {
                let p_uid = player.uid();
                let drafts = self.live.player_draft_count(p_uid);
                let is_dual = player.kind() == CandidateKind::PlayerStaff;
                let rich = self.live.squad_cache.get(&p_uid).unwrap_or(player);
                let ev = rich.editor_values();
                let dyn_info = ev.and_then(|e| e.dynamic());
                let ability = ev.and_then(|e| e.ability());
                let age = ev.and_then(|e| e.calendar_age(game_date));
                let squad_num = ev.and_then(|e| {
                    let ContractObservation::Observed(rows) = e.contracts() else {
                        return None;
                    };
                    rows.first().and_then(|r| r.squad_number())
                });
                let best_pos = roster
                    .familiarity_for(rich)
                    .and_then(|iter| iter.max_by_key(|(_, v)| *v))
                    .map(|(d, _)| d.native_code().to_owned())
                    .unwrap_or_else(|| "—".to_owned());

                let cond_pct = dyn_info.map(|d| d.condition_percent());
                let sharp_pct = dyn_info.map(|d| d.sharpness_percent());
                let morale = dyn_info.map(|d| d.morale);
                let needs_heal = dyn_info.is_some_and(|d| {
                    d.condition_x100 < 10_000
                        || d.match_sharpness_x100 < 10_000
                        || d.jadedness != 0
                        || d.morale < 20
                });
                let cond_color: Hsla = match cond_pct {
                    Some(c) if c >= 90.0 => cx.theme().primary,
                    Some(c) if c >= 75.0 => rgb(0xf59e0b).into(),
                    Some(_) => cx.theme().danger,
                    None => cx.theme().muted_foreground,
                };
                let row_bg = if idx % 2 == 1 {
                    cx.theme().muted.opacity(0.35)
                } else {
                    Hsla::transparent_black()
                };

                table = table.child(
                    div()
                        .id(("personal-squad-row", p_uid as usize))
                        .px_2()
                        .py(px(5.))
                        .rounded(px(5.))
                        .bg(row_bg)
                        .border_b_1()
                        .border_color(cx.theme().border.opacity(0.45))
                        .hover(|s| s.bg(cx.theme().accent))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.open_player(p_uid);
                            this.live.tab = LiveTab::Overview;
                            cx.notify();
                        }))
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .w(px(28.))
                                .flex_none()
                                .text_color(cx.theme().muted_foreground)
                                .child(
                                    squad_num
                                        .map(|n| format!("{n}"))
                                        .unwrap_or_else(|| "—".to_owned()),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(140.))
                                .flex()
                                .items_center()
                                .gap_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate()
                                        .child(player.name().to_owned()),
                                )
                                .when(is_dual, |r| {
                                    r.child(
                                        div()
                                            .px_1()
                                            .rounded_sm()
                                            .bg(cx.theme().muted)
                                            .text_color(cx.theme().muted_foreground)
                                            .child(self.t("Staff", "NS")),
                                    )
                                })
                                .when(drafts > 0, |r| {
                                    r.child(
                                        div()
                                            .px_1()
                                            .rounded_sm()
                                            .bg(cx.theme().primary.opacity(0.18))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(cx.theme().primary)
                                            .child(format!("*{drafts}")),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .w(px(46.))
                                .flex_none()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().muted_foreground)
                                .child(best_pos),
                        )
                        .child(
                            div()
                                .w(px(34.))
                                .flex_none()
                                .text_right()
                                .text_color(cx.theme().muted_foreground)
                                .child(
                                    age.map(|a| a.to_string()).unwrap_or_else(|| "—".to_owned()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(60.))
                                .flex_none()
                                .text_right()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cond_color)
                                .child(
                                    cond_pct
                                        .map(|c| format!("{c:.0}%"))
                                        .unwrap_or_else(|| "…".to_owned()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(54.))
                                .flex_none()
                                .text_right()
                                .text_color(cx.theme().muted_foreground)
                                .child(
                                    sharp_pct
                                        .map(|s| format!("{s:.0}%"))
                                        .unwrap_or_else(|| "…".to_owned()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(46.))
                                .flex_none()
                                .text_right()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(match morale {
                                    Some(m) if m >= 16 => cx.theme().primary,
                                    Some(m) if m <= 8 => cx.theme().danger,
                                    _ => cx.theme().foreground,
                                })
                                .child(
                                    morale
                                        .map(|m| format!("{m}/20"))
                                        .unwrap_or_else(|| "…".to_owned()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(68.))
                                .flex_none()
                                .text_right()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(
                                    ability
                                        .map(|a| {
                                            format!(
                                                "{} / {}",
                                                a.current_ability, a.potential_ability
                                            )
                                        })
                                        .unwrap_or_else(|| "…".to_owned()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(56.))
                                .flex_none()
                                .text_right()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(
                                    rich.season_stats()
                                        .and_then(|s| s.competitive)
                                        .filter(|c| c.goals > 0 || c.assists > 0)
                                        .map_or(cx.theme().muted_foreground, |_| {
                                            cx.theme().primary
                                        }),
                                )
                                .child(
                                    rich.season_stats()
                                        .and_then(|s| s.competitive)
                                        .map(|c| format!("{} / {}", c.goals, c.assists))
                                        .unwrap_or_else(|| "0 / 0".to_owned()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(64.))
                                .flex_none()
                                .text_right()
                                .text_color(cx.theme().muted_foreground)
                                .child(
                                    dyn_info
                                        .map(|d| fmt_money_compact(d.market_value_gbp))
                                        .unwrap_or_else(|| "…".to_owned()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(110.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_1()
                                .when(needs_heal, |bar| {
                                    bar.child(
                                        Button::new(("personal-heal-one", p_uid as usize))
                                            .xsmall()
                                            .ghost()
                                            .icon(IconName::Heart)
                                            .tooltip(self.t(
                                                "Heal & Inspire 100% live",
                                                "Hồi 100% thể lực & tinh thần ngay",
                                            ))
                                            .disabled(self.busy)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.heal_single_player_live(p_uid, cx);
                                            })),
                                    )
                                })
                                .child(
                                    Button::new(("personal-edit-attr", p_uid as usize))
                                        .xsmall()
                                        .outline()
                                        .label(self.t("Edit", "Chỉnh"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.open_player(p_uid);
                                            this.live.tab = LiveTab::Attributes;
                                            cx.notify();
                                        })),
                                ),
                        ),
                );
            }
            panel = panel.child(table);
        }
        panel
    }

    fn live_personal_manager_panel(
        &self,
        observation: &Observation,
        human: Option<&managerhub_fm_live::ObservedStaff>,
        facet: Option<&managerhub_fm_live::StaffFacet<'_>>,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap_3();
        let Some(h) = human else {
            return panel.child(
                div()
                    .p_3()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No active Human Manager record was found in this observation.",
                        "Không tìm thấy bản ghi HLV người chơi trong phiên quan sát này.",
                    )),
            );
        };
        let uid = h.uid();

        // Personality & Manager Ability Card
        let mut pers_card = div()
            .flex_1()
            .min_w_0()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_1()
            .when_some(facet.and_then(|f| f.ability_and_ratings()), |card, sa| {
                card.child(
                    div()
                        .pb_2()
                        .mb_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .flex()
                        .flex_wrap()
                        .gap_3()
                        .text_xs()
                        .child(format!("CA: {}", sa.current_ability))
                        .child(format!("PA: {}", sa.potential_ability))
                        .child(format!(
                            "{}: {} / {} / {}",
                            self.t("Rep (Home/Cur/World)", "Danh tiếng (Nội/Hiện/TG)"),
                            sa.home_reputation,
                            sa.current_reputation,
                            sa.world_reputation
                        )),
                )
            })
            .child(
                div()
                    .pb_1()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Manager Personality", "Tính cách Huấn luyện viên")),
            );
        if let Some(p) = facet.and_then(|f| f.personality()) {
            let rows = [
                (
                    "adaptability",
                    self.t("Adaptability", "Thích nghi"),
                    p.adaptability,
                ),
                ("ambition", self.t("Ambition", "Tham vọng"), p.ambition),
                ("loyalty", self.t("Loyalty", "Trung thành"), p.loyalty),
                ("pressure", self.t("Pressure", "Chịu áp lực"), p.pressure),
                (
                    "professionalism",
                    self.t("Professionalism", "Chuyên nghiệp"),
                    p.professionalism,
                ),
                (
                    "sportsmanship",
                    self.t("Sportsmanship", "Tinh thần thể thao"),
                    p.sportsmanship,
                ),
                (
                    "temperament",
                    self.t("Temperament", "Kiềm chế"),
                    p.temperament,
                ),
                (
                    "controversy",
                    self.t("Controversy", "Gây tranh cãi"),
                    p.controversy,
                ),
            ];
            for (key, label, value) in rows {
                pers_card = pers_card.child(self.live_rating_editable(
                    uid,
                    format!("staff:{key}"),
                    label.into(),
                    value,
                    false,
                    cx,
                ));
            }
            pers_card = pers_card.child(
                div()
                    .pt_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Manager profile edits are currently draft-only until HUMAN_NON_PLAYER live write certification.",
                        "Chỉnh sửa hồ sơ HLV hiện đang lưu ở bản nháp chờ chứng nhận ghi trực tiếp HUMAN_NON_PLAYER.",
                    )),
            );
        } else {
            pers_card = pers_card.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(if is_editor {
                        self.t(
                            "Personality block not available for this manager.",
                            "Không đọc được khối tính cách cho HLV này.",
                        )
                    } else {
                        self.t(
                            "Switch to Editor Preview to view & draft manager personality.",
                            "Chuyển sang Xem trước Editor để xem & chỉnh nháp tính cách HLV.",
                        )
                    }),
            );
        }

        // Contract & Manager Info Card
        let mut info_card = div()
            .flex_1()
            .min_w_0()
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
                    .child(self.t("Manager Details & Contract", "Thông tin & Hợp đồng HLV")),
            )
            .child(property(
                self.t("Full Name", "Họ tên").into(),
                h.name().to_owned(),
                cx,
            ))
            .child(property("UID".into(), uid.to_string(), cx))
            .child(property(
                self.t("Club", "Câu lạc bộ").into(),
                h.club()
                    .map(|c| format!("{} (UID {})", c.club().name(), c.club().uid()))
                    .unwrap_or_else(|| self.t("Unemployed", "Tự do").into()),
                cx,
            ))
            .child(property(
                self.t("Birth Date / Age", "Ngày sinh / Tuổi").into(),
                match (
                    facet.and_then(|f| f.birth_date()),
                    facet.and_then(|f| f.calendar_age(observation.candidate_game_date())),
                ) {
                    (Some(d), Some(a)) => format!("{d} ({a} {})", self.t("yo", "tuổi")),
                    (Some(d), None) => d.to_string(),
                    _ => self.missing_live().into(),
                },
                cx,
            ))
            .child(property(
                self.t("Nationality", "Quốc tịch").into(),
                facet
                    .and_then(|f| f.primary_nation())
                    .map(|n| n.name().to_owned())
                    .unwrap_or_else(|| self.missing_live().into()),
                cx,
            ));

        if let Some(f) = facet {
            info_card = info_card.child(self.live_contract_slots(f.contracts(), cx));
        }

        info_card = info_card.child(
            div().pt_1().flex().flex_wrap().gap_2().child(
                Button::new("personal-open-full-staff")
                    .small()
                    .outline()
                    .label(self.t(
                        "Open Full Staff Editor ↗",
                        "Mở trình chỉnh Nhân sự đầy đủ ↗",
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.open_staff(uid);
                        this.live.staff_tab = StaffTab::Editor;
                        cx.notify();
                    })),
            ),
        );

        panel = panel.child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_3()
                .child(info_card)
                .child(pers_card),
        );
        panel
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
                "shortcut-recruitment",
                self.t(
                    "Recruitment & Scouting Hub ↗",
                    "Tuyển trạch & Thay thế vị trí ↗",
                ),
                self.t(
                    "Rank targets by tactical role & club filter",
                    "Xếp hạng mục tiêu theo vai trò chiến thuật & lọc CLB",
                )
                .into(),
                Box::new(|this, _| {
                    this.live.object = LiveObject::Recruitment;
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
