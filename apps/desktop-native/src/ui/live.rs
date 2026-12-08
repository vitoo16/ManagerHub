//! Connection entry surface. The observation is never an active career.
use super::*;
use managerhub_fm_live::{Admission, LiveError};

impl AppView {
    fn live_error(&self, error: LiveError) -> &'static str {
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
                "FM's date field could not be read safely. Wait for the game to finish loading.",
                "Không thể đọc an toàn trường ngày trong FM. Hãy chờ game tải xong.",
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

    pub(super) fn live_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let status = if self.live_request {
            self.t("Checking running FM2013…", "Đang kiểm tra FM2013 đang chạy…")
        } else {
            match &self.live_admission {
                None => self.t(
                    "Start FM2013 and load a career in the game first.",
                    "Khởi động FM2013 và tải career trong game trước.",
                ),
                Some(Admission::NoProcess) => self.t(
                    "No running fm.exe found. Start FM2013 and check again.",
                    "Không tìm thấy fm.exe đang chạy. Hãy mở FM2013 rồi kiểm tra lại.",
                ),
                Some(Admission::Choose(_)) => self.t(
                    "Multiple FM processes found. Choose the instance to inspect.",
                    "Tìm thấy nhiều tiến trình FM. Hãy chọn phiên cần kiểm tra.",
                ),
                Some(Admission::Observed(_)) => self.t(
                    "Supported executable observed. Loaded career is not yet verified.",
                    "Đã quan sát executable phù hợp. Chưa xác minh được career đang tải.",
                ),
                Some(Admission::Rejected(error)) => self.live_error(*error),
            }
        };
        let candidates = match &self.live_admission {
            Some(Admission::Choose(candidates)) => candidates.as_slice(),
            _ => &[],
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .p_6()
            .child(
                div()
                    .w(px(640.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("FM2013 · Live Editor"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(status),
                    )
                    .when_some(
                        match &self.live_admission {
                            Some(Admission::Observed(observation)) => Some(observation),
                            _ => None,
                        },
                        |panel, observation| {
                            panel
                                .child(property(
                                    "PID / Build".into(),
                                    format!("{} · {}", observation.pid(), observation.build()),
                                    cx,
                                ))
                                .child(property(
                                    self.t("Last observed date (provisional)", "Ngày vừa quan sát (tạm thời)").into(),
                                    observation.candidate_game_date().to_string(),
                                    cx,
                                ))
                                .child(
                                    div()
                                        .text_sm()
                                        .child(self.t(
                                            "Only a point-in-time read. No current career, roster or editing session has been loaded.",
                                            "Chỉ đọc tại thời điểm kiểm tra. Chưa tải career, danh sách đối tượng hay phiên chỉnh sửa.",
                                        )),
                                )
                        },
                    )
                    .child(
                        div().flex().flex_wrap().gap_2().children(
                            candidates.iter().copied().map(|candidate| {
                                let mut label = format!("PID {}", candidate.pid());
                                if let Some(error) = candidate.error() {
                                    label = format!("{label} · {}", self.live_error(error));
                                }
                                Button::new(("fm-process", candidate.pid() as usize))
                                    .small()
                                    .label(label)
                                    .disabled(self.busy || candidate.error().is_some())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.start(Request::ObserveLive(candidate), cx);
                                    }))
                            }),
                        ),
                    )
                    .child(
                        div().flex().items_center().gap_2().child(
                            Button::new("load-game")
                                .primary()
                                .label(if self.live_admission.is_some() {
                                    self.t("Check again", "Kiểm tra lại")
                                } else {
                                    self.t("Load Game", "Kết nối game")
                                })
                                .disabled(self.busy)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start(Request::DiscoverLive, cx);
                                })),
                        ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "Development reader · No file picker · Writing disabled",
                                "Bộ đọc đang phát triển · Không chọn tệp · Khóa quyền ghi",
                            )),
                    ),
            )
    }
}
