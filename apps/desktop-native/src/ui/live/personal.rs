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

        // --- 1. Hero Career Banner ---
        let mut hero = div()
            .p_4()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_3();

        let title_row =
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded_sm()
                                .bg(cx
                                    .theme()
                                    .primary
                                    .opacity(if self.dark { 0.22 } else { 0.14 }))
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(self.t("ACTIVE MANAGER", "HLV ĐANG ĐIỀU KHIỂN")),
                        )
                        .child(div().text_xl().font_weight(FontWeight::BOLD).child(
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
                        .when_some(human, |row, h| {
                            row.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("UID #{}", h.uid())),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded_sm()
                                .bg(cx.theme().muted)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .child(format!(
                                    "{} {}",
                                    self.t("Date:", "Ngày game:"),
                                    observation.candidate_game_date()
                                )),
                        )
                        .when(humans.len() > 1, |bar| {
                            bar.children(humans.iter().enumerate().map(|(i, h)| {
                                let btn = Button::new(("personal-human-switch", i))
                                    .xsmall()
                                    .label(h.name().to_owned())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.personal_manager_index = i;
                                        this.live.personal_club_override = None;
                                        this.live.personal_squad_offset = 0;
                                        cx.notify();
                                    }));
                                if i == active_idx {
                                    btn.primary()
                                } else {
                                    btn.outline()
                                }
                            }))
                        }),
                );

        // Bio & Quick Facts Strip inside Career Hero
        let fact_chip = |label: &'static str, value: String, highlight: bool, cx: &App| {
            div()
                .px_3()
                .py_1()
                .rounded(cx.theme().radius)
                .bg(if highlight {
                    cx.theme()
                        .primary
                        .opacity(if self.dark { 0.16 } else { 0.10 })
                } else {
                    cx.theme().muted
                })
                .border_1()
                .border_color(if highlight {
                    cx.theme().primary.opacity(0.45)
                } else {
                    cx.theme().border
                })
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if highlight {
                            cx.theme().primary
                        } else {
                            cx.theme().foreground
                        })
                        .child(value),
                )
        };

        let club_label = active_club.map_or_else(
            || {
                self.t("Unemployed / Pick Club", "Tự do / Chọn CLB")
                    .to_owned()
            },
            |c| {
                format!(
                    "{} ({} {})",
                    c.club().name(),
                    c.observed_links(),
                    self.t("players", "cầu thủ")
                )
            },
        );
        let age_dob_label = match (manager_age, manager_dob) {
            (Some(a), Some(d)) => format!("{a} {} · {d}", self.t("yo", "tuổi")),
            (Some(a), None) => format!("{a} {}", self.t("yo", "tuổi")),
            (None, Some(d)) => d.to_string(),
            (None, None) => self.missing_live().to_owned(),
        };
        let nation_label = manager_nation
            .map(|n| n.name().to_owned())
            .unwrap_or_else(|| self.missing_live().to_owned());

        let facts_row = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(fact_chip(
                self.t("Managed Club", "CLB đang dẫn dắt"),
                club_label,
                active_club.is_some(),
                cx,
            ))
            .child(fact_chip(
                self.t("Age & Birth Date", "Tuổi & Ngày sinh"),
                age_dob_label,
                false,
                cx,
            ))
            .child(fact_chip(
                self.t("Nationality", "Quốc tịch"),
                nation_label,
                false,
                cx,
            ));

        // 1-Click Quick Jump Strip
        let mut quick_bar = div().flex().flex_wrap().items_center().gap_2();
        if let Some(c_uid) = active_club_uid {
            quick_bar = quick_bar
                .child(
                    Button::new("personal-jump-club-squad")
                        .small()
                        .primary()
                        .label(self.t("Club Squad & Best XI ↗", "Đội hình & Best XI ↗"))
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
                        .label(self.t("Club Finance & Contracts ↗", "Tài chính & Hợp đồng CLB ↗"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.open_club(c_uid);
                            this.live.club_tab = ClubTab::Finance;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("personal-jump-club-season")
                        .small()
                        .outline()
                        .label(self.t("Club Season Stats ↗", "Thống kê mùa CLB ↗"))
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
                    .outline()
                    .label(format!("{}: {} ↗", self.t("Nation", "Quốc gia"), n.name()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.object = LiveObject::Nation;
                        this.live.nation_selected = Some(n_uid);
                        this.live.compact_detail = true;
                        cx.notify();
                    })),
            );
        }
        if let Some(h) = human {
            let h_uid = h.uid();
            quick_bar = quick_bar.child(
                Button::new("personal-jump-manager-tab")
                    .small()
                    .outline()
                    .label(self.t("Manager Tab & Attributes", "Tab HLV & Chỉ số bản thân"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.personal_tab = PersonalTab::Manager;
                        let _ = h_uid;
                        cx.notify();
                    })),
            );
        }

        hero = hero.child(title_row).child(facts_row).child(quick_bar);

        // --- 2. Sub-tab Switcher ---
        let sub_tabs = [
            (
                PersonalTab::MySquad,
                self.t(
                    "My Club Squad (Quick Edit)",
                    "Đội hình CLB của tôi (Chỉnh nhanh)",
                ),
            ),
            (
                PersonalTab::Manager,
                self.t(
                    "Manager Profile & Personality",
                    "Hồ sơ HLV & Tính cách bản thân",
                ),
            ),
            (
                PersonalTab::Shortcuts,
                self.t(
                    "Nation, Club & Quick Links",
                    "Quốc gia, CLB & Lối tắt nhanh",
                ),
            ),
        ];
        let sub_bar =
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .children(sub_tabs.into_iter().enumerate().map(|(i, (tab, label))| {
                    let btn = Button::new(("personal-subtab", i))
                        .small()
                        .label(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.personal_tab = tab;
                            cx.notify();
                        }));
                    if self.live.personal_tab == tab {
                        btn.primary()
                    } else {
                        btn.ghost()
                    }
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
            let mut left_col = div().flex_1().min_w(px(280.)).flex().flex_col().gap_1();
            let mut right_col = div().flex_1().min_w(px(280.)).flex().flex_col().gap_1();
            let mid = page.rows.len().div_ceil(2);
            for (idx, player) in page.rows.into_iter().enumerate() {
                let p_uid = player.uid();
                let drafts = self.live.player_draft_count(p_uid);
                let is_dual = player.kind() == CandidateKind::PlayerStaff;
                let row = div()
                    .id(("personal-squad-row", p_uid as usize))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .hover(|s| s.bg(cx.theme().accent))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.open_player(p_uid);
                        this.live.tab = LiveTab::Overview;
                        cx.notify();
                    }))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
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
                                        .text_xs()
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
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().primary)
                                        .child(format!("*{drafts}")),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("#{p_uid}")),
                            )
                            .child(
                                Button::new(("personal-edit-attr", p_uid as usize))
                                    .xsmall()
                                    .outline()
                                    .label(self.t("Edit →", "Chỉnh →"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.open_player(p_uid);
                                        this.live.tab = LiveTab::Attributes;
                                        cx.notify();
                                    })),
                            ),
                    );
                if idx < mid {
                    left_col = left_col.child(row);
                } else {
                    right_col = right_col.child(row);
                }
            }
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_2()
                    .child(left_col)
                    .child(right_col),
            );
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
