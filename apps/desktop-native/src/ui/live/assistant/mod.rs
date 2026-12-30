//! Flagship Assistant Manager Hub (`LiveObject::Assistant`):
//! Auto-bound to the user's managed FM2013 club with four actionable workspaces:
//! 1. Action Briefing (`render_briefing.rs`) — priority upgrades, injuries/fitness, contracts & U21
//! 2. Best XI & Depth (`render_depth.rs`) — 11-slot starter + internal cover audit & set pieces
//! 3. Transfer Targets (`render_targets.rs`) — incumbent-compared role upgrades within club budget
//! 4. Staff & Coaching (`render_staff.rs`) — 9-department coaching/scouting/medical star audit

mod analysis;
mod club_doctor;
mod opposition_scout;
mod render_briefing;
mod render_depth;
mod render_staff;
mod render_staff_cards;
mod render_targets;
mod staff_advisor;
mod staff_boost;

use super::*;
use analysis::{ClubAssistantReport, build_assistant_report};
use gpui_kit::component::input::InputEvent;
use managerhub_domain::squad::Formation;
use managerhub_fm_live::PlayerFields;
use staff_advisor::{StaffAdvisorScope, StaffDeptId, StaffHireFilter};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::ui::live) enum AssistantTab {
    #[default]
    Briefing,
    BestXi,
    Targets,
    Staff,
    Opposition,
}

pub(in crate::ui::live) struct AssistantState {
    pub(in crate::ui::live) tab: AssistantTab,
    pub(super) formation: Formation,
    pub(super) selected_slot: usize,
    pub(super) within_budget: bool,
    pub(super) u23_only: bool,
    pub(super) expiring_only: bool,
    pub(super) outside_club: bool,
    pub(super) staff_scope: StaffAdvisorScope,
    pub(super) staff_dept: Option<StaffDeptId>,
    pub(super) staff_hire_filter: StaffHireFilter,
    pub(super) staff_youth_wwy_only: bool,
    doctor_filter: club_doctor::DoctorCategory,
    opp_club_uid: Option<u32>,
    opp_recent_clubs: Vec<u32>,
    opp_search: Entity<InputState>,
    _opp_search_sub: Subscription,
    opp_loading: bool,
    opp_report: Option<opposition_scout::OpponentScoutReport>,
    report_key: Option<(u64, u32, Formation)>,
    loading: bool,
    cancel: Option<Arc<AtomicBool>>,
    report: Option<ClubAssistantReport>,
}

impl AssistantState {
    pub(in crate::ui::live) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let opp_search =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search opponent club…"));
        let opp_sub = cx.subscribe(&opp_search, |_, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            tab: AssistantTab::Briefing,
            formation: Formation::FourThreeThree,
            selected_slot: 0,
            within_budget: true,
            u23_only: false,
            expiring_only: false,
            outside_club: true,
            staff_scope: StaffAdvisorScope::FirstTeam,
            staff_dept: None,
            staff_hire_filter: StaffHireFilter::All,
            staff_youth_wwy_only: false,
            doctor_filter: club_doctor::DoctorCategory::All,
            opp_club_uid: None,
            opp_recent_clubs: Vec::new(),
            opp_search,
            _opp_search_sub: opp_sub,
            opp_loading: false,
            opp_report: None,
            report_key: None,
            loading: false,
            cancel: None,
            report: None,
        }
    }

    pub(in crate::ui::live) fn invalidate(&mut self) {
        if let Some(c) = self.cancel.take() {
            c.store(true, Ordering::Release);
        }
        self.loading = false;
        self.report_key = None;
        self.report = None;
        self.opp_loading = false;
        self.opp_report = None;
    }

    pub(in crate::ui::live) fn reset(&mut self) {
        self.invalidate();
        self.tab = AssistantTab::Briefing;
        self.selected_slot = 0;
        self.u23_only = false;
        self.expiring_only = false;
        self.outside_club = true;
        self.staff_scope = StaffAdvisorScope::FirstTeam;
        self.staff_dept = None;
        self.staff_hire_filter = StaffHireFilter::All;
        self.staff_youth_wwy_only = false;
        self.doctor_filter = club_doctor::DoctorCategory::All;
        self.opp_club_uid = None;
        self.opp_recent_clubs.clear();
    }
}

pub(super) fn fmt_money_compact(gbp: Option<i32>) -> String {
    let Some(v) = gbp else {
        return "—".to_owned();
    };
    let sign = if v < 0 { "-" } else { "" };
    let abs = v.unsigned_abs();
    if abs >= 1_000_000 {
        format!("{sign}£{:.1}M", f64::from(abs) / 1_000_000.0)
    } else if abs >= 1_000 {
        format!("{sign}£{}K", abs / 1_000)
    } else {
        format!("{sign}£{abs}")
    }
}

impl AppView {
    /// Resolve the active managed club UID for Assistant analysis.
    pub(super) fn assistant_target_club<'a>(
        &self,
        roster: &'a managerhub_fm_live::RosterObservation,
    ) -> Option<&'a ObservedClub> {
        if let Some(uid) = self.live.personal_club_override
            && let Some(c) = roster.clubs().club(uid)
        {
            return Some(c);
        }
        let humans = roster.human_managers();
        if let Some(h) = humans.get(
            self.live
                .personal_manager_index
                .min(humans.len().saturating_sub(1)),
        ) && let Some(link) = h.club()
            && let Some(c) = roster.clubs().club(link.club().uid())
        {
            return Some(c);
        }
        if let Some(uid) = self.live.club_selected
            && let Some(c) = roster.clubs().club(uid)
        {
            return Some(c);
        }
        roster
            .clubs()
            .rows()
            .iter()
            .find(|c| !c.player_uids().is_empty())
    }

    /// Ensure the live Assistant Manager report is computed in the background for the managed club.
    pub(in crate::ui) fn ensure_assistant_report(&mut self, cx: &mut Context<Self>) {
        if self.live.object != LiveObject::Assistant || self.live.assistant.loading {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }
        let Some(club) = self.assistant_target_club(obs.roster()) else {
            return;
        };
        let club_uid = club.club().uid();
        let formation = self.live.assistant.formation;
        let key = (obs.ticket().generation(), club_uid, formation);
        if self.live.assistant.report_key == Some(key) && self.live.assistant.report.is_some() {
            return;
        }

        let uids: Vec<u32> = club.player_uids().to_vec();
        self.live.assistant.invalidate();
        let cancel = Arc::new(AtomicBool::new(false));
        self.live.assistant.cancel = Some(cancel.clone());
        self.live.assistant.loading = true;

        let obs_clone = (**obs).clone();
        let game_date = obs_clone.candidate_game_date();
        cx.spawn(async move |this, cx| {
            let cancel_bg = cancel.clone();
            let computed = cx
                .background_spawn(async move {
                    let mut rows = Vec::with_capacity(uids.len());
                    for chunk in uids.chunks(256) {
                        if cancel_bg.load(Ordering::Acquire) {
                            return None;
                        }
                        if let Some(plan) = obs_clone.prepare_players(chunk, PlayerFields::ALL)
                            && let Ok(proj) = plan.read(&cancel_bg)
                        {
                            rows.extend(proj.rows().iter().cloned());
                        }
                    }
                    let club_ref = obs_clone.roster().clubs().club(club_uid)?;
                    let is_fm13 = obs_clone.edition() == managerhub_fm_live::GameEdition::Fm2013;
                    Some(build_assistant_report(
                        obs_clone.roster(),
                        club_ref,
                        &rows,
                        formation,
                        game_date,
                        is_fm13,
                    ))
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                this.live.assistant.loading = false;
                this.live.assistant.cancel = None;
                if let Some(report) = computed {
                    this.live.assistant.report_key = Some(key);
                    this.live.assistant.report = Some(report);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn live_assistant_hub(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let editor = roster.mode() == ObservationMode::EditorPreview;
        let club = self.assistant_target_club(roster);

        if !editor {
            return div()
                .id("live-assistant-hub")
                .flex_1()
                .min_h_0()
                .p_4()
                .child(self.t(
                    "Switch to Editor mode to use Assistant Manager analysis.",
                    "Chuyển sang chế độ Editor để dùng phân tích Trợ lý HLV.",
                ));
        }
        let Some(club) = club else {
            return div()
                .id("live-assistant-hub")
                .flex_1()
                .min_h_0()
                .p_4()
                .child(self.t(
                    "No managed club found in the active save.",
                    "Chưa nhận diện được CLB đang dẫn dắt trong bản save hiện tại.",
                ));
        };

        let club_name = club.club().name().to_owned();
        let formation = self.live.assistant.formation;
        let active_tab = self.live.assistant.tab;
        let report = self
            .live
            .assistant
            .report
            .as_ref()
            .filter(|r| r.club_uid == club.club().uid() && r.formation == formation);
        let loading = self.live.assistant.loading;

        let tab_btn =
            |id: &'static str, tab: AssistantTab, label: String, cx: &mut Context<Self>| {
                let active = active_tab == tab;
                let btn = Button::new(id).small().label(label).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.live.assistant.tab = tab;
                        if tab == AssistantTab::Targets {
                            this.ensure_scout_index(cx);
                        }
                        cx.notify();
                    },
                ));
                if active { btn.primary() } else { btn.ghost() }
            };

        let formation_btn =
            |id: &'static str, f: Formation, label: &'static str, cx: &mut Context<Self>| {
                let active = formation == f;
                let btn = Button::new(id).xsmall().label(label).on_click(cx.listener(
                    move |this, _, _, cx| {
                        if this.live.assistant.formation != f {
                            this.live.assistant.formation = f;
                            this.live.assistant.selected_slot = 0;
                            this.live.assistant.report_key = None;
                            this.ensure_assistant_report(cx);
                            cx.notify();
                        }
                    },
                ));
                if active { btn.primary() } else { btn.outline() }
            };

        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .pb_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::BOLD).child(format!(
                        "{club_name} · {}",
                        self.t("Assistant Manager", "Trợ lý HLV")
                    )))
                    .child(
                        div()
                            .px_2()
                            .py(px(2.))
                            .rounded_sm()
                            .bg(cx.theme().muted)
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "{} {}",
                                club.player_uids().len(),
                                self.t("players", "cầu thủ")
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(formation_btn(
                        "asst-form-433",
                        Formation::FourThreeThree,
                        "4-3-3",
                        cx,
                    ))
                    .child(formation_btn(
                        "asst-form-4231",
                        Formation::FourTwoThreeOne,
                        "4-2-3-1",
                        cx,
                    ))
                    .child(
                        Button::new("asst-refresh")
                            .xsmall()
                            .outline()
                            .icon(IconName::RefreshCw)
                            .label(self.t("Re-analyze", "Phân tích lại"))
                            .disabled(loading)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.assistant.invalidate();
                                this.ensure_assistant_report(cx);
                                cx.notify();
                            })),
                    ),
            );

        let weak_badge = report
            .map(|r| r.doctor.alerts.len())
            .filter(|&n| n > 0)
            .map(|n| format!(" ({n})"))
            .unwrap_or_default();
        let staff_weak = report
            .map(|r| r.staff_weak_count)
            .filter(|&n| n > 0)
            .map(|n| format!(" ({n})"))
            .unwrap_or_default();

        let tabs = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(tab_btn(
                "asst-tab-briefing",
                AssistantTab::Briefing,
                format!(
                    "{}{weak_badge}",
                    self.t("Club Doctor & Briefing", "Bác sĩ CLB & Tổng quan")
                ),
                cx,
            ))
            .child(tab_btn(
                "asst-tab-depth",
                AssistantTab::BestXi,
                self.t("Best XI & Depth", "Đội hình & Chiều sâu").to_owned(),
                cx,
            ))
            .child(tab_btn(
                "asst-tab-targets",
                AssistantTab::Targets,
                self.t("Transfer Targets", "Gợi ý chuyển nhượng").to_owned(),
                cx,
            ))
            .child(tab_btn(
                "asst-tab-staff",
                AssistantTab::Staff,
                format!(
                    "{}{staff_weak}",
                    self.t("Staff & Coaching", "Ban huấn luyện")
                ),
                cx,
            ))
            .child(tab_btn(
                "asst-tab-opposition",
                AssistantTab::Opposition,
                self.t("Opposition Scout", "Soi đối thủ").to_owned(),
                cx,
            ));

        let body = if let Some(report) = report {
            match active_tab {
                AssistantTab::Briefing => self
                    .render_assistant_briefing(report, cx)
                    .into_any_element(),
                AssistantTab::BestXi => self.render_assistant_depth(report, cx).into_any_element(),
                AssistantTab::Targets => self
                    .render_assistant_targets(observation, report, cx)
                    .into_any_element(),
                AssistantTab::Staff => self
                    .render_assistant_staff(observation, report, cx)
                    .into_any_element(),
                AssistantTab::Opposition => self
                    .render_assistant_opposition(observation, report, cx)
                    .into_any_element(),
            }
        } else {
            div()
                .p_4()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(if loading {
                            self.t(
                                "Analyzing your squad Best XI, contracts, injuries, and coaching staff…",
                                "Đang phân tích đội hình mạnh nhất, hợp đồng, chấn thương và ban huấn luyện…",
                            )
                        } else {
                            self.t(
                                "Ready to analyze your squad and build your Assistant Manager report.",
                                "Sẵn sàng phân tích đội bóng và lập báo cáo Trợ lý HLV.",
                            )
                        }),
                )
                .when(!loading, |box_div| {
                    box_div.child(
                        Button::new("asst-start-analysis")
                            .small()
                            .primary()
                            .icon(IconName::Play)
                            .label(self.t("Analyze Club Now", "Phân tích CLB ngay"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.ensure_assistant_report(cx);
                                cx.notify();
                            })),
                    )
                })
                .into_any_element()
        };

        div()
            .id("live-assistant-hub")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .pr_1()
            .pb_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(header)
            .child(tabs)
            .child(body)
    }
}
