//! Modern 2026 Live Workspace chrome: Left Navigation Rail (with Lucide vector icons),
//! centered Disconnected Hero card, and persistent Bottom Live Apply Dock.
use super::*;

impl AppView {
    /// Sleek centered connection screen when FM2013 is not yet attached.
    pub(super) fn live_disconnected_hero(
        &self,
        status: String,
        candidates: &[managerhub_fm_live::Candidate],
        refresh_ticket: Option<&ObservationTicket>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let can_open = !self.busy && !self.pending();
        let feature_item = |icon: IconName, title: SharedString, desc: &'static str, cx: &App| {
            div()
                .flex_1()
                .min_w(px(160.))
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().muted.opacity(0.65))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(Icon::new(icon).size(px(15.)).text_color(cx.theme().primary))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child(title),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(desc),
                )
        };

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .child(
                div()
                    .w_full()
                    .max_w(px(680.))
                    .rounded(px(12.))
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    // Signature Emerald-to-Championship-Gold top identity accent bar
                    .child(
                        div()
                            .w_full()
                            .h(px(3.))
                            .flex()
                            .child(div().flex_1().bg(rgb(0x34d399)))
                            .child(div().flex_1().bg(rgb(0x10b981)))
                            .child(div().flex_1().bg(rgb(0xeab308))),
                    )
                    .child(
                        div()
                            .p_6()
                            .flex()
                            .flex_col()
                            .gap_4()
                            // High-contrast Red Lock Alert Banner whenever the attached FM game exited or unloaded its save.
                            .when_some(
                                self.live.stale.as_ref().and_then(|(t, check)| {
                                    let ed = t.edition().short_name();
                                    match check {
                                        ObservationCheck::Rejected(LiveError::ProcessChanged) => Some((
                                            format!(
                                                "{ed} {}",
                                                self.t(
                                                    "Closed — Live Editing Locked",
                                                    "đã tắt — Đã khóa chỉnh sửa save"
                                                )
                                            ),
                                            format!(
                                                "{} {ed} {}",
                                                self.t("The running", "Tiến trình"),
                                                self.t(
                                                    "process exited. All live editing is locked and unapplied drafts were cleared safely. Re-open your game or select another running game below.",
                                                    "đã thoát. Toàn bộ chức năng chỉnh sửa đã bị khóa và bản nháp chưa ghi đã được hủy an toàn. Hãy mở lại game hoặc chọn game đang chạy khác bên dưới."
                                                )
                                            ),
                                        )),
                                        ObservationCheck::Rejected(LiveError::NoStableCareer) => Some((
                                            format!(
                                                "{ed} {}",
                                                self.t(
                                                    "Save Closed — Live Editing Locked",
                                                    "đã đóng save — Đã khóa chỉnh sửa"
                                                )
                                            ),
                                            self.t(
                                                "No active career is loaded in the game. Load a save in Football Manager, then reconnect to edit.",
                                                "Game hiện không mở file save nào (đang ở Menu chính). Hãy tải save trong game rồi kết nối lại để chỉnh sửa.",
                                            )
                                            .to_owned(),
                                        )),
                                        ObservationCheck::Rejected(LiveError::CareerChanged) => Some((
                                            format!(
                                                "{ed} {}",
                                                self.t(
                                                    "Switched Save — Live Editing Locked",
                                                    "đã đổi save — Đã khóa chỉnh sửa"
                                                )
                                            ),
                                            self.t(
                                                "The game switched to a different career save. Previous data was cleared to protect your save — click Connect below to reload.",
                                                "Game đã chuyển sang một file save khác. Dữ liệu cũ đã được xóa để bảo vệ save — hãy bấm Kết nối bên dưới để nạp lại.",
                                            )
                                            .to_owned(),
                                        )),
                                        _ => None,
                                    }
                                }),
                                |card, (alert_title, alert_body)| {
                                    let danger_border = Hsla::from(rgb(0xef4444)).opacity(0.65);
                                    let danger_bg = Hsla::from(rgb(0xef4444))
                                        .opacity(if self.dark { 0.16 } else { 0.10 });
                                    let danger_text: Hsla = if self.dark {
                                        rgb(0xfca5a5).into()
                                    } else {
                                        rgb(0xb91c1c).into()
                                    };
                                    card.child(
                                        div()
                                            .p_3()
                                            .rounded(px(8.))
                                            .bg(danger_bg)
                                            .border_1()
                                            .border_color(danger_border)
                                            .flex()
                                            .items_start()
                                            .gap_3()
                                            .child(
                                                Icon::new(IconName::TriangleAlert)
                                                    .size(px(18.))
                                                    .text_color(danger_text),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(2.))
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(danger_text)
                                                            .child(alert_title),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().foreground)
                                                            .child(alert_body),
                                                    ),
                                            ),
                                    )
                                },
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_3()
                                            .child(crate::ui::brand::brand_crest(52.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(2.))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_2()
                                                            .child(
                                                                div()
                                                                    .text_xl()
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .child("ManagerHub"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .px(px(6.))
                                                                    .py(px(1.))
                                                                    .rounded_sm()
                                                                    .bg(Hsla::from(rgb(0xeab308))
                                                                        .opacity(if self.dark { 0.16 } else { 0.18 }))
                                                                    .text_size(px(10.))
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(if self.dark {
                                                                        rgb(0xeab308)
                                                                    } else {
                                                                        rgb(0x92400e)
                                                                    })
                                                                    .child("TACTICAL STUDIO"),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(status),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .px_2()
                                            .py(px(3.))
                                            .rounded_sm()
                                            .bg(cx.theme().muted)
                                            .border_1()
                                            .border_color(cx.theme().border)
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(cx.theme().muted_foreground)
                                            .child("MULTI-EDITION · FM2013 & FM2026"),
                                    ),
                            )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("load-game")
                                    .primary()
                                    .icon(IconName::Play)
                                    .label(self.t("Load Game", "Kết nối game"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.start(
                                            Request::DiscoverLive(ObservationMode::EditorPreview),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("hero-scan-games")
                                    .outline()
                                    .icon(IconName::RefreshCw)
                                    .label(self.t("Scan Running Games", "Quét game đang mở"))
                                    .disabled(self.busy || self.live.game_switcher.scanning)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.scan_running_games(cx);
                                    })),
                            )
                            .when_some(refresh_ticket.cloned(), |bar, ticket| {
                                bar.child(
                                    Button::new("refresh-live")
                                        .outline()
                                        .icon(IconName::RefreshCw)
                                        .label(self.t("Refresh FM", "Làm mới FM"))
                                        .disabled(self.busy)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.start(Request::RefreshLive(ticket.clone()), cx);
                                        })),
                                )
                            })
                            .child(
                                Button::new("hero-open-offline")
                                    .outline()
                                    .icon(IconName::FolderOpen)
                                    .label(self.t("Open offline .fm…", "Mở tệp .fm ngoại tuyến…"))
                                    .disabled(!can_open)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open(false, window, cx)
                                    })),
                            )
                            .child(
                                Button::new("hero-save-backup")
                                    .ghost()
                                    .icon(IconName::FolderOpen)
                                    .label(self.t("Save Backup", "Sao lưu Save"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_studio_center(
                                            crate::ui::about_modal::StudioTab::Backup,
                                            cx,
                                        );
                                    })),
                            )
                            .when(
                                self.live_admission.is_some() || self.live.stale.is_some(),
                                |bar| {
                                    bar.child(
                                        Button::new("clear-live-observation")
                                            .ghost()
                                            .label(self.t("Reset", "Đặt lại"))
                                            .disabled(self.busy)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.start(Request::ForgetLive, cx);
                                            })),
                                    )
                                },
                            ),
                    )
                    // Inline, non-blocking 3-step First-Run Onboarding Guide (fixed flex_none badges)
                    .when(!self.studio_settings.onboarding_dismissed, |card| {
                        let step = |num: &'static str, title: &'static str, cx: &App| {
                            div()
                                .flex_1()
                                .min_w(px(175.))
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(20.))
                                        .h(px(20.))
                                        .rounded_full()
                                        .bg(cx.theme().primary.opacity(0.18))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(cx.theme().primary)
                                        .child(num),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(cx.theme().foreground)
                                        .child(title),
                                )
                        };
                        card.child(
                            div()
                                .p_3()
                                .rounded(px(8.))
                                .bg(cx.theme().primary.opacity(if self.dark { 0.08 } else { 0.06 }))
                                .border_1()
                                .border_color(cx.theme().primary.opacity(0.28))
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(cx.theme().primary)
                                                .child(self.t(
                                                    "QUICK START · 3 SAFE STEPS",
                                                    "BẮT ĐẦU NHANH · 3 BƯỚC AN TOÀN",
                                                )),
                                        )
                                        .child(
                                            Button::new("hero-dismiss-onboarding")
                                                .xsmall()
                                                .ghost()
                                                .label(self.t("Got it", "Đã hiểu"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.studio_settings.onboarding_dismissed = true;
                                                    let _ = crate::studio_settings::save_studio_settings(
                                                        &this.studio_settings,
                                                    );
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_3()
                                        .child(step(
                                            "1",
                                            self.t(
                                                "Open FM13 / FM26 save",
                                                "Mở save FM13 / FM26",
                                            ),
                                            cx,
                                        ))
                                        .child(step(
                                            "2",
                                            self.t(
                                                "Click Load Game above",
                                                "Bấm Kết nối game",
                                            ),
                                            cx,
                                        ))
                                        .child(step(
                                            "3",
                                            self.t(
                                                "Edit, Ctrl+S, save in FM",
                                                "Chỉnh, Ctrl+S, lưu FM",
                                            ),
                                            cx,
                                        )),
                                ),
                        )
                    })
                    .when(
                        !candidates.is_empty()
                            || !self.live.game_switcher.games.is_empty()
                            || self.live.game_switcher.scanning,
                        |card| {
                            card.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(cx.theme().primary)
                                                    .child(self.t(
                                                        "RUNNING FOOTBALL MANAGER SAVES (FM2013 & FM2026)",
                                                        "GAME / SAVE FOOTBALL MANAGER ĐANG CHẠY (FM2013 & FM2026)",
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.))
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(self.t(
                                                        "Pick any running game to connect",
                                                        "Chọn game muốn kết nối",
                                                    )),
                                            ),
                                    )
                                    .child(self.running_games_list_cards(candidates, None, cx)),
                            )
                        },
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(feature_item(
                                IconName::Heart,
                                self.t("1-Click Squad Ops", "Thao tác đội hình 1 chạm").into(),
                                self.t(
                                    "Heal & inspire your entire squad or individual players live.",
                                    "Hồi 100% thể lực & tinh thần cả đội hình hoặc từng cầu thủ.",
                                ),
                                cx,
                            ))
                            .child(feature_item(
                                IconName::Settings2,
                                format!(
                                    "{} {}",
                                    managerhub_fm_live::writer::VERIFIED_LIVE_FIELD_COUNT,
                                    self.t("Editable Fields", "chỉ số chỉnh sửa")
                                )
                                .into(),
                                self.t(
                                    "Players, traits, injuries, contracts, clubs, staff, stadiums, nations & comps.",
                                    "Cầu thủ, PPM, chấn thương, hợp đồng, CLB, nhân sự, sân VĐ, quốc gia & giải đấu.",
                                ),
                                cx,
                            ))
                            .child(feature_item(
                                IconName::Undo2,
                                self.t("Safe Apply & Undo", "An toàn & Hoàn tác 1 chạm").into(),
                                self.t(
                                    "Every edit is reversible in 1 click; save normally inside FM.",
                                    "Mọi thay đổi đều hoàn tác 1 chạm; lưu game bình thường trong FM.",
                                ),
                                cx,
                            )),
                    ),
                ),
            )
    }

    /// Modern 2026 Vertical Left Navigation Rail replacing the stacked 10-button row.
    pub(super) fn live_nav_rail(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let diag = roster.diagnostics();
        let player_count = diag.player.accepted + diag.player_staff.accepted;
        let staff_count = diag.standalone_staff.accepted + diag.player_staff.accepted;
        let club_count = roster.clubs().rows().len();
        let stadium_count = roster.stadiums().len();
        let can_open = !self.busy && !self.pending();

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

        let active_human = roster.human_managers().get(
            self.live
                .personal_manager_index
                .min(roster.human_managers().len().saturating_sub(1)),
        );
        let detected_club_uid = active_human.and_then(|h| h.club()).map(|c| c.club().uid());
        let my_club_uid = self
            .live
            .personal_club_override
            .or(detected_club_uid)
            .filter(|&uid| roster.clubs().club(uid).is_some());

        let nav_item = |idx: usize,
                        object: LiveObject,
                        icon: IconName,
                        label: &'static str,
                        badge: Option<String>,
                        cx: &mut Context<Self>| {
            let active = self.live.object == object
                && !(object == LiveObject::Club
                    && my_club_uid.is_some()
                    && self.live.club_selected == my_club_uid);
            let fg = if active {
                cx.theme().primary
            } else {
                cx.theme().foreground.opacity(0.88)
            };
            let bg = if active {
                cx.theme()
                    .primary
                    .opacity(if self.dark { 0.14 } else { 0.11 })
            } else {
                Hsla::transparent_black()
            };
            let hover_bg = if active {
                cx.theme()
                    .primary
                    .opacity(if self.dark { 0.18 } else { 0.15 })
            } else {
                cx.theme().accent
            };
            div()
                .id(("live-object", idx))
                .w_full()
                .px_2()
                .py(px(6.))
                .rounded(px(6.))
                .cursor_pointer()
                .bg(bg)
                .hover(move |s| s.bg(hover_bg))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.busy {
                        return;
                    }
                    this.live.stats.cancel();
                    this.live.queries.cancel_pending_open();
                    this.live.object = object;
                    this.live.compact_detail = false;
                    this.live.recruitment.request = None;
                    match object {
                        LiveObject::Player => {
                            this.live.player_view_mode = scout_table::PlayerViewMode::ScoutTable;
                            this.ensure_scout_index(cx);
                        }
                        LiveObject::Staff => {
                            this.live.staff_view_mode = staff_table::StaffViewMode::FilterTable;
                        }
                        LiveObject::Assistant => {
                            this.ensure_assistant_report(cx);
                            this.ensure_scout_index(cx);
                        }
                        _ => {}
                    }
                    if (object == LiveObject::Player && this.live.tab == LiveTab::Season)
                        || (object == LiveObject::Club && this.live.club_tab == ClubTab::Season)
                        || (object == LiveObject::Staff && this.live.staff_tab == StaffTab::Season)
                    {
                        this.ensure_live_layouts(cx);
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .flex_1()
                        .child(Icon::new(icon).size(px(15.)).text_color(fg))
                        .child(
                            div()
                                .truncate()
                                .text_xs()
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(fg)
                                .child(label),
                        ),
                )
                .when_some(badge, |row, b| {
                    row.child(
                        div()
                            .flex_none()
                            .px(px(5.))
                            .py(px(1.))
                            .rounded_sm()
                            .bg(if active {
                                cx.theme().primary.opacity(0.18)
                            } else {
                                cx.theme().muted
                            })
                            .text_xs()
                            .text_color(if active {
                                cx.theme().primary
                            } else {
                                cx.theme().muted_foreground
                            })
                            .child(b),
                    )
                })
        };

        let my_club_badge = my_club_uid
            .and_then(|uid| roster.clubs().club(uid))
            .map(|c| {
                let s = c.club().name();
                if s.chars().count() > 10 {
                    format!("{}…", s.chars().take(9).collect::<String>())
                } else {
                    s.to_owned()
                }
            });

        let my_club_quick_item = my_club_uid.map(|c_uid| {
            let active =
                self.live.object == LiveObject::Club && self.live.club_selected == Some(c_uid);
            let fg = if active {
                cx.theme().primary
            } else {
                cx.theme().foreground.opacity(0.88)
            };
            let bg = if active {
                cx.theme()
                    .primary
                    .opacity(if self.dark { 0.14 } else { 0.11 })
            } else {
                Hsla::transparent_black()
            };
            let hover_bg = if active {
                cx.theme()
                    .primary
                    .opacity(if self.dark { 0.18 } else { 0.15 })
            } else {
                cx.theme().accent
            };
            div()
                .id("live-nav-my-club")
                .w_full()
                .px_2()
                .py(px(6.))
                .rounded(px(6.))
                .cursor_pointer()
                .bg(bg)
                .hover(move |s| s.bg(hover_bg))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.busy {
                        return;
                    }
                    this.live.open_club(c_uid);
                    this.live.compact_detail = false;
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .flex_1()
                        .child(Icon::new(IconName::Building2).size(px(15.)).text_color(fg))
                        .child(
                            div()
                                .truncate()
                                .text_xs()
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(fg)
                                .child(self.t("My Club", "CLB của tôi")),
                        ),
                )
                .when_some(my_club_badge.clone(), |row, b| {
                    row.child(
                        div()
                            .flex_none()
                            .px(px(5.))
                            .py(px(1.))
                            .rounded_sm()
                            .bg(if active {
                                cx.theme().primary.opacity(0.18)
                            } else {
                                cx.theme().muted
                            })
                            .text_xs()
                            .text_color(if active {
                                cx.theme().primary
                            } else {
                                cx.theme().muted_foreground
                            })
                            .child(b),
                    )
                })
        });

        div()
            .id("live-nav-rail")
            .w(if compact { px(164.) } else { px(204.) })
            .flex_none()
            .min_h_0()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .id("live-nav-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_2()
                    .pb_3()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(nav_section(self.t("MY CAREER", "SỰ NGHIỆP"), cx))
                    .when_some(my_club_quick_item, |col, item| col.child(item))
                    .child(nav_item(
                        0,
                        LiveObject::Personal,
                        IconName::CircleUser,
                        self.t("Manager & Career", "HLV & Sự nghiệp"),
                        None,
                        cx,
                    ))
                    .child(nav_item(
                        8,
                        LiveObject::Assistant,
                        IconName::Star,
                        self.t("Assistant", "Trợ lý HLV"),
                        None,
                        cx,
                    ))
                    .child(nav_item(
                        9,
                        LiveObject::Dashboard,
                        IconName::LayoutDashboard,
                        self.t("Dashboard", "Tổng quan"),
                        None,
                        cx,
                    ))
                    .child(nav_section(self.t("DATABASE", "CƠ SỞ DỮ LIỆU"), cx))
                    .child(nav_item(
                        1,
                        LiveObject::Player,
                        IconName::User,
                        self.t("Players", "Cầu thủ"),
                        Some(player_count.to_string()),
                        cx,
                    ))
                    .child(nav_item(
                        2,
                        LiveObject::Staff,
                        IconName::Settings2,
                        self.t("Staff", "Nhân sự"),
                        Some(staff_count.to_string()),
                        cx,
                    ))
                    .child(nav_item(
                        3,
                        LiveObject::Club,
                        IconName::Building2,
                        self.t("Clubs", "Câu lạc bộ"),
                        Some(club_count.to_string()),
                        cx,
                    ))
                    .child(nav_item(
                        4,
                        LiveObject::Team,
                        IconName::Star,
                        self.t("Teams", "Đội bóng"),
                        None,
                        cx,
                    ))
                    .child(nav_item(
                        5,
                        LiveObject::Stadium,
                        IconName::Map,
                        self.t("Stadiums", "Sân vận động"),
                        Some(stadium_count.to_string()),
                        cx,
                    ))
                    .child(nav_item(
                        6,
                        LiveObject::Nation,
                        IconName::Globe,
                        self.t("Nations", "Quốc gia"),
                        None,
                        cx,
                    ))
                    .child(nav_item(
                        7,
                        LiveObject::Competition,
                        IconName::ChartPie,
                        self.t("Competitions", "Giải đấu"),
                        None,
                        cx,
                    )),
            )
            .child(
                div()
                    .p_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        Button::new("rail-open-offline")
                            .xsmall()
                            .ghost()
                            .icon(IconName::FolderOpen)
                            .label(self.t("Open offline .fm", "Mở save .fm"))
                            .disabled(!can_open)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open(false, window, cx)),
                            ),
                    )
                    .child(
                        Button::new("rail-library")
                            .xsmall()
                            .ghost()
                            .icon(IconName::BookOpen)
                            .label(self.t("Saved Libraries", "Thư viện lưu trữ"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.appearance.open = false;
                                this.appearance.review = None;
                                this.start(
                                    Request::Inspections(crate::workspace::InspectionAction::Read),
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("clear-live-observation")
                            .xsmall()
                            .ghost()
                            .icon(IconName::Close)
                            .label(self.t("Disconnect FM", "Ngắt kết nối FM"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.start(Request::ForgetLive, cx);
                            })),
                    ),
            )
    }
}
