//! Explicit A/B persistence into the existing scoped native store.
use super::*;

impl SquadControls {
    pub(in crate::ui) fn receive_library(
        &mut self,
        view: SquadLibraryView,
    ) -> Option<Box<SessionSquad>> {
        if view.restored.is_some()
            && let Some(record) = &view.saved
        {
            self.active = match record.active {
                MatchdayPlanKey::A => 0,
                MatchdayPlanKey::B => 1,
            };
            self.slot = None;
            self.clear_candidates();
            self.exclusions_page = 0;
            self.accept_plans(record.plans.clone());
        }
        self.library = Some(view.saved);
        self.archive = view.archive;
        self.confirm_forget = false;
        view.restored
    }
}

impl AppView {
    fn request_squad_library(&mut self, action: SquadLibraryAction, cx: &mut Context<Self>) {
        if let Some(id) = self.id() {
            self.start(Request::SquadLibrary { id, action }, cx);
        }
    }
    pub(super) fn squad_library_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = &self.squad_controls;
        let mut panel=div().flex().flex_col().gap_2().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
            .child(div().flex().gap_2().items_center()
                .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(self.t("Saved A/B plans","Phương án A/B đã lưu")))
                .child(Button::new("squad-library-read").small().outline().label(self.t("Read saved plans","Đọc phương án đã lưu")).disabled(self.busy)
                    .on_click(cx.listener(|this,_,_,cx|this.request_squad_library(SquadLibraryAction::Read,cx)))))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Saved separately for this source and managed club. Restore requires explicit action.","Lưu riêng theo nguồn và CLB quản lý. Chỉ khôi phục khi chọn rõ ràng.")));
        let Some(saved) = controls.library.as_ref() else {
            return panel;
        };
        panel = panel.child(self.artifact_archive_panel(
            managerhub_save_session::ArtifactKind::SquadPlans,
            saved.is_some(),
            &controls.archive,
            cx,
        ));
        if controls.archive.review.is_some() {
            return panel;
        }
        let expected = saved.as_ref().map(|r| r.raw.clone());
        panel = panel
            .child(if let Some(record) = saved {
                div().text_sm().child(format!(
                    "{}: {} · A {} · B {}",
                    self.t("Saved at (UTC)", "Lưu lúc (UTC)"),
                    record.saved_at,
                    formation_name(record.plans[0].formation),
                    formation_name(record.plans[1].formation)
                ))
            } else {
                div()
                    .text_sm()
                    .child(self.t("No saved plan pair.", "Chưa có cặp phương án đã lưu."))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("squad-save")
                            .primary()
                            .label(if expected.is_some() {
                                self.t("Replace saved pair", "Thay cặp đã lưu")
                            } else {
                                self.t("Save A/B plans", "Lưu phương án A/B")
                            })
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(saved) = this.squad_controls.library.as_ref() {
                                    let expected = saved.as_ref().map(|r| r.raw.clone());
                                    this.request_squad_library(
                                        SquadLibraryAction::Save {
                                            plans: Box::new(this.squad_controls.plans.clone()),
                                            active: if this.squad_controls.active == 0 {
                                                MatchdayPlanKey::A
                                            } else {
                                                MatchdayPlanKey::B
                                            },
                                            expected,
                                        },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("squad-restore")
                            .outline()
                            .label(self.t("Restore saved A/B", "Khôi phục A/B đã lưu"))
                            .disabled(self.busy || expected.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(expected) = this
                                    .squad_controls
                                    .library
                                    .as_ref()
                                    .and_then(|s| s.as_ref())
                                    .map(|s| s.raw.clone())
                                {
                                    this.request_squad_library(
                                        SquadLibraryAction::Restore { expected },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("squad-forget")
                            .danger()
                            .label(self.t("Forget saved A/B", "Xóa A/B đã lưu"))
                            .disabled(self.busy || expected.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.squad_controls.confirm_forget = true;
                                cx.notify();
                            })),
                    ),
            );
        if controls.confirm_forget {
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().text_sm().child(self.t(
                        "Permanently remove saved plans? Current hypotheses remain unchanged.",
                        "Xóa vĩnh viễn phương án đã lưu? Giữ nguyên giả định hiện tại.",
                    )))
                    .child(
                        Button::new("squad-forget-confirm")
                            .danger()
                            .label(self.t("Confirm delete", "Xác nhận xóa"))
                            .disabled(self.busy || expected.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(expected) = this
                                    .squad_controls
                                    .library
                                    .as_ref()
                                    .and_then(|s| s.as_ref())
                                    .map(|s| s.raw.clone())
                                {
                                    this.request_squad_library(
                                        SquadLibraryAction::Forget { expected },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("squad-forget-cancel")
                            .outline()
                            .label(self.t("Cancel", "Hủy"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.squad_controls.confirm_forget = false;
                                cx.notify();
                            })),
                    ),
            );
        }
        panel
    }
}
