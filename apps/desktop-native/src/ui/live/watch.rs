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
                        // A heartbeat never renews capture age or asserts career identity.
                        if !this.live.check_matched {
                            this.live.check_matched = true;
                            cx.notify();
                        }
                        true
                    } else {
                        this.live_admission = None; // release all old object values
                        this.live.invalidate();
                        this.live.stale = Some((current_ticket, result));
                        cx.notify();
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
                    "Refresh to observe the selected process again.",
                    "Hãy làm mới để quan sát lại tiến trình đã chọn."
                )
            ),
            ObservationCheck::Expired => self
                .t(
                    "Observation expired. The old object data is no longer displayed.",
                    "Quan sát đã hết hạn. Dữ liệu đối tượng cũ không còn được hiển thị.",
                )
                .into(),
            ObservationCheck::Rejected(error) => self.live_error(error).into(),
            ObservationCheck::Matched => self
                .t(
                    "Process, date and save marker matched.",
                    "Tiến trình, ngày và dấu hiệu nhận diện save đều khớp.",
                )
                .into(),
        }
    }

    pub(super) fn live_error(&self, error: LiveError) -> &'static str {
        match error {
            LiveError::Cancelled => self.t("Connection check cancelled.", "Đã hủy kiểm tra kết nối."),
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
                "The FM process exited or changed. Check again.",
                "Tiến trình FM đã thoát hoặc thay đổi. Hãy kiểm tra lại.",
            ),
            LiveError::UnsupportedBuild => self.t(
                "Unsupported executable or architecture. This reader targets FM2013 13.3.3f359652 x86.",
                "Không hỗ trợ executable hoặc kiến trúc này. Bộ đọc nhắm FM2013 13.3.3f359652 x86.",
            ),
            LiveError::ImageUnavailable => self.t(
                "The local FM executable or module could not be verified.",
                "Không thể xác minh executable hoặc module FM cục bộ.",
            ),
            LiveError::MemoryUnavailable => self.t(
                "FM's date or player layout could not be read safely. Wait for the game to finish loading.",
                "Không thể đọc an toàn ngày hoặc cấu trúc cầu thủ trong FM. Hãy chờ game tải xong.",
            ),
            LiveError::NoStableCareer => self.t(
                "No stable save marker. Load a career in FM2013 or wait for loading to finish.",
                "Chưa có dấu hiệu nhận diện save ổn định. Hãy tải career trong FM2013 hoặc đợi game tải xong.",
            ),
            LiveError::CareerChanged => self.t(
                "The save marker changed. Use Load Game to inspect the current career.",
                "Dấu hiệu nhận diện save đã thay đổi. Bấm Kết nối game để kiểm tra career hiện tại.",
            ),
            LiveError::ChangingDate => self.t(
                "The observed date changed during reading. Pause game progress and retry.",
                "Ngày quan sát thay đổi khi đọc. Hãy ngừng tiến thời gian trong game rồi thử lại.",
            ),
            LiveError::InvalidDate => self.t(
                "No valid game date observed. Load your career in FM and retry.",
                "Chưa quan sát được ngày hợp lệ. Hãy tải career trong FM rồi thử lại.",
            ),
            LiveError::OsFailure => self.t(
                "Windows could not complete the process check. Retry.",
                "Windows không thể hoàn tất kiểm tra tiến trình. Hãy thử lại.",
            ),
        }
    }

    pub(super) fn live_tab_label(&self, tab: LiveTab) -> &'static str {
        match tab {
            LiveTab::Overview => self.t("Overview", "Tổng quan"),
            LiveTab::Attributes => self.t("Attributes", "Thuộc tính"),
            LiveTab::Tactics => self.t("Tactics & Roles", "Chiến thuật & Vai trò"),
            LiveTab::Compare => self.t("Compare", "So sánh"),
            LiveTab::Season => self.t("Season & History", "Thống kê mùa & Lịch sử"),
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
        self.t("Not decoded", "Chưa giải mã")
    }
}
