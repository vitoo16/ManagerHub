//! Explicit scoped tactical scenario persistence; no implicit formation changes.
use super::*;

impl SquadControls {
    pub(in crate::ui) fn receive_tactical_library(&mut self, library: TacticalLibraryView) -> bool {
        let Some(view) = self.tactical.as_mut().filter(|_| self.tactical_visible) else {
            return false;
        };
        let restored = library.restored
            && library.saved.as_ref().is_some_and(|r| {
                r.scenarios.each_ref().map(|s| s.formation)
                    == view.scenarios.each_ref().map(|s| s.formation)
            });
        if restored && let Some(record) = &library.saved {
            view.scenarios = record.scenarios.clone();
            view.history.iter_mut().for_each(Vec::clear);
            view.invalidate();
        }
        view.library = Some(library.saved);
        view.archive = library.archive;
        view.confirm_forget = false;
        restored
    }
}
impl AppView {
    fn request_tactical_library(&mut self, action: TacticalLibraryAction, cx: &mut Context<Self>) {
        if let Some(id) = self.id() {
            self.start(Request::TacticalLibrary { id, action }, cx);
        }
    }
    pub(super) fn tactical_library_panel(
        &self,
        view: &TacticalView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .p_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Saved tactical scenarios", "Chiến thuật đã lưu")),
                    )
                    .child(
                        Button::new("tac-lib-read")
                            .outline()
                            .small()
                            .label(self.t("Read saved tactics", "Đọc chiến thuật đã lưu"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request_tactical_library(TacticalLibraryAction::Read, cx)
                            })),
                    ),
            );
        let Some(record) = view.library.as_ref() else {
            return panel;
        };
        panel = panel.child(self.artifact_archive_panel(
            managerhub_save_session::ArtifactKind::TacticalScenarios,
            record.is_some(),
            &view.archive,
            cx,
        ));
        if view.archive.review.is_some() {
            return panel;
        }
        let saved = record.as_ref();
        let matches = saved.is_some_and(|r| {
            r.scenarios.each_ref().map(|s| s.formation)
                == view.scenarios.each_ref().map(|s| s.formation)
        });
        panel = panel
            .child(div().text_sm().child(saved.map_or_else(
                || {
                    self.t(
                        "No saved scenarios for this club.",
                        "Chưa có chiến thuật đã lưu cho CLB này.",
                    )
                    .into()
                },
                |r| {
                    format!(
                        "{}: {} · A {} · B {}",
                        self.t("Saved (UTC)", "Lưu lúc (UTC)"),
                        r.saved_at,
                        formation_name(r.scenarios[0].formation),
                        formation_name(r.scenarios[1].formation)
                    )
                },
            )))
            .when(saved.is_some() && !matches, |d| {
                d.child(div().text_sm().text_color(cx.theme().danger).child(self.t(
                    "Match the saved A/B formations in Squad Planner before restoring.",
                    "Chọn đúng sơ đồ A/B đã lưu trong Xếp đội hình trước khi khôi phục.",
                )))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("tac-lib-save")
                            .primary()
                            .label(if saved.is_some() {
                                self.t("Replace saved tactics", "Thay chiến thuật đã lưu")
                            } else {
                                self.t("Save both scenarios", "Lưu hai phương án")
                            })
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(v) = this.squad_controls.tactical.as_ref()
                                    && let Some(saved) = &v.library
                                {
                                    this.request_tactical_library(
                                        TacticalLibraryAction::Save {
                                            scenarios: Box::new(v.scenarios.clone()),
                                            expected: saved.as_ref().map(|r| r.raw.clone()),
                                        },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("tac-lib-restore")
                            .outline()
                            .label(self.t("Restore tactics", "Khôi phục chiến thuật"))
                            .disabled(self.busy || !matches)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(v) = this.squad_controls.tactical.as_ref()
                                    && let Some(saved) = v.library.as_ref().and_then(Option::as_ref)
                                {
                                    this.request_tactical_library(
                                        TacticalLibraryAction::Restore {
                                            formations: v.scenarios.each_ref().map(|s| s.formation),
                                            expected: saved.raw.clone(),
                                        },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("tac-lib-forget")
                            .danger()
                            .label(self.t("Forget saved tactics", "Xóa chiến thuật đã lưu"))
                            .disabled(self.busy || saved.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(v) = this.squad_controls.tactical.as_mut() {
                                    v.confirm_forget = true;
                                }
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
                        "Permanently delete saved scenarios? Current hypotheses remain.",
                        "Xóa vĩnh viễn chiến thuật đã lưu? Giữ nguyên giả định hiện tại.",
                    )))
                    .child(
                        Button::new("tac-lib-forget-confirm")
                            .danger()
                            .label(self.t("Confirm delete", "Xác nhận xóa"))
                            .disabled(self.busy || saved.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(saved) = this
                                    .squad_controls
                                    .tactical
                                    .as_ref()
                                    .and_then(|v| v.library.as_ref())
                                    .and_then(Option::as_ref)
                                {
                                    this.request_tactical_library(
                                        TacticalLibraryAction::Forget {
                                            expected: saved.raw.clone(),
                                        },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("tac-lib-cancel")
                            .outline()
                            .label(self.t("Cancel", "Hủy"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(v) = this.squad_controls.tactical.as_mut() {
                                    v.confirm_forget = false;
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        panel
    }
}
