//! Bounded native scouting hypotheses. The session owns every player identity and score.
use super::{AppView, Request, property};
use crate::workspace::{ScoutLibraryAction, ScoutLibraryView};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};
use managerhub_domain::{
    roles::role_choices,
    squad::{Assignment, Formation, Solution, slots},
};
use managerhub_save_session::{
    DraftEntity, MAX_SHORTLIST, SavedScoutShortlist, ScoutRequest, ScoutResult, SessionScout,
};
mod library;
const PAGE: usize = 10;
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Section {
    #[default]
    Shortlist,
    Roles,
    Contribution,
    Club,
}
pub(super) struct ScoutView {
    pub(super) visible: bool,
    ids: Vec<String>,
    shortlist: Option<Box<SessionScout>>,
    result: Option<Box<SessionScout>>,
    section: Section,
    selected: Option<String>,
    reference: Option<String>,
    role: String,
    formation: Formation,
    slot: String,
    page: usize,
    selector_page: usize,
    career: bool,
    library: Option<Option<SavedScoutShortlist>>,
    confirm_forget: bool,
    archive: crate::workspace::ArtifactArchiveState,
}
impl Default for ScoutView {
    fn default() -> Self {
        Self {
            visible: false,
            ids: vec![],
            shortlist: None,
            result: None,
            section: Section::Shortlist,
            selected: None,
            reference: None,
            role: "advanced-forward".into(),
            formation: Formation::FourThreeThree,
            slot: "st".into(),
            page: 0,
            selector_page: 0,
            career: false,
            library: None,
            confirm_forget: false,
            archive: Default::default(),
        }
    }
}
impl ScoutView {
    pub(super) fn artifact_state(
        &self,
    ) -> Option<(Option<&str>, &crate::workspace::ArtifactArchiveState)> {
        if !self.visible {
            return None;
        }
        Some((
            self.library.as_ref()?.as_ref().map(|r| r.raw.as_str()),
            &self.archive,
        ))
    }
    pub(super) fn artifact_state_mut(
        &mut self,
    ) -> Option<&mut crate::workspace::ArtifactArchiveState> {
        if !self.visible {
            return None;
        }
        self.library.as_ref().map(|_| &mut self.archive)
    }
    pub(super) fn hide(&mut self) {
        self.visible = false;
        self.archive = Default::default();
    }

    pub(super) fn at_limit(&self) -> bool {
        self.ids.len() >= MAX_SHORTLIST
    }
    pub(super) fn invalidate(&mut self) {
        self.shortlist = None;
        self.result = None;
        self.library = None;
        self.archive = Default::default();
        self.confirm_forget = false;
        self.page = 0;
        self.visible = false;
    }
    pub(super) fn receive(&mut self, response: Box<SessionScout>) {
        self.visible = true;
        if let ScoutRequest::Shortlist { ids } = response.request() {
            self.ids = ids.clone();
            self.selector_page = 0;
            if self.selected.as_ref().is_none_or(|id| !ids.contains(id)) {
                self.selected = ids.first().cloned();
            }
            if self.reference.as_ref().is_some_and(|id| !ids.contains(id)) {
                self.reference = None;
            }
            self.shortlist = Some(response);
            self.result = None;
            self.section = Section::Shortlist;
        } else {
            self.result = Some(response);
        }
        self.page = 0;
    }
}
pub(super) fn choice(button: Button, selected: bool) -> Button {
    if selected {
        button.primary()
    } else {
        button.outline()
    }
}
pub(super) fn formation_label(f: Formation) -> &'static str {
    match f {
        Formation::FourThreeThree => "4-3-3",
        Formation::FourTwoThreeOne => "4-2-3-1",
    }
}
fn num(n: Option<u8>) -> String {
    n.map_or_else(|| "—".into(), |n| n.to_string())
}
pub(super) fn delta(n: Option<f64>) -> String {
    n.map_or_else(|| "—".into(), |n| format!("{n:+.1}"))
}
pub(super) fn assignment(a: Option<&Assignment>) -> String {
    a.map_or_else(
        || "—".into(),
        |a| format!("{} · {} · {}", a.name, a.slot.label(), a.role_score),
    )
}
pub(super) fn status_label(status: &str, vi: bool) -> String {
    let (en, v) = match status {
        "candidate-not-found" | "player-not-found" => {
            ("Not in selected roster", "Không thuộc đội đã chọn")
        }
        "insufficient-data" => ("Incomplete baseline XI", "XI gốc chưa đủ"),
        "not-selected" => ("Not selected in best XI", "Không được chọn trong XI"),
        "required-for-complete-xi" => ("Required to complete XI", "Cần để đủ XI"),
        "comparison-ready" => ("Comparable XI", "XI có thể so sánh"),
        "club-not-found" => ("No eligible club roster", "Không có đội hợp lệ"),
        "candidate-club-unknown" => ("Candidate club unknown", "Chưa biết CLB của ứng viên"),
        "already-in-club" => ("Already in club", "Đã ở CLB"),
        "position-ineligible" => ("Position ineligible", "Không phù hợp vị trí"),
        "insufficient-attributes" => ("Insufficient attributes", "Thiếu chỉ số"),
        "eligible" => ("Eligible", "Hợp lệ"),
        "trial" => ("Hypothetical trial", "Thử nghiệm giả định"),
        "incomplete-xi" => ("Incomplete XI", "XI chưa đủ"),
        "fills-xi-gap" => ("Fills XI gap", "Bổ sung vị trí thiếu"),
        "changes-xi" => ("Changes XI", "Thay đổi XI"),
        _ => (status, status),
    };
    if vi { v.into() } else { en.into() }
}
impl AppView {
    pub(super) fn open_scout(&mut self, cx: &mut Context<Self>) {
        self.request_scout(
            ScoutRequest::Shortlist {
                ids: self.scout.ids.clone(),
            },
            cx,
        );
    }
    pub(super) fn add_scout_player(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.scout.at_limit() {
            return;
        }
        let Some(id) = self.id() else {
            return;
        };
        let Ok(uid) = self.details.uid.parse() else {
            return;
        };
        self.start(
            Request::ScoutAdd {
                id,
                uid,
                ids: self.scout.ids.clone(),
            },
            cx,
        );
    }
    fn request_scout(&mut self, request: ScoutRequest, cx: &mut Context<Self>) {
        if let Some(id) = self.id() {
            self.start(Request::Scout { id, request }, cx);
        }
    }
    fn run_scout(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let club = self
            .selection
            .as_ref()
            .and_then(|s| s.context.managed_club.as_ref())
            .map(|c| c.uid);
        let view = &mut self.scout;
        view.result = None;
        view.page = 0;
        let request = match view.section {
            Section::Shortlist => ScoutRequest::Shortlist {
                ids: view.ids.clone(),
            },
            Section::Roles => ScoutRequest::Roles {
                ids: view.ids.clone(),
                role_id: view.role.clone(),
                reference_id: view.reference.clone(),
            },
            Section::Contribution => {
                let Some(player_id) = view.selected.clone() else {
                    return;
                };
                ScoutRequest::Contribution {
                    player_id,
                    club_uid: if view.career { None } else { club },
                    formation: view.formation,
                }
            }
            Section::Club => {
                let Some(club_uid) = club else {
                    return;
                };
                ScoutRequest::Club {
                    ids: view.ids.clone(),
                    club_uid,
                    formation: view.formation,
                    slot_id: view.slot.clone(),
                    candidate_id: view.selected.clone(),
                }
            }
        };
        self.request_scout(request, cx);
    }
    pub(super) fn scout_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = &self.scout;
        let managed = self
            .selection
            .as_ref()
            .and_then(|s| s.context.managed_club.as_ref());
        let mut panel=div().id("scout-scroll").flex_1().min_w_0().min_h_0().overflow_y_scroll().flex().flex_col().gap_3().p_4()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(self.t("Scouting & recruitment","Tuyển trạch và tuyển dụng")))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Observed role fit and hypothetical lineup sensitivity only. No fabricated transfer advice or hidden Realism data.","Chỉ đánh giá vai trò quan sát được và độ nhạy đội hình giả định. Không bịa tư vấn chuyển nhượng hoặc dữ liệu ẩn Realism.")))
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().child(format!("{} · {} / {MAX_SHORTLIST}",self.t("Shortlist","Danh sách"),view.ids.len())))
                .child(Button::new("scout-browse").outline().label(self.t("Find players","Tìm cầu thủ")).disabled(self.busy)
                    .on_click(cx.listener(|this,_,_,cx|this.browse_kind(super::EntityKind::Player,this.query.clone(),0,cx)))))
            .child(div().flex().flex_wrap().gap_2().children([
                (Section::Shortlist,self.t("Shortlist","Danh sách")),(Section::Roles,self.t("Role comparison","So sánh vai trò")),
                (Section::Contribution,self.t("XI contribution","Đóng góp XI")),(Section::Club,self.t("Club needs","Nhu cầu CLB"))
            ].into_iter().enumerate().map(|(i,(section,label))|choice(Button::new(("scout-section",i)).label(label)
                .disabled(self.busy||view.section==section||(section==Section::Club&&managed.is_none()))
                .on_click(cx.listener(move|this,_,_,cx|{this.scout.section=section;this.scout.result=None;this.scout.page=0;cx.notify();})),view.section==section))));
        if view.section == Section::Shortlist {
            return panel
                .child(self.scout_shortlist(cx))
                .child(self.scout_library_panel(cx));
        }
        if view.section == Section::Roles {
            panel = panel
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(self.t("Baseline role", "Vai trò cơ sở")),
                )
                .child(
                    div().flex().flex_wrap().gap_1().children(
                        role_choices()
                            .filter(|r| r.baseline)
                            .enumerate()
                            .map(|(i, role)| {
                                choice(
                                    Button::new(("scout-role", i))
                                        .small()
                                        .label(super::development::option_name(role.id, self.vi()))
                                        .disabled(self.busy || view.role == role.id)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.scout.role = role.id.into();
                                            this.scout.result = None;
                                            cx.notify();
                                        })),
                                    view.role == role.id,
                                )
                            }),
                    ),
                );
        } else {
            panel = panel.child(
                div().flex().gap_2().children(
                    [Formation::FourThreeThree, Formation::FourTwoThreeOne]
                        .into_iter()
                        .enumerate()
                        .map(|(i, f)| {
                            choice(
                                Button::new(("scout-formation", i))
                                    .small()
                                    .label(formation_label(f))
                                    .disabled(self.busy || view.formation == f)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.scout.formation = f;
                                        this.scout.slot = "st".into();
                                        this.scout.result = None;
                                        cx.notify();
                                    })),
                                view.formation == f,
                            )
                        }),
                ),
            );
        }
        if view.section == Section::Contribution {
            panel = panel.child(
                div()
                    .flex()
                    .gap_2()
                    .child(choice(
                        Button::new("scout-managed")
                            .label(self.t("Managed club", "CLB quản lý"))
                            .disabled(self.busy || managed.is_none() || !view.career)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.scout.career = false;
                                this.scout.result = None;
                                cx.notify();
                            })),
                        !view.career && managed.is_some(),
                    ))
                    .child(choice(
                        Button::new("scout-career")
                            .label(self.t("Whole career", "Toàn bộ save"))
                            .disabled(self.busy || view.career)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.scout.career = true;
                                this.scout.result = None;
                                cx.notify();
                            })),
                        view.career,
                    )),
            );
        }
        if view.section == Section::Club {
            panel = panel
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(self.t("Target slot", "Vị trí cần bổ sung")),
                )
                .child(div().flex().flex_wrap().gap_1().children(
                    slots(view.formation).iter().enumerate().map(|(i, slot)| {
                        let key = slot.id.clone();
                        choice(
                            Button::new(("scout-slot", i))
                                .small()
                                .label(slot.label().to_owned())
                                .disabled(self.busy || view.slot == slot.id)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.scout.slot = key.clone();
                                    this.scout.result = None;
                                    cx.notify();
                                })),
                            view.slot == slot.id,
                        )
                    }),
                ));
        }
        // Selection remains bounded; shortlist is a separate typed result, not another career copy.
        if let Some(ScoutResult::Shortlist { rows }) = view.shortlist.as_ref().map(|r| r.data()) {
            let selected = if view.section == Section::Roles {
                view.reference.as_ref()
            } else {
                view.selected.as_ref()
            };
            let end = (view.selector_page + PAGE).min(rows.len());
            let start = view.selector_page.min(end);
            let selected_name = rows
                .iter()
                .find(|r| selected == Some(&r.player.id))
                .map_or("—", |r| r.player.name.as_str());
            panel = panel
                .child(div().font_weight(FontWeight::MEDIUM).child(
                    if view.section == Section::Roles {
                        self.t("Optional reference", "Cầu thủ đối chiếu (tùy chọn)")
                    } else {
                        self.t("Candidate", "Ứng viên")
                    },
                ))
                .child(div().text_sm().child(selected_name.to_owned()))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .when(view.section != Section::Contribution, |d| {
                            d.child(choice(
                                Button::new("scout-none")
                                    .small()
                                    .label(self.t("None", "Không chọn"))
                                    .disabled(self.busy || selected.is_none())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.scout.section == Section::Roles {
                                            this.scout.reference = None;
                                        } else {
                                            this.scout.selected = None;
                                        }
                                        this.scout.result = None;
                                        cx.notify();
                                    })),
                                selected.is_none(),
                            ))
                        })
                        .children(rows[start..end].iter().enumerate().map(|(i, row)| {
                            let id = row.player.id.clone();
                            choice(
                                Button::new(("scout-select", i))
                                    .small()
                                    .label(row.player.name.clone())
                                    .disabled(self.busy || selected == Some(&id))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.scout.section == Section::Roles {
                                            this.scout.reference = Some(id.clone());
                                        } else {
                                            this.scout.selected = Some(id.clone());
                                        }
                                        this.scout.result = None;
                                        cx.notify();
                                    })),
                                selected == Some(&row.player.id),
                            )
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(rows.len() > PAGE, |d| {
                            d.child(
                                Button::new("scout-selector-prev")
                                    .small()
                                    .label(self.t("Previous", "Trước"))
                                    .disabled(self.busy || start == 0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.scout.selector_page =
                                            this.scout.selector_page.saturating_sub(PAGE);
                                        cx.notify();
                                    })),
                            )
                            .child(div().flex_1().text_sm().child(format!(
                                "{}–{end} / {}",
                                start + 1,
                                rows.len()
                            )))
                            .child(
                                Button::new("scout-selector-next")
                                    .small()
                                    .label(self.t("Next", "Sau"))
                                    .disabled(self.busy || end == rows.len())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.scout.selector_page += PAGE;
                                        cx.notify();
                                    })),
                            )
                        }),
                );
        }
        panel = panel.child(
            Button::new("scout-run")
                .primary()
                .label(self.t("Calculate hypothesis", "Tính giả định"))
                .disabled(
                    self.busy
                        || (view.section == Section::Contribution
                            && (view.selected.is_none() || (!view.career && managed.is_none())))
                        || (view.section == Section::Roles && view.ids.is_empty()),
                )
                .on_click(cx.listener(|this, _, _, cx| this.run_scout(cx))),
        );
        if let Some(result) = view.result.as_ref() {
            panel = panel.child(self.scout_results(result, cx));
        }
        panel
    }
    fn scout_shortlist(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = &self.scout;
        let mut panel = div().flex().flex_col().gap_2();
        let Some(ScoutResult::Shortlist { rows }) = view.shortlist.as_ref().map(|r| r.data())
        else {
            return panel;
        };
        if rows.is_empty() {
            return panel.child(div().text_sm().child(self.t(
                "Find a player in the database and add them from the inspector.",
                "Tìm cầu thủ trong cơ sở dữ liệu và thêm từ hồ sơ.",
            )));
        }
        panel = panel.child(self.report_button(
            "scout-export",
            managerhub_save_session::ReportRequest::Scout {
                ids: view.ids.clone(),
            },
            false,
            cx,
        ));
        let end = (view.page + PAGE).min(rows.len());
        let start = view.page.min(end);
        for row in &rows[start..end] {
            let id = row.player.id.clone();
            let uid = id.split_once(':').map_or(id.as_str(), |(_, uid)| uid);
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .py_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format!("{} · UID {uid}", row.player.name)),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{} · {} · {}",
                                        row.player.position,
                                        row.player.club.as_deref().unwrap_or("—"),
                                        row.player
                                            .age
                                            .map_or_else(|| "—".into(), |n| n.to_string())
                                    )),
                            )
                            .child(div().text_sm().child(row.best_role.as_ref().map_or_else(
                                || "—".into(),
                                |r| {
                                    format!(
                                        "{} · {} · {:.0}%",
                                        super::development::option_name(r.id, self.vi()),
                                        r.score,
                                        r.coverage * 100.
                                    )
                                },
                            ))),
                    )
                    .child(
                        Button::new(SharedString::from(format!("scout-remove-{id}")))
                            .small()
                            .outline()
                            .label(self.t("Remove", "Bỏ khỏi danh sách"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let ids = this
                                    .scout
                                    .ids
                                    .iter()
                                    .filter(|v| *v != &id)
                                    .cloned()
                                    .collect();
                                this.request_scout(ScoutRequest::Shortlist { ids }, cx);
                            })),
                    ),
            );
        }
        panel.child(self.scout_pager(start, end, rows.len(), cx))
    }
    fn scout_pager(
        &self,
        start: usize,
        end: usize,
        total: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div().flex().items_center().gap_2().when(total > PAGE, |d| {
            d.child(
                Button::new("scout-prev")
                    .small()
                    .label(self.t("Previous", "Trước"))
                    .disabled(self.busy || start == 0)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.scout.page = this.scout.page.saturating_sub(PAGE);
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .text_sm()
                    .child(format!("{}–{end} / {total}", start + 1)),
            )
            .child(
                Button::new("scout-next")
                    .small()
                    .label(self.t("Next", "Sau"))
                    .disabled(self.busy || end == total)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.scout.page += PAGE;
                        cx.notify();
                    })),
            )
        })
    }
    pub(super) fn solution_summary(
        &self,
        label: &str,
        s: Option<&Solution>,
        cx: &App,
    ) -> impl IntoElement {
        property(
            label.into(),
            s.map_or_else(
                || "—".into(),
                |s| {
                    format!(
                        "{}/11 · {}",
                        s.lineup.len(),
                        s.average_role_score
                            .map_or_else(|| "—".into(), |v| format!("{v:.1}"))
                    )
                },
            ),
            cx,
        )
    }
    fn scout_results(&self, result: &SessionScout, cx: &mut Context<Self>) -> impl IntoElement {
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius);
        match result.data() {
            ScoutResult::Shortlist { .. } => {}
            ScoutResult::Roles { rows, reference } => {
                if let Some(r) = reference {
                    panel = panel.child(property(
                        self.t("Reference", "Đối chiếu").into(),
                        format!(
                            "{} · {} · {:.0}%",
                            r.player.name,
                            num(r.result.score),
                            r.result.coverage * 100.
                        ),
                        cx,
                    ));
                }
                let end = (self.scout.page + PAGE).min(rows.len());
                let start = self.scout.page.min(end);
                for row in &rows[start..end] {
                    let diff = row
                        .result
                        .score
                        .zip(reference.as_ref().and_then(|r| r.result.score))
                        .map_or_else(
                            || "—".into(),
                            |(a, b)| format!("{:+}", i16::from(a) - i16::from(b)),
                        );
                    panel = panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .py_2()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                                "{} · {} · {:.0}% · Δ {diff}",
                                row.player.name,
                                num(row.result.score),
                                row.result.coverage * 100.
                            )))
                            .child(
                                div().text_xs().child(
                                    row.result
                                        .evidence()
                                        .iter()
                                        .map(|e| {
                                            format!(
                                                "{} {} × {}",
                                                self.field_label(
                                                    DraftEntity::Player,
                                                    &format!("attributes.{}", e.attribute())
                                                ),
                                                e.value(),
                                                e.weight()
                                            )
                                        })
                                        .collect::<Vec<_>>()
                                        .join(" · "),
                                ),
                            )
                            .when(!row.result.missing().is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "{}: {}",
                                            self.t("Missing", "Thiếu"),
                                            row.result
                                                .missing()
                                                .iter()
                                                .map(|key| self.field_label(
                                                    DraftEntity::Player,
                                                    &format!("attributes.{key}")
                                                ))
                                                .collect::<Vec<_>>()
                                                .join(", ")
                                        )),
                                )
                            }),
                    );
                }
                panel = panel.child(self.scout_pager(start, end, rows.len(), cx));
            }
            ScoutResult::Contribution(r) => {
                panel = panel
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(status_label(r.status, self.vi())),
                    )
                    .child(self.solution_summary(
                        self.t("Baseline XI", "XI cơ sở"),
                        r.baseline.as_ref(),
                        cx,
                    ))
                    .child(self.solution_summary(
                        self.t("Without player", "Không có cầu thủ"),
                        r.without_player.as_ref(),
                        cx,
                    ))
                    .child(property(
                        self.t("Assignment", "Vị trí được xếp").into(),
                        assignment(r.assignment.as_ref()),
                        cx,
                    ))
                    .child(property(
                        self.t("Role fit contribution", "Đóng góp điểm vai trò")
                            .into(),
                        delta(r.role_fit_delta),
                        cx,
                    ))
                    .child(property(
                        self.t("Changed slots", "Vị trí thay đổi").into(),
                        r.changed_slots
                            .map_or_else(|| "—".into(), |n| n.to_string()),
                        cx,
                    ));
            }
            ScoutResult::Club {
                scenario,
                slot_need,
            } => {
                panel = panel
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                        "{} · {}",
                        slot_need.slot.label(),
                        self.t("Slot need", "Nhu cầu vị trí")
                    )))
                    .child(property(
                        self.t("Club roster", "Đội hình CLB").into(),
                        slot_need.club_player_count.to_string(),
                        cx,
                    ))
                    .child(property(
                        self.t("Incumbent", "Cầu thủ hiện tại").into(),
                        assignment(slot_need.incumbent.as_ref()),
                        cx,
                    ))
                    .child(self.solution_summary(
                        self.t("Baseline XI", "XI cơ sở"),
                        slot_need.baseline.as_ref(),
                        cx,
                    ));
                if let Some(depth) = &slot_need.internal_depth {
                    panel = panel
                        .child(property(
                            self.t("Internal replacement", "Thay thế nội bộ").into(),
                            assignment(depth.replacement.as_ref()),
                            cx,
                        ))
                        .child(property(
                            self.t("Role-fit delta", "Chênh lệch vai trò").into(),
                            delta(depth.average_role_fit_delta),
                            cx,
                        ));
                }
                if let Some(trial) = &slot_need.candidate_depth_trial {
                    panel = panel
                        .child(property(
                            self.t("Candidate depth trial", "Thử chiều sâu ứng viên")
                                .into(),
                            assignment(trial.candidate_assignment.as_ref()),
                            cx,
                        ))
                        .child(property(
                            self.t("Depth delta", "Chênh lệch chiều sâu").into(),
                            delta(trial.average_role_fit_delta),
                            cx,
                        ));
                }
                if let Some(s) = scenario {
                    panel = panel
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child(status_label(s.status, self.vi())),
                        )
                        .child(self.solution_summary(
                            self.t("Before", "Trước"),
                            s.before.as_ref(),
                            cx,
                        ))
                        .child(self.solution_summary(
                            self.t("After candidate", "Sau khi thêm ứng viên"),
                            s.after.as_ref(),
                            cx,
                        ))
                        .child(property(
                            self.t("Assignment", "Vị trí được xếp").into(),
                            assignment(s.candidate_assignment.as_ref()),
                            cx,
                        ))
                        .child(property(
                            self.t("Role-fit delta", "Chênh lệch vai trò").into(),
                            delta(s.role_fit_delta),
                            cx,
                        ));
                }
                let rows = &slot_need.candidates;
                let end = (self.scout.page + PAGE).min(rows.len());
                let start = self.scout.page.min(end);
                for row in &rows[start..end] {
                    panel = panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .py_2()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .child(div().font_weight(FontWeight::MEDIUM).child(format!(
                                "{} · {} · {}",
                                row.name,
                                row.position,
                                status_label(row.status, self.vi())
                            )))
                            .child(div().text_sm().child(format!(
                                    "{} · {} · {} · Δ {}",
                                    row.club.as_deref().unwrap_or("—"),
                                    num(row.role_fit),
                                    row.coverage.map_or_else(
                                        || "—".into(),
                                        |v| format!("{:.0}%", v * 100.)
                                    ),
                                    row.difference_from_incumbent
                                        .map_or_else(|| "—".into(), |d| format!("{d:+}"))
                                )))
                            .when(!row.evidence.is_empty(), |d| {
                                d.child(
                                    div().text_xs().child(
                                        row.evidence
                                            .iter()
                                            .map(|e| {
                                                format!(
                                                    "{} {} × {}",
                                                    self.field_label(
                                                        DraftEntity::Player,
                                                        &format!("attributes.{}", e.attribute())
                                                    ),
                                                    e.value(),
                                                    e.weight()
                                                )
                                            })
                                            .collect::<Vec<_>>()
                                            .join(" · "),
                                    ),
                                )
                            })
                            .when(!row.missing.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "{}: {}",
                                            self.t("Missing", "Thiếu"),
                                            row.missing
                                                .iter()
                                                .map(|key| self.field_label(
                                                    DraftEntity::Player,
                                                    &format!("attributes.{key}")
                                                ))
                                                .collect::<Vec<_>>()
                                                .join(", ")
                                        )),
                                )
                            }),
                    );
                }
                panel = panel.child(self.scout_pager(start, end, rows.len(), cx));
            }
        }
        panel
    }
}
