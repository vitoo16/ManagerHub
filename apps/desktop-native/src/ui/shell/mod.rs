//! AppView desktop shell panes (toolbar, sidebar, roster table, inspector, and status bar).
mod inspector;

use super::*;

impl AppView {
    pub(in crate::ui) fn toolbar(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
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
                    .child(brand::brand_topbar_lockup(is_live_connected, cx))
                    .when_some(live_obs, |row, obs| {
                        let switcher_label = format!(
                            "{} · {} ▾",
                            obs.edition().short_name(),
                            obs.candidate_game_date()
                        );
                        row.child(
                            Button::new("header-switch-game")
                                .xsmall()
                                .outline()
                                .label(switcher_label)
                                .tooltip(self.t(
                                    "Switch between running FM2013 / FM2026 saves or disconnect",
                                    "Chuyển đổi giữa các game/save FM2013 & FM2026 đang mở hoặc ngắt kết nối",
                                ))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_game_switcher(cx);
                                })),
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
                                .child(self.t(
                                    "Ready for FM2013 / FM2026",
                                    "Sẵn sàng kết nối FM2013 / FM2026",
                                )),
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
                                    | crate::ui::live::LiveObject::Assistant
                                    | crate::ui::live::LiveObject::Dashboard
                            );
                        let collapsed = self.live.list_collapsed;
                        let undo_count = self
                            .live
                            .audit_log
                            .active_count_for_generation(ticket.generation());
                        let freeze_count = self.live.active_freeze_count();
                        let guard_on = self.live.is_matchday_guard_enabled();
                        bar.child(
                            Button::new("topbar-quick-search")
                                .xsmall()
                                .outline()
                                .icon(IconName::Search)
                                .label(self.t("Search (Ctrl+K)", "Tìm nhanh (Ctrl+K)"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.live.toggle_quick_search(window, cx);
                                    cx.notify();
                                })),
                        )
                        .when(freeze_count > 0 || guard_on, |b| {
                            let label = match (freeze_count, guard_on) {
                                (n, true) if n > 0 => {
                                    format!("❄ {n} · {}", self.t("Guard", "Giữ 100%"))
                                }
                                (n, false) => format!("❄ {n} {}", self.t("Frozen", "Khóa")),
                                (0, true) => format!("❄ {}", self.t("Guard ON", "Giữ 100%: BẬT")),
                                _ => String::new(),
                            };
                            b.child(
                                Button::new("topbar-freeze-status")
                                    .xsmall()
                                    .primary()
                                    .label(label)
                                    .tooltip(self.t(
                                        "Active background live freeze / Matchday Guard (every 5s) — click to manage",
                                        "Đang bật đóng băng chỉ số / tự giữ 100% đội hình mỗi 5s — bấm để quản lý",
                                    ))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.matchday_hud = false;
                                        this.live.object =
                                            crate::ui::live::LiveObject::Personal;
                                        cx.notify();
                                    })),
                            )
                        })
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
                                    this.live.toggle_audit_drawer();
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
                        let button = Button::new("topbar-about-shortcuts")
                            .xsmall()
                            .icon(IconName::Info)
                            .when(!compact, |b| b.label("Studio"))
                            .tooltip(self.t(
                                "Studio Center · Themes, Save Backup, Diagnostics, License & Updates",
                                "Trung tâm Studio · Màu sắc, Sao lưu Save, Chẩn đoán, Bản quyền & Cập nhật",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.about_open {
                                    this.about_open = false;
                                    cx.notify();
                                } else {
                                    this.open_studio_center(
                                        crate::ui::about_modal::StudioTab::About,
                                        cx,
                                    );
                                }
                            }));
                        if self.about_open {
                            button.primary()
                        } else {
                            button.ghost()
                        }
                    })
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
    pub(in crate::ui) fn sidebar(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let nav_section = |title: &'static str, cx: &App| {
            div()
                .px_2()
                .pt_3()
                .pb_1()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground.opacity(0.75))
                .child(title)
        };
        div()
            .id("offline-navigation")
            .w(px(210.))
            .when(compact, |panel| panel.w(px(164.)).p_2())
            .flex_none()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.))
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .p_2()
            .child(
                div()
                    .px_2()
                    .py_2()
                    .mb_1()
                    .rounded(px(8.))
                    .bg(cx.theme().muted.opacity(0.55))
                    .border_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(self.t("OFFLINE SAVE MODE", "CHẾ ĐỘ SAVE NGOẠI TUYẾN")),
                    )
                    .child(
                        Button::new("offline-switch-to-live")
                            .xsmall()
                            .outline()
                            .icon(IconName::Play)
                            .disabled(self.busy)
                            .label(self.t("Live Editor →", "Sang Live Editor →"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(id) = this.id() {
                                    this.start(Request::Close { id }, cx);
                                }
                            })),
                    ),
            )
            .child(nav_section(self.t("DATABASE", "CƠ SỞ DỮ LIỆU"), cx))
            .children(KINDS.into_iter().enumerate().map(|(index, kind)| {
                let button = Button::new(("kind", index))
                    .small()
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
                nav.child(nav_section(self.t("EDITOR", "BIÊN TẬP"), cx))
                    .child({
                        let button = Button::new("mass-editor")
                            .small()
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
                            .small()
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
            .child(nav_section(self.t("PLANNING", "LẬP KẾ HOẠCH"), cx))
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
    pub(in crate::ui) fn status(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
