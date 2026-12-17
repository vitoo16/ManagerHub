//! One explicit, local portable archive flow for all typed workbench libraries.
use super::{AppView, Request, file_dialog::FileDialog, property};
use crate::workspace::{WorkbenchAction, WorkbenchView};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};
use managerhub_domain::matchday::Strategy;
use managerhub_save_session::{
    MatchdayPlanKey, ReviewedWorkbenchArchive, WorkbenchKind, WorkbenchRequest, WorkbenchValue,
};

impl AppView {
    fn visible_archive_library(&self) -> Option<&WorkbenchView> {
        if let Some(view) = self.matchday.as_ref() {
            view.archive_library()
        } else {
            self.planning.as_ref()?.archive_library()
        }
    }

    fn visible_archive_library_mut(&mut self) -> Option<&mut WorkbenchView> {
        if let Some(view) = self.matchday.as_mut() {
            view.archive_library_mut()
        } else {
            self.planning.as_mut()?.archive_library_mut()
        }
    }

    fn archive_context_current(&self, id: &str, request: &WorkbenchRequest) -> bool {
        let index = match request.active {
            MatchdayPlanKey::A => 0,
            MatchdayPlanKey::B => 1,
        };
        self.id().as_deref() == Some(id)
            && self.squad_controls.plans()[index] == request.plan
            && self.visible_archive_library().is_some_and(|l| {
                l.snapshot.id() == id
                    && l.request.kind == request.kind
                    && l.request.active == request.active
                    && l.request.plan == request.plan
            })
    }

    fn workbench_archive_picker(
        &mut self,
        export: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(lib) = self.visible_archive_library() else {
            return;
        };
        let id = lib.snapshot.id().to_owned();
        let request = lib.request.clone();
        let revision = lib.snapshot.revision().to_owned();
        let expected = lib.snapshot.token().map(str::to_owned);
        let stale = self.t(
            "Library changed; read it again.",
            "Thư viện đã thay đổi; hãy đọc lại.",
        );
        if !self.archive_context_current(&id, &request) {
            self.error = Some(stale.into());
            cx.notify();
            return;
        }
        let name = match request.kind {
            WorkbenchKind::Contingency => "contingency",
            WorkbenchKind::Leadership => "leadership",
            WorkbenchKind::Training => "training",
            WorkbenchKind::Continuity => "continuity",
            WorkbenchKind::Review => "review",
            WorkbenchKind::Opposition => "opposition-trials",
        };
        let dialog = if export {
            FileDialog::Save(format!("ManagerHub-{name}-v1.json"))
        } else if request.kind == WorkbenchKind::Opposition {
            FileDialog::Open(self.t(
                "Choose native workbench archive (.json)",
                "Chọn kho giả định native (.json)",
            ))
        } else {
            FileDialog::Open(self.t(
                "Choose native or Browser workbench archive (.json)",
                "Chọn kho giả định native hoặc Browser (.json)",
            ))
        };
        self.choose_file(
            dialog,
            move |this, path| {
                if !this.archive_context_current(&id, &request)
                    || this.visible_archive_library().is_none_or(|l| {
                        l.snapshot.revision() != revision
                            || l.snapshot.token() != expected.as_deref()
                    })
                {
                    return Err(stale);
                }
                let action = if export {
                    WorkbenchAction::ExportArchive {
                        revision,
                        expected: expected.ok_or(stale)?,
                        path,
                    }
                } else {
                    WorkbenchAction::ReviewArchive {
                        revision,
                        expected,
                        path,
                    }
                };
                Ok(Request::Workbench {
                    id,
                    request,
                    action,
                })
            },
            window,
            cx,
        );
    }

    pub(super) fn workbench_archive_toolbar(
        &self,
        lib: &WorkbenchView,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("workbench-archive-export")
                    .small()
                    .outline()
                    .label(self.t("Export archive…", "Xuất kho…"))
                    .disabled(self.busy || lib.snapshot.token().is_none() || lib.records.is_empty())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.workbench_archive_picker(true, window, cx)
                    })),
            )
            .child(
                Button::new("workbench-archive-import")
                    .small()
                    .outline()
                    .label(self.t("Review import…", "Xem trước nhập…"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.workbench_archive_picker(false, window, cx)
                    })),
            )
    }

    fn confirm_workbench_import(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(lib) = self.visible_archive_library() else {
            return;
        };
        let id = lib.snapshot.id().to_owned();
        let request = lib.request.clone();
        if !self.archive_context_current(&id, &request) {
            if let Some(lib) = self.visible_archive_library_mut() {
                lib.archive_review = None;
            }
            self.error = Some(
                self.t(
                    "Library changed; read it again.",
                    "Thư viện đã thay đổi; hãy đọc lại.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        let Some(review) = self
            .visible_archive_library_mut()
            .and_then(|l| l.archive_review.take())
        else {
            return;
        };
        if !review.added().is_empty() {
            self.start(
                Request::Workbench {
                    id,
                    request,
                    action: WorkbenchAction::ConfirmArchive(review),
                },
                cx,
            );
        }
    }

    /// Display every imported assumption, never derived results, so confirmation
    /// is meaningful even for a historical record or a manual observation.
    fn archive_value_detail(&self, value: &WorkbenchValue, cx: &App) -> Div {
        fn optional<T: ToString>(value: Option<T>) -> String {
            value.map(|n| n.to_string()).unwrap_or_else(|| "—".into())
        }
        let row = |label: &str, value: String| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label.to_owned()),
                )
                .child(div().text_sm().child(value))
        };
        let mut panel = div().flex().flex_col().gap_1();
        match value {
            WorkbenchValue::Contingency {
                absent_ids,
                strategy,
            } => {
                let strategy = match strategy {
                    Strategy::PreserveSlots => self.t("Preserve slots", "Giữ vị trí"),
                    Strategy::Reorganize => self.t("Reorganize", "Sắp xếp lại"),
                };
                panel = panel
                    .child(row(self.t("Strategy", "Chiến lược"), strategy.into()))
                    .child(row(
                        self.t("Absent player IDs", "ID cầu thủ vắng"),
                        absent_ids.join(", "),
                    ));
            }
            WorkbenchValue::Leadership {
                captain_id,
                vice_id,
            } => {
                let label = |s: &String| {
                    if s.is_empty() {
                        "—".into()
                    } else {
                        s.clone()
                    }
                };
                panel = panel
                    .child(row(
                        self.t("Captain ID", "ID đội trưởng"),
                        label(captain_id),
                    ))
                    .child(row(self.t("Vice-captain ID", "ID đội phó"), label(vice_id)));
            }
            WorkbenchValue::Training(n) => {
                panel = panel.child(row(self.t("Benchmark", "Mốc"), n.to_string()));
            }
            WorkbenchValue::Continuity(c) => {
                panel = panel
                    .child(row(
                        self.t("Horizon (years)", "Thời hạn (năm)"),
                        c.years.to_string(),
                    ))
                    .child(row(
                        self.t("Maximum age", "Tuổi tối đa"),
                        c.max_age.to_string(),
                    ))
                    .child(row(
                        self.t("Minimum average fit", "Phù hợp TB tối thiểu"),
                        c.minimum_average_fit.to_string(),
                    ))
                    .child(row(
                        self.t("Maximum weekly wage (GBP)", "Lương tối đa/tuần (GBP)"),
                        optional(c.maximum_weekly_wage_gbp),
                    ));
            }
            WorkbenchValue::Review(r) => {
                panel = panel
                    .child(row(
                        self.t("Opponent / date (manual)", "Đối thủ / ngày (thủ công)"),
                        format!("{} · {}", r.opponent, r.match_date),
                    ))
                    .child(row(
                        self.t("Score (manual)", "Tỷ số (thủ công)"),
                        format!("{} : {}", optional(r.goals_for), optional(r.goals_against)),
                    ))
                    .child(row(
                        self.t("Shots (manual)", "Sút (thủ công)"),
                        format!("{} : {}", optional(r.shots_for), optional(r.shots_against)),
                    ))
                    .child(row(
                        self.t("Possession % (manual)", "Kiểm soát bóng % (thủ công)"),
                        optional(r.possession),
                    ))
                    .child(row(self.t("Intention", "Ý định"), r.intention.clone()))
                    .child(row(
                        self.t("Observation", "Quan sát"),
                        r.observation.clone(),
                    ))
                    .child(row(
                        self.t("Next adjustment", "Điều chỉnh tiếp theo"),
                        r.next_adjustment.clone(),
                    ));
            }
            WorkbenchValue::Opposition(s) => {
                panel = panel.child(row(
                    self.t("Trial assumption", "Giả định XI thử"),
                    self.opposition_assumption_label(s),
                ));
            }
        }
        panel
    }

    pub(super) fn workbench_archive_review(
        &self,
        review: &ReviewedWorkbenchArchive,
        cx: &mut Context<Self>,
    ) -> Div {
        let current = review.added().iter().filter(|r| r.current).count();
        let prior = review.added().len() - current;
        let legacy = review.legacy_skipped();
        let (title, description) = if legacy.is_some() {
            (
                self.t("Browser migration preview · copy only", "Xem trước di chuyển Browser · chỉ sao chép"),
                self.t(
                    "Only records matching the exact old source, club, A/B plan and current Browser revision are copied. Other revisions stay in the original archive. No Browser data, local assumption, lineup or source save is overwritten.",
                    "Chỉ sao chép bản ghi khớp nguồn, CLB, kế hoạch A/B và revision Browser hiện tại. Revision khác vẫn ở kho cũ. Không ghi đè dữ liệu Browser, giả định, đội hình hay save gốc."
                ),
            )
        } else {
            (
                self.t("Import preview · add only", "Xem trước nhập · chỉ thêm"),
                self.t(
                    "Same source, club, library and A/B plan only. Prior revisions remain read-only. No existing assumption, lineup or source save is overwritten.",
                    "Chỉ cùng nguồn, CLB, thư viện và kế hoạch A/B. Revision cũ chỉ xem. Không ghi đè giả định, đội hình hay save gốc."
                ),
            )
        };
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(description),
            )
            .child(property(
                self.t(
                    "New current-revision records",
                    "Bản mới ở revision hiện tại",
                )
                .into(),
                current.to_string(),
                cx,
            ))
            .child(property(
                self.t("Identical records (skipped)", "Bản trùng khớp (bỏ qua)")
                    .into(),
                review.duplicates().to_string(),
                cx,
            ));
        if let Some(skipped) = legacy {
            panel = panel.child(property(
                self.t(
                    "Other Browser revisions (not copied)",
                    "Revision Browser khác (không sao chép)",
                )
                .into(),
                skipped.to_string(),
                cx,
            ));
            if skipped > 0 {
                panel = panel.child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                    "Keep the original archive. Reopen the matching old source and plan to review those records later.",
                    "Giữ kho gốc. Mở lại đúng nguồn và phương án cũ để xem trước các bản ghi đó sau."
                )));
            }
        } else {
            panel = panel.child(property(
                self.t("New prior-revision records", "Bản mới ở revision cũ")
                    .into(),
                prior.to_string(),
                cx,
            ));
        }
        if review.added().is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No new eligible records to copy.",
                        "Không có bản ghi mới đủ điều kiện để sao chép.",
                    )),
            );
        }
        for record in review.added() {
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
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "{} · {} UTC",
                                if record.current {
                                    self.t("Current revision", "Revision hiện tại")
                                } else {
                                    self.t("Prior revision", "Revision cũ")
                                },
                                record.saved_at
                            )),
                    )
                    .child(self.archive_value_detail(&record.value, cx)),
            );
        }
        panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("workbench-archive-confirm")
                        .small()
                        .primary()
                        .label(if legacy.is_some() {
                            self.t("Confirm copy", "Xác nhận sao chép")
                        } else {
                            self.t("Confirm import", "Xác nhận nhập")
                        })
                        .disabled(self.busy || review.added().is_empty())
                        .on_click(cx.listener(|this, _, _, cx| this.confirm_workbench_import(cx))),
                )
                .child(
                    Button::new("workbench-archive-cancel")
                        .small()
                        .outline()
                        .label(self.t("Cancel", "Hủy"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(lib) = this.visible_archive_library_mut() {
                                lib.archive_review = None;
                            }
                            cx.notify();
                        })),
                ),
        )
    }
}
