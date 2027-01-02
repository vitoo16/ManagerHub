//! Live session heartbeat watcher, error/stale status mapping, labels, and draft undo.
use super::*;

impl AppView {
    pub(super) fn undo_draft_button(&self, cx: &mut Context<Self>) -> Button {
        Button::new("undo-live-draft")
            .small()
            .outline()
            .label(self.t("Undo draft (Ctrl+Z)", "Hoàn tác nháp (Ctrl+Z)"))
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, _, cx| this.undo_live_draft(cx)))
    }

    pub(in crate::ui) fn undo_live_draft(&mut self, cx: &mut Context<Self>) {
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if self.busy
            || obs.ticket().expired()
            || obs.roster().mode() != ObservationMode::EditorPreview
        {
            return;
        }
        // 1. Active non-player entity (Club, Staff, Human Manager, Stadium, Nation, Competition)
        if let Some(target) = self.active_entity_target()
            && self.live.entity_editor.undo_last_for(target)
        {
            self.live.apply_notice = Some(
                self.t(
                    "Last draft change undone. FM is unchanged.",
                    "Đã hoàn tác thay đổi gần nhất trong bản nháp. Game không đổi.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        // 2. Active Player draft undo stack
        let live = &mut self.live;
        let Some(uid) = (match live.object {
            LiveObject::Player => live.selected,
            LiveObject::Staff => live.staff_selected,
            _ => None,
        }) else {
            return;
        };
        if live.review.history.undo(
            uid,
            &mut live.review.originals,
            &mut live.draft_edits,
            &mut live.draft_text_edits,
        ) {
            live.draft_changed();
            self.live.apply_notice = Some(
                self.t(
                    "Last draft change undone. FM is unchanged.",
                    "Đã hoàn tác thay đổi gần nhất trong bản nháp. Game không đổi.",
                )
                .into(),
            );
            cx.notify();
        }
    }

    /// One watcher per observation; weak view, cancellation, no roster scan and
    /// no waiting on a busy Workspace. The ticket equality check rejects late
    /// results from an overwritten observation or a changed mode.
    pub(in crate::ui) fn watch_live(&mut self, ticket: ObservationTicket, cx: &mut Context<Self>) {
        self.live.cancel_watch();
        self.live
            .analysis
            .sync_observation((ticket.generation(), ticket.pid(), ticket.mode()));
        self.live.check_matched = false;
        self.live.stale = None;
        let cancel = Arc::new(AtomicBool::new(false));
        self.live.watch_cancel = Some(cancel.clone());
        let workspace = self.workspace.clone();
        cx.spawn(async move |view, cx| {
            let mut pending_date: Option<chrono::NaiveDate> = None;
            let mut settled_ticks: u8 = 0;
            let mut transient_failures: u8 = 0;
            loop {
                cx.background_executor().timer(WATCH_INTERVAL).await;
                if cancel.load(Ordering::Acquire) {
                    break;
                }
                let current_ticket = ticket.clone();
                let worker_ticket = current_ticket.clone();
                let worker_cancel = cancel.clone();
                let worker_workspace = workspace.clone();
                let result = cx
                    .background_spawn(async move {
                        if worker_cancel.load(Ordering::Acquire) {
                            return None;
                        }
                        if worker_ticket.expired() {
                            return Some(ObservationCheck::Expired);
                        }
                        let lock = worker_workspace.try_lock();
                        match lock {
                            Ok(mut workspace) => {
                                Some(workspace.check_live(&worker_ticket, &worker_cancel))
                            }
                            Err(std::sync::TryLockError::WouldBlock) => None,
                            Err(std::sync::TryLockError::Poisoned(_)) => {
                                Some(ObservationCheck::Rejected(LiveError::OsFailure))
                            }
                        }
                    })
                    .await;
                if cancel.load(Ordering::Acquire) {
                    break;
                }
                let Some(result) = result else {
                    continue;
                };
                let keep_watching = view.update(cx, |this, cx| {
                    let same = matches!(&this.live_admission, Some(Admission::Observed(observation))
                        if observation.ticket() == &current_ticket);
                    if !same || cancel.load(Ordering::Acquire) {
                        return false;
                    }
                    if result == ObservationCheck::Matched {
                        pending_date = None;
                        settled_ticks = 0;
                        transient_failures = 0;
                        if !this.live.check_matched {
                            this.live.check_matched = true;
                            cx.notify();
                        }
                        if this.live.freeze.has_active_rules() {
                            this.enforce_live_freezes(cx);
                        }
                        true
                    } else if result == ObservationCheck::Rejected(LiveError::ChangingDate) {
                        // FM is mid-tick (e.g. Go on Vacation / Continue). Keep Matchday Guard
                        // active across day ticks and wait calmly instead of disconnecting.
                        pending_date = None;
                        settled_ticks = 0;
                        transient_failures = 0;
                        this.live.check_matched = false;
                        if this.live.freeze.has_active_rules() {
                            this.enforce_live_freezes(cx);
                        }
                        let ed_name = current_ticket.edition().short_name();
                        this.live.apply_notice = Some(format!(
                            "{ed_name} {}",
                            this.t(
                                "is advancing dates (Vacation/Continue) — Matchday Guard active, will auto-sync once settled…",
                                "đang chạy ngày (Nghỉ phép/Continue) — Matchday Guard vẫn đang giữ 100%, sẽ tự đồng bộ khi game dừng…"
                            )
                        ));
                        cx.notify();
                        true
                    } else if Self::live_refresh_allowed(result) {
                        transient_failures = 0;
                        // Debounce rapid date advances (e.g. Go on Vacation): wait until the same new date
                        // stays unchanged for enough ticks before triggering a single RefreshLive.
                        let ed_name = current_ticket.edition().short_name();
                        if let ObservationCheck::DateChanged(new_date) = result {
                            if this.live.freeze.has_active_rules() {
                                this.enforce_live_freezes(cx);
                            }
                            this.live.check_matched = false;
                            let settle_needed: u8 =
                                if this.live.freeze.has_active_rules() { 4 } else { 2 };
                            if pending_date != Some(new_date) {
                                pending_date = Some(new_date);
                                settled_ticks = 1;
                                this.live.apply_notice = Some(format!(
                                    "{ed_name} {} {new_date} — {}",
                                    this.t("advancing to", "đang chạy tới"),
                                    this.t(
                                        "Matchday Guard active; waiting for game to settle before syncing…",
                                        "Matchday Guard đang chạy; chờ game dừng để tự đồng bộ…"
                                    )
                                ));
                                cx.notify();
                                return true;
                            } else if settled_ticks < settle_needed {
                                settled_ticks += 1;
                                this.live.apply_notice = Some(format!(
                                    "{ed_name} {} {new_date} — {}",
                                    this.t("advancing to", "đang chạy tới"),
                                    this.t(
                                        "Matchday Guard active; waiting for game to settle before syncing…",
                                        "Matchday Guard đang chạy; chờ game dừng để tự đồng bộ…"
                                    )
                                ));
                                cx.notify();
                                return true;
                            }
                        }
                        pending_date = None;
                        settled_ticks = 0;
                        if !this.live.has_unsaved_edits() && !this.busy {
                            if let ObservationCheck::DateChanged(new_date) = result {
                                this.live.apply_notice = Some(format!(
                                    "{ed_name} {} {new_date}…",
                                    this.t(
                                        "advanced to — syncing live data:",
                                        "đã sang ngày — đang tự đồng bộ:"
                                    )
                                ));
                            }
                            this.start(Request::RefreshLive(current_ticket), cx);
                        } else {
                            this.live.apply_notice = Some(match result {
                                ObservationCheck::DateChanged(new_date) => format!(
                                    "{ed_name} {} {new_date}. {}",
                                    this.t("advanced to", "đã sang ngày"),
                                    this.t(
                                        "Click Refresh in the top bar when ready (your unsaved drafts are kept).",
                                        "Bấm Làm mới ở thanh trên khi sẵn sàng (bản nháp chưa ghi vẫn được giữ)."
                                    )
                                ),
                                _ => format!(
                                    "{} {ed_name} {}",
                                    this.t("Your", "Phiên"),
                                    this.t(
                                        "session needs a quick refresh. Click Refresh in the top bar.",
                                        "cần đồng bộ lại. Hãy bấm Làm mới ở thanh trên.",
                                    )
                                ),
                            });
                            cx.notify();
                        }
                        false
                    } else if matches!(
                        result,
                        ObservationCheck::Rejected(
                            LiveError::MemoryUnavailable
                                | LiveError::NoStableCareer
                                | LiveError::OsFailure
                                | LiveError::InvalidDate
                        )
                    ) {
                        // Process is still alive (not ProcessChanged). During Vacation / Auto-Save /
                        // match simulation FM can briefly fail memory/career checks; silently auto-reconnect
                        // instead of kicking to the red "FM Closed" screen and wiping Matchday Guard.
                        transient_failures = transient_failures.saturating_add(1);
                        if transient_failures < 3 {
                            return true;
                        }
                        let ed_name = current_ticket.edition().short_name();
                        this.live.apply_notice = Some(format!(
                            "{ed_name} {}",
                            this.t(
                                "is busy (Vacation/Auto-Save) — auto-reconnecting without clearing Matchday Guard…",
                                "đang bận (Nghỉ phép/Auto-Save) — tự kết nối lại và giữ nguyên Matchday Guard…"
                            )
                        ));
                        cx.notify();
                        if !this.busy {
                            transient_failures = 0;
                            this.start(Request::RefreshLive(current_ticket), cx);
                            return false;
                        }
                        true
                    } else {
                        // Process exited (ProcessChanged) or career switched -> hard-lock all editing!
                        this.disconnect_on_game_lost(current_ticket, result, cx);
                        false
                    }
                });
                if !matches!(keep_watching, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn live_refresh_allowed(check: ObservationCheck) -> bool {
        matches!(
            check,
            ObservationCheck::DateChanged(_)
                | ObservationCheck::Expired
                | ObservationCheck::Rejected(LiveError::ChangingDate)
        )
    }

    pub(super) fn live_stale_status(&self, check: ObservationCheck) -> String {
        match check {
            ObservationCheck::DateChanged(date) => format!(
                "{}: {date}. {}",
                self.t("Game date changed", "Ngày trong game đã thay đổi"),
                self.t(
                    "Click Refresh to reload the latest game state.",
                    "Bấm Làm mới để tải lại dữ liệu mới nhất."
                )
            ),
            ObservationCheck::Expired => self
                .t(
                    "Session expired. Click Load Game to reconnect.",
                    "Phiên kết nối đã hết hạn. Bấm Tải Game để kết nối lại.",
                )
                .into(),
            ObservationCheck::Rejected(error) => self.live_error(error).into(),
            ObservationCheck::Matched => self
                .t(
                    "Connected and synced with Football Manager.",
                    "Đã kết nối và đồng bộ với Football Manager.",
                )
                .into(),
        }
    }

    pub(super) fn live_error(&self, error: LiveError) -> &'static str {
        match error {
            LiveError::Cancelled => {
                self.t("Connection check cancelled.", "Đã hủy kiểm tra kết nối.")
            }
            LiveError::UnsupportedPlatform => self.t(
                "Live connection requires Windows x64.",
                "Kết nối trực tiếp cần Windows x64.",
            ),
            LiveError::TooManyProcesses => self.t(
                "Too many processes to inspect safely. Close unused instances and retry.",
                "Có quá nhiều tiến trình. Hãy đóng các phiên không dùng rồi thử lại.",
            ),
            LiveError::AccessDenied => self.t(
                "Windows denied read access to FM. Use the same Windows account.",
                "Windows từ chối quyền đọc FM. Hãy dùng cùng tài khoản Windows.",
            ),
            LiveError::ProcessChanged => self.t(
                "Football Manager exited or closed. Live editing is locked.",
                "Game Football Manager đã tắt. Chức năng chỉnh sửa save đã bị khóa.",
            ),
            LiveError::UnsupportedBuild => self.t(
                "Unsupported FM version. Supported: FM2013 (13.3.3) & FM2026 (26.3.2).",
                "Phiên bản game chưa được hỗ trợ. Hiện hỗ trợ: FM2013 (13.3.3) & FM2026 (26.3.2).",
            ),
            LiveError::ImageUnavailable => self.t(
                "Could not verify the running Football Manager executable.",
                "Không thể xác minh tệp chạy Football Manager đang mở.",
            ),
            LiveError::MemoryUnavailable => self.t(
                "Football Manager is still loading. Wait a moment and try again.",
                "Game đang tải dữ liệu. Hãy đợi vài giây rồi thử lại.",
            ),
            LiveError::NoStableCareer => self.t(
                "No loaded career found. Load your save inside Football Manager first.",
                "Chưa thấy file save đang mở. Hãy tải sự nghiệp trong Football Manager trước.",
            ),
            LiveError::CareerChanged => self.t(
                "Football Manager switched to another save. Click Connect to reload.",
                "Game đã chuyển sang save khác. Bấm Kết nối để đồng bộ lại.",
            ),
            LiveError::ChangingDate => self.t(
                "Game date is advancing. Pause Football Manager for a moment and retry.",
                "Ngày trong game đang chạy. Hãy tạm dừng game rồi thử lại.",
            ),
            LiveError::InvalidDate => self.t(
                "No loaded career date found. Open your save in Football Manager and retry.",
                "Chưa đọc được ngày trong game. Hãy mở file save trong game rồi thử lại.",
            ),
            LiveError::OsFailure => self.t(
                "Windows could not complete the connection check. Please retry.",
                "Windows không thể hoàn tất kiểm tra kết nối. Hãy thử lại.",
            ),
        }
    }

    pub(super) fn live_tab_label(&self, tab: LiveTab) -> &'static str {
        match tab {
            LiveTab::Overview => self.t("Information", "Thông tin"),
            LiveTab::Attributes => self.t("Attributes", "Chỉ số"),
            LiveTab::Traits => self.t("Traits (PPM)", "Kỹ năng (PPM)"),
            LiveTab::Tactics => self.t("Positions & Roles", "Vị trí & Vai trò"),
            LiveTab::Compare => self.t("Compare", "So sánh"),
            LiveTab::Season => self.t("Season Stats", "Thống kê mùa"),
            LiveTab::Contract => self.t("Contract", "Hợp đồng"),
        }
    }

    pub(super) fn live_category_label(&self, category: AttributeCategory) -> &'static str {
        match category {
            AttributeCategory::Technical => self.t("Technical", "Kỹ thuật"),
            AttributeCategory::Mental => self.t("Mental", "Tinh thần"),
            AttributeCategory::Physical => self.t("Physical", "Thể chất"),
            AttributeCategory::Goalkeeping => self.t("Goalkeeping", "Thủ môn"),
        }
    }

    pub(super) fn live_attribute_label(&self, key: &str, source_name: &str) -> String {
        if let Some(Admission::Observed(obs)) = &self.live_admission
            && let Some(renamed) = obs.edition().renamed_attribute_label(key, self.vi())
        {
            return renamed.to_owned();
        }
        match key {
            "aerialAbility" => self.t("Aerial ability", "Khả năng bóng bổng").into(),
            "creativity" => self.t("Creativity", "Sáng tạo").into(),
            "influence" => self.t("Influence", "Ảnh hưởng").into(),
            "workrate" => self.t("Work rate", "Nỗ lực").into(),
            "jumping" => self.t("Jumping", "Bật nhảy").into(),
            "leftFoot" | "rightFoot" => self.field_label(DraftEntity::Player, key),
            "freekicks" => self.t("Free kicks", "Đá phạt").into(),
            "longthrows" => self.t("Long throws", "Ném biên xa").into(),
            _ => {
                let path = format!("attributes.{key}");
                let label = self.field_label(DraftEntity::Player, &path);
                if label == path {
                    source_name.into()
                } else {
                    label
                }
            }
        }
    }

    pub(super) fn missing_live(&self) -> &'static str {
        "—"
    }
}
