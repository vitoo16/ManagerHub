//! Read-only managed-club planning on the current native session, not a second data store.
use super::{AppView, Request, property};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
    },
    prelude::FluentBuilder,
    *,
};
use managerhub_domain::{
    club_planning::{Assumptions, Decision, HORIZONS, Status},
    club_strategy::{CONTINUITY_YEARS, ContinuityCriteria, RetentionIssue, YOUTH_PAGE_SIZE},
    squad::{Formation, Solution},
};
use managerhub_fm_save::FinanceType;
use managerhub_save_session::{
    CONTRACT_PAGE_SIZE, ClubPlanningRequest, PlanningData, SessionClubPlanning,
};

mod library;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Runway,
    Transfer,
    Youth,
    Continuity,
}
pub(super) struct PlanningView {
    tab: Tab,
    library: Option<Box<crate::workspace::WorkbenchView>>,
    confirm_remove: Option<String>,
    result: Option<Box<SessionClubPlanning>>,
    search_result: Option<Box<SessionClubPlanning>>,
    search_page: usize,
    search: Entity<InputState>,
    fee: Entity<InputState>,
    wage: Entity<InputState>,
    age_limit: Entity<InputState>,
    wage_limit: Entity<InputState>,
    fit_goal: Entity<InputState>,
    decision: Decision,
    candidate: Option<i32>,
    formation: Formation,
    weeks: u16,
    max_age: u16,
    years: u16,
    plan_index: usize,
    _subscriptions: Vec<Subscription>,
}
impl PlanningView {
    fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx));
        let fee = cx.new(|cx| InputState::new(window, cx));
        let wage = cx.new(|cx| InputState::new(window, cx));
        let age_limit = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value("32", window, cx);
            state
        });
        let wage_limit = cx.new(|cx| InputState::new(window, cx));
        let fit_goal = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value("65", window, cx);
            state
        });
        let subscriptions = [&search, &fee, &wage, &age_limit, &wage_limit, &fit_goal]
            .into_iter()
            .enumerate()
            .map(|(i, state)| {
                cx.subscribe(state, move |this, _, event, cx| {
                    if matches!(event, InputEvent::Change)
                        && let Some(view) = this.planning.as_mut()
                    {
                        view.result = None;
                        if i == 0 {
                            view.candidate = None;
                            view.search_result = None;
                        }
                        cx.notify();
                    }
                })
            })
            .collect();
        Self {
            tab: Tab::Runway,
            library: None,
            confirm_remove: None,
            result: None,
            search_result: None,
            search_page: 0,
            search,
            fee,
            wage,
            age_limit,
            wage_limit,
            fit_goal,
            decision: Decision::Keep,
            candidate: None,
            formation: Formation::FourThreeThree,
            weeks: 52,
            max_age: 21,
            years: 3,
            plan_index: 0,
            _subscriptions: subscriptions,
        }
    }
    pub(super) fn receive(&mut self, result: Box<SessionClubPlanning>) {
        if matches!(result.data(), PlanningData::Search(_)) {
            self.search_result = Some(result);
            self.search_page = 0;
            self.candidate = None;
            self.result = None;
        } else {
            self.result = Some(result);
        }
    }
    fn assumptions(&self, cx: &App) -> Option<Assumptions> {
        let a = Assumptions {
            decision: self.decision,
            weeks: self.weeks,
            fee_gbp: if self.decision == Decision::Keep {
                None
            } else {
                optional_number(&self.fee, cx)?
            },
            weekly_club_wage_gbp: if matches!(self.decision, Decision::Sell | Decision::Keep) {
                None
            } else {
                optional_number(&self.wage, cx)?
            },
        };
        a.valid().then_some(a)
    }
    fn criteria(&self, cx: &App) -> Option<ContinuityCriteria> {
        let c = ContinuityCriteria {
            years: self.years,
            max_age: self.age_limit.read(cx).value().trim().parse().ok()?,
            maximum_weekly_wage_gbp: optional_number(&self.wage_limit, cx)?,
            minimum_average_fit: self.fit_goal.read(cx).value().trim().parse().ok()?,
        };
        c.valid().then_some(c)
    }
}
fn optional_number(input: &Entity<InputState>, cx: &App) -> Option<Option<i32>> {
    let value = input.read(cx).value();
    let value = value.trim();
    if value.is_empty() {
        Some(None)
    } else {
        value.parse().ok().map(Some)
    }
}
fn choice(button: Button, selected: bool) -> Button {
    if selected {
        button.primary()
    } else {
        button.outline()
    }
}
fn input(label: &str, state: &Entity<InputState>, disabled: bool) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().child(label.to_owned()))
        .child(Input::new(state).disabled(disabled))
}
fn value<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or_else(|| "—".into(), |v| v.to_string())
}
fn gbp(v: Option<i64>) -> String {
    v.map_or_else(|| "—".into(), |v| format!("£{v}"))
}
fn fit(v: Option<f64>) -> String {
    v.map_or_else(|| "—".into(), |v| format!("{v:+.1}"))
}
impl AppView {
    pub(super) fn open_club_planning(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy
            || self
                .selection
                .as_ref()
                .is_none_or(|s| s.context.managed_club.is_none())
        {
            return;
        }
        self.clear_inspection();
        self.mass = None;
        self.draft_page = None;
        self.squad = None;
        self.scout.visible = false;
        self.matchday = None;
        self.planning = Some(PlanningView::new(window, cx));
        self.run_planning(0, cx);
    }
    fn request_planning(&mut self, request: ClubPlanningRequest, cx: &mut Context<Self>) {
        if let Some(id) = self.id() {
            self.start(Request::ClubPlanning { id, request }, cx);
        }
    }
    fn run_planning(&mut self, offset: usize, cx: &mut Context<Self>) {
        let Some(view) = self.planning.as_ref() else {
            return;
        };
        let request = match view.tab {
            Tab::Runway => ClubPlanningRequest::Runway {
                offset,
                weeks: view.weeks,
            },
            Tab::Youth => ClubPlanningRequest::Youth {
                formation: view.formation,
                max_age: view.max_age,
                offset,
            },
            Tab::Transfer => {
                let (Some(uid), Some(assumptions)) = (view.candidate, view.assumptions(cx)) else {
                    return;
                };
                ClubPlanningRequest::Transfer {
                    uid,
                    formation: view.formation,
                    assumptions,
                }
            }
            Tab::Continuity => {
                let Some(criteria) = view.criteria(cx) else {
                    return;
                };
                ClubPlanningRequest::Continuity {
                    plan: self.squad_controls.plans()[view.plan_index].clone(),
                    criteria,
                }
            }
        };
        if let Some(view) = self.planning.as_mut() {
            view.result = None;
        }
        self.request_planning(request, cx);
    }
    fn planning_search(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.planning.as_mut() else {
            return;
        };
        let query = view.search.read(cx).value().to_string();
        view.result = None;
        view.candidate = None;
        view.search_result = None;
        let decision = view.decision;
        self.request_planning(ClubPlanningRequest::Search { decision, query }, cx);
    }
    pub(super) fn club_planning_panel(
        &self,
        view: &PlanningView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let club = self
            .selection
            .as_ref()
            .and_then(|s| s.context.managed_club.as_ref());
        let mut panel=div().id("club-planning-scroll").flex_1().min_w_0().min_h_0().overflow_y_scroll().p_4().flex().flex_col().gap_3()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(self.t("Club planning","Kế hoạch CLB")))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!("{} · {}",club.map_or_else(||"—".into(),|c|format!("UID {}",c.uid)), self.t("Observed data and explicit assumptions only; no save changes, negotiation or growth prediction.","Chỉ dữ liệu quan sát và giả định rõ ràng; không sửa save, dự báo đàm phán hay phát triển."))))
            .child(div().flex().flex_wrap().gap_2().children([(Tab::Runway,self.t("Contracts & finance","Hợp đồng & tài chính")),(Tab::Transfer,self.t("Transfer scenario","Kịch bản chuyển nhượng")),(Tab::Youth,self.t("Youth pipeline","Cầu thủ trẻ")),(Tab::Continuity,self.t("Succession & strategy","Kế thừa & chiến lược"))].into_iter().enumerate().map(|(i,(tab,label))|choice(Button::new(("planning-tab",i)).label(label).disabled(self.busy||tab==view.tab)
                .on_click(cx.listener(move|this,_,_,cx|{if let Some(v)=this.planning.as_mut(){v.tab=tab;v.result=None;v.library=None;v.confirm_remove=None;}
                    if matches!(tab,Tab::Runway|Tab::Youth){this.run_planning(0,cx);}cx.notify();})),view.tab==tab))));
        if self.editor() {
            panel = panel.child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Editor mode: staged values take precedence where present; original remains unchanged.","Editor: ưu tiên giá trị bản nháp nếu có; tệp gốc không đổi.")));
        }
        if matches!(view.tab, Tab::Runway | Tab::Transfer) {
            panel = panel
                .child(
                    div()
                        .text_sm()
                        .child(self.t("Horizon (weeks)", "Thời hạn (tuần)")),
                )
                .child(div().flex().flex_wrap().gap_1().children(
                    HORIZONS.into_iter().enumerate().map(|(i, weeks)| {
                        choice(
                            Button::new(("planning-weeks", i))
                                .small()
                                .label(weeks.to_string())
                                .disabled(self.busy || view.weeks == weeks)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(v) = this.planning.as_mut() {
                                        v.weeks = weeks;
                                        v.result = None;
                                    }
                                    cx.notify();
                                })),
                            view.weeks == weeks,
                        )
                    }),
                ));
        }
        if matches!(view.tab, Tab::Youth | Tab::Transfer) {
            panel = panel
                .child(div().text_sm().child(self.t("Formation", "Sơ đồ")))
                .child(
                    div().flex().gap_1().children(
                        [Formation::FourThreeThree, Formation::FourTwoThreeOne]
                            .into_iter()
                            .enumerate()
                            .map(|(i, f)| {
                                choice(
                                    Button::new(("planning-formation", i))
                                        .small()
                                        .label(if i == 0 { "4-3-3" } else { "4-2-3-1" })
                                        .disabled(self.busy || view.formation == f)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(v) = this.planning.as_mut() {
                                                v.formation = f;
                                                v.result = None;
                                            }
                                            cx.notify();
                                        })),
                                    view.formation == f,
                                )
                            }),
                    ),
                );
        }
        let mut ready = true;
        match view.tab {
            Tab::Runway => {}
            Tab::Youth => {
                panel =
                    panel
                        .child(
                            div()
                                .text_sm()
                                .child(self.t("Maximum observed age", "Tuổi tối đa quan sát")),
                        )
                        .child(div().flex().flex_wrap().gap_1().children(
                            (16..=23).enumerate().map(|(i, age)| {
                                choice(
                                    Button::new(("planning-age", i))
                                        .small()
                                        .label(age.to_string())
                                        .disabled(self.busy || view.max_age == age)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(v) = this.planning.as_mut() {
                                                v.max_age = age;
                                                v.result = None;
                                            }
                                            cx.notify();
                                        })),
                                    view.max_age == age,
                                )
                            }),
                        ));
            }
            Tab::Transfer => {
                panel = panel
                    .child(
                        div().flex().flex_wrap().gap_1().children(
                            [
                                (Decision::Buy, self.t("Buy", "Mua")),
                                (Decision::Sell, self.t("Sell", "Bán")),
                                (Decision::Renew, self.t("Renew", "Gia hạn")),
                                (Decision::Loan, self.t("Loan out", "Cho mượn")),
                                (Decision::Keep, self.t("Keep", "Giữ")),
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(i, (decision, label))| {
                                choice(
                                    Button::new(("planning-decision", i))
                                        .small()
                                        .label(label)
                                        .disabled(self.busy || view.decision == decision)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(v) = this.planning.as_mut() {
                                                v.decision = decision;
                                                v.candidate = None;
                                                v.result = None;
                                                v.search_result = None;
                                            }
                                            cx.notify();
                                        })),
                                    view.decision == decision,
                                )
                            }),
                        ),
                    )
                    .child(div().text_sm().child(self.t(
                        "Search eligible players by name or UID (2+ characters, first 24)",
                        "Tìm cầu thủ hợp lệ theo tên hoặc UID (2+ ký tự, tối đa 24)",
                    )))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&view.search).disabled(self.busy)),
                            )
                            .child(
                                Button::new("planning-search")
                                    .label(self.t("Find", "Tìm"))
                                    .disabled(
                                        self.busy
                                            || !(2..=128).contains(
                                                &view
                                                    .search
                                                    .read(cx)
                                                    .value()
                                                    .trim()
                                                    .chars()
                                                    .count(),
                                            )
                                            || view.search.read(cx).value().len() > 512,
                                    )
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.planning_search(cx)),
                                    ),
                            ),
                    );
                if let Some(search) = &view.search_result
                    && let PlanningData::Search(rows) = search.data()
                {
                    if rows.is_empty() {
                        panel = panel.child(
                            div()
                                .text_sm()
                                .child(self.t("No eligible players", "Không có cầu thủ hợp lệ")),
                        );
                    }
                    let start = view.search_page;
                    let end = (start + 8).min(rows.len());
                    if let Some(selected) = rows.iter().find(|row| Some(row.uid) == view.candidate)
                    {
                        panel = panel.child(property(
                            self.t("Selected player", "Cầu thủ đã chọn").into(),
                            format!("{} · UID {}", selected.display_name, selected.uid),
                            cx,
                        ));
                    }
                    for (index, row) in rows[start..end].iter().enumerate() {
                        let uid = row.uid;
                        panel = panel.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .py_1()
                                .child(div().flex_1().min_w_0().child(format!(
                                    "{} · UID {uid} · {} · {}{}",
                                    row.display_name,
                                    row.club_name.as_deref().unwrap_or("—"),
                                    gbp(row.wage),
                                    if row.is_loaned_in {
                                        self.t(" · loaned in", " · mượn về")
                                    } else {
                                        ""
                                    }
                                )))
                                .child(choice(
                                    Button::new(("planning-candidate", index))
                                        .small()
                                        .label(self.t("Select", "Chọn"))
                                        .disabled(self.busy || view.candidate == Some(uid))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(v) = this.planning.as_mut() {
                                                v.candidate = Some(uid);
                                                v.result = None;
                                            }
                                            cx.notify();
                                        })),
                                    view.candidate == Some(uid),
                                )),
                        );
                    }
                    if rows.len() > 8 {
                        panel = panel.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Button::new("planning-search-prev")
                                        .small()
                                        .label(self.t("Previous", "Trước"))
                                        .disabled(self.busy || start == 0)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(v) = this.planning.as_mut() {
                                                v.search_page = v.search_page.saturating_sub(8);
                                            }
                                            cx.notify();
                                        })),
                                )
                                .child(div().flex_1().text_sm().child(format!(
                                    "{}–{end} / {}",
                                    start + 1,
                                    rows.len()
                                )))
                                .child(
                                    Button::new("planning-search-next")
                                        .small()
                                        .label(self.t("Next", "Sau"))
                                        .disabled(self.busy || end == rows.len())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(v) = this.planning.as_mut() {
                                                v.search_page += 8;
                                            }
                                            cx.notify();
                                        })),
                                ),
                        );
                    }
                }
                panel = panel
                    .child(div().text_sm().child(self.t(
                        "Explicit assumptions in GBP. Blank = unknown, not zero.",
                        "Giả định rõ ràng bằng GBP. Trống = chưa biết, không phải 0.",
                    )))
                    .when(view.decision != Decision::Keep, |d| {
                        d.child(input(
                            self.t("Fee (GBP, 0–1.5bn)", "Phí (GBP, 0–1,5 tỷ)"),
                            &view.fee,
                            self.busy,
                        ))
                    })
                    .when(
                        !matches!(view.decision, Decision::Keep | Decision::Sell),
                        |d| {
                            d.child(input(
                                self.t(
                                    "Club weekly wage after (GBP, 0–10m)",
                                    "Lương CLB trả sau (GBP/tuần, 0–10 triệu)",
                                ),
                                &view.wage,
                                self.busy,
                            ))
                        },
                    );
                ready = view.candidate.is_some() && view.assumptions(cx).is_some();
            }
            Tab::Continuity => {
                panel = panel
                    .child(div().text_sm().child(self.t(
                        "Current Squad Planner constraints",
                        "Ràng buộc hiện tại của Squad Planner",
                    )))
                    .child(div().flex().gap_1().children((0..2).map(|i| {
                        choice(
                            Button::new(("planning-plan", i))
                                .small()
                                .label(format!("Plan {}", if i == 0 { "A" } else { "B" }))
                                .disabled(self.busy || view.plan_index == i)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(v) = this.planning.as_mut() {
                                        v.plan_index = i;
                                        v.result = None;
                                        v.library = None;
                                        v.confirm_remove = None;
                                    }
                                    cx.notify();
                                })),
                            view.plan_index == i,
                        )
                    })))
                    .child(
                        div()
                            .text_sm()
                            .child(self.t("Horizon (years)", "Thời hạn (năm)")),
                    )
                    .child(div().flex().gap_1().children(
                        CONTINUITY_YEARS.into_iter().enumerate().map(|(i, years)| {
                            choice(
                                Button::new(("planning-years", i))
                                    .small()
                                    .label(years.to_string())
                                    .disabled(self.busy || view.years == years)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(v) = this.planning.as_mut() {
                                            v.years = years;
                                            v.result = None;
                                        }
                                        cx.notify();
                                    })),
                                view.years == years,
                            )
                        }),
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(input(
                                self.t("Max age (18–45)", "Tuổi tối đa (18–45)"),
                                &view.age_limit,
                                self.busy,
                            ))
                            .child(input(
                                self.t(
                                    "Min average fit (0–100)",
                                    "Điểm phù hợp TB tối thiểu (0–100)",
                                ),
                                &view.fit_goal,
                                self.busy,
                            )),
                    )
                    .child(input(
                        self.t(
                            "Optional maximum weekly wage (GBP)",
                            "Giới hạn lương tuần tùy chọn (GBP)",
                        ),
                        &view.wage_limit,
                        self.busy,
                    ))
                    .child(div().text_sm().child(self.t(
                        "Existing contracts only; missing ages/contracts cannot imply retention.",
                        "Chỉ hợp đồng hiện có; thiếu tuổi/hợp đồng không thể giả định giữ lại.",
                    )));
                ready = view.criteria(cx).is_some();
            }
        }
        panel = panel.child(
            Button::new("planning-run")
                .primary()
                .label(self.t("Calculate", "Tính toán"))
                .disabled(self.busy || !ready)
                .on_click(cx.listener(|this, _, _, cx| this.run_planning(0, cx))),
        );
        if !ready {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Select an eligible player and valid inputs, or correct the criteria.",
                        "Chọn cầu thủ hợp lệ và nhập giá trị hợp lệ, hoặc sửa tiêu chí.",
                    )),
            );
        }
        if let Some(result) = view.result.as_ref() {
            panel = panel.child(self.planning_results(result, cx));
        }
        if view.tab == Tab::Continuity {
            panel = panel.child(self.continuity_library_panel(view, cx));
        }
        panel
    }
    fn open_planning_player(&mut self, uid: i32, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.search
            .update(cx, |state, cx| state.set_value(uid.to_string(), window, cx));
        self.restore_uid = Some(uid);
        let query = super::IdentityQuery {
            search: uid.to_string(),
            ..Default::default()
        };
        self.browse_kind(super::EntityKind::Player, query, 0, cx);
    }
    fn planning_player_link(&self, uid: i32, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new(SharedString::from(format!("planning-inspect-{uid}")))
            .small()
            .outline()
            .label(self.t("Open player profile", "Mở hồ sơ cầu thủ"))
            .disabled(self.busy)
            .on_click(
                cx.listener(move |this, _, window, cx| this.open_planning_player(uid, window, cx)),
            )
    }
    fn planning_pager(
        &self,
        offset: usize,
        size: usize,
        total: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let end = (offset + size).min(total);
        div()
            .flex()
            .gap_2()
            .items_center()
            .child(
                Button::new("planning-prev")
                    .small()
                    .label(self.t("Previous", "Trước"))
                    .disabled(self.busy || offset == 0)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.run_planning(offset.saturating_sub(size), cx)
                    })),
            )
            .child(div().flex_1().text_sm().child(format!(
                "{}–{end} / {total}",
                if total == 0 { 0 } else { offset + 1 }
            )))
            .child(
                Button::new("planning-next")
                    .small()
                    .label(self.t("Next", "Sau"))
                    .disabled(self.busy || end == total)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.run_planning(offset + size, cx)),
                    ),
            )
    }
    fn planning_lineup(&self, label: &str, s: &Solution, cx: &App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{} · {}/11 · {}",
                    label,
                    s.lineup.len(),
                    s.average_role_score
                        .map_or_else(|| "—".into(), |n| format!("{n:.1}"))
                )))
            .children(s.lineup.iter().map(|a| {
                property(
                    a.slot.label().into(),
                    format!("{} · {}", a.name, a.role_score),
                    cx,
                )
            }))
    }
    fn planning_results(
        &self,
        result: &SessionClubPlanning,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius);
        macro_rules! info {
            ($en:literal,$vi:literal,$value:expr) => {
                panel = panel.child(property(self.t($en, $vi).into(), $value, cx));
            };
        }
        match result.data() {
            PlanningData::Runway(r) => {
                let f = r.finance;
                info!(
                    "Finance source",
                    "Nguồn tài chính",
                    match f.finance_type {
                        FinanceType::Full => self.t("Full", "Đầy đủ"),
                        FinanceType::Basic => self.t("Basic", "Cơ bản"),
                        FinanceType::None => self.t("Unavailable", "Không có"),
                    }
                    .into()
                );
                info!("Cash balance", "Số dư", gbp(f.balance_gbp.map(i64::from)));
                info!(
                    "Transfer budget",
                    "Ngân sách chuyển nhượng",
                    gbp(f.transfer_budget_gbp.map(i64::from))
                );
                info!(
                    "Season transfer budget",
                    "Ngân sách chuyển nhượng mùa",
                    gbp(f.transfer_budget_season_gbp.map(i64::from))
                );
                info!(
                    "Weekly wage bill",
                    "Quỹ lương tuần",
                    gbp(f.weekly_wage_bill_gbp.map(i64::from))
                );
                info!(
                    "Weekly wage budget",
                    "Ngân sách lương tuần",
                    gbp(f.weekly_wage_budget_gbp.map(i64::from))
                );
                info!(
                    "Flat wage cost (chosen horizon)",
                    "Chi phí lương cố định (thời hạn đã chọn)",
                    gbp(r.flat_wage_cost)
                );
                info!(
                    "Known player wage subtotal / week",
                    "Tổng lương cầu thủ đã biết / tuần",
                    gbp(Some(r.totals.known_wage))
                );
                info!(
                    "Missing wage / expiry",
                    "Thiếu lương / hết hạn",
                    format!("{} / {}", r.totals.missing_wage, r.totals.missing_expiry)
                );
                info!(
                    "All player wages / week (if complete)",
                    "Tổng lương cầu thủ / tuần (nếu đủ)",
                    gbp(r.total_player_wage)
                );
                info!(
                    "Expired / expiring within 1 year",
                    "Hết hạn / trong vòng 1 năm",
                    format!("{} / {}", r.totals.expired, r.totals.expiring_within_year)
                );
                for row in &r.rows {
                    panel = panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .py_2()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .child(div().font_weight(FontWeight::MEDIUM).child(format!(
                                "{} · UID {} · {} · {}",
                                row.name,
                                row.uid,
                                row.position,
                                value(row.age)
                            )))
                            .child(div().text_sm().child(format!(
                                "{} · {} · {} {}{}",
                                gbp(row.wage),
                                row.expiry.as_deref().unwrap_or("—"),
                                value(row.days_remaining),
                                self.t("days remaining", "ngày còn lại"),
                                if row.loaned_in {
                                    self.t(" · Loaned in", " · Mượn về")
                                } else {
                                    ""
                                }
                            )))
                            .child(self.planning_player_link(row.uid, cx)),
                    );
                }
                if let ClubPlanningRequest::Runway { offset, .. } = result.request() {
                    panel =
                        panel.child(self.planning_pager(*offset, CONTRACT_PAGE_SIZE, r.total, cx));
                }
            }
            PlanningData::Search(_) => {}
            PlanningData::Transfer(r) => {
                let f = &r.financial;
                info!(
                    "Budget assessment",
                    "Đánh giá ngân sách",
                    match f.status {
                        Status::Within =>
                            self.t("Within observed limits", "Trong giới hạn quan sát"),
                        Status::Exceeds => self.t(
                            "Exceeds at least one known limit",
                            "Vượt ít nhất một giới hạn đã biết"
                        ),
                        Status::Insufficient => self.t("Insufficient evidence", "Thiếu dữ liệu"),
                    }
                    .into()
                );
                info!("Fee", "Phí", gbp(f.fee));
                info!(
                    "Immediate cash movement",
                    "Biến động tiền mặt tức thời",
                    gbp(f.cash_movement)
                );
                info!("Weekly wage before", "Lương tuần trước", gbp(f.wage_before));
                info!("Weekly wage after", "Lương tuần sau", gbp(f.wage_after));
                info!(
                    "Weekly wage delta",
                    "Chênh lệch lương tuần",
                    gbp(f.wage_delta)
                );
                info!(
                    "Projected weekly wage bill",
                    "Quỹ lương tuần giả định",
                    gbp(f.projected_wage_bill)
                );
                info!(
                    "Remaining weekly wage budget",
                    "Ngân sách lương tuần còn lại",
                    gbp(f.remaining_wage_budget)
                );
                info!(
                    "Remaining transfer budget",
                    "Ngân sách chuyển nhượng còn lại",
                    gbp(f.remaining_transfer_budget)
                );
                info!(
                    "Immediate cash after fee",
                    "Tiền mặt sau phí",
                    gbp(f.immediate_cash)
                );
                info!(
                    "Incremental cash vs keep (chosen horizon)",
                    "Chênh lệch tiền mặt so với giữ (thời hạn đã chọn)",
                    gbp(f.incremental_cash)
                );
                info!(
                    "Roster size before / after",
                    "Số cầu thủ trước / sau",
                    format!("{} / {}", r.lineup.roster_before, r.lineup.roster_after)
                );
                info!(
                    "Comparable role-fit delta",
                    "Chênh lệch phù hợp vai trò",
                    fit(r.lineup.fit_delta)
                );
                panel = panel
                    .child(self.planning_lineup(self.t("Before", "Trước"), &r.lineup.before, cx))
                    .child(self.planning_lineup(
                        self.t("After (hypothetical)", "Sau (giả định)"),
                        &r.lineup.after,
                        cx,
                    ));
            }
            PlanningData::Youth(r) => {
                info!(
                    "Prospects / unknown age",
                    "Cầu thủ trẻ / chưa rõ tuổi",
                    format!("{} / {}", r.total, r.unknown_age)
                );
                for row in &r.rows {
                    panel = panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .py_2()
                            .child(div().font_weight(FontWeight::MEDIUM).child(format!(
                                "{} · UID {} · {} · {}",
                                row.name, row.uid, row.age, row.position
                            )))
                            .child(div().text_sm().child(row.best.as_ref().map_or_else(
                                || "—".into(),
                                |best| {
                                    format!(
                                        "{} · {} · {} · {:.0}%",
                                        best.slot.label(),
                                        super::development::option_name(
                                            &best.slot.role_id,
                                            self.vi()
                                        ),
                                        best.score,
                                        best.coverage * 100.
                                    )
                                },
                            )))
                            .child(div().text_sm().child(format!(
                                "{}: {} · Δ {}{}",
                                self.t("Incumbent", "Cầu thủ hiện tại"),
                                row.incumbent.as_deref().unwrap_or("—"),
                                value(row.fit_gap),
                                if row.starts_in_model {
                                    self.t(" · In model XI", " · Trong XI mô hình")
                                } else {
                                    ""
                                }
                            )))
                            .child(div().text_sm().child(format!(
                                "{} · {}",
                                row.contract_expiry.as_deref().unwrap_or("—"),
                                gbp(row.wage.map(i64::from))
                            )))
                            .child(self.planning_player_link(row.uid, cx)),
                    );
                }
                if let ClubPlanningRequest::Youth { offset, .. } = result.request() {
                    panel = panel.child(self.planning_pager(*offset, YOUTH_PAGE_SIZE, r.total, cx));
                }
            }
            PlanningData::Continuity(r) => {
                if let Some(r) = r.as_ref() {
                    info!("Horizon date", "Ngày mục tiêu", r.horizon.clone());
                    info!(
                        "Roster / retained / at risk",
                        "Đội hình / giữ lại / rủi ro",
                        format!("{} / {} / {}", r.roster_count, r.retained_count, r.at_risk)
                    );
                    info!(
                        "Current XI known wage subtotal / week",
                        "Tổng lương XI hiện tại đã biết / tuần",
                        gbp(r.current_wages.known)
                    );
                    info!(
                        "Future XI known wage subtotal / week",
                        "Tổng lương XI tương lai đã biết / tuần",
                        gbp(r.future_wages.known)
                    );
                    info!(
                        "Missing wage current / future",
                        "Thiếu lương hiện tại / tương lai",
                        format!(
                            "{} / {}",
                            value(r.current_wages.missing),
                            value(r.future_wages.missing)
                        )
                    );
                    info!(
                        "Current XI total wage / week",
                        "Tổng lương XI hiện tại / tuần",
                        gbp(r.current_wages.total)
                    );
                    info!(
                        "Future XI total wage / week",
                        "Tổng lương XI tương lai / tuần",
                        gbp(r.future_wages.total)
                    );
                    info!(
                        "Fit goal",
                        "Mục tiêu phù hợp",
                        match r.fit_goal_met {
                            Some(true) => self.t("Met", "Đạt"),
                            Some(false) => self.t("Not met", "Chưa đạt"),
                            None => "—",
                        }
                        .into()
                    );
                    info!(
                        "Comparable role-fit delta",
                        "Chênh lệch điểm phù hợp",
                        fit(r.comparison.role_fit_delta)
                    );
                    info!(
                        "Released pinned slots",
                        "Vị trí bỏ ghim",
                        if r.released_pins.is_empty() {
                            "—".into()
                        } else {
                            r.released_pins.join(", ")
                        }
                    );
                    for row in &r.rows {
                        let reasons = row
                            .issues
                            .iter()
                            .map(|i| match i {
                                RetentionIssue::LoanedIn => self.t("Loaned in", "Mượn về"),
                                RetentionIssue::ContractUnknown => {
                                    self.t("Unknown contract", "Chưa rõ hợp đồng")
                                }
                                RetentionIssue::ContractEnding => {
                                    self.t("Contract ending", "Hợp đồng sắp hết")
                                }
                                RetentionIssue::AgeUnknown => self.t("Age unknown", "Chưa rõ tuổi"),
                                RetentionIssue::AgeLimit => self.t("Age limit", "Giới hạn tuổi"),
                                RetentionIssue::WageUnknown => {
                                    self.t("Unknown wage", "Chưa rõ lương")
                                }
                                RetentionIssue::WageLimit => self.t("Wage limit", "Giới hạn lương"),
                                RetentionIssue::Excluded => {
                                    self.t("Excluded", "Loại khỏi kế hoạch")
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" · ");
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
                                    row.assignment.slot.label(),
                                    row.assignment.name,
                                    row.assignment.role_score
                                )))
                                .child(div().text_sm().child(format!(
                                    "{}: {} · {}: {}",
                                    self.t("Age at horizon", "Tuổi tại mốc"),
                                    value(row.age_at_horizon),
                                    self.t("Expiry", "Hết hạn"),
                                    row.expiry.as_deref().unwrap_or("—")
                                )))
                                .child(div().text_sm().child(if reasons.is_empty() {
                                    self.t("Retained by constraints", "Giữ lại theo ràng buộc")
                                        .into()
                                } else {
                                    reasons
                                }))
                                .child(div().text_sm().child(format!(
                                    "{}: {} · {}",
                                    self.t("Replacement", "Thay thế"),
                                    row.replacement.as_ref().map_or("—", |a| a.name.as_str()),
                                    value(row.replacement_age)
                                ))),
                        );
                    }
                    panel = panel.child(self.planning_lineup(
                        self.t(
                            "Future XI (no assumed growth)",
                            "XI tương lai (không giả định tăng trưởng)",
                        ),
                        &r.future,
                        cx,
                    ));
                } else {
                    panel = panel.child(self.t(
                        "Unknown game date or unavailable continuity evidence.",
                        "Không rõ ngày trong game hoặc thiếu dữ liệu kế thừa.",
                    ));
                }
            }
        }
        panel
    }
}
