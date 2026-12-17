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
        let Some(selection) = self.selection.as_ref() else {
            return;
        };
        let id = selection.id.clone();
        let filename = request.filename(&selection.source.file_name);
        let stale = self.t(
            "Career changed; export cancelled.",
            "Career đã thay đổi; hủy xuất báo cáo.",
        );
        self.choose_file(
            super::file_dialog::FileDialog::Save(filename),
            move |this, path| {
                if this.id().as_ref() != Some(&id) {
                    return Err(stale);
                }
                Ok(Request::ExportReport {
                    id,
                    request: Box::new(request),
                    path,
                })
            },
            window,
            cx,
        );
    }
}
