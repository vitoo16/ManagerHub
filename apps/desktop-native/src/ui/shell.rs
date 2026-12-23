//! AppView desktop shell panes (toolbar, sidebar, roster table, inspector, and status bar).
use super::*;

impl AppView {
    pub(super) fn toolbar(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let can_open = !self.busy && !self.pending();
        let selection = self.selection.as_ref();
        let live_mode = match self.live_admission.as_ref() {
            Some(managerhub_fm_live::Admission::Observed(_)) => Some("Live Editor"),
            _ => None,
        };
        let status = selection
            .map(|s| {
                let mut items = vec![
                    self.t("Offline save", "Save ngoại tuyến").into(),
                    s.source.file_name.clone(),
                ];
                if let Some(summary) = &s.source.summary {
                    items.push(summary.game_version.clone());
                    if let Some(date) = &summary.game_date {
                        items.push(date.clone());
                    }
                }
                if let Some(language) = &s.source.language_db {
                    items.push(language.file_name.clone());
                }
                if let Some(club) = &s.context.managed_club {
                    items.push(club.name.clone());
                }
                items.join(" · ")
            })
            .unwrap_or_else(|| {
                if live_mode.is_some() {
                    self.t("Live FM2013 observation", "Quan sát FM2013 trực tiếp")
                } else {
                    self.t("No active career", "Chưa có sự nghiệp đang hoạt động")
                }
                .into()
            });
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .p_3()
            .flex_none()
            .when(compact, |bar| bar.flex_col().items_start().gap_1().p_2())
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .flex_1()
                    .when(compact, |title| title.w_full().flex_none())
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("ManagerHub"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .truncate()
                            .child(status),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(compact, |actions| actions.flex_wrap().gap_1())
                    .child(
                        Button::new("open")
                            .label(self.t("Open offline save…", "Mở save ngoại tuyến…"))
                            .disabled(!can_open)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open(false, window, cx)),
                            ),
                    )
                    .when(selection.is_some(), |row| {
                        row.child(
                            Button::new("language-db")
                                .label(self.t("Attach .dat", "Gắn .dat"))
                                .disabled(self.busy)
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.open(true, window, cx)),
                                ),
                        )
                        .child(
                            Button::new("close")
                                .label(self.t("Close save", "Đóng save"))
                                .disabled(!can_open)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(id) = this.id() {
                                        this.start(Request::Close { id }, cx);
                                    }
                                })),
                        )
                    })
                    .when(selection.is_some() || live_mode.is_some(), |row| {
                        row.child(
                            Button::new("mode")
                                .label(if selection.is_none() {
                                    live_mode.unwrap_or("Realism")
                                } else if self.editor() {
                                    "Editor"
                                } else {
                                    "Realism"
                                })
                                .disabled(selection.is_none() || self.busy)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(id) = this.id() {
                                        let mode = if this.editor() {
                                            ReadMode::Realism
                                        } else {
                                            ReadMode::Editor
                                        };
                                        this.start(Request::Mode { id, mode }, cx);
                                    }
                                })),
                        )
                    })
                    .child({
                        let library_active = self.inspection_library.view.is_some()
                            || self.player_library.view.is_some()
                            || self.historical_library.view.is_some();
                        let button = Button::new("save-library")
                            .label(if library_active {
                                self.t("Back", "Quay lại")
                            } else {
                                self.t("Library", "Thư viện")
                            })
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.appearance.open = false;
                                this.appearance.review = None;
                                if this.historical_library.view.is_some() {
                                    this.start(
                                        Request::HistoricalLibrary(
                                            crate::workspace::HistoricalAction::Close,
                                        ),
                                        cx,
                                    );
                                } else if this.player_library.view.is_some() {
                                    this.start(
                                        Request::PlayerLibrary(
                                            crate::workspace::PlayerLibraryAction::Close,
                                        ),
                                        cx,
                                    );
                                } else if this.inspection_library.view.is_some() {
                                    this.inspection_library = Default::default();
                                    cx.notify();
                                } else {
                                    this.start(
                                        Request::Inspections(
                                            crate::workspace::InspectionAction::Read,
                                        ),
                                        cx,
                                    );
                                }
                            }));
                        if library_active {
                            button.primary()
                        } else {
                            button
                        }
                    })
                    .child(
                        Button::new("theme")
                            .label(if self.dark {
                                self.t("Light", "Sáng")
                            } else {
                                self.t("Dark", "Tối")
                            })
                            .disabled(self.busy || self.preferences.is_none())
                            .on_click(
                                cx.listener(|this, _, _, cx| this.change_preferences(true, cx)),
                            ),
                    )
                    .child(
                        Button::new("language")
                            .label(match self.language {
                                Language::English => "VI",
                                Language::Vietnamese => "EN",
                            })
                            .disabled(self.busy || self.preferences.is_none())
                            .on_click(
                                cx.listener(|this, _, _, cx| this.change_preferences(false, cx)),
                            ),
                    )
                    .child({
                        let button = Button::new("appearance-backup")
                            .label(self.t("Appearance", "Giao diện"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.appearance.open = !this.appearance.open;
                                this.appearance.review = None;
                                cx.notify();
                            }));
                        if self.appearance.open {
                            button.primary()
                        } else {
                            button
                        }
                    })
                    .when(self.preferences.is_none() && !self.busy, |row| {
                        row.child(
                            Button::new("reload-settings")
                                .small()
                                .label(self.t("Reload settings", "Tải lại thiết lập"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start(Request::ReadPreferences, cx)
                                })),
                        )
                    }),
            )
    }
    pub(super) fn sidebar(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("offline-navigation")
            .w_48()
            .when(compact, |panel| panel.w(px(152.)).p_2())
            .flex_none()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .p_3()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("DATABASE", "CƠ SỞ DỮ LIỆU")),
            )
            .children(KINDS.into_iter().enumerate().map(|(index, kind)| {
                let button = Button::new(("kind", index))
                    .label(self.language.kind(kind))
                    .disabled(self.selection.is_none() || self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.browse_kind(kind, this.query.clone(), 0, cx);
                    }));
                if self.kind == kind
                    && self.planning.is_none()
                    && self.matchday.is_none()
                    && !self.scout.visible
                    && self.development.is_none()
                    && self.squad.is_none()
                    && self.mass.is_none()
                    && self.draft_page.is_none()
                {
                    button.primary()
                } else {
                    button.ghost()
                }
            }))
            .when(self.editor(), |nav| {
                nav.child(
                    div()
                        .mt_3()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t("EDITOR", "BIÊN TẬP")),
                )
                .child({
                    let button = Button::new("mass-editor")
                        .label(self.t("Mass Edit", "Sửa hàng loạt"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_mass(MassMode::Quick, window, cx)
                        }));
                    if self.mass.is_some() {
                        button.primary()
                    } else {
                        button.ghost()
                    }
                })
                .child({
                    let button = Button::new("draft-review")
                        .label(self.t("Draft review", "Xem bản nháp"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| this.open_draft_review(0, cx)));
                    if self.draft_page.is_some() {
                        button.primary()
                    } else {
                        button.ghost()
                    }
                })
            })
            .child(
                div()
                    .mt_4()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("PLANNING", "LẬP KẾ HOẠCH")),
            )
            .child({
                let button = Button::new("scout-workspace")
                    .label(self.t("Scouting", "Tuyển trạch"))
                    .disabled(self.busy || self.selection.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.open_scout(cx)));
                if self.scout.visible {
                    button.primary()
                } else {
                    button.ghost()
                }
            })
            .child({
                let button = Button::new("club-planning")
                    .label(self.t("Club Planning", "Kế hoạch CLB"))
                    .disabled(
                        self.busy
                            || self
                                .selection
                                .as_ref()
                                .is_none_or(|s| s.context.managed_club.is_none()),
                    )
                    .on_click(
                        cx.listener(|this, _, window, cx| this.open_club_planning(window, cx)),
                    );
                if self.planning.is_some() {
                    button.primary()
                } else {
                    button.ghost()
                }
            })
            .child({
                let button = Button::new("matchday-workspace")
                    .label(self.t("Matchday & staff", "Trận đấu & ban huấn luyện"))
                    .disabled(
                        self.busy
                            || self
                                .selection
                                .as_ref()
                                .is_none_or(|s| s.context.managed_club.is_none()),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.open_matchday(window, cx)));
                if self.matchday.is_some() {
                    button.primary()
                } else {
                    button.ghost()
                }
            })
            .child({
                let button = Button::new("squad-planner")
                    .label(self.t("Squad Planner", "Xếp đội hình"))
                    .disabled(
                        self.busy
                            || self
                                .selection
                                .as_ref()
                                .is_none_or(|s| s.context.managed_club.is_none()),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.recalculate_squad(cx);
                    }));
                if self.squad.is_some() {
                    button.primary()
                } else {
                    button.ghost()
                }
            })
            .when(
                self.squad.is_none() && self.squad_controls.has_constraints(),
                |nav| {
                    nav.child(
                        Button::new("squad-reset-outside")
                            .outline()
                            .small()
                            .label(self.t("Clear A/B constraints", "Xóa ràng buộc A/B"))
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|this, _, _, cx| this.reset_squad_constraints(cx)),
                            ),
                    )
                },
            )
            .when(
                self.selection
                    .as_ref()
                    .is_some_and(|s| s.context.managed_club.is_none()),
                |this| {
                    this.child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "Select your club in Clubs first.",
                                "Chọn CLB quản lý trong mục Câu lạc bộ trước.",
                            )),
                    )
                },
            )
            .child(
                div()
                    .mt_4()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "One local save · Original read-only",
                        "Một save cục bộ · Tệp gốc chỉ đọc",
                    )),
            )
    }
    pub(super) fn roster(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.total;
        let start = if total == 0 { 0 } else { self.offset + 1 };
        let end = (self.offset + PAGE_SIZE).min(total);
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.language.kind(self.kind)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{start}–{end} / {total}")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(
                        Input::new(&self.search).disabled(self.busy || self.selection.is_none()),
                    ))
                    .child(
                        Button::new("search")
                            .label(self.t("Search", "Tìm kiếm"))
                            .disabled(self.selection.is_none() || self.busy)
                            .on_click(cx.listener(|this, _, _, cx| this.search(cx))),
                    )
                    .child(
                        Button::new("sort")
                            .label(match self.sort {
                                IdentitySort::UidAsc => "UID ↑",
                                IdentitySort::UidDesc => "UID ↓",
                                IdentitySort::NameAsc => "A–Z",
                                IdentitySort::NameDesc => "Z–A",
                            })
                            .disabled(self.selection.is_none() || self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sort = match this.sort {
                                    IdentitySort::UidAsc => IdentitySort::UidDesc,
                                    IdentitySort::UidDesc => IdentitySort::NameAsc,
                                    IdentitySort::NameAsc => IdentitySort::NameDesc,
                                    IdentitySort::NameDesc => IdentitySort::UidAsc,
                                };
                                this.search(cx);
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .child(DataTable::new(&self.table)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("prev")
                            .label(self.t("Previous", "Trang trước"))
                            .disabled(self.offset == 0 || self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.browse(this.offset.saturating_sub(PAGE_SIZE), cx)
                            })),
                    )
                    .child(
                        Button::new("next")
                            .label(self.t("Next", "Trang sau"))
                            .disabled(end >= total || self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.browse(this.offset + PAGE_SIZE, cx)
                            })),
                    )
                    .child(
                        Button::new("inspect")
                            .primary()
                            .label(self.t("Inspect selected", "Xem bản ghi"))
                            .disabled(
                                self.busy
                                    || self.selection.is_none()
                                    || self.table.read(cx).selected_row().is_none(),
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.inspect(cx))),
                    ),
            )
    }
    pub(super) fn inspector(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let mut panel = div()
            .w_96()
            .when(compact, |panel| panel.w(px(310.)).min_w_0())
            .flex_none()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .border_l_1()
            .border_color(theme.border);
        let Some(inspection) = self.inspection.as_ref() else {
            return panel
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Record details", "Chi tiết bản ghi")),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(self.t(
                            "Select a row, then inspect it.",
                            "Chọn một dòng rồi xem chi tiết.",
                        )),
                );
        };
        let name = self.details.name.clone();
        panel = panel
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "UID {} · {}",
                        self.details.uid,
                        if self.editor() { "Editor" } else { "Realism" }
                    )),
            );
        if self.kind == EntityKind::Club
            && let Ok(uid) = self.details.uid.parse::<i32>()
        {
            let managed = self
                .selection
                .as_ref()
                .and_then(|s| s.context.managed_club.as_ref())
                .is_some_and(|club| club.uid == uid);
            panel = panel.child(
                Button::new("managed-club")
                    .label(if managed {
                        self.t("Clear managed club", "Bỏ CLB quản lý")
                    } else {
                        self.t("Set managed club", "Chọn CLB quản lý")
                    })
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(id) = this.id() {
                            this.start(
                                Request::ManagedClub {
                                    id,
                                    uid: (!managed).then_some(uid),
                                },
                                cx,
                            );
                        }
                    })),
            );
        }
        if inspection.roles.is_some() {
            panel = panel.child(
                Button::new("scout-add-player")
                    .outline()
                    .label(self.t(
                        "Add to scouting shortlist",
                        "Thêm vào danh sách tuyển trạch",
                    ))
                    .disabled(self.busy || self.scout.at_limit())
                    .on_click(cx.listener(|this, _, _, cx| this.add_scout_player(cx))),
            );
        }
        if inspection.roles.is_some() {
            panel = panel.child(
                Button::new("development-open")
                    .label(self.t("Player Development", "Phát triển cầu thủ"))
                    .outline()
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.open_development(window, cx))),
            );
        }
        let mut sections = ProfileSection::ORDER
            .map(|group| {
                let label = match group {
                    ProfileSection::Overview => self.t("Info", "Thông tin"),
                    ProfileSection::Attributes if self.kind == EntityKind::Staff => {
                        self.t("Coaching", "Huấn luyện")
                    }
                    ProfileSection::Attributes => self.t("Attributes", "Chỉ số"),
                    ProfileSection::Positions => self.t("Positions", "Vị trí"),
                    ProfileSection::Contract => self.t("Contract", "Hợp đồng"),
                    ProfileSection::International => self.t("International", "Đội tuyển"),
                    ProfileSection::Roster => self.t("Roster counts", "Số nhân sự"),
                    ProfileSection::Finance => self.t("Finance", "Tài chính"),
                    ProfileSection::Facilities => self.t("Facilities", "Cơ sở vật chất"),
                    ProfileSection::Capacity => self.t("Capacity", "Sức chứa"),
                    ProfileSection::Location => self.t("Location", "Vị trí địa lý"),
                    ProfileSection::Restricted => self.t("Editor data", "Dữ liệu Editor"),
                };
                (Section::Profile(group), label)
            })
            .to_vec();
        sections.extend([
            (Section::Roles, self.t("Roles", "Vai trò")),
            (Section::Ability, self.t("Ability", "Năng lực")),
            (Section::Draft, self.t("Draft", "Bản nháp")),
            (Section::Presets, self.t("Presets", "Thiết lập sẵn")),
        ]);
        panel = panel.child(
            div().flex().flex_wrap().gap_1().children(
                sections
                    .into_iter()
                    .enumerate()
                    .filter(|(_, (section, _))| match section {
                        Section::Roles => inspection.roles.is_some(),
                        Section::Ability => inspection.ability.is_some(),
                        Section::Draft => inspection.drafts.is_some(),
                        Section::Presets => inspection.drafts.as_ref().is_some_and(|fields| {
                            matches!(fields.kind, DraftEntity::Player | DraftEntity::Club)
                        }),
                        Section::Profile(ProfileSection::Overview) => true,
                        Section::Profile(group) => !self.details.rows(*group).is_empty(),
                    })
                    .map(|(index, (section, label))| {
                        let b = Button::new(("section", index))
                            .small()
                            .label(label)
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.section != section {
                                    this.clear_preview();
                                }
                                this.section = section;
                                cx.notify();
                            }));
                        if self.section == section {
                            b.primary()
                        } else {
                            b.ghost()
                        }
                    }),
            ),
        );
        let mut content = div()
            .id("detail-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2();
        match self.section {
            Section::Profile(group) => {
                let rows = self.details.rows(group);
                let vietnamese = matches!(self.language, Language::Vietnamese);
                if group == ProfileSection::International {
                    content =
                        content.child(div().text_sm().text_color(theme.muted_foreground).child(
                            self.t(
                                "International career totals; not club-season statistics.",
                                "Tổng thành tích đội tuyển; không phải thống kê mùa giải CLB.",
                            ),
                        ));
                }
                content = content.children(rows.iter().map(|row| {
                    let color = row.tier.map(|tier| {
                        rgb(if self.dark {
                            DARK_TIERS[tier]
                        } else {
                            LIGHT_TIERS[tier]
                        })
                        .into()
                    });
                    colored_property(row.label(vietnamese), row.value(vietnamese), color, cx)
                }));
            }
            Section::Roles => {
                if let Some(roles) = &inspection.roles {
                    content =
                        content
                            .child(div().text_sm().text_color(theme.muted_foreground).child(
                                self.t(
                                    "Derived role-fit · coverage",
                                    "Độ phù hợp ước tính · độ phủ",
                                ),
                            ))
                            .children(roles.roles.iter().map(|role| {
                                property(
                                    role.title.to_owned(),
                                    format!(
                                        "{} · {:.0}%",
                                        role.score
                                            .map(|score| score.to_string())
                                            .unwrap_or_else(|| "—".into()),
                                        role.coverage * 100.0
                                    ),
                                    cx,
                                )
                            }));
                }
            }
            Section::Ability => {
                if let Some(ability) = &inspection.ability {
                    content = content.child(div().text_sm().text_color(theme.muted_foreground).child(self.t("Editor only · Advisory RCA, never auto-matched or certified for writing.", "Chỉ Editor · RCA tham khảo, không tự cân bằng hay được chứng nhận ghi.")));
                    for (label, snapshot) in [
                        (self.t("Source", "Nguồn"), Some(&ability.source)),
                        (
                            self.t("Applied draft", "Bản nháp đã áp dụng"),
                            ability.draft.as_ref(),
                        ),
                    ] {
                        if let Some(snapshot) = snapshot {
                            let local_value = |v: Option<u16>| {
                                v.map(|n| n.to_string()).unwrap_or_else(|| "—".into())
                            };
                            let values = [
                                ("CA", local_value(snapshot.ca)),
                                ("PA", local_value(snapshot.pa)),
                                (
                                    self.t("Remaining potential", "Tiềm năng còn lại"),
                                    snapshot
                                        .remaining_potential
                                        .map(|n| n.to_string())
                                        .unwrap_or_else(|| "—".into()),
                                ),
                                (
                                    self.t("Advisory RCA", "RCA tham khảo"),
                                    local_value(snapshot.advisory_rca),
                                ),
                                (
                                    self.t("Position", "Vị trí"),
                                    snapshot
                                        .rca_diagnostics
                                        .selected_position
                                        .unwrap_or("—")
                                        .into(),
                                ),
                                (
                                    self.t("Weight coverage", "Độ phủ trọng số"),
                                    format!(
                                        "{:.0}%",
                                        snapshot.rca_diagnostics.observed_weight_coverage * 100.0
                                    ),
                                ),
                                (
                                    self.t("Diagnostic status", "Trạng thái phân tích"),
                                    snapshot.rca_diagnostics.status.into(),
                                ),
                            ];
                            content = content
                                .child(
                                    div()
                                        .mt_2()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(label),
                                )
                                .children(
                                    values.into_iter().map(|(k, v)| property(k.into(), v, cx)),
                                );
                        }
                    }
                }
            }
            Section::Presets => {
                if let Some(fields) = &inspection.drafts {
                    content = content.child(self.preset_panel(fields.kind, fields.uid, cx));
                }
            }
            Section::Draft => {
                if let Some(fields) = &inspection.drafts {
                    content = content.child(self.draft_fields_panel(fields, cx));
                }
            }
        }
        panel.child(content)
    }
    pub(super) fn status(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let status = if let Some(error) = &self.error {
            error.clone()
        } else if self.busy {
            self.t("Working…", "Đang xử lý…").into()
        } else if let Some(notice) = &self.notice {
            notice.clone()
        } else if self.pending() {
            self.t(
                "Pending draft · original unchanged",
                "Có bản nháp · tệp gốc không đổi",
            )
            .into()
        } else {
            self.t(
                "Local only · Original save protected",
                "Cục bộ · Tệp save gốc được bảo vệ",
            )
            .into()
        };
        let draft = self.selection.as_ref().and_then(|s| s.draft.as_ref());
        div()
            .flex()
            .items_center()
            .gap_2()
            .p_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .text_color(if self.error.is_some() {
                        cx.theme().danger
                    } else {
                        cx.theme().muted_foreground
                    })
                    .child(status),
            )
            .when(
                self.busy && self.cancellable && self.cancel.is_some(),
                |this| {
                    this.child(
                        Button::new("cancel")
                            .small()
                            .label(self.t("Cancel", "Hủy"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(cancel) = &this.cancel {
                                    cancel.store(true, Ordering::Release);
                                }
                                cx.notify();
                            })),
                    )
                },
            )
            .when(self.editor(), |this| {
                this.child(
                    Button::new("undo")
                        .small()
                        .label(self.t("Undo", "Hoàn tác"))
                        .disabled(self.busy || draft.is_none_or(|d| d.undo_count == 0))
                        .on_click(
                            cx.listener(|this, _, _, cx| this.history(DraftAction::Undo, cx)),
                        ),
                )
                .child(
                    Button::new("redo")
                        .small()
                        .label(self.t("Redo", "Làm lại"))
                        .disabled(self.busy || draft.is_none_or(|d| d.redo_count == 0))
                        .on_click(
                            cx.listener(|this, _, _, cx| this.history(DraftAction::Redo, cx)),
                        ),
                )
                .child(
                    Button::new("discard")
                        .small()
                        .danger()
                        .label(if self.confirm_discard {
                            self.t("Confirm discard", "Xác nhận bỏ")
                        } else {
                            self.t("Discard drafts…", "Bỏ bản nháp…")
                        })
                        .disabled(self.busy || !self.pending())
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.confirm_discard {
                                this.history(DraftAction::Discard, cx);
                            } else {
                                this.confirm_discard = true;
                                cx.notify();
                            }
                        })),
                )
                .when(self.confirm_discard, |this| {
                    this.child(
                        Button::new("cancel-discard")
                            .small()
                            .label(self.t("Keep drafts", "Giữ bản nháp"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.confirm_discard = false;
                                cx.notify();
                            })),
                    )
                })
            })
    }
}
