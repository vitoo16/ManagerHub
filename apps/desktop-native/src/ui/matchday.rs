//! Bounded native views of the shared matchday service. All reports stay read-only.
use super::{AppView, Request, property};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
    },
    *,
};
use managerhub_domain::{
    matchday::{Contingency, MAX_ABSENCES, Strategy},
    squad::{Formation, ReserveDepth, Solution},
    tactical::Scenario,
};
use managerhub_fm_save::OpponentClub;
use managerhub_save_session::{
    DraftEntity, ManualMatchReview, MatchdayData, MatchdayPlanKey, MatchdayRequest, SessionMatchday,
};
mod comparison;
mod library;
mod observations;
mod opposition;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Contingency,
    Reserves,
    Opposition,
    Training,
    Leadership,
    Review,
    Briefing,
}
pub(super) struct MatchdayView {
    tab: Tab,
    library: Option<Box<crate::workspace::WorkbenchView>>,
    confirm_remove: Option<String>,
    confirm_adopt: bool,
    compare_ids: Vec<String>,
    comparison: Option<Box<managerhub_save_session::SavedOpponentTrialComparison>>,
    plan_index: usize,
    leadership: Option<Box<SessionMatchday>>,
    result: Option<Box<SessionMatchday>>,
    reserve_trial: Option<Box<SessionMatchday>>,
    absent: Vec<String>,
    strategy: Strategy,
    captain: Option<String>,
    vice: Option<String>,
    benchmark: u8,
    training_page: usize,
    player: Option<String>,
    search: Entity<InputState>,
    search_result: Option<Box<SessionMatchday>>,
    search_page: usize,
    opponent: Option<OpponentClub>,
    opposition_library_open: bool,
    formation: Formation,
    opposition_page: usize,
    matchup_lane: usize,
    observations: observations::ReviewForm,
    _subscription: Subscription,
}
impl MatchdayView {
    fn new(active: usize, window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe(&search, |this, _, event, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(v) = this.matchday.as_mut()
            {
                v.search_result = None;
                v.opponent = None;
                v.result = None;
                cx.notify();
            }
        });
        Self {
            tab: Tab::Contingency,
            library: None,
            confirm_remove: None,
            confirm_adopt: false,
            compare_ids: vec![],
            comparison: None,
            plan_index: active,
            leadership: None,
            result: None,
            reserve_trial: None,
            absent: vec![],
            strategy: Strategy::PreserveSlots,
            captain: None,
            vice: None,
            benchmark: 15,
            training_page: 0,
            player: None,
            search,
            search_result: None,
            search_page: 0,
            opponent: None,
            opposition_library_open: false,
            formation: Formation::FourThreeThree,
            opposition_page: 0,
            matchup_lane: 0,
            observations: observations::ReviewForm::new(window, cx),
            _subscription: subscription,
        }
    }
    pub(super) fn receive(&mut self, r: Box<SessionMatchday>) {
        self.confirm_adopt = false;
        match r.data() {
            MatchdayData::ReserveTrial(_) => {
                if self.tab == Tab::Reserves {
                    self.reserve_trial = Some(r);
                }
            }
            MatchdayData::Leadership(_) => {
                self.leadership = Some(r);
            }
            MatchdayData::OpponentSearch(_) => {
                self.search_result = Some(r);
                self.search_page = 0;
                self.opponent = None;
            }
            MatchdayData::OpponentTrial(report) if self.tab == Tab::Opposition => {
                self.opponent = Some(report.baseline.opposition.club.clone());
                self.formation = report.baseline.opposition.solution.formation;
                self.opposition_library_open = false;
                self.clear_opponent_comparison();
                self.opposition_page = 3;
                self.matchup_lane = report
                    .baseline
                    .lanes
                    .as_ref()
                    .and_then(|lanes| {
                        lanes
                            .iter()
                            .position(|lane| lane.lane == report.priority.lane)
                    })
                    .unwrap_or(0);
                self.result = Some(r);
            }
            _ => {
                self.training_page = 0;
                self.opposition_page = 0;
                self.matchup_lane = 0;
                self.result = Some(r);
            }
        }
    }
    fn reset_plan(&mut self, index: usize) {
        self.plan_index = index;
        self.library = None;
        self.confirm_remove = None;
        self.confirm_adopt = false;
        self.clear_opponent_comparison();
        self.leadership = None;
        self.result = None;
        self.reserve_trial = None;
        self.absent.clear();
        self.captain = None;
        self.vice = None;
        self.player = None;
        self.observations.preview = None;
    }
    fn key(&self) -> MatchdayPlanKey {
        if self.plan_index == 0 {
            MatchdayPlanKey::A
        } else {
            MatchdayPlanKey::B
        }
    }
}
fn choice(button: Button, selected: bool) -> Button {
    if selected {
        button.primary()
    } else {
        button.outline()
    }
}
fn value<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map_or_else(|| "—".into(), |v| v.to_string())
}
fn delta(value: Option<f64>) -> String {
    value.map_or_else(|| "—".into(), |v| format!("{v:+.1}"))
}
impl AppView {
    pub(super) fn open_matchday(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy
            || self
                .selection
                .as_ref()
                .is_none_or(|s| s.context.managed_club.is_none())
        {
            return;
        }
        self.clear_inspection();
        self.squad = None;
        self.scout.visible = false;
        self.planning = None;
        self.mass = None;
        self.draft_page = None;
        self.matchday = Some(MatchdayView::new(self.squad_controls.active(), window, cx));
        self.matchday_leadership(cx);
    }
    fn request_matchday(&mut self, request: MatchdayRequest, cx: &mut Context<Self>) {
        if let Some(id) = self.id() {
            self.start(Request::Matchday { id, request }, cx);
        }
    }
    fn matchday_leadership(&mut self, cx: &mut Context<Self>) {
        if let Some(v) = self.matchday.as_ref() {
            self.request_matchday(
                MatchdayRequest::Leadership {
                    plan: self.squad_controls.plans()[v.plan_index].clone(),
                },
                cx,
            );
        }
    }
    fn select_matchday_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(v) = self.matchday.as_mut() else {
            return;
        };
        v.tab = tab;
        v.opposition_library_open = false;
        v.result = None;
        v.reserve_trial = None;
        v.observations.preview = None;
        v.library = None;
        v.confirm_remove = None;
        v.confirm_adopt = false;
        v.clear_opponent_comparison();
        if matches!(tab, Tab::Contingency | Tab::Leadership) && v.leadership.is_none() {
            self.matchday_leadership(cx);
        }
        cx.notify();
    }
    fn calculate_matchday(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(v) = self.matchday.as_mut() else {
            return;
        };
        let plan = self.squad_controls.plans()[v.plan_index].clone();
        let request = match v.tab {
            Tab::Contingency => MatchdayRequest::Contingency {
                plan,
                absent_ids: v.absent.clone(),
                strategy: v.strategy,
            },
            Tab::Reserves => MatchdayRequest::Reserves { plan },
            Tab::Training => MatchdayRequest::Training {
                plan,
                benchmark: v.benchmark,
            },
            Tab::Leadership => MatchdayRequest::Leadership { plan },
            Tab::Review => MatchdayRequest::Review {
                plan,
                active: v.key(),
            },
            Tab::Briefing => MatchdayRequest::Briefing {
                scenario: self
                    .squad_controls
                    .tactical_scenario(v.plan_index)
                    .unwrap_or_else(|| Scenario::new(plan.formation)),
                plan,
                active: v.key(),
            },
            Tab::Opposition => {
                let Some(opponent) = &v.opponent else {
                    return;
                };
                MatchdayRequest::OpponentMatchups {
                    uid: opponent.uid,
                    formation: v.formation,
                    plan,
                    active: v.key(),
                }
            }
        };
        v.result = None;
        v.reserve_trial = None;
        v.player = None;
        v.observations.preview = None;
        self.request_matchday(request, cx);
    }
    fn try_decoded_reserve(&mut self, slot_id: String, reserve_id: String, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(v) = self.matchday.as_mut().filter(|v| v.tab == Tab::Reserves) else {
            return;
        };
        let Some(MatchdayData::Reserves(Some(depth))) = v.result.as_ref().map(|r| r.data()) else {
            return;
        };
        if !depth.rows.iter().any(|row| {
            row.starter.slot.id == slot_id
                && row.candidates.iter().any(|p| p.player_id == reserve_id)
        }) {
            return;
        }
        let plan = self.squad_controls.plans()[v.plan_index].clone();
        v.reserve_trial = None;
        self.request_matchday(
            MatchdayRequest::ReserveTrial {
                plan,
                slot_id,
                reserve_id,
            },
            cx,
        );
    }

    fn close_decoded_trial(&mut self, cx: &mut Context<Self>) {
        if let Some(v) = self.matchday.as_mut() {
            v.reserve_trial = None;
        }
        cx.notify();
    }

    fn search_opponent(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.matchday.as_mut() else {
            return;
        };
        let query = v.search.read(cx).value().to_string();
        v.search_result = None;
        v.opponent = None;
        v.result = None;
        self.request_matchday(MatchdayRequest::OpponentSearch { query }, cx);
    }
    pub(super) fn matchday_panel(
        &self,
        v: &MatchdayView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut panel=div().id("matchday-scroll").flex_1().min_w_0().min_h_0().overflow_y_scroll().p_4().flex().flex_col().gap_3()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(self.t("Matchday & staff","Trận đấu & ban huấn luyện")))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Selected current plan and observed attributes only; no predicted fitness, injury, actual lineup or match events.","Chỉ kế hoạch hiện tại và thuộc tính quan sát; không dự báo thể lực, chấn thương, XI thực tế hay sự kiện trận đấu.")))
            .child(div().flex().flex_wrap().gap_2().children([(Tab::Contingency,self.t("Plan C","Phương án C")),(Tab::Reserves,self.t("Reserve depth","Chiều sâu dự bị")),(Tab::Opposition,self.t("Opposition","Đối thủ")),(Tab::Training,self.t("Training","Tập luyện")),(Tab::Leadership,self.t("Leadership","Lãnh đạo")),(Tab::Review,self.t("Post-match","Sau trận")),(Tab::Briefing,self.t("Staff briefing","Báo cáo ban huấn luyện"))].into_iter().enumerate().map(|(i,(tab,label))|choice(Button::new(("matchday-tab",i)).label(label).disabled(self.busy||v.tab==tab)
                .on_click(cx.listener(move|this,_,_,cx|{this.select_matchday_tab(tab,cx);})),v.tab==tab))));
        panel = panel.child(div().flex().flex_wrap().gap_2().children((0..2).map(|i| {
            let formation = self.squad_controls.plans()[i].formation;
            let label = format!(
                "{} {} · {}",
                self.t("Plan", "Phương án"),
                if i == 0 { "A" } else { "B" },
                if formation == Formation::FourThreeThree {
                    "4-3-3"
                } else {
                    "4-2-3-1"
                }
            );
            choice(
                Button::new(("matchday-plan", i))
                    .label(label)
                    .disabled(self.busy || v.plan_index == i)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(v) = this.matchday.as_mut() {
                            v.reset_plan(i);
                            if !matches!(v.tab, Tab::Contingency | Tab::Leadership) {
                                cx.notify();
                                return;
                            }
                        }
                        this.matchday_leadership(cx);
                    })),
                v.plan_index == i,
            )
        })));
        if self.editor() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Editor mode: staged public values may affect your plan.",
                        "Editor: giá trị công khai trong bản nháp có thể ảnh hưởng kế hoạch.",
                    )),
            );
        }
        if v.tab == Tab::Opposition {
            panel = panel.child(
                div().flex().gap_1().children(
                    [
                        (false, self.t("Analysis", "Phân tích")),
                        (true, self.t("Saved trials", "XI thử đã lưu")),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (open, title))| {
                        choice(
                            Button::new(("opposition-library-tab", i))
                                .small()
                                .label(title)
                                .disabled(self.busy || v.opposition_library_open == open)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(v) = this.matchday.as_mut() {
                                        v.opposition_library_open = open;
                                        if let Some(lib) = v.library.as_mut() {
                                            lib.archive_review = None;
                                        }
                                        v.confirm_remove = None;
                                        v.confirm_adopt = false;
                                        v.clear_opponent_comparison();
                                    }
                                    cx.notify();
                                })),
                            v.opposition_library_open == open,
                        )
                    }),
                ),
            );
            if v.opposition_library_open {
                return panel.child(self.matchday_library_panel(v, cx));
            }
        }
        let leadership = v.leadership.as_ref().and_then(|r| match r.data() {
            MatchdayData::Leadership(r) => r.as_ref(),
            _ => None,
        });
        let ready = match v.tab {
            Tab::Contingency => {
                panel=panel.child(div().text_sm().child(self.t("Select 1–3 hypothetical unavailable starters; these are not recorded injuries.","Chọn 1–3 cầu thủ XI giả định vắng mặt; không phải chấn thương ghi nhận.")))
                    .child(div().flex().gap_2().children([(Strategy::PreserveSlots,self.t("Preserve slots","Giữ vị trí")),(Strategy::Reorganize,self.t("Reorganize","Sắp xếp lại"))].into_iter().enumerate().map(|(i,(strategy,label))|choice(Button::new(("matchday-strategy",i)).label(label).disabled(self.busy||v.strategy==strategy)
                        .on_click(cx.listener(move|this,_,_,cx|{if let Some(v)=this.matchday.as_mut(){v.strategy=strategy;v.result=None;}cx.notify();})),v.strategy==strategy))));
                if let Some(r) = leadership {
                    panel = panel.child(div().flex().flex_wrap().gap_1().children(
                        r.rows.iter().enumerate().map(|(i, row)| {
                            let id = row.id.clone();
                            let selected = v.absent.contains(&id);
                            choice(
                                Button::new(("matchday-absent", i))
                                    .small()
                                    .label(format!("{} · {}", row.slot, row.name))
                                    .disabled(
                                        self.busy || (!selected && v.absent.len() >= MAX_ABSENCES),
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(v) = this.matchday.as_mut() {
                                            if let Some(i) =
                                                v.absent.iter().position(|item| *item == id)
                                            {
                                                v.absent.remove(i);
                                            } else if v.absent.len() < MAX_ABSENCES {
                                                v.absent.push(id.clone());
                                            }
                                            v.result = None;
                                        }
                                        cx.notify();
                                    })),
                                selected,
                            )
                        }),
                    ));
                } else {
                    panel = panel.child(self.matchday_incomplete(cx));
                }
                leadership.is_some() && !v.absent.is_empty()
            }
            Tab::Reserves => {
                panel = panel.child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                    "Compare observed non-starters for the current Plan A/B, excluding your unavailable choices. This is not a registered match bench.",
                    "So sánh cầu thủ ngoài XI của phương án A/B hiện tại, bỏ những người đã loại khỏi phương án. Đây không phải danh sách dự bị đăng ký thi đấu."
                )));
                leadership.is_some()
            }
            Tab::Leadership => {
                if let Some(r) = leadership {
                    panel=panel.child(property(self.t("Missing leadership or teamwork","Thiếu lãnh đạo hoặc đồng đội").into(),r.missing.to_string(),cx))
                        .child(div().text_sm().child(self.t("Captain / vice captain are local manager choices. No dressing-room reaction is inferred.","Đội trưởng / đội phó là lựa chọn cục bộ. Không suy diễn phản ứng phòng thay đồ.")));
                    for row in &r.candidates {
                        let captain = row.id.clone();
                        let vice = row.id.clone();
                        panel = panel.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .py_1()
                                .child(div().flex_1().min_w_0().child(format!(
                                    "{} · {} · {} {} · {} {}",
                                    row.name,
                                    row.slot,
                                    self.t("Leadership", "Lãnh đạo"),
                                    value(row.leadership),
                                    self.t("Teamwork", "Đồng đội"),
                                    value(row.teamwork)
                                )))
                                .child(choice(
                                    Button::new(SharedString::from(format!("captain-{}", row.id)))
                                        .small()
                                        .label(self.t("Captain", "Đội trưởng"))
                                        .disabled(self.busy || v.vice.as_ref() == Some(&row.id))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(v) = this.matchday.as_mut() {
                                                v.captain = (v.captain.as_ref() != Some(&captain))
                                                    .then(|| captain.clone());
                                            }
                                            cx.notify();
                                        })),
                                    v.captain.as_ref() == Some(&row.id),
                                ))
                                .child(choice(
                                    Button::new(SharedString::from(format!("vice-{}", row.id)))
                                        .small()
                                        .label(self.t("Vice", "Đội phó"))
                                        .disabled(self.busy || v.captain.as_ref() == Some(&row.id))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(v) = this.matchday.as_mut() {
                                                v.vice = (v.vice.as_ref() != Some(&vice))
                                                    .then(|| vice.clone());
                                            }
                                            cx.notify();
                                        })),
                                    v.vice.as_ref() == Some(&row.id),
                                )),
                        );
                    }
                    for row in r
                        .rows
                        .iter()
                        .filter(|row| row.leadership.is_none() || row.teamwork.is_none())
                    {
                        panel = panel.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{} · {} · {} / {}",
                                    row.name,
                                    row.slot,
                                    value(row.leadership),
                                    value(row.teamwork)
                                )),
                        );
                    }
                } else {
                    panel = panel.child(self.matchday_incomplete(cx));
                }
                false
            }
            Tab::Training => {
                panel = panel
                    .child(div().text_sm().child(self.t(
                        "Observed role-gap benchmark (1–20), not workload or medical advice.",
                        "Mốc thiếu hụt vai trò (1–20), không phải tải tập hay tư vấn y tế.",
                    )))
                    .child(div().flex().flex_wrap().gap_1().children((1..=20).map(|n| {
                        choice(
                            Button::new(("training-benchmark", n as usize))
                                .small()
                                .label(n.to_string())
                                .disabled(self.busy || v.benchmark == n)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(v) = this.matchday.as_mut() {
                                        v.benchmark = n;
                                        v.result = None;
                                        v.player = None;
                                    }
                                    cx.notify();
                                })),
                            v.benchmark == n,
                        )
                    })));
                leadership.is_some()
            }
            Tab::Review => {
                panel=panel.child(div().text_sm().child(self.t("Load intended XI. Enter manual observations separately; missing metrics remain unknown.","Tải XI dự kiến. Nhập quan sát thủ công riêng; thiếu số liệu vẫn là chưa biết.")));
                leadership.is_some()
            }
            Tab::Briefing => {
                panel = panel.child(
                    div().text_sm().child(
                        if self
                            .squad_controls
                            .tactical_scenario(v.plan_index)
                            .is_some()
                        {
                            self.t(
                                "Uses your current tactical placements and instructions.",
                                "Dùng vị trí và chỉ dẫn chiến thuật hiện tại.",
                            )
                        } else {
                            self.t(
                                "No Tactical Lab geometry yet: uses canonical default formation.",
                                "Chưa có hình học Tactical Lab: dùng sơ đồ mặc định chuẩn.",
                            )
                        },
                    ),
                );
                true
            }
            Tab::Opposition => {
                panel=panel.child(div().text_sm().child(self.t("Choose your plan and a hypothetical opponent formation. Other clubs always use original Realism values, not observed match tactics.","Chọn phương án đội nhà và sơ đồ giả định của đối thủ. CLB khác luôn dùng giá trị Realism gốc, không phải chiến thuật quan sát trong trận.")))
                    .child(div().flex().gap_2().child(div().flex_1().child(Input::new(&v.search).disabled(self.busy))).child(Button::new("opponent-search").label(self.t("Find club","Tìm CLB"))
                        .disabled(self.busy||!(2..=128).contains(&v.search.read(cx).value().trim().chars().count())||v.search.read(cx).value().chars().count()>128)
                        .on_click(cx.listener(|this,_,_,cx|this.search_opponent(cx)))))
                    .child(div().text_sm().child(self.t("Hypothetical opponent formation","Sơ đồ giả định của đối thủ")))
                    .child(div().flex().gap_1().children([Formation::FourThreeThree,Formation::FourTwoThreeOne].into_iter().enumerate().map(|(i,f)|choice(Button::new(("opponent-formation",i)).small().label(if i==0{"4-3-3"}else{"4-2-3-1"}).disabled(self.busy||v.formation==f)
                        .on_click(cx.listener(move|this,_,_,cx|{if let Some(v)=this.matchday.as_mut(){v.formation=f;v.result=None;}cx.notify();})),v.formation==f))));
                if let Some(row) = &v.opponent {
                    let name = if row.full_name.is_empty() {
                        format!("UID {}", row.uid)
                    } else {
                        row.full_name.clone()
                    };
                    panel = panel.child(property(
                        self.t("Selected opponent", "Đối thủ đã chọn").into(),
                        name,
                        cx,
                    ));
                }
                if let Some(r) = v.search_result.as_ref()
                    && let MatchdayData::OpponentSearch(rows) = r.data()
                {
                    let start = v.search_page;
                    let end = (start + 8).min(rows.len());
                    if rows.is_empty() {
                        panel = panel
                            .child(self.t("No eligible opponents.", "Không có đối thủ hợp lệ."));
                    }
                    for (i, row) in rows[start..end].iter().enumerate() {
                        let uid = row.uid;
                        let selected = v.opponent.as_ref().is_some_and(|p| p.uid == uid);
                        let opponent = row.clone();
                        panel = panel.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .py_1()
                                .child(div().flex_1().child(format!(
                                    "{} · UID {uid} · {}",
                                    row.full_name, row.player_count
                                )))
                                .child(choice(
                                    Button::new(("opponent-select", i))
                                        .small()
                                        .label(self.t("Select", "Chọn"))
                                        .disabled(self.busy || selected)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(v) = this.matchday.as_mut() {
                                                v.opponent = Some(opponent.clone());
                                                v.result = None;
                                            }
                                            cx.notify();
                                        })),
                                    selected,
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
                                    Button::new("opponent-prev")
                                        .small()
                                        .label(self.t("Previous", "Trước"))
                                        .disabled(self.busy || start == 0)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(v) = this.matchday.as_mut() {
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
                                    Button::new("opponent-next")
                                        .small()
                                        .label(self.t("Next", "Sau"))
                                        .disabled(self.busy || end == rows.len())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(v) = this.matchday.as_mut() {
                                                v.search_page += 8;
                                            }
                                            cx.notify();
                                        })),
                                ),
                        );
                    }
                }
                v.opponent.is_some()
            }
        };
        if v.tab != Tab::Leadership {
            panel = panel.child(
                Button::new("matchday-run")
                    .primary()
                    .label(if v.tab == Tab::Review {
                        self.t("Load intended XI", "Tải XI dự kiến")
                    } else {
                        self.t("Calculate", "Tính toán")
                    })
                    .disabled(self.busy || !ready)
                    .on_click(cx.listener(|this, _, _, cx| this.calculate_matchday(cx))),
            );
        }
        if let Some(r) = v.result.as_ref() {
            panel = panel.child(self.matchday_result(v, r, cx));
        }
        if v.tab != Tab::Opposition {
            panel = panel.child(self.matchday_library_panel(v, cx));
        }
        panel
    }
    /// Reused in imported and decoded workbenches; only bounded top-three rows.
    pub(super) fn reserve_depth_panel(
        &self,
        report: Option<&ReserveDepth>,
        try_reserve: fn(&mut Self, String, String, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> Div {
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Reserve depth · role-fit evidence",
                "Chiều sâu dự bị · bằng chứng độ phù hợp vai trò",
            )));
        let Some(r) = report else {
            return panel.child(self.matchday_incomplete(cx));
        };
        panel = panel
            .child(property(self.t("Distinct scored / eligible reserves", "Dự bị khác nhau có điểm / đúng vị trí").into(), format!("{} / {}", r.distinct_scored, r.distinct_eligible), cx))
            .child(property(self.t("Slots with a scored alternative", "Vị trí có phương án có điểm").into(), format!("{} / 11", r.covered_slots), cx))
            .child(property(self.t("Simultaneous unique coverage", "Vị trí có thể thay đồng thời, không trùng người").into(), format!("{} / 11", r.simultaneous_slots), cx))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Top 3 per slot · role-fit score (0–100) and observed attribute coverage (%). The same versatile reserve may appear in several lists. Unique coverage uses distinct identities across all scored options, not just the displayed names. No fitness or registration is verified.",
                "Tối đa 3 người mỗi vị trí · điểm vai trò (0–100) và độ phủ thuộc tính quan sát (%). Một cầu thủ đa năng có thể xuất hiện nhiều nơi. Độ phủ đồng thời dựa trên danh tính khác nhau của mọi phương án có điểm, không chỉ tên hiển thị. Chưa xác minh thể lực hoặc đăng ký thi đấu."
            )));
        for (index, row) in r.rows.iter().enumerate() {
            let mut card = div()
                .flex()
                .flex_col()
                .gap_1()
                .border_b_1()
                .border_color(cx.theme().border)
                .pb_2()
                .child(property(
                    format!("{} · {}", row.starter.slot.label(), row.starter.name),
                    format!(
                        "{}: {} / {}",
                        self.t("Scored / eligible", "Có điểm / đúng vị trí"),
                        row.scored,
                        row.eligible
                    ),
                    cx,
                ));
            if row.candidates.is_empty() {
                card = card.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(self.t("No scored reserve", "Chưa có dự bị đủ dữ liệu")),
                );
            } else {
                for (option, candidate) in row.candidates.iter().enumerate() {
                    let slot_id = row.starter.slot.id.clone();
                    let reserve_id = candidate.player_id.clone();
                    card = card.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().min_w_0().text_sm().child(format!(
                                "{} · {} · {:.0}%",
                                candidate.name,
                                candidate.score,
                                candidate.coverage * 100.
                            )))
                            .child(
                                Button::new(("reserve-trial-option", index * 3 + option))
                                    .small()
                                    .outline()
                                    .label(self.t("Try replacement", "Thử thay người"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        try_reserve(this, slot_id.clone(), reserve_id.clone(), cx)
                                    })),
                            ),
                    );
                }
            }
            panel = panel.child(card);
        }
        panel
    }

    pub(super) fn reserve_trial_panel(
        &self,
        report: Option<&Contingency>,
        go_back: fn(&mut Self, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap_2().p_3()
            .border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Direct substitute trial", "Thử thay người trực tiếp")))
            .child(Button::new("reserve-trial-back").small().outline()
                .label(self.t("Back to reserve options", "Về danh sách dự bị"))
                .disabled(self.busy)
                .on_click(cx.listener(move |this,_,_,cx| go_back(this,cx))))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Temporary preview only. The other ten starters are retained; Plan A/B and the original save/export are unchanged. Role-fit difference is not a match outcome forecast.",
                "Chỉ xem trước tạm thời. Giữ nguyên 10 người còn lại; không sửa phương án A/B hay save/file xuất. Chênh lệch điểm vai trò không phải dự báo kết quả trận đấu."
            )));
        let Some(r) = report else {
            return panel.child(self.matchday_incomplete(cx));
        };
        if let Some(out) = r.absent.first() {
            panel = panel.child(property(
                self.t("Outgoing starter", "Cầu thủ rời XI").into(),
                format!("{} · {} · {}", out.slot.label(), out.name, out.role_score),
                cx,
            ));
        }
        if let Some(incoming) = r.incoming.first() {
            panel = panel.child(property(
                self.t("Incoming reserve", "Cầu thủ dự bị vào XI").into(),
                format!(
                    "{} · {} · {}",
                    incoming.slot.label(),
                    incoming.name,
                    incoming.role_score
                ),
                cx,
            ));
        }
        panel = panel
            .child(property(
                self.t("Changed slots", "Vị trí thay đổi").into(),
                value(r.comparison.changed_slots),
                cx,
            ))
            .child(property(
                self.t("Mean role-fit difference", "Chênh lệch điểm vai trò TB")
                    .into(),
                delta(r.comparison.role_fit_delta),
                cx,
            ));
        if !r.released_pins.is_empty() {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Outgoing starter pin is released only in this temporary trial.",
                        "Khóa cầu thủ rời XI chỉ được bỏ trong bản thử tạm thời.",
                    )),
            );
        }
        panel.child(self.matchday_lineup(&r.solution, cx))
    }

    fn matchday_incomplete(&self, cx: &App) -> impl IntoElement {
        div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(self.t(
                "A complete eligible XI is required; unknown values are not imputed.",
                "Cần XI hợp lệ đầy đủ; không điền giá trị chưa biết.",
            ))
    }
    fn matchday_lineup(&self, solution: &Solution, cx: &App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{}/11 · {}",
                    solution.lineup.len(),
                    solution
                        .average_role_score
                        .map_or_else(|| "—".into(), |n| format!("{n:.1}"))
                )))
            .children(solution.lineup.iter().map(|a| {
                property(
                    a.slot.label().into(),
                    format!("{} · {} · {:.0}%", a.name, a.role_score, a.coverage * 100.),
                    cx,
                )
            }))
    }
    fn matchday_result(
        &self,
        v: &MatchdayView,
        r: &SessionMatchday,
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
        match r.data() {
            MatchdayData::Reserves(report) => {
                panel = panel.child(
                    if let Some(MatchdayData::ReserveTrial(trial)) =
                        v.reserve_trial.as_ref().map(|r| r.data())
                    {
                        self.reserve_trial_panel(trial.as_deref(), Self::close_decoded_trial, cx)
                    } else {
                        self.reserve_depth_panel(report.as_ref(), Self::try_decoded_reserve, cx)
                    },
                );
            }
            MatchdayData::Contingency(Some(report)) => {
                info!(
                    "Unavailable starters",
                    "Cầu thủ vắng mặt",
                    report
                        .absent
                        .iter()
                        .map(|a| a.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" · ")
                );
                info!(
                    "Incoming players",
                    "Cầu thủ bổ sung",
                    report
                        .incoming
                        .iter()
                        .map(|a| a.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" · ")
                );
                info!(
                    "Changed slots",
                    "Vị trí thay đổi",
                    value(report.comparison.changed_slots)
                );
                info!(
                    "Comparable role-fit delta",
                    "Chênh lệch điểm vai trò",
                    delta(report.comparison.role_fit_delta)
                );
                info!(
                    "Released pins",
                    "Vị trí bỏ ghim",
                    if report.released_pins.is_empty() {
                        "—".into()
                    } else {
                        report.released_pins.join(", ")
                    }
                );
                panel = panel.child(self.matchday_lineup(&report.solution, cx));
            }
            MatchdayData::Training(Some(report)) => {
                info!("Benchmark", "Mốc", report.benchmark.to_string());
                panel = panel.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Team priorities (ranked)", "Ưu tiên đội (xếp hạng)")),
                );
                let end = (v.training_page + 10).min(report.team.len());
                let start = v.training_page.min(end);
                for row in &report.team[start..end] {
                    panel = panel.child(property(
                        self.field_label(DraftEntity::Player, &format!("attributes.{}", row.key)),
                        format!(
                            "{} · {} {} · {} {} / {} {}",
                            row.priority,
                            row.affected,
                            self.t("affected", "cần cải thiện"),
                            row.observed,
                            self.t("observed", "quan sát"),
                            row.missing,
                            self.t("missing", "thiếu")
                        ),
                        cx,
                    ));
                }
                if report.team.len() > 10 {
                    panel = panel.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("training-team-prev")
                                    .small()
                                    .label(self.t("Previous", "Trước"))
                                    .disabled(self.busy || start == 0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(v) = this.matchday.as_mut() {
                                            v.training_page = v.training_page.saturating_sub(10);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(div().flex_1().text_sm().child(format!(
                                "{}–{end} / {}",
                                start + 1,
                                report.team.len()
                            )))
                            .child(
                                Button::new("training-team-next")
                                    .small()
                                    .label(self.t("Next", "Sau"))
                                    .disabled(self.busy || end == report.team.len())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(v) = this.matchday.as_mut() {
                                            v.training_page += 10;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    );
                }
                panel = panel
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(
                        self.t("Individual role priorities", "Ưu tiên cá nhân theo vai trò"),
                    ))
                    .child(div().flex().flex_wrap().gap_1().children(
                        report.rows.iter().enumerate().map(|(i, row)| {
                            let id = row.assignment.player_id.clone();
                            choice(
                                Button::new(("training-player", i))
                                    .small()
                                    .label(row.assignment.name.clone())
                                    .disabled(self.busy || v.player.as_ref() == Some(&id))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(v) = this.matchday.as_mut() {
                                            v.player = Some(id.clone());
                                        }
                                        cx.notify();
                                    })),
                                v.player.as_ref() == Some(&row.assignment.player_id),
                            )
                        }),
                    ));
                if let Some(row) = report
                    .rows
                    .iter()
                    .find(|row| v.player.as_ref() == Some(&row.assignment.player_id))
                {
                    info!(
                        "Missing role attributes",
                        "Thuộc tính vai trò thiếu",
                        row.missing.to_string()
                    );
                    for priority in &row.priorities {
                        let color =
                            super::attribute_tier(i64::from(priority.value), false).map(|i| {
                                rgb(if self.dark {
                                    super::DARK_TIERS[i]
                                } else {
                                    super::LIGHT_TIERS[i]
                                })
                                .into()
                            });
                        panel = panel.child(super::colored_property(
                            format!(
                                "{} · {} {}",
                                self.field_label(
                                    DraftEntity::Player,
                                    &format!("attributes.{}", priority.key)
                                ),
                                self.t("priority", "ưu tiên"),
                                priority.priority
                            ),
                            priority.value.to_string(),
                            color,
                            cx,
                        ));
                    }
                    let uid = row.native_id;
                    panel = panel.child(
                        Button::new("training-profile")
                            .outline()
                            .label(self.t("Open player profile", "Mở hồ sơ cầu thủ"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_matchday_player(uid, window, cx)
                            })),
                    );
                }
            }
            MatchdayData::Opponent(report) => {
                info!("Club", "CLB", report.club.full_name.clone());
                info!(
                    "Observed roster size",
                    "Số cầu thủ quan sát",
                    report.club.player_count.to_string()
                );
                panel = panel.child(self.opposition_lineup(&report.solution, cx));
            }
            MatchdayData::OpponentMatchups(report) => {
                panel = panel.child(self.opposition_comparison(v, report, cx));
            }
            MatchdayData::OpponentTrial(report) => {
                if v.opposition_page == 3 {
                    panel = panel.child(self.opposition_trial(report, cx));
                } else {
                    panel = panel.child(self.opposition_comparison(v, &report.baseline, cx));
                }
            }
            MatchdayData::Briefing(report) => {
                if let MatchdayRequest::Briefing {
                    plan,
                    active,
                    scenario,
                } = r.request()
                {
                    panel = panel.child(self.report_button(
                        "briefing-export",
                        managerhub_save_session::ReportRequest::Briefing {
                            plan: plan.clone(),
                            active: *active,
                            scenario: scenario.clone(),
                        },
                        false,
                        cx,
                    ));
                }
                info!("Club", "CLB", report.club_name.clone());
                panel = panel.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Tactical analyst", "Phân tích chiến thuật")),
                );
                info!(
                    "Cautions (complete XI only)",
                    "Cảnh báo (chỉ XI đủ)",
                    value(report.cautions)
                );
                panel = panel.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Recruitment analyst", "Phân tích tuyển dụng")),
                );
                info!(
                    "Slots with 0 / 1 scored candidates",
                    "Vị trí có 0 / 1 cầu thủ đủ điểm",
                    format!(
                        "{} / {}",
                        report.no_scored_candidate, report.one_scored_candidate
                    )
                );
                panel = panel.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Development analyst", "Phân tích phát triển")),
                );
                info!(
                    "Prospects / with eligible fit / unknown age",
                    "Cầu thủ trẻ / đủ vai trò / chưa rõ tuổi",
                    format!(
                        "{} / {} / {}",
                        report.prospects, report.prospects_with_fit, report.unknown_age
                    )
                );
                panel = panel.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Contract analyst", "Phân tích hợp đồng")),
                );
                info!(
                    "Expired / within one year",
                    "Hết hạn / trong một năm",
                    format!(
                        "{} / {}",
                        report.contracts.expired, report.contracts.expiring_within_year
                    )
                );
                info!(
                    "Known weekly wage subtotal (GBP)",
                    "Tổng lương tuần đã biết (GBP)",
                    report.contracts.known_wage.to_string()
                );
                info!(
                    "Missing wages / expiry",
                    "Thiếu lương / hết hạn",
                    format!(
                        "{} / {}",
                        report.contracts.missing_wage, report.contracts.missing_expiry
                    )
                );
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                        "Deterministic offline report; review evidence in the related workbenches.",
                        "Báo cáo offline xác định; kiểm tra bằng chứng tại khu vực liên quan.",
                    )),
                );
            }
            MatchdayData::Review(Some(review)) => {
                panel = panel.child(self.review_panel(v, review, cx));
            }
            MatchdayData::Contingency(None)
            | MatchdayData::Training(None)
            | MatchdayData::Review(None) => {
                panel = panel.child(self.matchday_incomplete(cx));
            }
            _ => {}
        }
        panel
    }
    fn open_matchday_player(&mut self, uid: i32, window: &mut Window, cx: &mut Context<Self>) {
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
}
