//! Portable backup and CSV dialogs: exact source token and explicit review.
use super::{Action, AppView, Plan, StorageAction, property};
use crate::ui::{Request, file_dialog::FileDialog};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};
use managerhub_save_session::{ArtifactArchiveStatus, SquadPlanInput};

pub(super) enum FileOperation {
    Csv(Box<[Plan; 2]>, Option<String>),
    Backup(String),
    Review,
}

impl AppView {
    pub(super) fn squad_file(
        &mut self,
        op: FileOperation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((page, snapshot)) = self
            .player_library
            .view
            .as_ref()
            .and_then(|v| v.page.as_ref().zip(v.snapshot.as_ref()))
        else {
            return;
        };
        let id = page.summary.id.clone();
        let expected = snapshot.token.clone();
        let dialog = match &op {
            FileOperation::Csv(..) => FileDialog::Save("ManagerHub-imported-plans.csv".into()),
            FileOperation::Backup(_) => FileDialog::Save("ManagerHub-squad-plans-v1.json".into()),
            FileOperation::Review => FileDialog::Open(self.t(
                "Choose squad plans backup (.json)",
                "Chọn bản sao phương án (.json)",
            )),
        };
        let stale = self.t("Roster changed; retry.", "Roster đã thay đổi; thử lại.");
        self.player_library.squad.invalidate_review();
        self.choose_file(
            dialog,
            move |this, path| {
                let source = this
                    .player_library
                    .view
                    .as_ref()
                    .and_then(|v| v.page.as_ref().zip(v.snapshot.as_ref()));
                if !source.is_some_and(|(p, s)| p.summary.id == id && s.token == expected) {
                    return Err(stale);
                }
                if let FileOperation::Csv(plans, club) = &op
                    && (plans.as_ref() != &this.player_library.squad.scopes.drafts.plans
                        || club != &this.player_library.squad.scopes.club)
                {
                    return Err(stale);
                }
                Ok(Request::PlayerLibrary(Action::SquadStorage {
                    id,
                    expected,
                    action: match op {
                        FileOperation::Csv(plans, club) => {
                            StorageAction::ExportCsv { plans, club, path }
                        }
                        FileOperation::Backup(expected) => {
                            StorageAction::ExportBackup { expected, path }
                        }
                        FileOperation::Review => StorageAction::ReviewBackup { path },
                    },
                }))
            },
            window,
            cx,
        );
    }

    pub(super) fn roster_squad_storage_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = &self.player_library.squad;
        if state.scopes.club.is_some() {
            return div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Club drafts are temporary. Export club A/B CSV, or return to the entire export to save or restore portable plans. Your full-export drafts are preserved.",
                "Bản nháp CLB dùng tạm thời. Xuất CSV A/B của CLB hoặc quay về toàn bộ file để lưu/khôi phục portable. Bản nháp toàn bộ file được giữ nguyên."
            ));
        }
        let mut panel = div().flex().flex_col().gap_2().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Saved plans", "Phương án đã lưu")))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t("Explicit local save · only formation and player IDs, bound to this exact export. Restore replaces the current two drafts. Maximum saved record: 12 KB.", "Lưu cục bộ rõ ràng · chỉ sơ đồ và ID cầu thủ, gắn với đúng file xuất này. Khôi phục thay thế hai bản nháp hiện tại. Bản lưu tối đa 12 KB.")))
            .child(Button::new("export-plan-refresh-storage").small().outline().label(self.t("Refresh saved status", "Làm mới trạng thái lưu")).disabled(self.busy).on_click(cx.listener(|this, _, _, cx| this.request_roster_squad_storage(StorageAction::Read, cx))));
        let Some(storage) = &state.storage else {
            return panel;
        };
        if !storage.can_persist || storage.storage_blocked {
            return panel.child(div().text_sm().child(if storage.storage_blocked {
                self.t(
                    "Saved record cannot be read or validated. It will not be overwritten.",
                    "Không thể đọc hoặc xác minh bản lưu. Không ghi đè.",
                )
            } else {
                self.t(
                    "This export exceeds the supported fingerprint limit. Plans remain temporary.",
                    "File xuất vượt giới hạn tạo dấu vân tay. Phương án chỉ dùng tạm thời.",
                )
            }));
        }
        let saved = storage.saved.as_ref();
        let changed = saved.is_none_or(|saved| {
            saved.plans != state.scopes.drafts.plans || saved.active != state.active_key()
        });
        let raw = saved.map(|s| s.raw.clone());
        let expected = raw.clone();
        panel = panel
            .child(property(
                self.t("Last saved", "Lưu lần cuối").into(),
                saved.map_or_else(|| self.t("None", "Chưa có").into(), |s| s.saved_at.clone()),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("export-plan-save")
                            .small()
                            .primary()
                            .label(if saved.is_some() {
                                self.t("Update saved plans", "Cập nhật phương án đã lưu")
                            } else {
                                self.t("Save both plans", "Lưu cả hai phương án")
                            })
                            .disabled(self.busy || !changed)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let state = &this.player_library.squad;
                                let input = Box::new(SquadPlanInput {
                                    plans: state.scopes.drafts.plans.clone(),
                                    active: state.active_key(),
                                    saved_at: chrono::Utc::now()
                                        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                                });
                                this.request_roster_squad_storage(
                                    StorageAction::Save {
                                        input,
                                        expected: expected.clone(),
                                    },
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("export-plan-restore")
                            .small()
                            .outline()
                            .label(self.t("Restore both plans", "Khôi phục cả hai phương án"))
                            .disabled(self.busy || raw.is_none() || !changed)
                            .on_click(cx.listener({
                                let raw = raw.clone();
                                move |this, _, _, cx| {
                                    if let Some(expected) = raw.clone() {
                                        this.request_roster_squad_storage(
                                            StorageAction::Restore { expected },
                                            cx,
                                        );
                                    }
                                }
                            })),
                    )
                    .child(
                        Button::new("export-plan-forget")
                            .small()
                            .outline()
                            .label(self.t("Forget saved", "Xóa bản đã lưu"))
                            .disabled(self.busy || raw.is_none() || state.confirm_forget)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player_library.squad.confirm_forget = true;
                                cx.notify();
                            })),
                    ),
            );
        panel = panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("export-plan-backup")
                        .small()
                        .outline()
                        .label(self.t("Export saved backup", "Xuất bản sao đã lưu"))
                        .disabled(self.busy || raw.is_none())
                        .on_click(cx.listener({
                            let raw = raw.clone();
                            move |this, _, w, cx| {
                                if let Some(raw) = raw.clone() {
                                    this.squad_file(FileOperation::Backup(raw), w, cx);
                                }
                            }
                        })),
                )
                .child(
                    Button::new("export-plan-review-backup")
                        .small()
                        .outline()
                        .label(self.t("Review backup", "Kiểm tra bản sao"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.squad_file(FileOperation::Review, w, cx)
                        })),
                ),
        );
        if let Some(review) = &storage.preview {
            let status = match review.status {
                ArtifactArchiveStatus::Available => self.t(
                    "Ready to import (no saved record)",
                    "Có thể nhập (chưa có bản lưu)",
                ),
                ArtifactArchiveStatus::Identical => {
                    self.t("Identical saved record", "Trùng bản lưu hiện có")
                }
                ArtifactArchiveStatus::Conflict => {
                    self.t("Conflict · no overwrite", "Xung đột · không ghi đè")
                }
                ArtifactArchiveStatus::Restored => self.t(
                    "Backup imported · restore drafts explicitly",
                    "Đã nhập bản sao · khôi phục bản nháp riêng",
                ),
            };
            let sha = review.sha256.clone();
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .child(div().font_weight(FontWeight::MEDIUM).child(status))
                    .child(div().text_xs().child(format!(
                        "{} · {:?} · A: {} {} / {} {} · B: {} {} / {} {}",
                        review.saved_at,
                        review.active,
                        review.pins[0],
                        self.t("pins", "khóa"),
                        review.exclusions[0],
                        self.t("excluded", "loại"),
                        review.pins[1],
                        self.t("pins", "khóa"),
                        review.exclusions[1],
                        self.t("excluded", "loại")
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("export-plan-confirm-backup")
                                    .small()
                                    .primary()
                                    .label(
                                        self.t(
                                            "Import reviewed backup",
                                            "Nhập bản sao đã kiểm tra",
                                        ),
                                    )
                                    .disabled(
                                        self.busy
                                            || review.status != ArtifactArchiveStatus::Available,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.request_roster_squad_storage(
                                            StorageAction::ConfirmBackup {
                                                sha256: sha.clone(),
                                            },
                                            cx,
                                        )
                                    })),
                            )
                            .child(
                                Button::new("export-plan-cancel-backup")
                                    .small()
                                    .outline()
                                    .label(self.t("Dismiss", "Đóng"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.request_roster_squad_storage(
                                            StorageAction::CancelBackup,
                                            cx,
                                        )
                                    })),
                            ),
                    ),
            );
        }
        if changed {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                    "Current drafts are not saved. Closing this roster discards unsaved changes.",
                    "Các bản nháp hiện tại chưa được lưu. Đóng roster sẽ bỏ thay đổi chưa lưu.",
                )),
            );
        }
        if state.confirm_forget {
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(self.t(
                        "Forget only the saved plans? Current drafts stay.",
                        "Chỉ xóa bản đã lưu? Các bản nháp hiện tại vẫn giữ.",
                    ))
                    .child(
                        Button::new("export-plan-confirm-forget")
                            .small()
                            .danger()
                            .label(self.t("Confirm forget", "Xác nhận xóa"))
                            .disabled(self.busy || raw.is_none())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(expected) = raw.clone() {
                                    this.request_roster_squad_storage(
                                        StorageAction::Forget { expected },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("export-plan-keep")
                            .small()
                            .label(self.t("Keep", "Giữ"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player_library.squad.confirm_forget = false;
                                cx.notify();
                            })),
                    ),
            );
        }
        panel
    }
}
