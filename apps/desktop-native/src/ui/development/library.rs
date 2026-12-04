//! Named scenarios only. Explicit revision-bound restore and rebase; no auto-apply.
use super::*;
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
