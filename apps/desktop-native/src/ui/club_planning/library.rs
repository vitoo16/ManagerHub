//! Continuity assumptions use the same native revision-bound library as Matchday.
use super::*;
use crate::workspace::{WorkbenchAction, WorkbenchView};
use managerhub_save_session::{
    MAX_WORKBENCH_RECORDS, MatchdayPlanKey, WorkbenchKind, WorkbenchRequest, WorkbenchValue,
};
impl PlanningView {
    fn key(&self) -> MatchdayPlanKey {
        if self.plan_index == 0 {
            MatchdayPlanKey::A
        } else {
            MatchdayPlanKey::B
        }
    }
    pub(in crate::ui) fn archive_library(&self) -> Option<&WorkbenchView> {
        let library = self.library.as_deref()?;
        (self.tab == Tab::Continuity
            && library.request.kind == WorkbenchKind::Continuity
            && self.key() == library.request.active)
            .then_some(library)
    }
    pub(in crate::ui) fn archive_library_mut(&mut self) -> Option<&mut WorkbenchView> {
        self.archive_library()?;
        self.library.as_deref_mut()
    }
    pub(in crate::ui) fn receive_library(&mut self, v: Box<WorkbenchView>) {
        if self.tab == Tab::Continuity
            && v.request.kind == WorkbenchKind::Continuity
            && v.request.active == self.key()
        {
            self.library = Some(v);
            self.confirm_remove = None;
        }
    }
    fn reviewed_criteria(&self, cx: &App) -> Option<ContinuityCriteria> {
        let criteria = self.criteria(cx)?;
        let result = self.result.as_ref()?;
        if !matches!(result.data(), PlanningData::Continuity(Some(_))) {
            return None;
        }
        match result.request() {
            ClubPlanningRequest::Continuity {
                criteria: reviewed, ..
            } if *reviewed == criteria => Some(criteria),
            _ => None,
        }
    }
}
impl AppView {
    fn continuity_library_request(&mut self, action: WorkbenchAction, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let (Some(id), Some(v)) = (self.id(), self.planning.as_ref()) else {
            return;
        };
        if v.tab != Tab::Continuity {
            return;
        }
        self.start(
            Request::Workbench {
                id,
                request: WorkbenchRequest {
                    kind: WorkbenchKind::Continuity,
                    active: v.key(),
                    plan: self.squad_controls.plans()[v.plan_index].clone(),
                },
                action,
            },
            cx,
        );
    }
    fn restore_continuity(&mut self, record_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(v) = self.planning.as_mut() else {
            return;
        };
        let Some(record) = v
            .library
            .as_ref()
            .and_then(|l| l.records.iter().find(|r| r.id == record_id && r.current))
        else {
            return;
        };
        let WorkbenchValue::Continuity(criteria) = record.value else {
            return;
        };
        v.years = criteria.years;
        v.age_limit.update(cx, |state, cx| {
            state.set_value(criteria.max_age.to_string(), window, cx)
        });
        v.fit_goal.update(cx, |state, cx| {
            state.set_value(criteria.minimum_average_fit.to_string(), window, cx)
        });
        v.wage_limit.update(cx, |state, cx| {
            state.set_value(
                criteria
                    .maximum_weekly_wage_gbp
                    .map_or_else(String::new, |n| n.to_string()),
                window,
                cx,
            )
        });
        v.confirm_remove = None;
        self.run_planning(0, cx);
    }
    pub(super) fn continuity_library_panel(
        &self,
        v: &PlanningView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut panel=div().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius).flex().flex_col().gap_2()
            .child(div().flex().items_center().gap_2().child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(self.t("Saved continuity criteria","Tiêu chí kế thừa đã lưu")))
                .child(Button::new("continuity-library-read").small().outline().label(self.t("Read library","Đọc thư viện")).disabled(self.busy||v.reviewed_criteria(cx).is_none())
                    .on_click(cx.listener(|this,_,_,cx|this.continuity_library_request(WorkbenchAction::Read,cx)))))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Calculate a current XI first. Prior revisions stay visible but cannot be restored.","Tính XI hiện tại trước. Revision cũ vẫn hiển thị nhưng không thể khôi phục.")));
        let Some(l) = v.library.as_ref() else {
            return panel;
        };
        if let Some(review) = l.archive_review.as_ref() {
            return div()
                .p_3()
                .border_1()
                .border_color(cx.theme().border)
                .rounded(cx.theme().radius)
                .child(self.workbench_archive_review(review, cx));
        }
        panel = panel.child(self.workbench_archive_toolbar(l, cx));
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .child(format!("{} / {MAX_WORKBENCH_RECORDS}", l.records.len())),
                )
                .child(
                    Button::new("continuity-library-save")
                        .primary()
                        .small()
                        .label(self.t("Save new snapshot", "Lưu bản chụp mới"))
                        .disabled(
                            self.busy
                                || l.records.len() >= MAX_WORKBENCH_RECORDS
                                || v.reviewed_criteria(cx).is_none(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(v) = this.planning.as_ref()
                                && let Some(l) = v.library.as_ref()
                                && let Some(criteria) = v.reviewed_criteria(cx)
                            {
                                let action = WorkbenchAction::Save {
                                    revision: l.snapshot.revision().into(),
                                    expected: l.snapshot.token().map(str::to_owned),
                                    value: WorkbenchValue::Continuity(criteria),
                                };
                                this.continuity_library_request(action, cx);
                            }
                        })),
                ),
        );
        for (i, r) in l.records.iter().enumerate() {
            let WorkbenchValue::Continuity(criteria) = r.value else {
                continue;
            };
            let restore_id = r.id.clone();
            let remove_id = r.id.clone();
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
                            .child(div().font_weight(FontWeight::MEDIUM).child(format!(
                                "{} {} · {} {} · {} {} · {}",
                                criteria.years,
                                self.t("years", "năm"),
                                self.t("Age ≤", "Tuổi ≤"),
                                criteria.max_age,
                                self.t("Fit ≥", "Phù hợp ≥"),
                                criteria.minimum_average_fit,
                                gbp(criteria.maximum_weekly_wage_gbp.map(i64::from))
                            )))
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
                    .child(
                        Button::new(("continuity-restore", i))
                            .outline()
                            .small()
                            .label(self.t("Restore", "Khôi phục"))
                            .disabled(self.busy || !r.current)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.restore_continuity(&restore_id, window, cx)
                            })),
                    )
                    .child(if v.confirm_remove.as_ref() == Some(&r.id) {
                        Button::new(("continuity-confirm", i))
                            .danger()
                            .small()
                            .label(self.t("Confirm delete", "Xác nhận xóa"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(l) =
                                    this.planning.as_ref().and_then(|v| v.library.as_ref())
                                {
                                    let action = WorkbenchAction::Remove {
                                        revision: l.snapshot.revision().into(),
                                        expected: l.snapshot.token().map(str::to_owned),
                                        record_id: remove_id.clone(),
                                    };
                                    this.continuity_library_request(action, cx);
                                }
                            }))
                    } else {
                        Button::new(("continuity-delete", i))
                            .outline()
                            .small()
                            .label(self.t("Delete", "Xóa"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(v) = this.planning.as_mut() {
                                    v.confirm_remove = Some(remove_id.clone());
                                }
                                cx.notify();
                            }))
                    }),
            );
        }
        if v.confirm_remove.is_some() {
            panel = panel.child(
                Button::new("continuity-cancel")
                    .outline()
                    .small()
                    .label(self.t("Cancel delete", "Hủy xóa"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(v) = this.planning.as_mut() {
                            v.confirm_remove = None;
                        }
                        cx.notify();
                    })),
            );
        }
        panel
    }
}
