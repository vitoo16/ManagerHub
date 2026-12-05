//! Imported scouting controls; all roster membership and writes are checked by the worker.
use super::{Action, AppView, PlayerLibraryView, property};
use crate::ui::scout::choice;
use crate::ui::{Request, file_dialog::FileDialog};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};
use managerhub_domain::roles::{RoleEvidence, ScoredRole, role_choices};
use managerhub_save_session::{
    ArtifactArchiveStatus, DraftEntity,
    player_library::{ImportedShortlistAction as A, ImportedShortlistView, PlayerDetail},
};

pub(super) struct Controls {
    pub(super) visible: bool,
    pub(super) result: Option<ImportedShortlistView>,
    pub(super) offset: usize,
    pub(super) slot_depth: super::slot_depth::Controls,
    role: String,
    reference: Option<String>,
    choose_role: bool,
    confirm_forget: bool,
    explain: Option<String>,
}
impl Default for Controls {
    fn default() -> Self {
        Self {
            visible: false,
            result: None,
            offset: 0,
            slot_depth: Default::default(),
            role: "advanced-forward".into(),
            reference: None,
            choose_role: false,
            confirm_forget: false,
            explain: None,
        }
    }
}

enum FileOperation {
    Csv,
    Backup(String),
    Review,
}

impl AppView {
    pub(super) fn invalidate_shortlist_review(&mut self) {
        let state = &mut self.player_library.shortlist;
        state.confirm_forget = false;
        state.explain = None;
        state.slot_depth.clear_result();
        if let Some(result) = state.result.as_mut() {
            result.comparison = None;
            result.slot_need = None;
            result.preview = None;
        }
    }

    pub(super) fn request_imported_shortlist(&mut self, action: A, cx: &mut Context<Self>) {
        let Some((page, snapshot)) = self
            .player_library
            .view
            .as_ref()
            .and_then(|v| v.page.as_ref().zip(v.snapshot.as_ref()))
        else {
            return;
        };
        self.player_library_action(
            Action::Shortlist {
                id: page.summary.id.clone(),
                expected: snapshot.token.clone(),
                action,
            },
            cx,
        );
    }

    pub(super) fn shortlist_selected_button(
        &self,
        detail: &PlayerDetail,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rows = self
            .player_library
            .shortlist
            .result
            .as_ref()
            .map(|r| r.rows.as_slice())
            .unwrap_or_default();
        let id = detail.row.id.clone();
        let included = rows.iter().any(|row| row.player.id == id);
        Button::new("imported-shortlist-selected")
            .small()
            .outline()
            .label(if included {
                self.t("Remove from shortlist", "Bỏ khỏi danh sách theo dõi")
            } else {
                self.t("Add to shortlist", "Thêm vào danh sách theo dõi")
            })
            .disabled(self.busy || (!included && rows.len() >= 50))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.request_imported_shortlist(
                    if included {
                        A::Remove(id.clone())
                    } else {
                        A::Add(id.clone())
                    },
                    cx,
                );
            }))
    }

    fn shortlist_file(&mut self, op: FileOperation, window: &mut Window, cx: &mut Context<Self>) {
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
            FileOperation::Csv => FileDialog::Save("ManagerHub-imported-shortlist.csv".into()),
            FileOperation::Backup(_) => {
                FileDialog::Save("ManagerHub-scout-shortlist-v1.json".into())
            }
            FileOperation::Review => FileDialog::Open(self.t(
                "Choose shortlist backup (.json)",
                "Chọn bản sao danh sách (.json)",
            )),
        };
        let stale = self.t("Roster changed; retry.", "Roster đã thay đổi; thử lại.");
        self.invalidate_shortlist_review();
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
                Ok(Request::PlayerLibrary(Action::Shortlist {
                    id,
                    expected,
                    action: match op {
                        FileOperation::Csv => A::ExportCsv { path },
                        FileOperation::Backup(raw) => A::ExportBackup {
                            path,
                            expected: raw,
                        },
                        FileOperation::Review => A::ReviewBackup { path },
                    },
                }))
            },
            window,
            cx,
        );
    }

    pub(super) fn shortlist_evidence(
        &self,
        evidence: &[RoleEvidence<'_>],
        missing: &[&str],
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_sm().child(format!(
                    "{}: {}",
                    self.t("Observed × weight", "Quan sát × trọng số"),
                    evidence
                        .iter()
                        .map(|e| format!(
                            "{}: {} × {}",
                            self.field_label(
                                DraftEntity::Player,
                                &format!("attributes.{}", e.attribute())
                            ),
                            e.value(),
                            e.weight()
                        ))
                        .collect::<Vec<_>>()
                        .join(" · ")
                )))
            .child(div().text_sm().child(format!(
                    "{}: {}",
                    self.t("Missing", "Thiếu"),
                    missing
                        .iter()
                        .map(|key| self
                            .field_label(DraftEntity::Player, &format!("attributes.{key}")))
                        .collect::<Vec<_>>()
                        .join(", ")
                )))
    }

    pub(super) fn roster_shortlist_panel(
        &self,
        view: &PlayerLibraryView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let state = &self.player_library.shortlist;
        let depth_visible = state.slot_depth.visible;
        let navigation = div().flex().gap_2().children(
            [
                (
                    "imported-scout-list",
                    false,
                    self.t("Shortlist & roles", "Danh sách & vai trò"),
                ),
                (
                    "imported-scout-depth",
                    true,
                    self.t("Slot & depth", "Vị trí & chiều sâu"),
                ),
            ]
            .into_iter()
            .map(|(id, visible, label)| {
                choice(
                    Button::new(id).small().label(label),
                    depth_visible == visible,
                )
                .disabled(self.busy || depth_visible == visible)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.invalidate_shortlist_review();
                    this.player_library.shortlist.offset = 0;
                    this.player_library.shortlist.slot_depth.visible = visible;
                    cx.notify();
                }))
            }),
        );
        if depth_visible {
            return div()
                .flex()
                .flex_col()
                .gap_3()
                .child(navigation)
                .child(self.roster_slot_depth_panel(view, cx));
        }
        let mut panel = div().flex().flex_col().gap_3()
            .child(navigation)
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Observed export only · maximum 50 candidates · FM2013 reference attribute fit, not CA/PA, fees, wages or a signing recommendation.",
                "Chỉ dữ liệu từ file xuất · tối đa 50 ứng viên · độ hợp thuộc tính tham chiếu FM2013, không phải CA/PA, phí, lương hay khuyến nghị chiêu mộ.")))
            .child(div().flex().items_center().flex_wrap().gap_2()
                .child(div().flex_1().child(view.detail.as_ref().map_or_else(
                    || self.t("Select a player in Players.", "Chọn cầu thủ ở tab Cầu thủ.").into(),
                    |detail| format!("{}: {}", self.t("Selected", "Đã chọn"), detail.row.name))))
                .when_some(view.detail.as_ref(), |r, detail| r.child(self.shortlist_selected_button(detail, cx)))
                .child(Button::new("imported-shortlist-refresh").small().label(self.t("Refresh", "Làm mới"))
                    .disabled(self.busy).on_click(cx.listener(|this, _, _, cx| this.request_imported_shortlist(A::Read, cx)))));
        let Some(result) = state.result.as_ref() else {
            return panel;
        };
        let saved = result.saved.as_ref();
        let can_write = result.can_persist && !result.storage_blocked;
        let changed = saved.is_none_or(|s| {
            !s.player_ids
                .iter()
                .eq(result.rows.iter().map(|r| &r.player.id))
        });
        let raw = saved.map(|s| s.raw.clone());
        let save_expected = raw.clone();
        panel = panel.child(div().flex().flex_col().gap_2().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
            .child(property(self.t("Shortlist", "Danh sách theo dõi").into(), format!("{} / 50", result.rows.len()), cx))
            .child(property(self.t("Saved shortlist", "Danh sách đã lưu").into(),
                saved.map_or_else(|| self.t("None", "Chưa có").into(), |s| format!("{} · {}", s.player_ids.len(), s.saved_at)), cx))
            .when(!result.can_persist, |p| p.child(self.t("Roster has no compatible portable fingerprint; only temporary shortlist and CSV are enabled.", "Roster không có dấu vân tay tương thích; chỉ dùng danh sách tạm và CSV.")))
            .when(result.storage_blocked, |p| p.child(self.t("Saved record is unreadable; no overwrite allowed.", "Không đọc được bản ghi đã lưu; không cho ghi đè.")))
            .child(div().flex().flex_wrap().gap_2()
                .child(Button::new("imported-shortlist-save").small().primary().label(self.t("Save", "Lưu"))
                    .disabled(self.busy || !can_write || !changed)
                    .on_click(cx.listener(move |this, _, _, cx| this.request_imported_shortlist(A::Save {
                        expected: save_expected.clone(), saved_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
                    }, cx))))
                .when_some(raw.clone(), |r, raw| r.child(Button::new("imported-shortlist-restore").small().outline()
                    .label(self.t("Restore saved", "Khôi phục đã lưu")).disabled(self.busy || !changed || !can_write)
                    .on_click(cx.listener(move |this, _, _, cx| this.request_imported_shortlist(A::Restore { expected: raw.clone() }, cx)))))
                .child(Button::new("imported-shortlist-forget").small().outline().label(self.t("Forget saved", "Xóa bản đã lưu"))
                    .disabled(self.busy || raw.is_none() || !can_write || state.confirm_forget)
                    .on_click(cx.listener(|this, _, _, cx| { this.player_library.shortlist.confirm_forget = true; cx.notify(); })))
                .child(Button::new("imported-shortlist-csv").small().outline().label(self.t("Export CSV", "Xuất CSV"))
                    .disabled(self.busy || result.rows.is_empty()).on_click(cx.listener(|this, _, w, cx| this.shortlist_file(FileOperation::Csv, w, cx))))
                .when_some(raw.clone(), |r, raw| r.child(Button::new("imported-shortlist-backup").small().outline()
                    .label(self.t("Export saved backup", "Xuất bản sao đã lưu")).disabled(self.busy || !can_write)
                    .on_click(cx.listener(move |this, _, w, cx| this.shortlist_file(FileOperation::Backup(raw.clone()), w, cx)))))
                .child(Button::new("imported-shortlist-review").small().outline().label(self.t("Review backup", "Kiểm tra bản sao"))
                    .disabled(self.busy || !can_write).on_click(cx.listener(|this, _, w, cx| this.shortlist_file(FileOperation::Review, w, cx)))))
            .when(state.confirm_forget, |p| p.child(div().flex().flex_wrap().gap_2()
                .child(self.t("Forget only the saved IDs? Current shortlist stays.", "Xóa ID đã lưu? Danh sách hiện tại vẫn giữ."))
                .when_some(raw, |r, raw| r.child(Button::new("imported-shortlist-confirm-forget").small().danger()
                    .label(self.t("Confirm forget", "Xác nhận xóa")).disabled(self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| this.request_imported_shortlist(A::Forget { expected: raw.clone() }, cx)))))
                .child(Button::new("imported-shortlist-keep").small().label(self.t("Keep", "Giữ")).on_click(cx.listener(|this, _, _, cx| {
                    this.player_library.shortlist.confirm_forget = false; cx.notify();
                })))))
            .when_some(result.preview.as_ref(), |p, preview| {
                let status = match preview.status {
                    ArtifactArchiveStatus::Available => self.t("Ready to import saved IDs", "Có thể nhập ID đã lưu"),
                    ArtifactArchiveStatus::Identical => self.t("Identical saved record", "Bản ghi giống hệt"),
                    ArtifactArchiveStatus::Conflict => self.t("Conflict: existing saved record retained", "Xung đột: giữ bản đã lưu"),
                    ArtifactArchiveStatus::Restored => self.t("Restored", "Đã khôi phục"),
                };
                let sha256 = preview.sha256.clone();
                p.child(div().flex().flex_col().gap_1().child(format!("{} · {} · {}",status,preview.count,preview.saved_at))
                    .child(div().flex().gap_2()
                        .child(Button::new("imported-shortlist-confirm-backup").small().primary().label(self.t("Import reviewed backup", "Nhập bản sao đã kiểm tra"))
                            .disabled(self.busy || preview.status != ArtifactArchiveStatus::Available)
                            .on_click(cx.listener(move |this, _, _, cx| this.request_imported_shortlist(A::ConfirmBackup { sha256: sha256.clone() }, cx))))
                        .child(Button::new("imported-shortlist-cancel-backup").small().label(self.t("Cancel", "Hủy"))
                            .disabled(self.busy).on_click(cx.listener(|this, _, _, cx| this.request_imported_shortlist(A::CancelBackup, cx))))))
            }));
        let reference = view.detail.as_ref().map(|d| d.row.id.clone());
        let role = state.role.clone();
        let compare_ref = state.reference.clone();
        panel = panel.child(div().flex().flex_col().gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Compare one reference role", "So sánh một vai trò tham chiếu")))
            .child(div().flex().flex_wrap().gap_2()
                .child(Button::new("imported-shortlist-role").small().outline().label(super::super::development::option_name(&state.role, self.vi()))
                    .disabled(self.busy).on_click(cx.listener(|this, _, _, cx| { this.player_library.shortlist.choose_role = !this.player_library.shortlist.choose_role; cx.notify(); })))
                .child(Button::new("imported-shortlist-reference").small().outline().label(self.t("Use selected as reference", "Dùng cầu thủ đã chọn làm mốc"))
                    .disabled(self.busy || reference.is_none() || reference == state.reference)
                    .on_click(cx.listener(move |this, _, _, cx| { this.invalidate_shortlist_review(); this.player_library.shortlist.reference = reference.clone(); cx.notify(); })))
                .child(Button::new("imported-shortlist-clear-reference").small().label(self.t("Clear reference", "Bỏ mốc"))
                    .disabled(self.busy || state.reference.is_none()).on_click(cx.listener(|this, _, _, cx| { this.invalidate_shortlist_review(); this.player_library.shortlist.reference = None; cx.notify(); })))
                .child(Button::new("imported-shortlist-compare").small().primary().label(self.t("Compare", "So sánh"))
                    .disabled(self.busy || result.rows.is_empty())
                    .on_click(cx.listener(move |this, _, _, cx| this.request_imported_shortlist(A::Compare {role: role.clone(), reference: compare_ref.clone()}, cx)))))
            .child(property(self.t("Reference row ID", "ID cầu thủ làm mốc").into(), state.reference.clone().unwrap_or_else(|| "—".into()), cx))
            .when(state.choose_role, |p| p.child(div().flex().flex_wrap().gap_1().children(role_choices().filter(|r|r.baseline).map(|role| {
                Button::new(format!("imported-shortlist-role-{}",role.id)).small().outline().label(super::super::development::option_name(role.id, self.vi()))
                    .disabled(self.busy || state.role == role.id)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.invalidate_shortlist_review(); this.player_library.shortlist.role = role.id.into();
                        this.player_library.shortlist.choose_role = false; cx.notify();
                    }))
            }))))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t("Score requires ≥65% weighted coverage. Declared positions are not verified familiarity; differing observed inputs can affect comparability. Unknowns stay unknown.", "Cần độ phủ trọng số ≥65%. Vị trí khai báo không xác nhận độ quen; đầu vào quan sát khác nhau có thể ảnh hưởng so sánh. Không suy diễn dữ liệu thiếu."))));
        let offset = state
            .offset
            .min(result.rows.len().saturating_sub(1) / 10 * 10);
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("imported-shortlist-prev")
                        .small()
                        .label(self.t("Previous", "Trước"))
                        .disabled(self.busy || offset == 0)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.player_library.shortlist.offset = offset.saturating_sub(10);
                            cx.notify();
                        })),
                )
                .child(format!(
                    "{} / {}",
                    offset / 10 + 1,
                    result.rows.len().div_ceil(10).max(1)
                ))
                .child(
                    Button::new("imported-shortlist-next")
                        .small()
                        .label(self.t("Next", "Tiếp"))
                        .disabled(self.busy || offset + 10 >= result.rows.len())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.player_library.shortlist.offset = offset + 10;
                            cx.notify();
                        })),
                ),
        );
        if let Some(comparison) = &result.comparison {
            let baseline = comparison.reference.as_ref().and_then(|r| r.fit.score);
            panel = panel.child(
                Button::new("shortlist-back-to-rows")
                    .small()
                    .outline()
                    .label(self.t("Back to shortlist", "Về danh sách theo dõi"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.invalidate_shortlist_review();
                        cx.notify();
                    })),
            );
            if let Some(reference) = &comparison.reference {
                panel =
                    panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_2()
                            .bg(cx.theme().muted)
                            .rounded(cx.theme().radius)
                            .child(property(
                                self.t("Reference", "Mốc").into(),
                                format!(
                                    "{} · {} · {} · {}",
                                    reference.player.name,
                                    reference.player.position.as_deref().unwrap_or("—"),
                                    reference.player.club.as_deref().unwrap_or("—"),
                                    fit_label(&reference.fit)
                                ),
                                cx,
                            ))
                            .child(self.shortlist_evidence(
                                reference.fit.evidence(),
                                reference.fit.missing(),
                            )),
                    );
            }
            for row in comparison.rows.iter().skip(offset).take(10) {
                let delta = row.fit.score.zip(baseline).map_or_else(
                    || "—".into(),
                    |(a, b)| format!("{:+}", i16::from(a) - i16::from(b)),
                );
                let id = row.player.id.clone();
                let explain = state.explain.as_deref() == Some(id.as_str());
                panel = panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .py_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(row.player.name.clone())
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(format!(
                                                    "{} · {}",
                                                    row.player.position.as_deref().unwrap_or("—"),
                                                    row.player.club.as_deref().unwrap_or("—")
                                                )),
                                        ),
                                )
                                .child(format!("{} · Δ {}", fit_label(&row.fit), delta))
                                .child(
                                    Button::new(format!("imported-shortlist-explain-{id}"))
                                        .small()
                                        .label(self.t("Explain", "Giải thích"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.player_library.shortlist.explain =
                                                (!explain).then(|| id.clone());
                                            cx.notify();
                                        })),
                                ),
                        )
                        .when(explain, |p| {
                            p.child(self.shortlist_evidence(row.fit.evidence(), row.fit.missing()))
                        }),
                );
            }
        } else {
            for row in result.rows.iter().skip(offset).take(10) {
                let id = row.player.id.clone();
                panel = panel.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .py_1()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(row.player.name.clone())
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "{} · {}",
                                            row.player.position.as_deref().unwrap_or("—"),
                                            row.player.club.as_deref().unwrap_or("—")
                                        )),
                                ),
                        )
                        .child(div().text_sm().child(row.best_role.as_ref().map_or_else(
                            || "—".into(),
                            |r| {
                                format!(
                                    "{} · {}",
                                    super::super::development::option_name(r.id, self.vi()),
                                    fit_label(r)
                                )
                            },
                        )))
                        .child(
                            Button::new(format!("imported-shortlist-remove-{id}"))
                                .small()
                                .outline()
                                .label(self.t("Remove", "Bỏ"))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.request_imported_shortlist(A::Remove(id.clone()), cx)
                                })),
                        ),
                );
            }
        }
        panel
    }
}
fn fit_label(role: &ScoredRole<'_>) -> String {
    format!(
        "{} · {:.1}%",
        role.score
            .map_or_else(|| "—".into(), |score| format!("{score}/100")),
        role.coverage * 100.
    )
}
