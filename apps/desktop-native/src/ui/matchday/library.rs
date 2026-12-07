//! Explicit local save/restore/forget. Library records are scoped to plan and source revision.
use super::*;
use crate::workspace::{WorkbenchAction, WorkbenchView};
use managerhub_save_session::{
    MAX_WORKBENCH_RECORDS, OpponentTrialAssumption, WorkbenchKind, WorkbenchRequest, WorkbenchValue,
};

impl MatchdayView {
    fn kind(&self) -> Option<WorkbenchKind> {
        Some(match self.tab {
            Tab::Contingency => WorkbenchKind::Contingency,
            Tab::Leadership => WorkbenchKind::Leadership,
            Tab::Training => WorkbenchKind::Training,
            Tab::Review => WorkbenchKind::Review,
            Tab::Opposition => WorkbenchKind::Opposition,
            _ => return None,
        })
    }
    pub(in crate::ui) fn receive_library(&mut self, view: Box<WorkbenchView>) {
        if self.kind() == Some(view.request.kind) && self.key() == view.request.active {
            self.library = Some(view);
            self.confirm_remove = None;
            self.clear_opponent_comparison();
        }
    }
    fn saved_value(&self) -> Option<WorkbenchValue> {
        Some(match self.tab {
            Tab::Contingency
                if !self.absent.is_empty()
                    && self.result.as_ref().is_some_and(|r| {
                        matches!(r.data(), MatchdayData::Contingency(Some(_)))
                    }) =>
            {
                WorkbenchValue::Contingency {
                    absent_ids: self.absent.clone(),
                    strategy: self.strategy,
                }
            }
            Tab::Leadership if self.captain.is_some() || self.vice.is_some() => {
                WorkbenchValue::Leadership {
                    captain_id: self.captain.clone().unwrap_or_default(),
                    vice_id: self.vice.clone().unwrap_or_default(),
                }
            }
            Tab::Training
                if self
                    .result
                    .as_ref()
                    .is_some_and(|r| matches!(r.data(), MatchdayData::Training(Some(_)))) =>
            {
                WorkbenchValue::Training(self.benchmark)
            }
            Tab::Review => WorkbenchValue::Review(self.observations.preview.clone()?),
            Tab::Opposition => {
                let MatchdayData::OpponentTrial(report) = self.result.as_ref()?.data() else {
                    return None;
                };
                WorkbenchValue::Opposition(OpponentTrialAssumption::from_report(report)?)
            }
            _ => return None,
        })
    }
}
impl AppView {
    fn matchday_library_request(&mut self, action: WorkbenchAction, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let (Some(id), Some(v)) = (self.id(), self.matchday.as_ref()) else {
            return;
        };
        let Some(kind) = v.kind() else {
            return;
        };
        let request = WorkbenchRequest {
            kind,
            active: v.key(),
            plan: self.squad_controls.plans()[v.plan_index].clone(),
        };
        if let Some(view) = self.matchday.as_mut() {
            view.clear_opponent_comparison();
        }
        self.start(
            Request::Workbench {
                id,
                request,
                action,
            },
            cx,
        );
    }
    fn opponent_archive_picker(
        &mut self,
        export: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::ui::file_dialog::FileDialog;
        let Some(v) = self
            .matchday
            .as_ref()
            .filter(|v| v.tab == Tab::Opposition && v.opposition_library_open)
        else {
            return;
        };
        let Some(lib) = v.library.as_ref() else {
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
        let dialog = if export {
            FileDialog::Save("ManagerHub-opposition-trials-v1.json".into())
        } else {
            FileDialog::Open(self.t(
                "Choose opposition trial archive (.json)",
                "Chọn kho XI thử đối thủ (.json)",
            ))
        };
        self.choose_file(
            dialog,
            move |this, path| {
                let Some(v) = this
                    .matchday
                    .as_ref()
                    .filter(|v| v.tab == Tab::Opposition && v.opposition_library_open)
                else {
                    return Err(stale);
                };
                if this.id().as_ref() != Some(&id)
                    || v.key() != request.active
                    || this.squad_controls.plans()[v.plan_index] != request.plan
                    || v.library.as_ref().is_none_or(|l| {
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

    fn opponent_archive_review(
        &self,
        review: &managerhub_save_session::ReviewedOpponentArchive,
        cx: &mut Context<Self>,
    ) -> Div {
        let current = review.added().iter().filter(|r| r.current).count();
        let prior = review.added().len() - current;
        let mut panel = div().flex().flex_col().gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Import preview · add only", "Xem trước nhập · chỉ thêm")))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Same source, club and A/B plan only. Prior revisions remain read-only. No existing trial, lineup or save is overwritten.",
                "Chỉ cùng nguồn, CLB và kế hoạch A/B. Revision cũ chỉ xem. Không ghi đè XI thử, đội hình hay save hiện có."
            )))
            .child(property(self.t("New current-revision trials", "XI thử mới ở revision hiện tại").into(), current.to_string(), cx))
            .child(property(self.t("New prior-revision trials", "XI thử mới ở revision cũ").into(), prior.to_string(), cx))
            .child(property(self.t("Identical records (skipped)", "Bản trùng khớp (bỏ qua)").into(), review.duplicates().to_string(), cx));
        for record in review.added() {
            if let WorkbenchValue::Opposition(scenario) = &record.value {
                panel = panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .py_1()
                        .child(self.opposition_assumption_label(scenario))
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
                        ),
                );
            }
        }
        panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("opposition-archive-confirm")
                        .small()
                        .primary()
                        .label(self.t("Confirm import", "Xác nhận nhập"))
                        .disabled(self.busy || review.added().is_empty())
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.busy {
                                return;
                            }
                            if let Some(review) = this
                                .matchday
                                .as_mut()
                                .and_then(|v| v.library.as_mut())
                                .and_then(|l| l.archive_review.take())
                            {
                                this.matchday_library_request(
                                    WorkbenchAction::ConfirmArchive(review),
                                    cx,
                                );
                            }
                        })),
                )
                .child(
                    Button::new("opposition-archive-cancel")
                        .small()
                        .outline()
                        .label(self.t("Cancel", "Hủy"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(lib) =
                                this.matchday.as_mut().and_then(|v| v.library.as_mut())
                            {
                                lib.archive_review = None;
                            }
                            cx.notify();
                        })),
                ),
        )
    }

    fn restore_matchday_record(
        &mut self,
        record_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        let Some(v) = self.matchday.as_mut() else {
            return;
        };
        let Some(record) = v
            .library
            .as_ref()
            .and_then(|l| l.records.iter().find(|r| r.current && r.id == record_id))
        else {
            return;
        };
        if v.kind() != Some(record.value.kind()) {
            return;
        }
        let mut recalculate = false;
        match record.value.clone() {
            WorkbenchValue::Contingency {
                absent_ids,
                strategy,
            } => {
                v.absent = absent_ids;
                v.strategy = strategy;
                v.result = None;
                recalculate = !v.absent.is_empty();
            }
            WorkbenchValue::Leadership {
                captain_id,
                vice_id,
            } => {
                v.captain = (!captain_id.is_empty()).then_some(captain_id);
                v.vice = (!vice_id.is_empty()).then_some(vice_id);
            }
            WorkbenchValue::Training(benchmark) => {
                v.benchmark = benchmark;
                v.result = None;
                v.player = None;
                recalculate = true;
            }
            WorkbenchValue::Review(review) => {
                v.observations.restore(&review, window, cx);
                // Rebuild the current intended XI. The user must preview again before saving.
                recalculate = true;
            }
            WorkbenchValue::Opposition(_) => {
                let Some(lib) = v.library.as_ref() else {
                    return;
                };
                let Some(expected) = lib.snapshot.token().map(str::to_owned) else {
                    return;
                };
                let request = Request::RestoreOpponentTrial {
                    id: lib.snapshot.id().into(),
                    request: WorkbenchRequest {
                        kind: WorkbenchKind::Opposition,
                        active: v.key(),
                        plan: self.squad_controls.plans()[v.plan_index].clone(),
                    },
                    revision: lib.snapshot.revision().into(),
                    expected,
                    record_id: record_id.into(),
                };
                v.confirm_remove = None;
                self.start(request, cx);
                return;
            }
            WorkbenchValue::Continuity(_) => return,
        }
        v.confirm_remove = None;
        if recalculate {
            self.calculate_matchday(cx);
        }
        cx.notify();
    }
    fn opposition_assumption_label(&self, scenario: &OpponentTrialAssumption) -> String {
        let name = if scenario.opponent_name.is_empty() {
            format!("UID {}", scenario.opponent_uid)
        } else {
            scenario.opponent_name.clone()
        };
        let formation = crate::ui::scout::formation_label(scenario.formation);
        let attr = self.field_label(
            managerhub_save_session::DraftEntity::Player,
            &format!("attributes.{}", scenario.priority.attribute),
        );
        format!(
            "{name} · {formation} · {} · {attr}",
            self.lane_label(scenario.priority.lane)
        )
    }

    pub(super) fn matchday_library_panel(
        &self,
        v: &MatchdayView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut panel = div().flex().flex_col().gap_2();
        if v.tab == Tab::Opposition
            && let Some(result) = v.comparison.as_ref()
        {
            return self.opponent_comparison_panel(result, cx);
        }
        if v.kind().is_none() {
            return panel;
        }
        if v.tab == Tab::Opposition
            && let Some(review) = v
                .library
                .as_ref()
                .and_then(|lib| lib.archive_review.as_ref())
        {
            return panel
                .p_3()
                .border_1()
                .border_color(cx.theme().border)
                .rounded(cx.theme().radius)
                .child(self.opponent_archive_review(review, cx));
        }
        let complete = v.tab == Tab::Opposition
            || v.leadership
                .as_ref()
                .is_some_and(|r| matches!(r.data(), MatchdayData::Leadership(Some(_))));
        panel=panel.p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
            .child(div().flex().items_center().gap_2().child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(self.t("Saved assumptions","Giả định đã lưu")))
                .child(Button::new("matchday-library-read").small().outline().label(self.t("Read library","Đọc thư viện")).disabled(self.busy||!complete)
                    .on_click(cx.listener(|this,_,_,cx|this.matchday_library_request(WorkbenchAction::Read,cx)))))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Current source/club/plan revision only. Prior revisions stay visible but cannot be restored.","Chỉ revision nguồn/CLB/kế hoạch hiện tại. Revision cũ vẫn hiển thị nhưng không thể khôi phục.")));
        if v.tab == Tab::Opposition {
            panel = panel.child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Requires a complete managed XI. Only trial inputs are saved. Restore re-solves the current plan; no changes to A/B or the source save.",
                "Cần XI đội nhà đầy đủ. Chỉ lưu đầu vào thử nghiệm. Khôi phục sẽ giải lại phương án hiện tại, không đổi A/B hay save gốc."
            ))).child(match v.saved_value() {
                Some(WorkbenchValue::Opposition(scenario)) => div().child(property(
                    self.t("Ready to save", "Sẵn sàng lưu").into(), self.opposition_assumption_label(&scenario), cx)),
                _ => div().text_sm().child(self.t(
                    "Run a complete priority trial first to save a new snapshot.",
                    "Chạy một XI thử ưu tiên đầy đủ trước khi lưu bản chụp mới."
                )),
            });
        }
        let Some(lib) = v.library.as_ref() else {
            return panel;
        };
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .child(format!("{} / {MAX_WORKBENCH_RECORDS}", lib.records.len())),
                )
                .child(
                    Button::new("matchday-library-save")
                        .primary()
                        .small()
                        .label(self.t("Save new snapshot", "Lưu bản chụp mới"))
                        .disabled(
                            self.busy
                                || lib.records.len() >= MAX_WORKBENCH_RECORDS
                                || v.saved_value().is_none(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(v) = this.matchday.as_ref()
                                && let Some(l) = v.library.as_ref()
                                && let Some(value) = v.saved_value()
                            {
                                let action = WorkbenchAction::Save {
                                    revision: l.snapshot.revision().into(),
                                    expected: l.snapshot.token().map(str::to_owned),
                                    value,
                                };
                                this.matchday_library_request(action, cx);
                            }
                        })),
                ),
        );
        if let Some(summary) = &lib.summary {
            let result = if summary.scored > 0 {
                format!("{} / {} / {}", summary.wins, summary.draws, summary.losses)
            } else {
                "—".into()
            };
            let goals = if let (Some(gf), Some(ga)) = (summary.goals_for, summary.goals_against) {
                format!("{gf} / {ga}")
            } else {
                "—".into()
            };
            panel=panel.child(div().p_3().bg(cx.theme().muted).rounded(cx.theme().radius).flex().flex_col().gap_1()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Saved manual review summary", "Tổng hợp báo cáo thủ công đã lưu")))
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("This source, club and plan only, including earlier revisions. Repeated date/opponent groups and missing scores are excluded. Not a verified season record.", "Chỉ nguồn, CLB và kế hoạch này, gồm revision cũ. Loại nhóm trùng ngày/đối thủ và thiếu tỷ số. Không phải kết quả mùa giải đã xác minh.")))
                .child(property(self.t("Review snapshots", "Bản chụp").into(),summary.snapshots.to_string(),cx))
                .child(property(self.t("Distinct date/opponent groups", "Nhóm ngày/đối thủ riêng").into(),summary.distinct_groups.to_string(),cx))
                .child(property(self.t("Ambiguous repeated groups", "Nhóm trùng không rõ").into(),summary.ambiguous.to_string(),cx))
                .child(property(self.t("Missing score groups", "Nhóm thiếu tỷ số").into(),summary.missing_score.to_string(),cx))
                .child(property(self.t("Scored groups", "Nhóm có tỷ số").into(),summary.scored.to_string(),cx))
                .child(property(self.t("Wins / draws / losses (manual)", "Thắng / hòa / thua (thủ công)").into(),result,cx))
                .child(property(self.t("Goals for / against (manual)", "Bàn thắng / thua (thủ công)").into(),goals,cx)));
        }
        if v.tab == Tab::Opposition {
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("opposition-archive-export")
                            .small()
                            .outline()
                            .label(self.t("Export archive…", "Xuất kho…"))
                            .disabled(
                                self.busy
                                    || lib.snapshot.token().is_none()
                                    || lib.records.is_empty(),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.opponent_archive_picker(true, window, cx)
                            })),
                    )
                    .child(
                        Button::new("opposition-archive-import")
                            .small()
                            .outline()
                            .label(self.t("Review import…", "Xem trước nhập…"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.opponent_archive_picker(false, window, cx)
                            })),
                    ),
            );
            panel = panel.child(self.opponent_comparison_controls(v, cx));
        }
        for (i, r) in lib.records.iter().enumerate() {
            let restore_id = r.id.clone();
            let remove_id = r.id.clone();
            let summary = match &r.value {
                WorkbenchValue::Contingency { absent_ids, .. } => format!(
                    "{}: {}",
                    self.t("Absent starters", "Cầu thủ vắng"),
                    absent_ids.len()
                ),
                WorkbenchValue::Leadership {
                    captain_id,
                    vice_id,
                } => format!(
                    "{} · {}",
                    captain_id.split(':').next_back().unwrap_or("—"),
                    vice_id.split(':').next_back().unwrap_or("—")
                ),
                WorkbenchValue::Training(n) => format!("{}: {n}", self.t("Benchmark", "Mốc")),
                WorkbenchValue::Review(review) => format!(
                    "{} · {} · {} : {}",
                    review.opponent,
                    review.match_date,
                    value(review.goals_for),
                    value(review.goals_against)
                ),
                WorkbenchValue::Continuity(criteria) => {
                    format!("{}: {}", self.t("Years", "Năm"), criteria.years)
                }
                WorkbenchValue::Opposition(scenario) => self.opposition_assumption_label(scenario),
            };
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
                            .gap_1()
                            .child(div().font_weight(FontWeight::MEDIUM).child(summary))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{} · {} UTC",
                                        if r.current {
                                            self.t("Current revision", "Revision hiện tại")
                                        } else {
                                            self.t("Prior revision", "Revision cũ")
                                        },
                                        r.saved_at
                                    )),
                            ),
                    )
                    .children(
                        (v.tab == Tab::Opposition)
                            .then(|| self.opponent_compare_choice(v, r, i, cx)),
                    )
                    .child(
                        Button::new(("matchday-library-restore", i))
                            .small()
                            .outline()
                            .label(self.t("Restore", "Khôi phục"))
                            .disabled(self.busy || !r.current)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.restore_matchday_record(&restore_id, window, cx)
                            })),
                    )
                    .child(if v.confirm_remove.as_ref() == Some(&r.id) {
                        Button::new(("matchday-library-confirm", i))
                            .danger()
                            .small()
                            .label(self.t("Confirm delete", "Xác nhận xóa"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(l) =
                                    this.matchday.as_ref().and_then(|v| v.library.as_ref())
                                {
                                    let action = WorkbenchAction::Remove {
                                        revision: l.snapshot.revision().into(),
                                        expected: l.snapshot.token().map(str::to_owned),
                                        record_id: remove_id.clone(),
                                    };
                                    this.matchday_library_request(action, cx);
                                }
                            }))
                    } else {
                        Button::new(("matchday-library-forget", i))
                            .outline()
                            .small()
                            .label(self.t("Delete", "Xóa"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(v) = this.matchday.as_mut() {
                                    v.confirm_remove = Some(remove_id.clone());
                                }
                                cx.notify();
                            }))
                    }),
            );
        }
        if v.confirm_remove.is_some() {
            panel = panel.child(
                Button::new("matchday-library-cancel")
                    .outline()
                    .small()
                    .label(self.t("Cancel delete", "Hủy xóa"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(v) = this.matchday.as_mut() {
                            v.confirm_remove = None;
                        }
                        cx.notify();
                    })),
            );
        }
        panel
    }
}
