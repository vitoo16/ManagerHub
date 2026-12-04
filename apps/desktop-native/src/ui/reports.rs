//! Explicit platform save dialog, verified revision, add-only report export.
use super::{AppView, Request};
use gpui_kit::{
    component::{Disableable, button::Button},
    *,
};
use managerhub_save_session::ReportRequest;

impl AppView {
    pub(super) fn report_button(
        &self,
        id: &'static str,
        request: ReportRequest,
        unavailable: bool,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(id)
            .outline()
            .label(self.t("Export CSV", "Xuất CSV"))
            .disabled(self.busy || unavailable)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.export_report(request.clone(), window, cx)
            }))
    }
    fn export_report(
        &mut self,
        request: ReportRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        let Some(selection) = self.selection.as_ref() else {
            return;
        };
        let id = selection.id.clone();
        let filename = request.filename(&selection.source.file_name);
        let Some(directory) = dirs::document_dir().or_else(dirs::home_dir) else {
            self.error = Some(
                self.t(
                    "No local document directory.",
                    "Không tìm thấy thư mục tài liệu cục bộ.",
                )
                .into(),
            );
            cx.notify();
            return;
        };
        self.busy = true;
        self.error = None;
        self.notice = None;
        cx.notify();
        let receiver = cx.prompt_for_new_path(&directory, Some(&filename));
        cx.spawn_in(window, async move |view, cx| {
            let selected = receiver.await;
            _ = view.update_in(cx, |this, _, cx| {
                this.busy = false;
                match selected {
                    Ok(Ok(Some(path))) if this.id().as_ref() == Some(&id) => this.start(
                        Request::ExportReport {
                            id,
                            request: Box::new(request),
                            path,
                        },
                        cx,
                    ),
                    Ok(Ok(None)) => {}
                    Ok(Ok(Some(_))) => {
                        this.error = Some(
                            this.t(
                                "Career changed; export cancelled.",
                                "Career đã thay đổi; hủy xuất báo cáo.",
                            )
                            .into(),
                        );
                    }
                    _ => {
                        this.error = Some(
                            this.t("File picker failed.", "Không thể mở hộp chọn tệp.")
                                .into(),
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
