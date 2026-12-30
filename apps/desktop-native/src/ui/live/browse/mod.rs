//! Live object browsers (Players, Clubs, Stadiums) and top-level live panel layout.
use super::*;

mod clubs;
mod stadiums;

pub(in crate::ui::live) use clubs::staff_best_specialty;

impl AppView {
    pub(super) fn entity_list_row(
        id: (&'static str, usize),
        primary: String,
        meta: String,
        selected: bool,
        cx: &App,
    ) -> Stateful<Div> {
        let (bg, fg, meta_fg) = if selected {
            (
                cx.theme().primary,
                cx.theme().primary_foreground,
                cx.theme().primary_foreground.opacity(0.85),
            )
        } else {
            (
                Hsla::transparent_black(),
                cx.theme().foreground,
                cx.theme().muted_foreground,
            )
        };
        let hover_bg = if selected {
            cx.theme().primary_hover
        } else {
            cx.theme().accent
        };
        div()
            .id(id)
            .w_full()
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .bg(bg)
            .hover(move |style| style.bg(hover_bg))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(fg)
                    .child(primary),
            )
            .child(div().flex_none().text_xs().text_color(meta_fg).child(meta))
    }

    fn live_roster(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active_filters = self.live.scout_table.active_filter_count();

        if self.live.player_view_mode == scout_table::PlayerViewMode::ScoutTable {
            let filter_header = div().flex().items_center().justify_between().gap_2().child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("players-back-to-profile")
                            .xsmall()
                            .outline()
                            .icon(IconName::User)
                            .label(self.t("← Player Profile", "← Hồ sơ cầu thủ"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.player_view_mode = scout_table::PlayerViewMode::Profile;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t(
                                "Player Search & Advanced Filters",
                                "Tìm kiếm & Bộ lọc cầu thủ nâng cao",
                            )),
                    ),
            );
            return div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(filter_header)
                .child(self.live_scout_table_view(observation, cx));
        }

        let roster = observation.roster();
        let page = self
            .live
            .queries
            .player_page(roster, self.live.offset, LIVE_PAGE_SIZE);
        let filter_trigger_label = if active_filters > 0 {
            format!("{} ({active_filters})", self.t("Filters", "Bộ lọc"))
        } else {
            self.t("Filters", "Bộ lọc").to_owned()
        };
        let quick_filter_strip = div()
            .flex()
            .flex_col()
            .gap_1()
            .pb_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child({
                        let btn = Button::new("players-open-filters")
                            .xsmall()
                            .icon(IconName::Settings2)
                            .label(filter_trigger_label)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let typed = this.live.search.read(cx).value().trim().to_owned();
                                if !typed.is_empty()
                                    && !typed.to_ascii_lowercase().starts_with("uid:")
                                {
                                    this.live.scout_table.filter_input.update(cx, |input, cx| {
                                        input.set_value(typed, window, cx);
                                    });
                                }
                                this.live.player_view_mode =
                                    scout_table::PlayerViewMode::ScoutTable;
                                this.ensure_scout_index(cx);
                                cx.notify();
                            }));
                        if active_filters > 0 {
                            btn.primary()
                        } else {
                            btn.outline()
                        }
                    })
                    .child(
                        Button::new("players-quick-wonderkids")
                            .xsmall()
                            .ghost()
                            .label(self.t("Wonderkids", "Thần đồng"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.max_age = Some(21);
                                this.live.scout_table.min_pa = Some(155);
                                this.live.scout_table.sort = scout_table::ScoutSort::PaDesc;
                                this.live.player_view_mode =
                                    scout_table::PlayerViewMode::ScoutTable;
                                this.ensure_scout_index(cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("players-quick-bargains")
                            .xsmall()
                            .ghost()
                            .label(self.t("Bargains", "Món hời"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.max_age = Some(24);
                                this.live.scout_table.min_pa = Some(145);
                                this.live.scout_table.max_value_gbp = Some(5_000_000);
                                this.live.scout_table.sort = scout_table::ScoutSort::BargainDesc;
                                this.live.player_view_mode =
                                    scout_table::PlayerViewMode::ScoutTable;
                                this.ensure_scout_index(cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("players-quick-expiring")
                            .xsmall()
                            .ghost()
                            .label(self.t("Expiring", "Sắp hết HĐ"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.expiring_only = true;
                                this.live.scout_table.sort = scout_table::ScoutSort::PaDesc;
                                this.live.player_view_mode =
                                    scout_table::PlayerViewMode::ScoutTable;
                                this.ensure_scout_index(cx);
                                cx.notify();
                            })),
                    )
                    .when(!self.live.scout_table.shortlist_uids.is_empty(), |row| {
                        row.child(
                            Button::new("players-quick-shortlist")
                                .xsmall()
                                .ghost()
                                .label(format!(
                                    "★ ({})",
                                    self.live.scout_table.shortlist_uids.len()
                                ))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.scout_table.clear_filters();
                                    this.live.scout_table.shortlist_only = true;
                                    this.live.player_view_mode =
                                        scout_table::PlayerViewMode::ScoutTable;
                                    this.ensure_scout_index(cx);
                                    cx.notify();
                                })),
                        )
                    }),
            );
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
            .child(self.player_search_bar(cx))
            .child(quick_filter_strip);
        if let Some(page) = page {
            let total = page.total;
            let offset = page.offset;
            if total == 0 {
                list = list.child(self.no_player_matches());
            } else {
                let end = (offset + page.rows.len()).min(total);
                list = list
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("{}–{end} / {total}", offset + 1)),
                            )
                            .when(total > LIVE_PAGE_SIZE, |bar| {
                                bar.child(
                                    div()
                                        .flex()
                                        .gap_1()
                                        .child(
                                            Button::new("live-prev")
                                                .xsmall()
                                                .label(self.t("Previous", "Trước"))
                                                .disabled(offset == 0 || self.busy)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.live.offset =
                                                        offset.saturating_sub(LIVE_PAGE_SIZE);
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("live-next")
                                                .xsmall()
                                                .label(self.t("Next", "Sau"))
                                                .disabled(end >= total || self.busy)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.live.offset = end;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                            })
                            .when(
                                total == 1
                                    && (self.live.queries.dual_only
                                        || !self.live.search.read(cx).value().trim().is_empty()),
                                |bar| {
                                    bar.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().primary)
                                            .child(self.t("Enter to open", "Enter để mở")),
                                    )
                                },
                            ),
                    )
                    .child(
                        div()
                            .id(("live-player-rows", offset))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .pb_2()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(
                                page.rows
                                    .into_iter()
                                    .map(|player| self.player_result(player, cx)),
                            ),
                    );
            }
        } else {
            list = list.child(self.player_search_status(cx));
        }
        let detail = self
            .live
            .selected
            .and_then(|uid| roster.player(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select a player from the list to inspect.",
                            "Chọn một cầu thủ từ danh sách để xem hồ sơ.",
                        ))
                        .into_any_element()
                },
                |player| {
                    self.live_player_detail(observation, player, compact, cx)
                        .into_any_element()
                },
            );
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.live_split(list, detail, compact, cx))
    }

    pub(super) fn live_split(
        &self,
        list: Div,
        detail: AnyElement,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let container = div().flex_1().min_h_0().min_w_0().flex().gap_3();
        if !compact {
            if self.live.list_collapsed {
                return container.child(detail);
            }
            return container.child(list.w(px(295.)).flex_none()).child(detail);
        }
        if self.live.compact_detail {
            container
                .flex_col()
                .child(
                    Button::new("live-compact-back")
                        .small()
                        .ghost()
                        .label(self.t("Back to list", "Về danh sách"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.compact_detail = false;
                            cx.notify();
                        })),
                )
                .child(detail)
        } else {
            container.child(list.flex_1().min_w_0())
        }
    }

    pub(in crate::ui) fn live_panel(
        &self,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let observed = match &self.live_admission {
            Some(Admission::Observed(observation)) => Some(observation.as_ref()),
            _ => None,
        };
        let expired = observed.is_some_and(|observation| observation.ticket().expired());
        let refresh_ticket = observed.map(Observation::ticket).or_else(|| {
            self.live
                .stale
                .as_ref()
                .and_then(|(ticket, check)| Self::live_refresh_allowed(*check).then_some(ticket))
        });
        let status: String = if self.live_request {
            self.t(
                "Connecting to running Football Manager…",
                "Đang kết nối Football Manager đang chạy…",
            )
            .into()
        } else if expired {
            self.live_stale_status(ObservationCheck::Expired)
        } else if let Some((_, check)) = &self.live.stale {
            self.live_stale_status(*check)
        } else {
            match &self.live_admission {
                None => self
                    .t(
                        "Open FM2013 or FM2026 and load a career, then pick a game below.",
                        "Mở FM2013 hoặc FM2026 và tải save, sau đó chọn game bên dưới.",
                    )
                    .into(),
                Some(Admission::NoProcess) => self
                    .t(
                        "No running FM2013 or FM2026 process found.",
                        "Không tìm thấy FM2013 hoặc FM2026 đang chạy.",
                    )
                    .into(),
                Some(Admission::Choose(_)) => self
                    .t(
                        "Multiple Football Manager games detected — choose which save to open below.",
                        "Phát hiện nhiều game Football Manager đang chạy — hãy chọn save cần mở bên dưới.",
                    )
                    .into(),
                Some(Admission::Observed(obs)) if self.live.check_matched => {
                    if obs.roster().mode() == ObservationMode::EditorPreview {
                        let ed = obs.edition().short_name();
                        if self.vi() {
                            format!(
                                "Đã kết nối {ed} · Tiến trình, ngày và save đều khớp. Sẵn sàng chỉnh sửa trực tiếp (Ctrl+S)."
                            )
                        } else {
                            format!(
                                "Connected to {ed} · Process, date and save matched. Live Editor active (Ctrl+S)."
                            )
                        }
                    } else {
                        self.t(
                            "Process, date and save marker matched. Public read-only snapshot.",
                            "Tiến trình, ngày và dấu hiệu nhận diện save đều khớp. Chế độ chỉ đọc công khai.",
                        )
                        .into()
                    }
                }
                Some(Admission::Observed(obs)) => format!(
                    "{} {} — {}",
                    self.t("Connected to", "Đã kết nối"),
                    obs.edition().short_name(),
                    self.t("verifying live session heartbeat…", "đang xác minh nhịp đồng bộ phiên…")
                ),
                Some(Admission::Rejected(error)) => self.live_error(*error).into(),
            }
        };
        let candidates = match &self.live_admission {
            Some(Admission::Choose(candidates)) => candidates.as_slice(),
            _ => &[],
        };
        let compact_observation = observed.is_some() && !expired;
        if !compact_observation {
            return div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .child(self.live_disconnected_hero(status, candidates, refresh_ticket, cx));
        }

        let observation = observed.expect("observed checked above");
        if self.live.matchday_hud {
            return div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .child(self.live_matchday_hud_panel(observation, cx))
                .when_some(self.live_apply_dock(cx), |col, dock| col.child(dock));
        }
        let roster = observation.roster();
        let workspace_body = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .when(compact, |panel| panel.gap_2().p_2())
            .when_some(self.live_projection_status(), |panel, status| {
                panel.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(status),
                )
            })
            .when_some(self.live.queries.failed_coverage(), |panel, coverage| {
                panel.child(self.live_analysis_coverage(
                    observation.roster().players().len(),
                    coverage,
                    None,
                    cx,
                ))
            })
            .when(self.live.queries.projection_loading(), |panel| {
                panel.child(
                    Button::new("live-projection-cancel")
                        .xsmall()
                        .outline()
                        .label(self.t("Cancel read", "Hủy đọc"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.queries.cancel_projection();
                            cx.notify();
                        })),
                )
            })
            .when(self.live.queries.can_retry_projection(), |panel| {
                panel.child(
                    Button::new("live-projection-retry")
                        .xsmall()
                        .outline()
                        .label(self.t("Retry fields", "Thử đọc lại"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.queries.retry_projection();
                            this.sync_live_queries(cx);
                            cx.notify();
                        })),
                )
            })
            .when(!self.live.open_tabs.is_empty(), |root| {
                root.on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                    let ks = &event.keystroke;
                    if !this.busy
                        && ks.modifiers.control
                        && (ks.key == "pageup" || ks.key == "pagedown")
                    {
                        this.live.cycle_profile(ks.key == "pagedown");
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .child(self.profile_strip(roster, compact, cx))
            })
            .child(match self.live.object {
                LiveObject::Personal => self
                    .live_personal_tab(observation, compact, cx)
                    .into_any_element(),
                LiveObject::Player => self
                    .live_roster(observation, compact, cx)
                    .into_any_element(),
                LiveObject::Staff => self.live_staff(observation, compact, cx).into_any_element(),
                LiveObject::Club => self.live_clubs(observation, compact, cx).into_any_element(),
                LiveObject::Team => self.live_teams(observation, compact, cx).into_any_element(),
                LiveObject::Stadium => self
                    .live_stadiums(observation, compact, cx)
                    .into_any_element(),
                LiveObject::Nation => self
                    .live_nations(observation, compact, cx)
                    .into_any_element(),
                LiveObject::Competition => self
                    .live_competitions(observation, compact, cx)
                    .into_any_element(),
                LiveObject::Assistant => {
                    self.live_assistant_hub(observation, cx).into_any_element()
                }
                LiveObject::Dashboard => self
                    .live_dashboard(observation, compact, cx)
                    .into_any_element(),
            });

        let main_column = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .child(workspace_body)
            .when_some(self.live_apply_dock(cx), |col, dock| col.child(dock));

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .child(self.live_nav_rail(observation, compact, cx))
            .child(main_column)
    }
}
