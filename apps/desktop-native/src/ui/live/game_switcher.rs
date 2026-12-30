//! Multi-Edition Live Game / Save Switcher & Fail-Closed Game-Exit Lock.
//!
//! Lets users running **FM2013** and **FM2026** simultaneously inspect every running save
//! (edition badge, career/save name, in-game date, PID) and switch cleanly at any time,
//! while guaranteeing that closing a game immediately locks all live editing controls.

use super::*;
use managerhub_fm_live::{Candidate, GameEdition, RunningGamePreview};

#[derive(Default)]
pub(in crate::ui) struct GameSwitcherState {
    pub(in crate::ui) open: bool,
    pub(super) games: Vec<RunningGamePreview>,
    pub(super) scanning: bool,
    pub(super) error: Option<String>,
    scan_token: Option<Arc<AtomicBool>>,
}

impl GameSwitcherState {
    pub(super) fn close(&mut self) {
        self.open = false;
    }

    pub(super) fn cancel_scan(&mut self) {
        if let Some(tok) = self.scan_token.take() {
            tok.store(true, Ordering::Release);
        }
        self.scanning = false;
    }
}

/// Errors indicating the attached game exited or unloaded its career — live editing must lock immediately.
pub(in crate::ui::live) const fn is_terminal_game_loss(error: LiveError) -> bool {
    matches!(
        error,
        LiveError::ProcessChanged | LiveError::CareerChanged | LiveError::NoStableCareer
    )
}

impl AppView {
    /// Non-destructively scans all running FM2013 and FM2026 processes with fast save/date previews.
    pub(in crate::ui) fn scan_running_games(&mut self, cx: &mut Context<Self>) {
        self.live.game_switcher.cancel_scan();
        let token = Arc::new(AtomicBool::new(false));
        self.live.game_switcher.scan_token = Some(token.clone());
        self.live.game_switcher.scanning = true;
        self.live.game_switcher.error = None;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let stop = token.clone();
            let result = cx
                .background_spawn(async move {
                    managerhub_fm_live::list_running_games(ObservationMode::EditorPreview, &stop)
                })
                .await;
            let _ = view.update(cx, |this, cx| {
                if !this
                    .live
                    .game_switcher
                    .scan_token
                    .as_ref()
                    .is_some_and(|t| Arc::ptr_eq(t, &token))
                {
                    return;
                }
                this.live.game_switcher.scanning = false;
                match result {
                    Ok(games) => {
                        this.live.game_switcher.games = games;
                        this.live.game_switcher.error = None;
                    }
                    Err(err) => {
                        this.live.game_switcher.error = Some(this.live_error(err).to_owned());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens the Multi-Edition Running Games / Saves Switcher modal and refreshes the live list.
    pub(in crate::ui) fn open_game_switcher(&mut self, cx: &mut Context<Self>) {
        self.live.close_all_overlays();
        self.about_open = false;
        self.live.game_switcher.open = true;
        self.scan_running_games(cx);
    }

    /// Connects or switches directly to a specific running FM2013 / FM2026 candidate.
    pub(in crate::ui) fn switch_to_live_candidate(
        &mut self,
        candidate: Candidate,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.live.game_switcher.close();
        self.start(Request::ObserveLive(candidate), cx);
    }

    /// Immediately locks all live editing when the attached Football Manager process exits,
    /// closes its save, or switches careers. Clears unsaved drafts/freezes and rescans any
    /// other still-running edition so the user can reconnect safely.
    pub(in crate::ui::live) fn disconnect_on_game_lost(
        &mut self,
        ticket: ObservationTicket,
        check: ObservationCheck,
        cx: &mut Context<Self>,
    ) {
        self.live_admission = None;
        self.live.invalidate();
        self.live.stale = Some((ticket, check));
        self.scan_running_games(cx);
        cx.notify();
    }

    /// Rich cards for every running FM2013 / FM2026 game (save name, date, edition badge, PID).
    pub(super) fn running_games_list_cards(
        &self,
        fallback_candidates: &[Candidate],
        active_pid: Option<u32>,
        cx: &mut Context<Self>,
    ) -> Div {
        // Merge rich scanned previews with any Admission::Choose candidates if scan is still running.
        let previews: Vec<RunningGamePreview> = if !self.live.game_switcher.games.is_empty() {
            self.live.game_switcher.games.clone()
        } else {
            fallback_candidates
                .iter()
                .copied()
                .map(|candidate| RunningGamePreview {
                    candidate,
                    career_name: None,
                    game_date: None,
                    has_loaded_career: false,
                })
                .collect()
        };

        let mut list = div().flex().flex_col().gap_2();
        if previews.is_empty() {
            list = list.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(cx.theme().muted.opacity(0.45))
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(if self.live.game_switcher.scanning {
                        self.t(
                            "Scanning running FM2013 & FM2026 games…",
                            "Đang tìm các bản FM2013 & FM2026 đang chạy…",
                        )
                    } else {
                        self.t(
                            "No running FM2013 or FM2026 detected. Launch your game and load a save, then click Rescan.",
                            "Không tìm thấy FM2013 hoặc FM2026 đang chạy. Hãy mở game, tải save rồi bấm Quét lại.",
                        )
                    }),
            );
            return list;
        }

        for item in previews {
            let cand = item.candidate;
            let ed = cand.edition();
            let is_active = active_pid == Some(cand.pid());
            let is_fm26 = ed == GameEdition::Fm2026;
            let pill_bg: Hsla = if is_fm26 {
                Hsla::from(rgb(0x10b981)).opacity(if self.dark { 0.22 } else { 0.16 })
            } else {
                Hsla::from(rgb(0xeab308)).opacity(if self.dark { 0.22 } else { 0.18 })
            };
            let pill_fg: Hsla = if is_fm26 {
                if self.dark {
                    rgb(0x34d399).into()
                } else {
                    rgb(0x047857).into()
                }
            } else if self.dark {
                rgb(0xfacc15).into()
            } else {
                rgb(0x92400e).into()
            };

            let title = if let Some(ref name) = item.career_name {
                name.clone()
            } else if let Some(date) = item.game_date {
                format!(
                    "{} · {date}",
                    if is_fm26 {
                        self.t("FM26 Career", "Save FM26")
                    } else {
                        self.t("FM2013 Career", "Save FM2013")
                    }
                )
            } else if let Some(err) = cand.error() {
                self.live_error(err).to_owned()
            } else if self.live.game_switcher.scanning {
                format!("{} · PID {}", ed.short_name(), cand.pid())
            } else {
                self.t(
                    "Main Menu (no save loaded yet)",
                    "Menu chính (chưa mở file save)",
                )
                .to_owned()
            };

            let mut meta_parts = vec![format!("PID {}", cand.pid())];
            if let Some(date) = item.game_date {
                meta_parts.push(format!("{}: {date}", self.t("In-game", "Ngày game")));
            } else if item.career_name.is_none() && cand.error().is_none() {
                meta_parts.push(
                    self.t(
                        "Load a save in game to edit",
                        "Tải save trong game để chỉnh",
                    )
                    .to_owned(),
                );
            }
            let meta = meta_parts.join(" · ");

            let disabled = self.busy || cand.error().is_some();
            let action_el = if is_active {
                div()
                    .flex_none()
                    .px_2()
                    .py(px(4.))
                    .rounded_sm()
                    .bg(cx.theme().primary.opacity(0.18))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().primary)
                    .child(self.t("✓ Connected", "✓ Đang kết nối"))
                    .into_any_element()
            } else {
                let btn = Button::new(("switch-fm-game", cand.pid() as usize))
                    .small()
                    .disabled(disabled)
                    .label(if active_pid.is_some() {
                        self.t("Switch", "Chuyển sang")
                    } else {
                        self.t("Connect", "Kết nối")
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.switch_to_live_candidate(cand, cx);
                    }));
                if item.has_loaded_career || fallback_candidates.contains(&cand) {
                    btn.primary().into_any_element()
                } else {
                    btn.outline().into_any_element()
                }
            };

            list = list.child(
                div()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(if is_active {
                        cx.theme()
                            .primary
                            .opacity(if self.dark { 0.12 } else { 0.08 })
                    } else {
                        cx.theme().muted.opacity(0.45)
                    })
                    .border_1()
                    .border_color(if is_active {
                        cx.theme().primary.opacity(0.55)
                    } else {
                        cx.theme().border
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_none()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded_sm()
                                    .bg(pill_bg)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(pill_fg)
                                    .child(ed.short_name()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().foreground)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(11.))
                                            .text_color(cx.theme().muted_foreground)
                                            .child(meta),
                                    ),
                            ),
                    )
                    .child(action_el),
            );
        }
        list
    }

    /// Overlay modal allowing users to switch cleanly between running FM2013 and FM2026 saves.
    pub(in crate::ui) fn live_game_switcher_modal(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.live.game_switcher.open {
            return None;
        }
        let active_obs = match &self.live_admission {
            Some(Admission::Observed(obs)) if !obs.ticket().expired() => Some(obs.as_ref()),
            _ => None,
        };
        let active_pid = active_obs.map(|o| o.pid());
        let pending_drafts = self.live.total_draft_count();

        Some(
            div()
                .id("game-switcher-backdrop")
                .absolute()
                .inset_0()
                .bg(Hsla::black().opacity(0.55))
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.live.game_switcher.close();
                    cx.notify();
                }))
                .child(
                    div()
                        .id("game-switcher-dialog")
                        .w(px(560.))
                        .max_w_full()
                        .rounded(px(12.))
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(cx.theme().border)
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            Icon::new(IconName::Play)
                                                .size(px(15.))
                                                .text_color(cx.theme().primary),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::BOLD)
                                                .child(self.t(
                                                    "Switch Running Game / Save (FM2013 & FM2026)",
                                                    "Chọn Game / Save đang chạy (FM2013 & FM2026)",
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            Button::new("switcher-rescan")
                                                .xsmall()
                                                .outline()
                                                .icon(IconName::RefreshCw)
                                                .label(self.t("Rescan", "Quét lại"))
                                                .disabled(self.live.game_switcher.scanning)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.scan_running_games(cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("switcher-close")
                                                .xsmall()
                                                .ghost()
                                                .label("✕")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.live.game_switcher.close();
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                        .when(pending_drafts > 0 && active_obs.is_some(), |card| {
                            card.child(
                                div()
                                    .px_3()
                                    .py_2()
                                    .rounded(px(6.))
                                    .bg(Hsla::from(rgb(0xf59e0b)).opacity(0.14))
                                    .border_1()
                                    .border_color(Hsla::from(rgb(0xf59e0b)).opacity(0.45))
                                    .text_xs()
                                    .text_color(if self.dark {
                                        rgb(0xfcd34d)
                                    } else {
                                        rgb(0x92400e)
                                    })
                                    .child(format!(
                                        "⚠ {} {pending_drafts} {}",
                                        self.t("You have", "Bạn đang có"),
                                        self.t(
                                            "unapplied draft(s). Switching games will clear pending drafts.",
                                            "chỉnh sửa nháp chưa ghi. Chuyển game sẽ xóa các bản nháp này."
                                        )
                                    )),
                            )
                        })
                        .when_some(self.live.game_switcher.error.clone(), |card, err| {
                            card.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().danger_foreground)
                                    .child(err),
                            )
                        })
                        .child(self.running_games_list_cards(&[], active_pid, cx))
                        .child(
                            div()
                                .pt_2()
                                .border_t_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t(
                                            "Closing a connected game locks live editing automatically within 2s.",
                                            "Khi tắt game đang kết nối, app tự động khóa chỉnh sửa sau tối đa 2 giây.",
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .when(active_obs.is_some(), |bar| {
                                            bar.child(
                                                Button::new("switcher-disconnect")
                                                    .xsmall()
                                                    .outline()
                                                    .label(self.t("Disconnect", "Ngắt kết nối"))
                                                    .disabled(self.busy)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.live.game_switcher.close();
                                                        this.start(Request::ForgetLive, cx);
                                                    })),
                                            )
                                        })
                                        .child(
                                            Button::new("switcher-done")
                                                .xsmall()
                                                .ghost()
                                                .label(self.t("Close", "Đóng"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.live.game_switcher.close();
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
