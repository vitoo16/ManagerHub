//! Explicit source-scoped shortlist persistence, IDs only.
use super::*;
impl ScoutView {
    pub(in crate::ui) fn receive_library(&mut self, view: ScoutLibraryView) {
        if let Some(restored) = view.restored {
            self.receive(restored);
        }
        self.library = Some(view.saved);
        self.archive = view.archive;
        self.confirm_forget = false;
    }
}
impl AppView {
    fn request_scout_library(&mut self, action: ScoutLibraryAction, cx: &mut Context<Self>) {
        if let Some(id) = self.id() {
            self.start(Request::ScoutLibrary { id, action }, cx);
        }
    }
    pub(super) fn scout_library_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = &self.scout;
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Saved shortlist", "Danh sách đã lưu")),
                    )
                    .child(
                        Button::new("scout-library-read")
                            .small()
                            .outline()
                            .label(self.t("Read saved list", "Đọc danh sách đã lưu"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request_scout_library(ScoutLibraryAction::Read, cx)
                            })),
                    ),
            );
        let Some(saved) = view.library.as_ref() else {
            return panel;
        };
        panel = panel.child(self.artifact_archive_panel(
            managerhub_save_session::ArtifactKind::ScoutShortlist,
            saved.is_some(),
            &view.archive,
            cx,
        ));
        if view.archive.review.is_some() {
            return panel;
        }
        panel = panel
            .child(div().text_sm().child(saved.as_ref().map_or_else(
                || {
                    self.t("No saved shortlist.", "Chưa có danh sách đã lưu.")
                        .into()
                },
                |r| {
                    format!(
                        "{} · {} · {}",
                        self.t("Saved (UTC)", "Lưu lúc (UTC)"),
                        r.saved_at,
                        r.player_ids.len()
                    )
                },
            )))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("scout-library-save")
                            .primary()
                            .label(if saved.is_some() {
                                self.t("Replace saved list", "Thay danh sách đã lưu")
                            } else {
                                self.t("Save shortlist", "Lưu danh sách")
                            })
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(saved) = this.scout.library.as_ref() {
                                    this.request_scout_library(
                                        ScoutLibraryAction::Save {
                                            ids: this.scout.ids.clone(),
                                            expected: saved.as_ref().map(|r| r.raw.clone()),
                                        },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("scout-library-restore")
                            .outline()
                            .label(self.t("Restore", "Khôi phục"))
                            .disabled(self.busy || saved.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(r) =
                                    this.scout.library.as_ref().and_then(Option::as_ref)
                                {
                                    this.request_scout_library(
                                        ScoutLibraryAction::Restore {
                                            expected: r.raw.clone(),
                                        },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("scout-library-forget")
                            .danger()
                            .label(self.t("Forget saved list", "Xóa danh sách đã lưu"))
                            .disabled(self.busy || saved.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.scout.confirm_forget = true;
                                cx.notify();
                            })),
                    ),
            );
        if view.confirm_forget {
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().text_sm().child(self.t(
                        "Delete saved list permanently? Current shortlist stays.",
                        "Xóa vĩnh viễn danh sách đã lưu? Giữ danh sách hiện tại.",
                    )))
                    .child(
                        Button::new("scout-library-confirm")
                            .danger()
                            .label(self.t("Confirm delete", "Xác nhận xóa"))
                            .disabled(self.busy || saved.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(r) =
                                    this.scout.library.as_ref().and_then(Option::as_ref)
                                {
                                    this.request_scout_library(
                                        ScoutLibraryAction::Forget {
                                            expected: r.raw.clone(),
                                        },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("scout-library-cancel")
                            .outline()
                            .label(self.t("Cancel", "Hủy"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.scout.confirm_forget = false;
                                cx.notify();
                            })),
                    ),
            );
        }
        panel
    }
}
