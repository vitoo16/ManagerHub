//! One explicit portable-backup interaction for the three single-record libraries.
use super::{
    AppView,
    file_dialog::FileDialog,
    squad::{
        formation_name,
        tactics::{level_label, width_label},
    },
};
use crate::workspace::{ArtifactArchiveAction, ArtifactArchiveState};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};
use managerhub_save_session::{
    ArtifactArchiveContent, ArtifactArchiveStatus, ArtifactKind, MatchdayPlanKey,
    ReviewedArtifactArchive,
};

impl AppView {
    fn artifact_context(
        &self,
        kind: ArtifactKind,
    ) -> Option<(Option<&str>, &ArtifactArchiveState)> {
        match kind {
            ArtifactKind::ScoutShortlist => self.scout.artifact_state(),
            _ if self.squad.is_some() => self.squad_controls.artifact_state(kind),
            _ => None,
        }
    }

    fn artifact_context_mut(&mut self, kind: ArtifactKind) -> Option<&mut ArtifactArchiveState> {
        match kind {
            ArtifactKind::ScoutShortlist => self.scout.artifact_state_mut(),
            _ if self.squad.is_some() => self.squad_controls.artifact_state_mut(kind),
            _ => None,
        }
    }

    fn artifact_picker(
        &mut self,
        kind: ArtifactKind,
        export: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.id() else {
            return;
        };
        let Some((expected, state)) = self.artifact_context(kind) else {
            return;
        };
        if state.review.is_some() || (export && expected.is_none()) {
            return;
        }
        let expected = expected.map(str::to_owned);
        let stale = self.t(
            "Library changed; read it again.",
            "Thư viện đã thay đổi; hãy đọc lại.",
        );
        let name = match kind {
            ArtifactKind::SquadPlans => "squad-plans",
            ArtifactKind::TacticalScenarios => "tactical-scenarios",
            ArtifactKind::ScoutShortlist => "scout-shortlist",
        };
        let dialog = if export {
            FileDialog::Save(format!("managerhub-{name}-backup-v1.json"))
        } else {
            FileDialog::Open(self.t(
                "Choose Browser, Tauri or native artifact backup (.json)",
                "Chọn bản sao Browser, Tauri hoặc native (.json)",
            ))
        };
        self.choose_file(
            dialog,
            move |this, path| {
                if this.id().as_ref() != Some(&id)
                    || this.artifact_context(kind).is_none_or(|(raw, state)| {
                        raw != expected.as_deref() || state.review.is_some()
                    })
                {
                    return Err(stale);
                }
                let action = if export {
                    ArtifactArchiveAction::Export {
                        expected: expected.ok_or(stale)?,
                        path,
                    }
                } else {
                    ArtifactArchiveAction::Review { expected, path }
                };
                Ok(action.request(id, kind))
            },
            window,
            cx,
        );
    }

    fn confirm_artifact_import(&mut self, kind: ArtifactKind, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(id) = self.id() else {
            return;
        };
        let Some((None, state)) = self.artifact_context(kind) else {
            return;
        };
        if !state
            .review
            .as_ref()
            .is_some_and(|r| r.kind() == kind && r.status() == ArtifactArchiveStatus::Available)
        {
            return;
        }
        if let Some(review) = self
            .artifact_context_mut(kind)
            .and_then(|state| state.review.take())
        {
            self.start(ArtifactArchiveAction::Confirm(review).request(id, kind), cx);
        }
    }

    pub(super) fn artifact_archive_panel(
        &self,
        kind: ArtifactKind,
        saved: bool,
        state: &ArtifactArchiveState,
        cx: &mut Context<Self>,
    ) -> Div {
        if let Some(review) = state.review.as_ref() {
            return self.artifact_review_panel(kind, saved, review, cx);
        }
        let mut panel = div().flex().flex_col().gap_1()
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Portable backup · Same source (and club where applicable) · No automatic restore",
                "Bản sao di động · Cùng nguồn (và CLB nếu có) · Không tự khôi phục",
            )))
            .child(div().flex().flex_wrap().gap_2()
                .child(Button::new(("artifact-export", kind as usize)).small().outline().label(self.t("Export backup…", "Xuất bản sao…"))
                    .disabled(self.busy || !saved).on_click(cx.listener(move |this, _, window, cx| this.artifact_picker(kind, true, window, cx))))
                .child(Button::new(("artifact-import", kind as usize)).small().outline().label(self.t("Review backup import…", "Xem trước nhập bản sao…"))
                    .disabled(self.busy).on_click(cx.listener(move |this, _, window, cx| this.artifact_picker(kind, false, window, cx)))));
        if state.exported || state.imported {
            panel = panel.child(div().text_sm().child(if state.exported {
                self.t("Backup saved.", "Đã xuất bản sao.")
            } else {
                self.t(
                    "Backup imported. Use Restore to apply it.",
                    "Đã nhập bản sao. Chọn Khôi phục để áp dụng.",
                )
            }));
        }
        panel
    }

    fn artifact_review_panel(
        &self,
        kind: ArtifactKind,
        saved: bool,
        review: &ReviewedArtifactArchive,
        cx: &mut Context<Self>,
    ) -> Div {
        use ArtifactArchiveStatus::*;
        let status = review.status();
        let mut panel = div().flex().flex_col().gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Review backup", "Xem trước bản sao")))
            .child(div().text_sm().child(format!("{}: {}", self.t("Saved at (UTC)", "Lưu lúc (UTC)"), review.content().saved_at())))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!("SHA-256: {}", review.sha256())))
            .child(div().text_sm().text_color(if status == Conflict {cx.theme().danger} else {cx.theme().foreground}).child(match status {
                Available => self.t("Verified for this scope. Import adds one saved record; current assumptions remain unchanged.", "Đã kiểm tra đúng phạm vi. Nhập thêm một bản ghi; giữ nguyên giả định hiện tại."),
                Identical => self.t("This saved record already exists. Nothing needs to change.", "Bản ghi này đã tồn tại. Không cần thay đổi."),
                Conflict => self.t("A different saved record exists. Nothing will be overwritten.", "Đã có bản ghi khác. Không ghi đè."),
                Restored => self.t("Backup imported.", "Đã nhập bản sao."),
            }));
        match review.content() {
            ArtifactArchiveContent::Squad(record) => {
                panel = panel.child(div().text_sm().child(format!(
                    "{}: {}",
                    self.t("Saved active plan", "Phương án đang chọn"),
                    if record.active == MatchdayPlanKey::A {
                        "A"
                    } else {
                        "B"
                    }
                )));
                for (i, plan) in record.plans.iter().enumerate() {
                    panel = panel.child(div().text_sm().child(format!(
                        "{} · {} · {} {} · {} {}",
                        if i == 0 { "A" } else { "B" },
                        formation_name(plan.formation),
                        plan.locked_slots.len(),
                        self.t("locked slots", "vị trí khóa"),
                        plan.excluded_player_ids.len(),
                        self.t("excluded players", "cầu thủ loại trừ")
                    )));
                }
            }
            ArtifactArchiveContent::Tactical(record) => {
                for (i, scenario) in record.scenarios.iter().enumerate() {
                    let ins = &scenario.instructions;
                    panel = panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                                "{} · {}",
                                if i == 0 { "A" } else { "B" },
                                formation_name(scenario.formation)
                            )))
                            .child(div().text_sm().child(format!(
                                "{}: {} · {}: {} · {}: {} · {}: {}",
                                self.t("Width", "Độ rộng"),
                                width_label(ins.width, self.vi()),
                                self.t("Tempo", "Nhịp độ"),
                                level_label(ins.tempo, self.vi()),
                                self.t("Pressing", "Áp sát"),
                                level_label(ins.pressing, self.vi()),
                                self.t("Defensive line", "Hàng phòng ngự"),
                                level_label(ins.defensive_line, self.vi())
                            ))),
                    );
                }
            }
            ArtifactArchiveContent::Scout(record) => {
                panel = panel.child(div().text_sm().child(format!(
                    "{} {}",
                    record.player_ids.len(),
                    self.t("player IDs", "ID cầu thủ")
                )));
                if !record.player_ids.is_empty() {
                    panel = panel.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(record.player_ids.join(" · ")),
                    );
                }
            }
        }
        panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new(("artifact-confirm", kind as usize))
                        .primary()
                        .label(self.t("Confirm backup import", "Xác nhận nhập bản sao"))
                        .disabled(self.busy || saved || status != Available)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.confirm_artifact_import(kind, cx)
                        })),
                )
                .child(
                    Button::new(("artifact-close", kind as usize))
                        .outline()
                        .label(self.t("Close preview", "Đóng xem trước"))
                        .disabled(self.busy)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(state) = this.artifact_context_mut(kind) {
                                state.review = None;
                            }
                            cx.notify();
                        })),
                ),
        )
    }
}
