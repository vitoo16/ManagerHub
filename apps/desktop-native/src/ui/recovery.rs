//! App-global read-only recovery inventory. Never offers restore or write authority.
use super::AppView;
use gpui_kit::{
    component::{ActiveTheme, Disableable, Sizable, button::Button},
    *,
};
use managerhub_save_session::recovery_inventory::{BlockReason, RecoveryStatus};

impl AppView {
    pub(super) fn refresh_recovery(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.recovery.begin() else {
            return;
        };
        cx.notify();
        // Metadata observation never takes the active career/workspace lock.
        // A completed result is owned by the monitor rather than the view.
        cx.spawn(async move |view, cx| {
            cx.background_spawn(async move { crate::workspace::observe_recovery(job) })
                .await;
            _ = view.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    fn recovery_status_label(&self, status: RecoveryStatus) -> String {
        match status {
            RecoveryStatus::NotChecked => self.t("Not checked", "Chưa kiểm tra").into(),
            RecoveryStatus::Scanning => self
                .t("Checking metadata…", "Đang kiểm tra metadata…")
                .into(),
            RecoveryStatus::NotInitialized => self
                .t(
                    "No recovery namespace observed",
                    "Không tìm thấy thư mục phục hồi",
                )
                .into(),
            RecoveryStatus::Empty => self
                .t(
                    "Recovery namespace observed empty",
                    "Thư mục phục hồi được quan sát là trống",
                )
                .into(),
            RecoveryStatus::AttentionRequired { entries } => format!(
                "{}: {entries}",
                self.t(
                    "Unverified entries — retain for review",
                    "Mục chưa xác thực — giữ lại để kiểm tra"
                )
            ),
            RecoveryStatus::Blocked { reason } => {
                let reason = match reason {
                    BlockReason::InvalidNamespace => {
                        self.t("invalid namespace", "thư mục không hợp lệ")
                    }
                    BlockReason::UnsupportedEntry => {
                        self.t("unsupported entry", "mục không được hỗ trợ")
                    }
                    BlockReason::EntryLimit => {
                        self.t("entry limit exceeded", "vượt giới hạn số mục")
                    }
                    BlockReason::Changed => self.t("observation changed", "metadata đã thay đổi"),
                    BlockReason::Unavailable => {
                        self.t("metadata unavailable", "không thể đọc metadata")
                    }
                    BlockReason::Interrupted => {
                        self.t("check interrupted", "kiểm tra bị gián đoạn")
                    }
                };
                format!("{}: {reason}", self.t("Check blocked", "Kiểm tra bị chặn"))
            }
        }
    }

    pub(super) fn recovery_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.recovery.status();
        div().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
            .flex().flex_col().gap_2()
            .child(div().flex().gap_2().items_center()
                .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(self.t("Recovery evidence", "Bằng chứng phục hồi")))
                .child(Button::new("recovery-refresh").small().outline()
                    .label(self.t("Check again", "Kiểm tra lại"))
                    .disabled(status == RecoveryStatus::Scanning)
                    .on_click(cx.listener(|this, _, _, cx| this.refresh_recovery(cx)))))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(self.recovery_status_label(status)))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Read-only metadata check. Empty or missing entries do not prove a save is safe. Original file writing and restore remain disabled.",
                "Chỉ kiểm tra metadata đọc. Thư mục trống hoặc thiếu không chứng minh save an toàn. Ghi tệp gốc và phục hồi vẫn bị vô hiệu hóa.")))
    }
}
