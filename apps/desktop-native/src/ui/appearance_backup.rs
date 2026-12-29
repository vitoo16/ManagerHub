//! Global appearance backup, separate from all save-bound workflows.
use super::{AppView, Request, file_dialog::FileDialog};
use crate::workspace::{AppearanceAction, AppearanceResult};
use gpui_kit::{
    component::{ActiveTheme, Disableable, Sizable, button::Button},
    prelude::FluentBuilder,
    *,
};
use managerhub_save_session::SessionError;
use managerhub_save_session::preferences::{
    DEFAULT, Glass, Locale, Preferences, Theme, backup::ReviewedAppearance,
};

#[derive(Default)]
pub(super) struct AppearanceControls {
    pub(super) open: bool,
    pub(super) review: Option<ReviewedAppearance>,
}

impl AppView {
    pub(super) fn appearance_error(&self, error: SessionError) -> String {
        let message = match error {
            SessionError::StorageConflict => self.t(
                "Settings changed; reload settings and review again.",
                "Thiết lập đã thay đổi; hãy tải lại và xem trước lần nữa.",
            ),
            SessionError::StorageLimit => self.t(
                "Appearance backup must be 1–1024 bytes.",
                "Bản sao giao diện phải có kích thước 1–1024 byte.",
            ),
            SessionError::InvalidQuery => self.t(
                "Invalid or incompatible appearance backup or settings record.",
                "Bản sao giao diện hoặc thiết lập không hợp lệ hay không tương thích.",
            ),
            SessionError::InvalidPath => self.t(
                "Choose a regular local JSON file. Export needs a new name outside private app data.",
                "Chọn tệp JSON cục bộ thông thường. Cần tên tệp mới ngoài dữ liệu riêng của ứng dụng khi xuất.",
            ),
            _ => self.t(
                "Appearance backup operation could not be completed.",
                "Không thể hoàn tất thao tác sao lưu giao diện.",
            ),
        };
        format!("{message} ({error:?})")
    }
    fn appearance_picker(&mut self, export: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(expected) = self.preferences else {
            return;
        };
        if self.appearance.review.is_some() || !self.appearance.open {
            return;
        }
        let dialog = if export {
            FileDialog::Save("managerhub-appearance-backup-v1.json".into())
        } else {
            FileDialog::Open(self.t(
                "Choose appearance backup (.json)",
                "Chọn bản sao giao diện (.json)",
            ))
        };
        let stale = self.t(
            "Settings changed; review again.",
            "Thiết lập đã thay đổi; hãy xem lại.",
        );
        self.choose_file(
            dialog,
            move |this, path| {
                if this.preferences != Some(expected)
                    || !this.appearance.open
                    || this.appearance.review.is_some()
                {
                    return Err(stale);
                }
                Ok(Request::AppearanceBackup(if export {
                    AppearanceAction::Export { expected, path }
                } else {
                    AppearanceAction::Review { expected, path }
                }))
            },
            window,
            cx,
        );
    }

    pub(super) fn accept_appearance(&mut self, result: AppearanceResult, cx: &mut Context<Self>) {
        match result {
            AppearanceResult::Exported => {
                self.notice = Some(
                    self.t("Appearance backup exported.", "Đã xuất bản sao giao diện.")
                        .into(),
                );
            }
            AppearanceResult::Reviewed(review) => self.appearance.review = Some(review),
            AppearanceResult::Restored(value) => {
                self.appearance.review = None;
                self.accept_preferences(Some(value), cx);
                self.notice = Some(
                    self.t(
                        "Appearance settings restored.",
                        "Đã khôi phục thiết lập giao diện.",
                    )
                    .into(),
                );
            }
        }
    }

    fn describe_appearance(&self, value: Preferences) -> String {
        format!(
            "{}: {} · {}: {} · {}: {}",
            self.t("Theme", "Chủ đề"),
            match value.theme {
                Theme::Dark => self.t("Dark", "Tối"),
                Theme::Light => self.t("Light", "Sáng"),
            },
            self.t("Language", "Ngôn ngữ"),
            match value.locale {
                Locale::En => "English",
                Locale::Vi => "Tiếng Việt",
            },
            self.t("Stored glass", "Kính đã lưu"),
            match value.glass {
                Glass::On => self.t("On", "Bật"),
                Glass::Off => self.t("Off", "Tắt"),
            }
        )
    }

    pub(super) fn appearance_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let blocked = self.busy || self.preferences.is_none();
        let reviewing = self.appearance.review.is_some();
        div()
            .flex_none().flex().flex_col().gap_2().p_3()
            .bg(cx.theme().sidebar)
            .border_b_1().border_color(cx.theme().border)
            .child(
                div().flex().items_center().justify_between().gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Portable appearance settings", "Sao lưu thiết lập giao diện")))
                    .child(Button::new("appearance-close").small().label(self.t("Close", "Đóng")).disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.appearance.open = false;
                            this.appearance.review = None;
                            cx.notify();
                        }))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(self.t("STUDIO THEME PRESETS", "BẢNG MÀU STUDIO")),
                    )
                    .child(self.studio_theme_picker_row("panel-theme-preset", cx)),
            )
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Browser / Tauri / native JSON. Theme and language apply after confirmation; stored glass is preserved, not rendered as blur.",
                "JSON Browser / Tauri / native. Chủ đề và ngôn ngữ áp dụng sau xác nhận; thiết lập kính được giữ lại, không tạo hiệu ứng làm mờ."
            )))
            .when_some(self.preferences, |panel, value| panel.child(div().text_sm().child(format!("{}: {}", self.t("Current", "Hiện tại"), self.describe_appearance(value.unwrap_or(DEFAULT)))) ))
            .child(div().flex().flex_wrap().gap_2()
                .child(Button::new("appearance-export").small().label(self.t("Export backup", "Xuất bản sao")).disabled(blocked || reviewing)
                    .on_click(cx.listener(|this, _, window, cx| this.appearance_picker(true, window, cx))))
                .child(Button::new("appearance-review").small().label(self.t("Review import…", "Xem trước nhập…")).disabled(blocked || reviewing)
                    .on_click(cx.listener(|this, _, window, cx| this.appearance_picker(false, window, cx)))))
            .when_some(self.appearance.review.as_ref(), |panel, review| {
                panel.child(div().flex().flex_col().gap_2()
                    .child(div().text_sm().child(format!("{}: {}", self.t("Reviewed current", "Hiện tại khi xem trước"), self.describe_appearance(review.current()))))
                    .child(div().text_sm().child(format!("{}: {}", self.t("Incoming", "Sẽ nhập"), self.describe_appearance(review.incoming()))))
                    .child(div().text_sm().child(self.t("This changes appearance only; no save or draft data is changed.", "Chỉ thay đổi giao diện; không sửa save hoặc dữ liệu bản nháp.")))
                    .child(div().flex().gap_2()
                        .child(Button::new("appearance-confirm").small().label(self.t("Confirm restore", "Xác nhận khôi phục")).disabled(blocked)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.busy && this.preferences.is_some()
                                    && let Some(review) = this.appearance.review.take()
                                {
                                    this.start(Request::AppearanceBackup(AppearanceAction::Confirm(review)), cx);
                                }
                            })))
                        .child(Button::new("appearance-cancel").small().label(self.t("Cancel", "Hủy")).disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.appearance.review = None;
                                cx.notify();
                            })))))
            })
    }
}
