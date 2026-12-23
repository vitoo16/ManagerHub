//! Observed Staff (standalone ACTUAL_NON_PLAYER + dual PlayerStaff).
use super::*;
use managerhub_fm_live::{StaffFacet, StaffKind};

impl AppView {
    fn live_staff_tab_label(&self, tab: StaffTab) -> &'static str {
        match tab {
            StaffTab::Overview => self.t("Information", "Thông tin"),
            StaffTab::Coaching => self.t("Coaching", "Huấn luyện"),
            StaffTab::Contract => self.t("Contract", "Hợp đồng"),
            StaffTab::Career => self.t("Career", "Sự nghiệp"),
            StaffTab::Season => self.t("Season Stats", "Thống kê mùa"),
            StaffTab::Tactics => self.t("Tactics", "Chiến thuật"),
            StaffTab::Editor => self.t("Presets", "Bộ cài nhanh"),
        }
    }

    fn staff_unknown(&self, labels: &[&'static str], cx: &App) -> Div {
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
                        "Not yet supported in Live mode (open an offline .fm save to view & edit all 18 staff attributes).",
                        "Chưa hỗ trợ đọc trực tiếp ở chế độ Live (hãy mở tệp .fm ngoại tuyến để xem & chỉnh đủ 18 chỉ số nhân sự).",
                    )),
            )
            .children(
                labels
                    .iter()
                    .map(|label| property((*label).into(), self.missing_live().into(), cx)),
            )
    }

    fn live_staff_detail(
        &self,
        observation: &Observation,
        staff: StaffFacet<'_>,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let uid = staff.uid();
        let roster = observation.roster();
        let editor = roster.mode() == ObservationMode::EditorPreview;
        let selected_tab = if self.live.staff_tab == StaffTab::Editor && !editor {
            StaffTab::Overview
        } else {
            self.live.staff_tab
        };
        let club_text = staff
            .club()
            .map(|link| format!("{} · UID {}", link.club().name(), link.club().uid()))
            .unwrap_or_else(|| self.missing_live().into());
        let is_dual = staff.kind() == StaffKind::PlayerStaff;
        let content = match selected_tab {
            StaffTab::Overview => {
                let mut left = div()
                    .flex_1()
                    .min_w(px(250.))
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
                            .pb_1()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(self.t("STAFF INFORMATION", "THÔNG TIN NHÂN SỰ")),
                    )
                    .child(property(
                        self.t("Role Type", "Loại hồ sơ").into(),
                        if is_dual {
                            self.t("Player & Staff", "Cầu thủ kiêm Nhân sự").into()
                        } else {
                            self.t("Staff", "Nhân sự").into()
                        },
                        cx,
                    ))
                    .child(property(self.t("Club", "Câu lạc bộ").into(), club_text, cx))
                    .child(property("UID".into(), uid.to_string(), cx));
                if editor {
                    let age_dob = match (
                        staff.calendar_age(observation.candidate_game_date()),
                        staff.birth_date(),
                    ) {
                        (Some(a), Some(d)) => format!("{a} {} ({d})", self.t("yo", "tuổi")),
                        (Some(a), None) => format!("{a} {}", self.t("yo", "tuổi")),
                        (None, Some(d)) => d.to_string(),
                        (None, None) => self.missing_live().to_owned(),
                    };
                    left = left
                        .child(property(
                            self.t("Age / Birth Date", "Tuổi / Ngày sinh").into(),
                            age_dob,
                            cx,
                        ))
                        .child(property(
                            self.t("Nationality", "Quốc tịch").into(),
                            staff
                                .primary_nation()
                                .map(|n| n.name().to_owned())
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ));
                    if let Some(sa) = staff.ability_and_ratings() {
                        left = left
                            .child(property(
                                self.t("Staff CA / PA", "Năng lực / Tiềm năng (CA / PA)")
                                    .into(),
                                format!("{} / {}", sa.current_ability, sa.potential_ability),
                                cx,
                            ))
                            .child(property(
                                self.t(
                                    "Reputation (Home / Cur / World)",
                                    "Danh tiếng (Nội / Hiện / TG)",
                                )
                                .into(),
                                format!(
                                    "{} / {} / {}",
                                    sa.home_reputation, sa.current_reputation, sa.world_reputation
                                ),
                                cx,
                            ));
                    }
                } else {
                    left = left.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "Switch to Editor mode to view birth date, nationality, and personality.",
                                "Chuyển sang Chế độ Editor để xem ngày sinh, quốc tịch và tính cách.",
                            )),
                    );
                }
                let mut actions = div().pt_1().flex().flex_wrap().gap_2();
                if is_dual {
                    actions = actions.child(
                        Button::new("staff-open-player")
                            .xsmall()
                            .primary()
                            .label(self.t("Player Profile ↗", "Hồ sơ Cầu thủ ↗"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.open_player(uid);
                                cx.notify();
                            })),
                    );
                }
                if let Some(link) = staff.club() {
                    let club_uid = link.club().uid();
                    if roster
                        .clubs()
                        .club(club_uid)
                        .is_some_and(|club| club.club() == link.club())
                    {
                        actions = actions.child(
                            Button::new("staff-open-linked-club")
                                .xsmall()
                                .outline()
                                .label(self.t("Open Club ↗", "Mở CLB ↗"))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_club(club_uid);
                                    cx.notify();
                                })),
                        );
                    }
                }
                left = left.child(actions);

                let mut right = div()
                    .flex_1()
                    .min_w(px(250.))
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
                            .child(self.t("PERSONALITY", "TÍNH CÁCH")),
                    );
                if let Some(personality) = staff.personality() {
                    let rows = [
                        (
                            self.t("Adaptability", "Thích nghi"),
                            personality.adaptability,
                        ),
                        (self.t("Ambition", "Tham vọng"), personality.ambition),
                        (self.t("Loyalty", "Trung thành"), personality.loyalty),
                        (self.t("Pressure", "Chịu áp lực"), personality.pressure),
                        (
                            self.t("Professionalism", "Chuyên nghiệp"),
                            personality.professionalism,
                        ),
                        (
                            self.t("Sportsmanship", "Tinh thần thể thao"),
                            personality.sportsmanship,
                        ),
                        (self.t("Temperament", "Kiềm chế"), personality.temperament),
                        (
                            self.t("Controversy", "Gây tranh cãi"),
                            personality.controversy,
                        ),
                    ];
                    for (label, value) in rows {
                        right = right.child(self.live_rating(label.into(), value, false, cx));
                    }
                } else {
                    right = right.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(if editor {
                                self.t(
                                    "Personality data unavailable.",
                                    "Không có dữ liệu tính cách.",
                                )
                            } else {
                                self.t("Visible in Editor mode.", "Hiển thị trong Chế độ Editor.")
                            }),
                    );
                }

                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .child(left)
                    .child(right)
            }
            StaffTab::Coaching => {
                if let Some(sa) = staff.ability_and_ratings() {
                    let group_card =
                        |title: &'static str, rows: Vec<(&'static str, u8)>, cx: &App| {
                            div()
                                .flex_1()
                                .min_w(px(230.))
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
                                        .child(title),
                                )
                                .children(rows.into_iter().map(|(label, val)| {
                                    self.live_rating(label.into(), val, false, cx)
                                }))
                        };
                    let coaching = vec![
                        (self.t("Attacking", "Tấn công"), sa.attacking),
                        (self.t("Defending", "Phòng ngự"), sa.defending),
                        (self.t("Fitness", "Thể lực"), sa.fitness),
                        (self.t("Goalkeepers", "Thủ môn"), sa.goalkeepers),
                        (self.t("Mental", "Tinh thần"), sa.mental),
                        (self.t("Tactical", "Chiến thuật"), sa.tactical),
                        (self.t("Technical", "Kỹ thuật"), sa.technical),
                        (
                            self.t("Man Management", "Quản lý nhân sự"),
                            sa.man_management,
                        ),
                        (
                            self.t("Working with Youngsters", "Đào tạo trẻ"),
                            sa.working_with_youngsters,
                        ),
                        (
                            self.t("Player Coaching", "Huấn luyện cầu thủ"),
                            sa.player_coaching,
                        ),
                    ];
                    let mental = vec![
                        (self.t("Adaptability", "Thích nghi"), sa.adaptability),
                        (self.t("Determination", "Quyết tâm"), sa.determination),
                        (
                            self.t("Level of Discipline", "Kỷ luật"),
                            sa.level_of_discipline,
                        ),
                        (self.t("Motivating", "Động viên"), sa.motivating),
                        (
                            self.t("Tactical Knowledge", "Kiến thức chiến thuật"),
                            sa.tactical_knowledge,
                        ),
                    ];
                    let scouting_med = vec![
                        (
                            self.t("Judging Player Ability", "Đánh giá năng lực (JPA)"),
                            sa.judging_player_ability,
                        ),
                        (
                            self.t("Judging Player Potential", "Đánh giá tiềm năng (JPP)"),
                            sa.judging_player_potential,
                        ),
                        (self.t("Physiotherapy", "Vật lý trị liệu"), sa.physiotherapy),
                    ];
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .p_2()
                                .rounded(cx.theme().radius)
                                .bg(cx.theme().sidebar)
                                .border_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_4()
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
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_start()
                                .gap_3()
                                .child(group_card(
                                    self.t("COACHING (10)", "HUẤN LUYỆN (10)"),
                                    coaching,
                                    cx,
                                ))
                                .child(group_card(
                                    self.t("MENTAL & TACTICAL (5)", "TINH THẦN & CHIẾN THUẬT (5)"),
                                    mental,
                                    cx,
                                ))
                                .child(group_card(
                                    self.t("SCOUTING & MEDICAL (3)", "TUYỂN TRẠCH & Y TẾ (3)"),
                                    scouting_med,
                                    cx,
                                )),
                        )
                } else {
                    div().p_3().text_sm().text_color(cx.theme().muted_foreground).child(
                        if editor {
                            self.t(
                                "Staff coaching attributes unavailable for this record.",
                                "Không có dữ liệu chỉ số huấn luyện cho nhân sự này.",
                            )
                        } else {
                            self.t(
                                "Switch to Editor mode to view Staff CA/PA and 18 coaching/scouting attributes.",
                                "Chuyển sang Chế độ Editor để xem CA/PA và 18 chỉ số huấn luyện/tuyển trạch.",
                            )
                        },
                    )
                }
            }
            StaffTab::Contract => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.live_contract_slots(staff.contracts(), cx)),
            StaffTab::Career => self.staff_unknown(
                &[
                    self.t("Employment history", "Lịch sử công tác"),
                    self.t("Appointments / roles", "Chức vụ / vai trò"),
                    self.t("Honours / awards", "Danh hiệu / giải thưởng"),
                    self.t("Career record", "Thành tích sự nghiệp"),
                ],
                cx,
            ),
            StaffTab::Season => self.live_season_stats(StatKind::Staff, cx),
            StaffTab::Tactics => {
                let mut panel = div().flex().flex_col().gap_3();
                if let Some(personality) = staff.personality() {
                    let rows = [
                        (
                            self.t("Adaptability", "Thích nghi"),
                            personality.adaptability,
                        ),
                        (self.t("Ambition", "Tham vọng"), personality.ambition),
                        (self.t("Loyalty", "Trung thành"), personality.loyalty),
                        (self.t("Pressure", "Chịu áp lực"), personality.pressure),
                        (
                            self.t("Professionalism", "Chuyên nghiệp"),
                            personality.professionalism,
                        ),
                        (
                            self.t("Sportsmanship", "Tinh thần thể thao"),
                            personality.sportsmanship,
                        ),
                        (self.t("Temperament", "Kiềm chế"), personality.temperament),
                        (
                            self.t("Controversy", "Gây tranh cãi"),
                            personality.controversy,
                        ),
                    ];
                    panel = panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                                "Personality (Editor Preview)",
                                "Tính cách (Xem trước Editor)",
                            )))
                            .children(rows.into_iter().map(|(label, value)| {
                                self.live_rating(label.into(), value, false, cx)
                            })),
                    );
                }
                panel.child(self.staff_unknown(
                    &[
                        self.t("Preferred formation", "Sơ đồ ưa thích"),
                        self.t("Playing style", "Phong cách thi đấu"),
                        self.t("Tactical tendencies", "Xu hướng chiến thuật"),
                        self.t("Training preferences", "Ưu tiên huấn luyện"),
                    ],
                    cx,
                ))
            }
            StaffTab::Editor => {
                let vi = self.language == Language::Vietnamese;
                let renewal = single_linked_expiry(
                    staff.contracts(),
                    staff.club(),
                    observation.candidate_game_date(),
                )
                .and_then(|date| date.checked_add_months(chrono::Months::new(36)));
                let active_role = self.live.staff_preset_role;
                let preset_card = div()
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
                                            "Staff drafts by role",
                                            "Bản nháp theo vai trò nhân sự",
                                        ),
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(active_role.preserved_summary(vi)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        Button::new("staff-preset-max-200")
                                            .small()
                                            .primary()
                                            .label(self.t("Draft Max 200", "Tạo bản nháp Max 200"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let role = this.live.staff_preset_role;
                                                this.live.apply_staff_role_preset(uid, role);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("staff-preset-renew-3y")
                                            .small()
                                            .outline()
                                            .disabled(renewal.is_none() || self.busy)
                                            .label(
                                                self.t(
                                                    "Preview expiry +3 years",
                                                    "Thử tăng hạn 3 năm",
                                                ),
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(date) = renewal {
                                                    this.live.set_draft_text(
                                                        uid,
                                                        "contract:expiry".into(),
                                                        date.to_string(),
                                                    );
                                                    cx.notify();
                                                }
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div().flex().flex_wrap().gap_1().children(
                            StaffPresetRole::ALL
                                .into_iter()
                                .enumerate()
                                .map(|(i, role)| {
                                    let btn = Button::new(("staff-role-pick", i))
                                        .xsmall()
                                        .label(role.label(vi))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.staff_preset_role = role;
                                            cx.notify();
                                        }));
                                    if active_role == role {
                                        btn.primary()
                                    } else {
                                        btn.outline()
                                    }
                                }),
                        ),
                    )
                    .child(div().flex().flex_wrap().gap_1().children(
                        active_role.boosted_attributes().iter().map(|(k, en, vn)| {
                            let staged = self.live.draft_value(uid, k, 0);
                            let lbl = if vi { *vn } else { *en };
                            let col: Hsla = if staged == 20 {
                                cx.theme().primary
                            } else {
                                cx.theme().muted_foreground
                            };
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded_sm()
                                .bg(col.opacity(if self.dark { 0.2 } else { 0.12 }))
                                .text_xs()
                                .text_color(cx.theme().foreground)
                                .child(if staged == 20 {
                                    format!("{lbl}: 20/20")
                                } else {
                                    format!("{lbl} → 20")
                                })
                        }),
                    ));
                div().flex().flex_col().gap_2()
                .child(preset_card)
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                    "Preview expiry +3 years applies to staff with an active contract. Live staff editing is draft-only.",
                    "Thử tăng hạn 3 năm áp dụng cho nhân sự có hợp đồng đang hiệu lực. Chỉnh sửa nhân sự hiện ở chế độ xem trước bản nháp.",
                )))
                .child(div().text_sm().child(self.t("Changes stay in ManagerHub. Applying them to FM is unavailable.", "Thay đổi chỉ nằm trong ManagerHub. Chưa thể ghi vào FM.")))
                .child(self.staff_unknown(&[
                    self.t("Staff CA", "CA nhân sự"),
                    self.t("Staff PA", "PA nhân sự"),
                    self.t("Reputation", "Danh tiếng"),
                ], cx))
            }
        };
        let staff_draft_count = self.live.player_draft_count(uid);
        let header =
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    profiles::identity_surface(cx)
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
                                        .child(staff.name().to_owned()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "UID #{uid} · {}",
                                            if is_dual {
                                                self.t("Player & staff", "Cầu thủ kiêm nhân sự")
                                            } else {
                                                self.t("Staff", "Nhân sự")
                                            }
                                        )),
                                ),
                        )
                        .child(div().flex().flex_wrap().gap_2().when(is_dual, |bar| {
                            bar.child(
                                Button::new("staff-hdr-open-player")
                                    .small()
                                    .outline()
                                    .label(self.t("Player Profile", "Hồ sơ cầu thủ"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.open_player(uid);
                                        cx.notify();
                                    })),
                            )
                        })),
                )
                .when(staff_draft_count > 0, |root| {
                    let parts: Vec<String> = self
                        .live
                        .draft_edits
                        .iter()
                        .filter(|((id, _), _)| *id == uid)
                        .map(|((_, k), v)| format!("{k}={v}"))
                        .chain(
                            self.live
                                .draft_text_edits
                                .iter()
                                .filter(|((id, _), _)| *id == uid)
                                .map(|((_, k), v)| format!("{k}={v}")),
                        )
                        .take(5)
                        .collect();
                    let summary = parts.join(" · ");
                    let heading = format!(
                        "{} ({staff_draft_count}): {summary}",
                        self.t("Unsaved Staff Edits", "Thay đổi nhân sự chưa lưu")
                    );
                    root.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded(cx.theme().radius)
                            .bg(cx
                                .theme()
                                .primary
                                .opacity(if self.dark { 0.14 } else { 0.10 }))
                            .border_1()
                            .border_color(cx.theme().primary.opacity(0.6))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().primary)
                                    .child(heading),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .when(self.live.review.history.has(uid), |bar| {
                                        bar.child(self.undo_draft_button(cx))
                                    })
                                    .when(staff_draft_count > 0, |bar| {
                                        bar.child(
                                            Button::new("save-staff-drafts")
                                                .small()
                                                .primary()
                                                .label(self.t(
                                                    "Check apply status (Ctrl+S)",
                                                    "Kiểm tra khả năng ghi (Ctrl+S)",
                                                ))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.check_live_apply(cx);
                                                })),
                                        )
                                    })
                                    .child(
                                        Button::new("reset-staff-drafts")
                                            .small()
                                            .outline()
                                            .label(self.t(
                                                "Clear local overrides",
                                                "Xóa điều chỉnh cục bộ",
                                            ))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.live.clear_player_all_edits(uid);
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                })
                .child(
                    div().flex().flex_wrap().gap_1().children(
                        [
                            StaffTab::Overview,
                            StaffTab::Coaching,
                            StaffTab::Contract,
                            StaffTab::Career,
                            StaffTab::Season,
                            StaffTab::Tactics,
                            StaffTab::Editor,
                        ]
                        .into_iter()
                        .filter(|tab| *tab != StaffTab::Editor || editor)
                        .enumerate()
                        .map(|(i, tab)| {
                            let button = Button::new(("live-staff-tab", i))
                                .small()
                                .label(self.live_staff_tab_label(tab))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.stats.cancel();
                                    this.live.staff_tab = tab;
                                    if tab == StaffTab::Season {
                                        this.ensure_live_layouts(cx);
                                    }
                                    cx.notify();
                                }));
                            profiles::section_button(button, selected_tab == tab, cx)
                        }),
                    ),
                );
        profiles::profile_frame(
            "live-staff-profile",
            uid,
            selected_tab as usize,
            compact || staff_draft_count > 0,
            header,
            content,
        )
    }

    pub(super) fn live_staff(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let search = self.live.staff_search.read(cx).value().to_string();
        let mut list = div()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Staff", "Ban huấn luyện & Nhân sự")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                    "Managers, coaches, scouts, and dual Player/Staff in the loaded career.",
                    "Bao gồm HLV, trợ lý, tuyển trạch viên và cầu thủ kiêm HLV trong save đang mở.",
                )),
            )
            .child(Input::new(&self.live.staff_search).disabled(self.busy));
        if let Some(page) = roster.browse_staff(&search, self.live.staff_offset, LIVE_PAGE_SIZE) {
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
                        .id("live-staff-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|staff| {
                            let uid = staff.uid();
                            let tag = if staff.kind() == StaffKind::PlayerStaff {
                                "Dual"
                            } else {
                                "Staff"
                            };
                            Self::entity_list_row(
                                ("live-staff-row", uid as usize),
                                staff.name().to_owned(),
                                format!("{uid} · {tag}"),
                                self.live.staff_selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if !this.busy {
                                        this.live.open_staff(uid);
                                        cx.notify();
                                    }
                                },
                            ))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("live-staff-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(self.busy || offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.staff_offset = offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-staff-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(self.busy || offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.staff_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .staff_selected
            .and_then(|uid| roster.staff(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select a staff member from the list to inspect.",
                            "Chọn một nhân sự từ danh sách để xem hồ sơ.",
                        ))
                        .into_any_element()
                },
                |staff| {
                    self.live_staff_detail(observation, staff, compact, cx)
                        .into_any_element()
                },
            );
        self.live_split(list, detail, compact, cx)
    }
}
