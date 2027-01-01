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
        let roster = observation.roster();
        if self.live.player_view_mode == scout_table::PlayerViewMode::ScoutTable
            || self.live.selected.is_none()
        {
            return div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.live_scout_table_view(observation, cx));
        }
        let detail = if let Some(player) = self.live.selected.and_then(|uid| roster.player(uid)) {
            self.live_player_detail(observation, player, compact, cx)
                .into_any_element()
        } else {
            self.live_scout_table_view(observation, cx)
                .into_any_element()
        };
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(detail)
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
        self.live.clear_active_list_target();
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
