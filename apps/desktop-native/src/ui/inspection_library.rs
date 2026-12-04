//! Save Library is an app-global historical metadata view, separate from live career inspection.
use super::{AppView, Request};
use crate::workspace::{InspectionAction, InspectionView};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};

#[derive(Default)]
pub(super) struct LibraryControls {
    pub(super) view: Option<Box<InspectionView>>,
    offset: usize,
    selected: Option<String>,
    confirming: Option<String>,
}

impl AppView {
    pub(super) fn accept_inspections(&mut self, view: Box<InspectionView>) {
        self.inspection_library.offset = self
            .inspection_library
            .offset
            .min(view.records.len().saturating_sub(1) / 10 * 10);
        self.inspection_library.confirming = None;
        if view.exported {
            self.notice = Some(
                self.t("Inspection archive saved.", "Đã lưu kho metadata.")
                    .into(),
            );
        }
        self.inspection_library.view = Some(view);
    }

    fn inspection_request(&mut self, action: InspectionAction, cx: &mut Context<Self>) {
        self.start(Request::Inspections(action), cx);
    }

    fn inspection_picker(&mut self, export: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(view) = self.inspection_library.view.as_ref() else {
            return;
        };
        let expected = view.token.clone();
        if export && expected.is_none() {
            return;
        }
        self.busy = true;
        self.error = None;
        self.notice = None;
        cx.notify();
        if export {
            let Some(directory) = dirs::document_dir().or_else(dirs::home_dir) else {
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
            let receiver = cx.prompt_for_new_path(&directory, Some("ManagerHub-inspections.json"));
            cx.spawn_in(window, async move |view, cx| {
                let result = receiver.await;
                _ = view.update_in(cx, |this, _, cx| {
                    this.busy = false;
                    match result {
                        Ok(Ok(Some(path))) if this.inspection_library.view.is_some() => {
                            if let Some(expected) = expected {
                                this.inspection_request(
                                    InspectionAction::Export { path, expected },
                                    cx,
                                );
                            }
                        }
                        Ok(Ok(_)) => {}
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
        } else {
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some(
                    self.t(
                        "Select ManagerHub inspection archive (.json)",
                        "Chọn kho metadata ManagerHub (.json)",
                    )
                    .into(),
                ),
            });
            cx.spawn_in(window, async move |view, cx| {
                let result = receiver.await;
                _ = view.update_in(cx, |this, _, cx| {
                    this.busy = false;
                    match result {
                        Ok(Ok(Some(mut paths))) if this.inspection_library.view.is_some() => {
                            if let Some(path) = paths.pop() {
                                this.inspection_request(
                                    InspectionAction::ReviewImport { path },
                                    cx,
                                );
                            }
                        }
                        Ok(Ok(_)) => {}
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

    pub(super) fn inspections_panel(
        &self,
        view: &InspectionView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let token = view.token.clone();
        let id = self.id();
        let review = view.review;
        let controls = &self.inspection_library;
        let disabled = self.busy || review.is_some();
        let mut panel = div().id("inspections-scroll").flex_1().min_w_0().min_h_0().overflow_y_scroll().p_4().flex().flex_col().gap_3()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(self.t("Save Library", "Thư viện save")))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Historical inspection metadata only. Open the original .fm separately to verify or work with it. No file path or save bytes are stored here.", "Chỉ lưu metadata kiểm tra trong quá khứ. Mở tệp .fm riêng để xác thực hoặc làm việc. Không lưu đường dẫn hay nội dung save.")))
            .child(div().flex().gap_2().flex_wrap()
                .child(Button::new("inspections-refresh").small().label(self.t("Refresh", "Tải lại")).disabled(self.busy).on_click(cx.listener(|this, _, _, cx| this.inspection_request(InspectionAction::Read, cx))))
                .child(Button::new("inspections-save").primary().small().label(self.t("Save current inspection", "Lưu kiểm tra hiện tại")).disabled(disabled || id.is_none()).on_click(cx.listener({ let expected = token.clone(); move |this, _, _, cx| {
                    if let Some(id) = this.id() { this.inspection_request(InspectionAction::Save { id, expected: expected.clone() }, cx); }
                }})))
                .child(Button::new("inspections-export").small().label(self.t("Export archive", "Xuất kho")).disabled(disabled || token.is_none()).on_click(cx.listener(|this, _, window, cx| this.inspection_picker(true, window, cx))))
                .child(Button::new("inspections-import").small().label(self.t("Review import…", "Xem trước nhập…")).disabled(disabled).on_click(cx.listener(|this, _, window, cx| this.inspection_picker(false, window, cx)))))
            .child(div().text_sm().child(format!("{} / 50 {}", view.records.len(), self.t("records", "bản ghi"))));
        if let Some(review) = review {
            panel = panel.child(
                div()
                    .p_3()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div().font_weight(FontWeight::SEMIBOLD).child(
                            self.t("Import preview · add-only", "Xem trước nhập · chỉ thêm"),
                        ),
                    )
                    .child(format!(
                        "{}: {} · {}: {}",
                        self.t("New", "Mới"),
                        review.added,
                        self.t("Identical", "Trùng khớp"),
                        review.duplicates
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                Button::new("inspections-import-confirm")
                                    .primary()
                                    .small()
                                    .label(self.t("Confirm import", "Xác nhận nhập"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener({
                                        let expected = token.clone();
                                        move |this, _, _, cx| {
                                            this.inspection_request(
                                                InspectionAction::ConfirmImport {
                                                    expected: expected.clone(),
                                                },
                                                cx,
                                            )
                                        }
                                    })),
                            )
                            .child(
                                Button::new("inspections-import-cancel")
                                    .small()
                                    .label(self.t("Cancel", "Hủy"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.inspection_request(InspectionAction::CancelImport, cx)
                                    })),
                            ),
                    ),
            );
        }
        for (i, record) in view
            .records
            .iter()
            .enumerate()
            .skip(controls.offset)
            .take(10)
        {
            let id = record.id.clone();
            let selected = controls.selected.as_ref() == Some(&id);
            let confirming = controls.confirming.as_ref() == Some(&id);
            let mut row = div()
                .p_3()
                .border_1()
                .border_color(cx.theme().border)
                .rounded(cx.theme().radius)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(record.name.clone()),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{} · {:.2} MiB",
                                    record.imported_at,
                                    record.size as f64 / 1048576.0
                                )),
                        )
                        .child(
                            Button::new(("inspection-detail", i))
                                .small()
                                .label(if selected {
                                    self.t("Hide", "Ẩn")
                                } else {
                                    self.t("Details", "Chi tiết")
                                })
                                .disabled(self.busy)
                                .on_click(cx.listener({
                                    let id = id.clone();
                                    move |this, _, _, cx| {
                                        let controls = &mut this.inspection_library;
                                        controls.selected =
                                            if controls.selected.as_ref() == Some(&id) {
                                                None
                                            } else {
                                                Some(id.clone())
                                            };
                                        controls.confirming = None;
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(
                            Button::new(("inspection-remove", i))
                                .small()
                                .danger()
                                .label(if confirming {
                                    self.t("Confirm remove", "Xác nhận xóa")
                                } else {
                                    self.t("Remove…", "Xóa…")
                                })
                                .disabled(disabled || token.is_none())
                                .on_click(cx.listener({
                                    let id = id.clone();
                                    let expected = token.clone();
                                    move |this, _, _, cx| {
                                        if this.inspection_library.confirming.as_ref() == Some(&id)
                                        {
                                            if let Some(expected) = expected.clone() {
                                                this.inspection_request(
                                                    InspectionAction::Remove {
                                                        id: id.clone(),
                                                        expected,
                                                    },
                                                    cx,
                                                );
                                            }
                                        } else {
                                            this.inspection_library.confirming = Some(id.clone());
                                            cx.notify();
                                        }
                                    }
                                })),
                        )
                        .when(confirming, |el| {
                            el.child(
                                Button::new(("inspection-keep", i))
                                    .small()
                                    .label(self.t("Keep", "Giữ"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.inspection_library.confirming = None;
                                        cx.notify();
                                    })),
                            )
                        }),
                );
            if selected {
                row = row
                    .child(div().text_sm().child(format!(
                            "{} · {} · {}",
                            record.edition.as_deref().unwrap_or("—"),
                            record
                                .build
                                .as_deref()
                                .filter(|s| !s.is_empty())
                                .unwrap_or("—"),
                            match record.support {
                                "decoded" => self.t("Decoded", "Đã giải mã"),
                                "signature_only" => self.t("Signature only", "Chỉ chữ ký"),
                                _ => self.t("Unrecognized", "Chưa nhận dạng"),
                            }
                        )))
                    .child(div().text_sm().child(format!(
                        "SHA-256: {}",
                        record.sha256.as_deref().unwrap_or("—")
                    )))
                    .child(div().text_sm().child(format!(
                        "{}: {}",
                        self.t("Signature", "Chữ ký"),
                        record.signature
                    )))
                    .children(record.warnings.iter().map(|warning| {
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(match warning.as_str() {
                                "Historical metadata from a provisional native decode; not current file verification." => self.t("Historical metadata from a provisional native decode; not current file verification.", "Metadata từ lần giải mã thử nghiệm trước; không xác minh file hiện tại.").into(),
                                "Game version was not observed." => self.t("Game version was not observed.", "Chưa quan sát được phiên bản game.").into(),
                                _ => warning.clone(),
                            })
                    }));
            }
            panel = panel.child(row);
        }
        panel.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("inspection-prev")
                        .small()
                        .label(self.t("Previous", "Trước"))
                        .disabled(self.busy || controls.offset == 0)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.inspection_library.offset =
                                this.inspection_library.offset.saturating_sub(10);
                            this.inspection_library.confirming = None;
                            cx.notify();
                        })),
                )
                .child(format!(
                    "{} / {}",
                    controls.offset / 10 + 1,
                    view.records.len().div_ceil(10).max(1)
                ))
                .child(
                    Button::new("inspection-next")
                        .small()
                        .label(self.t("Next", "Tiếp"))
                        .disabled(self.busy || controls.offset + 10 >= view.records.len())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.inspection_library.offset += 10;
                            this.inspection_library.confirming = None;
                            cx.notify();
                        })),
                ),
        )
    }
}
