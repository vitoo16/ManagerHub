//! Manual observation form. The intended XI is never used as actual match data.
use super::*;
use gpui_kit::component::input::{Textarea, TextareaState};
use managerhub_save_session::ReviewContext;

pub(super) struct ReviewForm {
    opponent: Entity<InputState>,
    date: Entity<InputState>,
    goals_for: Entity<InputState>,
    goals_against: Entity<InputState>,
    shots_for: Entity<InputState>,
    shots_against: Entity<InputState>,
    possession: Entity<InputState>,
    intention: Entity<TextareaState>,
    observation: Entity<TextareaState>,
    adjustment: Entity<TextareaState>,
    pub(super) preview: Option<ManualMatchReview>,
    _subscriptions: Vec<Subscription>,
}
impl ReviewForm {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let [
            opponent,
            date,
            goals_for,
            goals_against,
            shots_for,
            shots_against,
            possession,
        ] = std::array::from_fn(|_| cx.new(|cx| InputState::new(window, cx)));
        let [intention, observation, adjustment] =
            std::array::from_fn(|_| cx.new(|cx| TextareaState::new(window, cx).rows(3)));
        let mut subscriptions = Vec::new();
        for state in [
            &opponent,
            &date,
            &goals_for,
            &goals_against,
            &shots_for,
            &shots_against,
            &possession,
        ] {
            subscriptions.push(cx.subscribe(state, |this, _, event, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(v) = this.matchday.as_mut()
                {
                    v.observations.preview = None;
                    cx.notify();
                }
            }));
        }
        for state in [&intention, &observation, &adjustment] {
            subscriptions.push(cx.subscribe(state, |this, _, event, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(v) = this.matchday.as_mut()
                {
                    v.observations.preview = None;
                    cx.notify();
                }
            }));
        }
        Self {
            opponent,
            date,
            goals_for,
            goals_against,
            shots_for,
            shots_against,
            possession,
            intention,
            observation,
            adjustment,
            preview: None,
            _subscriptions: subscriptions,
        }
    }
    pub(super) fn restore(
        &mut self,
        review: &ManualMatchReview,
        window: &mut Window,
        cx: &mut Context<AppView>,
    ) {
        for (state, text) in [
            (&self.opponent, review.opponent.clone()),
            (&self.date, review.match_date.clone()),
            (
                &self.goals_for,
                review.goals_for.map_or_else(String::new, |n| n.to_string()),
            ),
            (
                &self.goals_against,
                review
                    .goals_against
                    .map_or_else(String::new, |n| n.to_string()),
            ),
            (
                &self.shots_for,
                review.shots_for.map_or_else(String::new, |n| n.to_string()),
            ),
            (
                &self.shots_against,
                review
                    .shots_against
                    .map_or_else(String::new, |n| n.to_string()),
            ),
            (
                &self.possession,
                review
                    .possession
                    .map_or_else(String::new, |n| n.to_string()),
            ),
        ] {
            state.update(cx, |state, cx| state.set_value(text, window, cx));
        }
        for (state, text) in [
            (&self.intention, &review.intention),
            (&self.observation, &review.observation),
            (&self.adjustment, &review.next_adjustment),
        ] {
            state.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
        }
        self.preview = None;
    }
    fn normalized(&self, cx: &App) -> Option<ManualMatchReview> {
        ManualMatchReview {
            opponent: self.opponent.read(cx).value().to_string(),
            match_date: self.date.read(cx).value().trim().into(),
            goals_for: number(&self.goals_for, cx)?,
            goals_against: number(&self.goals_against, cx)?,
            shots_for: number(&self.shots_for, cx)?,
            shots_against: number(&self.shots_against, cx)?,
            possession: number(&self.possession, cx)?,
            intention: self.intention.read(cx).value().to_string(),
            observation: self.observation.read(cx).value().to_string(),
            next_adjustment: self.adjustment.read(cx).value().to_string(),
        }
        .normalize()
    }
}
fn number<T: std::str::FromStr>(state: &Entity<InputState>, cx: &App) -> Option<Option<T>> {
    let s = state.read(cx).value();
    let s = s.trim();
    if s.is_empty() {
        Some(None)
    } else {
        s.parse().ok().map(Some)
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
fn textarea(label: &str, state: &Entity<TextareaState>, disabled: bool) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().child(label.to_owned()))
        .child(Textarea::new(state).disabled(disabled))
}
impl AppView {
    pub(super) fn review_panel(
        &self,
        v: &MatchdayView,
        context: &ReviewContext,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let form = &v.observations;
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Intended XI · not actual selection",
                "XI dự kiến · không phải đội hình thi đấu thực tế",
            )))
            .child(property(
                self.t("Career / build", "Career / bản build").into(),
                format!(
                    "{} · {} · {}",
                    context.file_name, context.edition, context.build
                ),
                cx,
            ))
            .child(property(
                self.t("Save / club", "Save / CLB").into(),
                format!(
                    "{} · {}",
                    context.save_date.as_deref().unwrap_or("—"),
                    context.club_name
                ),
                cx,
            ))
            .child(property(
                self.t("Plan / verification", "Kế hoạch / xác minh").into(),
                format!("{:?} · {}", context.plan, self.t("Provisional", "Tạm thời")),
                cx,
            ))
            .children(
                context
                    .intended_lineup
                    .iter()
                    .map(|row| property(row.slot.clone(), row.name.clone(), cx)),
            )
            .child(div().mt_2().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Manual user observations (not verified match data)",
                "Quan sát thủ công (không phải dữ liệu trận đã xác minh)",
            )))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(input(
                        self.t("Opponent", "Đối thủ"),
                        &form.opponent,
                        self.busy,
                    ))
                    .child(input(
                        self.t("Match date (YYYY-MM-DD)", "Ngày trận (YYYY-MM-DD)"),
                        &form.date,
                        self.busy,
                    )),
            )
            .child(div().text_sm().child(self.t(
                "Blank = unknown; enter both goal counts or neither.",
                "Trống = chưa biết; nhập cả hai số bàn thắng hoặc để cả hai trống.",
            )))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(input(
                        self.t("Goals for (0–99)", "Bàn thắng (0–99)"),
                        &form.goals_for,
                        self.busy,
                    ))
                    .child(input(
                        self.t("Goals against (0–99)", "Bàn thua (0–99)"),
                        &form.goals_against,
                        self.busy,
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(input(
                        self.t("Shots for (0–999)", "Cú sút (0–999)"),
                        &form.shots_for,
                        self.busy,
                    ))
                    .child(input(
                        self.t("Shots against (0–999)", "Cú sút đối thủ (0–999)"),
                        &form.shots_against,
                        self.busy,
                    )),
            )
            .child(input(
                self.t("Possession % (0–100)", "Kiểm soát bóng % (0–100)"),
                &form.possession,
                self.busy,
            ))
            .child(textarea(
                self.t(
                    "Intended approach (≤2000 characters)",
                    "Cách tiếp cận dự kiến (≤2000 ký tự)",
                ),
                &form.intention,
                self.busy,
            ))
            .child(textarea(
                self.t(
                    "Observed notes (≤2000 characters)",
                    "Ghi chú quan sát (≤2000 ký tự)",
                ),
                &form.observation,
                self.busy,
            ))
            .child(textarea(
                self.t(
                    "Next adjustment (≤2000 characters)",
                    "Điều chỉnh tiếp theo (≤2000 ký tự)",
                ),
                &form.adjustment,
                self.busy,
            ))
            .child(
                Button::new("review-preview")
                    .primary()
                    .label(self.t("Preview observation report", "Xem trước báo cáo quan sát"))
                    .disabled(self.busy || form.normalized(cx).is_none())
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(v) = this.matchday.as_mut() {
                            v.observations.preview = v.observations.normalized(cx);
                        }
                        cx.notify();
                    })),
            );
        if let Some(r) = &form.preview {
            panel = panel.child(self.report_button(
                "review-export",
                managerhub_save_session::ReportRequest::Review {
                    plan: self.squad_controls.plans()[v.plan_index].clone(),
                    active: v.key(),
                    observation: r.clone(),
                },
                false,
                cx,
            ));
            panel = panel
                .child(div().mt_2().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Reviewed manual observations",
                    "Quan sát thủ công đã xem trước",
                )))
                .child(property(
                    self.t("Opponent / date", "Đối thủ / ngày").into(),
                    format!("{} · {}", r.opponent, r.match_date),
                    cx,
                ))
                .child(property(
                    self.t("Goals for / against", "Bàn thắng / thua").into(),
                    format!("{} : {}", value(r.goals_for), value(r.goals_against)),
                    cx,
                ))
                .child(property(
                    self.t("Shots for / against", "Cú sút / đối thủ").into(),
                    format!("{} : {}", value(r.shots_for), value(r.shots_against)),
                    cx,
                ))
                .child(property(
                    self.t("Possession (%)", "Kiểm soát bóng (%)").into(),
                    value(r.possession),
                    cx,
                ))
                .child(div().text_sm().child(format!(
                    "{}: {}",
                    self.t("Intended approach", "Cách tiếp cận dự kiến"),
                    r.intention
                )))
                .child(div().text_sm().child(format!(
                    "{}: {}",
                    self.t("Observed notes", "Ghi chú quan sát"),
                    r.observation
                )))
                .child(div().text_sm().child(format!(
                    "{}: {}",
                    self.t("Next adjustment", "Điều chỉnh tiếp theo"),
                    r.next_adjustment
                )));
        }
        panel
    }
}
