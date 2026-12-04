//! Shared explicit local file picker; no write before user selects a destination.
use super::{AppView, Request};
use gpui_kit::*;
use std::path::PathBuf;

pub(super) enum FileDialog {
    Open(&'static str),
    Save(String),
}

impl AppView {
    pub(super) fn choose_file(
        &mut self,
        dialog: FileDialog,
        request: impl FnOnce(&Self, PathBuf) -> Result<Request, &'static str> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        self.notice = None;
        cx.notify();
        let directory = dirs::document_dir().or_else(dirs::home_dir);
        match dialog {
            FileDialog::Open(prompt) => {
                let receiver = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some(prompt.into()),
                });
                cx.spawn_in(window, async move |view, cx| {
                    let result = receiver.await;
                    _ = view.update_in(cx, |this, _, cx| {
                        this.busy = false;
                        match result {
                            Ok(Ok(Some(mut paths))) => {
                                if let Some(path) = paths.pop() {
                                    this.finish_file_choice(request(this, path), cx);
                                }
                            }
                            Ok(Ok(None)) => {}
                            _ => {
                                this.error = Some(
                                    this.t("File picker failed.", "Không thể mở hộp chọn tệp.")
                                        .into(),
                                )
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            FileDialog::Save(filename) => {
                let Some(directory) = directory else {
                    self.busy = false;
                    self.error = Some(
                        self.t(
                            "No local document directory.",
                            "Không tìm thấy thư mục tài liệu.",
                        )
                        .into(),
                    );
                    cx.notify();
                    return;
                };
                let receiver = cx.prompt_for_new_path(&directory, Some(&filename));
                cx.spawn_in(window, async move |view, cx| {
                    let result = receiver.await;
                    _ = view.update_in(cx, |this, _, cx| {
                        this.busy = false;
                        match result {
                            Ok(Ok(Some(path))) => this.finish_file_choice(request(this, path), cx),
                            Ok(Ok(None)) => {}
                            _ => {
                                this.error = Some(
                                    this.t("File picker failed.", "Không thể mở hộp chọn tệp.")
                                        .into(),
                                )
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
    }

    fn finish_file_choice(
        &mut self,
        request: Result<Request, &'static str>,
        cx: &mut Context<Self>,
    ) {
        match request {
            Ok(request) => self.start(request, cx),
            Err(error) => self.error = Some(error.into()),
        }
    }
}
