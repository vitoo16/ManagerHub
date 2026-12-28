//! AppView desktop shell panes (toolbar, sidebar, roster table, inspector, and status bar).
use super::*;

impl AppView {
    pub(super) fn toolbar(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let can_open = !self.busy && !self.pending();
        let selection = self.selection.as_ref();
        let live_obs = match self.live_admission.as_ref() {
            Some(managerhub_fm_live::Admission::Observed(obs))
                if !obs.ticket().expired() && self.live.stale.is_none() =>
            {
                Some(obs.as_ref())
            }
            _ => None,
        };
        let is_live_connected = selection.is_none() && live_obs.is_some();
        let library_active = self.inspection_library.view.is_some()
            || self.player_library.view.is_some()
            || self.historical_library.view.is_some();

        let active_manager_pill = live_obs.and_then(|obs| {
            let roster = obs.roster();
            let humans = roster.human_managers();
            let h = humans.get(
                self.live
                    .personal_manager_index
                    .min(humans.len().saturating_sub(1)),
            )?;
            Some(match h.club() {
                Some(c) => format!("{} · {}", h.name(), c.club().name()),
                None => h.name().to_owned(),
            })
        });

        let offline_status = selection.map(|s| {
            let mut items = vec![
                self.t("Offline", "Ngoại tuyến").into(),
                s.source.file_name.clone(),
            ];
            if let Some(summary) = &s.source.summary
                && let Some(date) = &summary.game_date
            {
                items.push(date.clone());
            }
            if let Some(club) = &s.context.managed_club {
                items.push(club.name.clone());
            }
            items.join(" · ")
        });

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_4()
            .py_2()
            .h(px(46.))
            .flex_none()
            .bg(cx.theme().sidebar)
            .when(compact, |bar| {
                bar.h_auto().flex_col().items_start().gap_1().p_2()
            })
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .flex_1()
                    .when(compact, |title| title.w_full().flex_none())
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(
                                if is_live_connected {
                                    cx.theme().primary
                                } else {
                                    cx.theme().muted_foreground.opacity(0.45)
                                },
                            ))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .child("ManagerHub"),
                            ),
                    )
                    .when_some(live_obs, |row, obs| {
                        row.child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded_sm()
                                .bg(cx
                                    .theme()
                                    .primary
                                    .opacity(if self.dark { 0.16 } else { 0.12 }))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().primary)
                                .child(format!("FM2013 · {}", obs.candidate_game_date())),
                        )
                        .when_some(active_manager_pill, |r, badge| {
                            r.child(
                                Button::new("header-manager-badge")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::CircleUser)
                                    .label(badge)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.object = crate::ui::live::LiveObject::Personal;
                                        cx.notify();
                                    })),
                            )
                        })
                    })
                    .when_some(offline_status, |row, text| {
                        row.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .child(text),
                        )
                    })
                    .when(live_obs.is_none() && selection.is_none(), |row| {
                        row.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("Ready for FM2013", "Sẵn sàng kết nối FM2013")),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(compact, |actions| actions.flex_wrap().gap_1())
                    .when_some(live_obs.map(|obs| obs.ticket().clone()), |bar, ticket| {
                        let show_list_toggle = !compact
                            && !matches!(
                                self.live.object,
                                crate::ui::live::LiveObject::Personal
                                    | crate::ui::live::LiveObject::Recruitment
                                    | crate::ui::live::LiveObject::Dashboard
                            );
                        let collapsed = self.live.list_collapsed;
                        let undo_count = self
                            .live
                            .audit_log
                            .active_count_for_generation(ticket.generation());
                        bar.child(
                            Button::new("topbar-quick-search")
                                .xsmall()
                                .outline()
                                .icon(IconName::Search)
                                .label(self.t("Search (Ctrl+K)", "Tìm nhanh (Ctrl+K)"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.live.quick_search.toggle(window, cx);
                                    cx.notify();
                                })),
                        )
                        .child({
                            let btn = Button::new("topbar-audit-history")
                                .xsmall()
                                .icon(IconName::Undo2)
                                .label(if undo_count > 0 {
                                    format!("{} ({undo_count})", self.t("History", "Lịch sử"))
                                } else {
                                    self.t("History", "Lịch sử").to_owned()
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.audit_log.toggle();
                                    cx.notify();
                                }));
                            if undo_count > 0 || self.live.audit_log.open {
                                btn.outline()
                            } else {
                                btn.ghost()
                            }
                        })
                        .child({
                            let hud_on = self.live.matchday_hud;
                            let btn = Button::new("topbar-matchday-hud")
                                .xsmall()
                                .icon(IconName::Heart)
                                .label(if hud_on {
                                    self.t("Exit HUD", "Thoát HUD")
                                } else {
                                    self.t("Matchday HUD", "HUD Trận đấu")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.toggle_matchday_hud();
                                    cx.notify();
                                }));
                            if hud_on { btn.primary() } else { btn.outline() }
                        })
                        .when(show_list_toggle, |b| {
                            b.child(
                                Button::new("live-toggle-list-sidebar")
                                    .xsmall()
                                    .ghost()
                                    .icon(if collapsed {
                                        IconName::PanelLeftOpen
                                    } else {
                                        IconName::PanelLeftClose
                                    })
                                    .label(if collapsed {
                                        self.t("Show list", "Hiện DS")
                                    } else {
                                        self.t("Focus", "Thu gọn")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.list_collapsed = !this.live.list_collapsed;
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            Button::new("refresh-live")
                                .xsmall()
                                .outline()
                                .icon(IconName::RefreshCw)
                                .label(self.t("Refresh", "Làm mới"))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.start(Request::RefreshLive(ticket.clone()), cx);
                                })),
                        )
                    })
                    .when(!is_live_connected || library_active, |row| {
                        row.child(
                            Button::new("open")
                                .xsmall()
                                .ghost()
                                .icon(IconName::FolderOpen)
                                .label(self.t("Open offline save…", "Mở save ngoại tuyến…"))
                                .disabled(!can_open)
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.open(false, window, cx)),
                                ),
                        )
                    })
                    .when(selection.is_some(), |row| {
                        row.child(
                            Button::new("language-db")
                                .xsmall()
                                .ghost()
                                .label(self.t("Attach .dat", "Gắn .dat"))
                                .disabled(self.busy)
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.open(true, window, cx)),
                                ),
                        )
                        .child(
                            Button::new("close")
                                .xsmall()
                                .ghost()
                                .label(self.t("Close save", "Đóng save"))
                                .disabled(!can_open)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(id) = this.id() {
                                        this.start(Request::Close { id }, cx);
                                    }
                                })),
                        )
                        .child(
                            Button::new("mode")
                                .xsmall()
                                .outline()
                                .label(if self.editor() { "Editor" } else { "Realism" })
                                .disabled(self.busy)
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
                    .when(!is_live_connected || library_active, |row| {
                        let button = Button::new("save-library")
                            .xsmall()
                            .icon(IconName::BookOpen)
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
                        row.child(if library_active {
                            button.primary()
                        } else {
                            button.ghost()
                        })
                    })
                    .child(
                        Button::new("theme")
                            .xsmall()
                            .ghost()
                            .icon(if self.dark {
                                IconName::Sun
                            } else {
                                IconName::Moon
                            })
                            .tooltip(if self.dark {
                                self.t("Switch to Light mode", "Chuyển sang giao diện Sáng")
                            } else {
                                self.t("Switch to Dark mode", "Chuyển sang giao diện Tối")
                            })
                            .disabled(self.busy || self.preferences.is_none())
                            .on_click(
                                cx.listener(|this, _, _, cx| this.change_preferences(true, cx)),
                            ),
                    )
                    .child(
                        Button::new("language")
                            .xsmall()
                            .ghost()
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
                            .xsmall()
                            .icon(IconName::Settings)
                            .tooltip(self.t("Appearance & Backups", "Giao diện & Sao lưu"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.appearance.open = !this.appearance.open;
                                this.appearance.review = None;
                                cx.notify();
                            }));
                        if self.appearance.open {
                            button.primary()
                        } else {
                            button.ghost()
                        }
                    })
                    .when(self.preferences.is_none() && !self.busy, |row| {
                        row.child(
                            Button::new("reload-settings")
                                .xsmall()
                                .ghost()
                                .label(self.t("Reload", "Tải lại"))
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
