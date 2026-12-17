//! Named scenarios only. Explicit revision-bound restore and rebase; no auto-apply.
use super::*;
use crate::ui::file_dialog::FileDialog;
use gpui_kit::component::input::Input;
use managerhub_save_session::{DevelopmentRebaseStatus, MAX_DEVELOPMENT_RECORDS};

impl DevelopmentView {
    pub(in crate::ui) fn restore_scenario(&mut self, scenario: Scenario) {
        self.scenarios[self.active] = scenario;
        self.page = 0;
        self.library_open = false;
    }

    pub(in crate::ui) fn receive_library(&mut self, library: Box<LibraryView>) {
        if self
            .selected_record
            .as_ref()
            .is_some_and(|id| !library.records.iter().any(|r| &r.id == id))
        {
            self.selected_record = None;
        }
        self.confirm_forget = false;
        self.library = Some(library);
    }
}

impl AppView {
    fn request_development_library(
        &mut self,
        change: Option<LibraryChange>,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.id() else {
            return;
        };
        let Some(view) = self.development.as_ref() else {
            return;
        };
        let action = if let Some(change) = change {
            let Some(library) = view.library.as_ref() else {
                return;
            };
            LibraryAction::Change {
                revision: library.snapshot.revision.clone(),
                expected: library.snapshot.token.clone(),
                change,
            }
        } else {
            LibraryAction::Read
        };
        self.start(
            Request::DevelopmentLibrary {
                id,
                uid: view.uid,
                action,
            },
            cx,
        );
    }

    pub(super) fn development_library_panel(
        &self,
        view: &DevelopmentView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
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
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Saved scenarios", "Kịch bản đã lưu")),
                    )
                    .child(
                        Button::new("dev-library-toggle")
                            .outline()
                            .label(if view.library_open {
                                self.t("Hide", "Ẩn")
                            } else {
                                self.t("Open library", "Mở thư viện")
                            })
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(view) = this.development.as_mut() {
                                    view.library_open = !view.library_open;
                                    if !view.library_open
                                        && let Some(library) = view.library.as_mut()
                                    {
                                        library.archive_review = None;
                                    }
                                    if view.library_open && view.library.is_none() {
                                        this.request_development_library(None, cx);
                                    }
                                }
                                cx.notify();
                            })),
                    ),
            );
        if !view.library_open {
            return panel;
        }
        panel = panel.child(div().flex().items_center().gap_2()
            .child(div().flex_1().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Local v1 library · Same player and source · Never restored automatically",
                "Thư viện v1 cục bộ · Cùng cầu thủ và nguồn · Không tự khôi phục")))
            .child(Button::new("dev-library-reload").small().outline().label(self.t("Refresh", "Tải lại"))
                .disabled(self.busy).on_click(cx.listener(|this,_,_,cx|this.request_development_library(None,cx)))));
        let Some(library) = view.library.as_ref() else {
            return panel;
        };
        if let Some(review) = library.archive_review.as_ref() {
            return panel.child(self.development_archive_review(library, review, cx));
        }
        panel = panel.child(self.development_archive_toolbar(library, cx));
        let name = view.library_name.read(cx).value().trim().to_owned();
        let valid_name = !name.is_empty()
            && name.encode_utf16().count() <= 80
            && !name.chars().any(char::is_control);
        let full = library.records.len() >= MAX_DEVELOPMENT_RECORDS;
        let blocked = self.busy;
        let valid_result = view
            .result
            .as_ref()
            .is_some_and(|r| r.results[view.active].rejected.is_empty());
        panel = panel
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
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .child(self.t("Name (1–80 characters)", "Tên (1–80 ký tự)")),
                            )
                            .child(Input::new(&view.library_name).disabled(blocked)),
                    )
                    .child(
                        Button::new("dev-library-save")
                            .primary()
                            .label(self.t("Save active scenario", "Lưu kịch bản hiện tại"))
                            .disabled(blocked || !valid_name || full || !valid_result)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(view) = this.development.as_ref() {
                                    let name = view.library_name.read(cx).value().trim().to_owned();
                                    let scenario = view.scenarios[view.active].clone();
                                    this.request_development_library(
                                        Some(LibraryChange::Save { name, scenario }),
                                        cx,
                                    );
                                }
                            })),
                    ),
            )
            .child(div().text_sm().child(format!(
                "{} / {MAX_DEVELOPMENT_RECORDS}",
                library.records.len()
            )));
        if library.records.is_empty() {
            return panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("No saved scenarios.", "Chưa có kịch bản đã lưu.")),
            );
        }
        for record in &library.records {
            let record_id = record.id.clone();
            let name = record.name.clone();
            let current = record.revision == library.snapshot.revision;
            let selected = view.selected_record.as_ref() == Some(&record.id);
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .py_1()
                    .child(choice(
                        Button::new(SharedString::from(format!("dev-record-{}", record.id)))
                            .label(record.name.clone())
                            .small()
                            .disabled(blocked)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if let Some(view) = this.development.as_mut() {
                                    view.selected_record = Some(record_id.clone());
                                    view.confirm_forget = false;
                                    if let Some(library) = view.library.as_mut() {
                                        library.rebase = None;
                                    }
                                    view.library_name.update(cx, |input, cx| {
                                        input.set_value(name.clone(), window, cx)
                                    });
                                }
                                cx.notify();
                            })),
                        selected,
                    ))
                    .child(div().flex_1().min_w_0().text_sm().child(format!(
                        "{} · {} {}",
                        option_name(record.scenario.target.role_id(), self.vi()),
                        record.scenario.target.position(),
                        duty_name(record.scenario.target.duty(), self.vi())
                    )))
                    .child(
                        div()
                            .text_xs()
                            .text_color(if current {
                                cx.theme().muted_foreground
                            } else {
                                cx.theme().danger
                            })
                            .child(if current {
                                self.t("Source matches", "Khớp nguồn")
                            } else {
                                self.t("Source changed", "Nguồn đã đổi")
                            }),
                    ),
            );
        }
        let Some(record) = view
            .selected_record
            .as_ref()
            .and_then(|id| library.records.iter().find(|r| &r.id == id))
        else {
            return panel;
        };
        let stale = record.revision != library.snapshot.revision;
        let restore_id = record.id.clone();
        let rename_id = record.id.clone();
        let duplicate_id = record.id.clone();
        let rebase_id = record.id.clone();
        let forget_id = record.id.clone();
        panel = panel
            .child(div().text_sm().child(format!(
                "{} · {}",
                self.t("Saved at (UTC)", "Lưu lúc (UTC)"),
                record.saved_at
            )))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("dev-library-restore")
                            .primary()
                            .label(format!(
                                "{} {}",
                                self.t("Restore to", "Khôi phục vào"),
                                if view.active == 0 { "A" } else { "B" }
                            ))
                            .disabled(blocked || stale)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.request_development_library(
                                    Some(LibraryChange::Restore {
                                        record_id: restore_id.clone(),
                                    }),
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("dev-library-rename")
                            .outline()
                            .label(self.t("Rename", "Đổi tên"))
                            .disabled(blocked || !valid_name)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(view) = this.development.as_ref() {
                                    let name = view.library_name.read(cx).value().trim().to_owned();
                                    this.request_development_library(
                                        Some(LibraryChange::Rename {
                                            record_id: rename_id.clone(),
                                            name,
                                        }),
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("dev-library-duplicate")
                            .outline()
                            .label(self.t("Duplicate", "Nhân bản"))
                            .disabled(blocked || !valid_name || full)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(view) = this.development.as_ref() {
                                    let name = view.library_name.read(cx).value().trim().to_owned();
                                    this.request_development_library(
                                        Some(LibraryChange::Duplicate {
                                            record_id: duplicate_id.clone(),
                                            name,
                                        }),
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new("dev-library-rebase")
                            .outline()
                            .label(self.t("Review rebase", "Xem trước cập nhật nguồn"))
                            .disabled(blocked || !stale || full)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.request_development_library(
                                    Some(LibraryChange::ReviewRebase {
                                        record_id: rebase_id.clone(),
                                    }),
                                    cx,
                                )
                            })),
                    )
                    .child(
                        Button::new("dev-library-forget")
                            .danger()
                            .label(self.t("Forget", "Xóa"))
                            .disabled(blocked)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(view) = this.development.as_mut() {
                                    view.confirm_forget = true;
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
                    .child(div().flex_1().text_sm().child(format!(
                        "{}: {}",
                        self.t(
                            "Delete saved scenario permanently?",
                            "Xóa vĩnh viễn kịch bản đã lưu?"
                        ),
                        record.name
                    )))
                    .child(
                        Button::new("dev-library-confirm-forget")
                            .danger()
                            .label(self.t("Confirm delete", "Xác nhận xóa"))
                            .disabled(blocked)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.request_development_library(
                                    Some(LibraryChange::Forget {
                                        record_id: forget_id.clone(),
                                    }),
                                    cx,
                                )
                            })),
                    )
                    .child(
                        Button::new("dev-library-cancel-forget")
                            .outline()
                            .label(self.t("Cancel", "Hủy"))
                            .disabled(blocked)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(view) = this.development.as_mut() {
                                    view.confirm_forget = false;
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        if stale {
            panel=panel.child(div().text_sm().text_color(cx.theme().danger).child(self.t(
                "Source values changed: restore is blocked. Review absolute targets before creating a separate copy.",
                "Giá trị nguồn đã đổi: không thể khôi phục. Hãy kiểm tra mục tiêu tuyệt đối trước khi lưu một bản sao.")));
        }
        if let Some(rebase) = library.rebase.as_ref() {
            let proposed = rebase.scenario.clone();
            panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Rebase preview: current / old target / proposed",
                "Xem trước: hiện tại / mục tiêu cũ / đề xuất",
            )));
            for row in &rebase.rows {
                let status = match row.status {
                    DevelopmentRebaseStatus::Retained => self.t("Retained", "Giữ mục tiêu"),
                    DevelopmentRebaseStatus::Satisfied => self.t("Already met", "Đã đạt"),
                    DevelopmentRebaseStatus::Locked => {
                        self.t("Locked current", "Khóa giá trị hiện tại")
                    }
                    DevelopmentRebaseStatus::Missing => self.t("Missing input", "Thiếu dữ liệu"),
                };
                panel = panel.child(property(
                    self.field_label(DraftEntity::Player, &format!("attributes.{}", row.key)),
                    format!(
                        "{} / {} / {} · {status}",
                        num(row.current),
                        num(row.previous_target),
                        num(row.proposed)
                    ),
                    cx,
                ));
            }
            panel = panel.child(
                Button::new("dev-library-save-rebased")
                    .primary()
                    .label(self.t("Save rebased copy", "Lưu bản sao cập nhật"))
                    .disabled(blocked || proposed.is_none() || !valid_name || full)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(view) = this.development.as_ref()
                            && let Some(scenario) = proposed.clone()
                        {
                            let name = view.library_name.read(cx).value().trim().to_owned();
                            this.request_development_library(
                                Some(LibraryChange::Save { name, scenario }),
                                cx,
                            );
                        }
                    })),
            );
        }
        panel
    }
}

impl AppView {
    fn development_archive_picker(
        &mut self,
        export: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(library) = self
            .development
            .as_ref()
            .and_then(|view| view.library.as_ref())
        else {
            return;
        };
        let id = library.id.clone();
        let uid = library.uid;
        let revision = library.snapshot.revision.clone();
        let expected = library.snapshot.token.clone();
        let stale = self.t(
            "Library changed; refresh it.",
            "Thư viện đã thay đổi; hãy tải lại.",
        );
        let dialog = if export {
            FileDialog::Save("managerhub-development-library-backup-v1.json".into())
        } else {
            FileDialog::Open(self.t(
                "Choose Browser, Tauri or native development backup (.json)",
                "Chọn bản sao lưu phát triển từ Browser, Tauri hoặc native (.json)",
            ))
        };
        self.choose_file(
            dialog,
            move |this, path| {
                if this.id().as_deref() != Some(&id)
                    || this.development.as_ref().is_none_or(|view| {
                        !view.library_open
                            || view.uid != uid
                            || view.library.as_ref().is_none_or(|library| {
                                library.id != id
                                    || library.snapshot.revision != revision
                                    || library.snapshot.token != expected
                                    || library.archive_review.is_some()
                            })
                    })
                {
                    return Err(stale);
                }
                let change = if export {
                    LibraryChange::ExportArchive { path }
                } else {
                    LibraryChange::ReviewArchive { path }
                };
                Ok(Request::DevelopmentLibrary {
                    id,
                    uid,
                    action: LibraryAction::Change {
                        revision,
                        expected,
                        change,
                    },
                })
            },
            window,
            cx,
        );
    }

    fn development_archive_toolbar(&self, library: &LibraryView, cx: &mut Context<Self>) -> Div {
        div().flex().flex_col().gap_1()
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Portable JSON backups contain saved names and assumptions only, not save bytes. Import is add-only and rejects duplicate IDs.",
                "Bản sao JSON chỉ chứa tên và giả định đã lưu, không chứa dữ liệu tệp save. Nhập chỉ thêm mới và từ chối ID trùng.",
            )))
            .child(div().flex().flex_wrap().gap_2()
                .child(Button::new("dev-archive-export").small().outline()
                    .label(self.t("Export backup…", "Xuất bản sao…"))
                    .disabled(self.busy || library.records.is_empty())
                    .on_click(cx.listener(|this, _, window, cx| this.development_archive_picker(true, window, cx))))
                .child(Button::new("dev-archive-import").small().outline()
                    .label(self.t("Review backup import…", "Xem trước nhập bản sao…"))
                    .disabled(self.busy || library.records.len() >= MAX_DEVELOPMENT_RECORDS)
                    .on_click(cx.listener(|this, _, window, cx| this.development_archive_picker(false, window, cx)))))
    }

    fn development_archive_review(
        &self,
        library: &LibraryView,
        review: &managerhub_save_session::ReviewedDevelopmentArchive,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Review development backup", "Xem trước bản sao phát triển")))
            .child(div().text_sm().child(format!("{}: {} + {} / {MAX_DEVELOPMENT_RECORDS}",
                self.t("Saved scenarios after import", "Kịch bản đã lưu sau khi nhập"),
                library.records.len(), review.incoming().len())))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "The reviewed records match this player and source. Older revisions stay stale and require explicit rebase. No scenario, draft or original save changes automatically.",
                "Các bản ghi khớp cầu thủ và nguồn này. Phiên bản cũ vẫn cần cập nhật nguồn rõ ràng. Không tự thay đổi kịch bản, bản nháp hay tệp save.",
            )));
        for record in review.incoming() {
            let scenario = &record.scenario;
            let current = record.revision == library.snapshot.revision;
            let overrides = scenario
                .overrides
                .iter()
                .map(|(key, value)| {
                    format!(
                        "{}: {value}",
                        self.field_label(DraftEntity::Player, &format!("attributes.{key}"))
                    )
                })
                .collect::<Vec<_>>()
                .join(" · ");
            let locks = scenario
                .locked
                .iter()
                .map(|key| self.field_label(DraftEntity::Player, &format!("attributes.{key}")))
                .collect::<Vec<_>>()
                .join(" · ");
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .pb_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(record.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{} · {}", record.id, record.saved_at)),
                    )
                    .child(div().text_sm().child(format!(
                        "{} · {} · {} · {} {}",
                        option_name(scenario.target.role_id(), self.vi()),
                        scenario.target.position(),
                        duty_name(scenario.target.duty(), self.vi()),
                        self.t("Benchmark", "Mốc"),
                        scenario.benchmark
                    )))
                    .child(
                        div()
                            .text_sm()
                            .text_color(if current {
                                cx.theme().muted_foreground
                            } else {
                                cx.theme().danger
                            })
                            .child(if current {
                                self.t("Current revision", "Phiên bản hiện tại")
                            } else {
                                self.t(
                                    "Older revision — cannot restore directly",
                                    "Phiên bản cũ — không khôi phục trực tiếp",
                                )
                            }),
                    )
                    .child(div().text_sm().child(format!(
                        "{}: {}",
                        self.t("Absolute targets", "Mục tiêu tuyệt đối"),
                        if overrides.is_empty() {
                            "—"
                        } else {
                            &overrides
                        }
                    )))
                    .child(div().text_sm().child(format!(
                        "{}: {}",
                        self.t("Locked attributes", "Thuộc tính khóa"),
                        if locks.is_empty() { "—" } else { &locks }
                    ))),
            );
        }
        panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("dev-archive-confirm")
                        .primary()
                        .label(self.t("Add reviewed scenarios", "Thêm kịch bản đã xem"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.busy {
                                return;
                            }
                            let review = this
                                .development
                                .as_mut()
                                .and_then(|v| v.library.as_mut())
                                .and_then(|l| l.archive_review.take());
                            if let Some(review) = review {
                                this.request_development_library(
                                    Some(LibraryChange::ConfirmArchive(review)),
                                    cx,
                                );
                            }
                        })),
                )
                .child(
                    Button::new("dev-archive-cancel")
                        .outline()
                        .label(self.t("Cancel review", "Hủy xem trước"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(library) =
                                this.development.as_mut().and_then(|v| v.library.as_mut())
                            {
                                library.archive_review = None;
                            }
                            cx.notify();
                        })),
                ),
        )
    }
}
