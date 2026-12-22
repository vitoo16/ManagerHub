//! Observed Staff (standalone ACTUAL_NON_PLAYER + dual PlayerStaff).
use super::*;
use managerhub_fm_live::{StaffFacet, StaffKind};

impl AppView {
    fn live_staff_tab_label(&self, tab: StaffTab) -> &'static str {
        match tab {
            StaffTab::Overview => self.t("Overview", "Tổng quan"),
            StaffTab::Coaching => self.t("Coaching", "Năng lực"),
            StaffTab::Contract => self.t("Contract", "Hợp đồng"),
            StaffTab::Career => self.t("Career", "Sự nghiệp"),
            StaffTab::Season => self.t("Season Stats", "Thống kê mùa"),
            StaffTab::Tactics => self.t("Tactics", "Chiến thuật"),
            StaffTab::Editor => self.t("Editor", "Chỉnh sửa"),
        }
    }

    fn staff_unknown(&self, labels: &[&'static str], cx: &App) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Staff-specific fields have not been decoded from this build.",
                        "Chưa giải mã các trường riêng của nhân sự trong build này.",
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
                let mut panel = div().flex().flex_col().gap_2()
                    .child(property("UID".into(), uid.to_string(), cx))
                    .child(property(
                        self.t("Native class", "Lớp native").into(),
                        if is_dual {
                            "PlayerStaff (Dual)".into()
                        } else {
                            self.t("Standalone Staff", "Nhân sự độc lập").into()
                        },
                        cx,
                    ))
                    .child(property(self.t("First contract's team → club", "Đội từ hợp đồng đầu tiên → CLB").into(), club_text, cx))
                    .child(div().text_sm().child(self.t(
                        "This club link is not a verified staff employer or current coaching appointment.",
                        "Liên kết CLB này không xác minh nơi làm việc hay chức vụ huấn luyện hiện tại.")))
                    .when(is_dual, |panel| {
                        panel.child(Button::new("staff-open-player").small().outline().label(self.t("Open player facet", "Mở hồ sơ cầu thủ"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| { this.live.open_player(uid); cx.notify(); })))
                    });
                if let Some(link) = staff.club() {
                    let club_uid = link.club().uid();
                    if roster.clubs().club(club_uid).is_some_and(|club| club.club() == link.club()) {
                        panel = panel.child(Button::new("staff-open-linked-club").small().outline()
                            .label(self.t("Open linked club", "Mở CLB liên kết"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.open_club(club_uid); cx.notify();
                            })));
                    }
                }
                if editor {
                    panel = panel
                        .child(property(self.t("Birth date", "Ngày sinh").into(), staff.birth_date().map(|d| d.to_string()).unwrap_or_else(|| self.missing_live().into()), cx))
                        .child(property(self.t("Age (calendar, observed date)", "Tuổi (lịch, ngày quan sát)").into(), staff.calendar_age(observation.candidate_game_date()).map(|a| a.to_string()).unwrap_or_else(|| self.missing_live().into()), cx))
                        .child(property(self.t("Primary nation link", "Liên kết quốc gia chính").into(), staff.primary_nation().map(|n| format!("{} · UID {}", n.name(), n.uid())).unwrap_or_else(|| self.missing_live().into()), cx));
                } else {
                    panel = panel.child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                        "Exact biography is withheld in public inspection until manager visibility is verified.",
                        "Ẩn thông tin tiểu sử chính xác khi quan sát công khai cho đến khi xác minh quyền quan sát của HLV.")));
                }
                panel.child(self.staff_unknown(&[
                    self.t("Current job / employer", "Chức vụ / nơi làm việc hiện tại"),
                    self.t("Preferred roles", "Vai trò ưa thích"),
                    self.t("Qualifications", "Bằng cấp"),
                ], cx))
            }
            StaffTab::Coaching => div().flex().flex_col().gap_3()
                .child(div().text_sm().child(self.t("No player attributes are reused as staff attributes.", "Không dùng chỉ số cầu thủ làm chỉ số nhân sự.")))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Coaching", "Huấn luyện")))
                .child(self.staff_unknown(&[
                    self.t("Attacking", "Tấn công"), self.t("Defending", "Phòng ngự"),
                    self.t("Fitness", "Thể lực"), self.t("Goalkeepers", "Thủ môn"),
                    self.t("Tactical", "Chiến thuật"), self.t("Technical", "Kỹ thuật"),
                    self.t("Mental", "Tinh thần"), self.t("Working with youngsters", "Đào tạo trẻ"),
                ], cx))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Management & recruitment", "Quản lý & tuyển trạch")))
                .child(self.staff_unknown(&[
                    self.t("Judging player ability", "Đánh giá năng lực"), self.t("Judging player potential", "Đánh giá tiềm năng"),
                    self.t("People management", "Quản lý nhân sự"), self.t("Discipline", "Kỷ luật"),
                    self.t("Motivation", "Động viên"), self.t("Tactical knowledge", "Kiến thức chiến thuật"),
                    self.t("Physiotherapy", "Vật lý trị liệu"),
                ], cx)),
            StaffTab::Contract => div().flex().flex_col().gap_3()
                .child(div().text_sm().child(self.t(
                    "These native slots belong to the shared person. No slot is classified as a staff job or a player contract.",
                    "Các bản ghi native thuộc danh tính dùng chung. Chưa phân loại bản ghi nào là hợp đồng nhân sự hay cầu thủ.")))
                .child(self.live_contract_slots(staff.contracts(), cx))
                .child(self.staff_unknown(&[
                    self.t("Staff job and employer", "Chức vụ và nơi làm việc"),
                    self.t("Contract type / status", "Loại / trạng thái hợp đồng"),
                    self.t("Salary / currency / frequency", "Lương / tiền tệ / kỳ trả"),
                    self.t("Staff-specific start / expiry", "Ngày bắt đầu / hết hạn riêng nhân sự"),
                    self.t("Terms / clauses / bonuses", "Điều khoản / thưởng"),
                ], cx)),
            StaffTab::Career => self.staff_unknown(&[
                self.t("Employment history", "Lịch sử công tác"),
                self.t("Appointments / roles", "Chức vụ / vai trò"),
                self.t("Honours / awards", "Danh hiệu / giải thưởng"),
                self.t("Career record", "Thành tích sự nghiệp"),
            ], cx),
            StaffTab::Season => self.live_season_stats(StatKind::Staff, cx),
            StaffTab::Tactics => {
                let mut panel = div().flex().flex_col().gap_3();
                if let Some(personality) = staff.personality() {
                    let rows = [
                        (self.t("Adaptability", "Thích nghi"), personality.adaptability),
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
                        (self.t("Controversy", "Gây tranh cãi"), personality.controversy),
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
                panel.child(self.staff_unknown(&[
                    self.t("Preferred formation", "Sơ đồ ưa thích"),
                    self.t("Playing style", "Phong cách thi đấu"),
                    self.t("Tactical tendencies", "Xu hướng chiến thuật"),
                    self.t("Training preferences", "Ưu tiên huấn luyện"),
                ], cx))
            }
            StaffTab::Editor => {
                let vi = self.language == Language::Vietnamese;
                let renewal = single_linked_expiry(
                    staff.contracts(), staff.club(), observation.candidate_game_date(),
                ).and_then(|date| date.checked_add_months(chrono::Months::new(36)));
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
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(self.t(
                                                "Staff drafts by role",
                                                "Bản nháp theo vai trò nhân sự",
                                            )),
                                    )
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
                                            .label(self.t("Preview expiry +3 years", "Thử tăng hạn 3 năm"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(date) = renewal {
                                                    this.live.set_draft_text(uid, "contract:expiry".into(), date.to_string());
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
                    "Expiry preview requires one linked active record. Its contract type is unverified.",
                    "Chỉ thử gia hạn khi có một bản ghi còn hạn khớp CLB. Loại hợp đồng chưa được xác minh.",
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
        let mut list = div().min_h_0().flex().flex_col().gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Observed staff", "Nhân sự quan sát được")))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Standalone staff and dual PlayerStaff records found in this capture. Coaching attributes and staff CA/PA remain unread.",
                "Gồm nhân sự độc lập và nhân sự kép PlayerStaff trong lượt quan sát. Chưa giải mã chỉ số huấn luyện và CA/PA nhân sự.")))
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
                            "Select an observed staff member to inspect.",
                            "Chọn một nhân sự quan sát được để xem hồ sơ.",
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
