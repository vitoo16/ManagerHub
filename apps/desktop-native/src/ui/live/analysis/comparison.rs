//! The open player's tactical plan is the comparison target for both profiles.
use super::super::*;
use super::*;
use managerhub_domain::{
    rca::RcaPlayerInput,
    roles::{self, RoleTarget},
};

fn observed(value: Option<&f64>) -> Option<u8> {
    value
        .copied()
        .filter(|v| v.fract() == 0.0 && (1.0..=20.0).contains(v))
        .map(|v| v as u8)
}

fn familiarity(input: &RcaPlayerInput, position: &str) -> String {
    observed(input.positions.get(position)).map_or_else(|| "—".to_owned(), |n| format!("{n}/20"))
}

impl AppView {
    pub(super) fn compare_duty(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        other: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let uid = player.uid();
        let key = analysis_key(observation);
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(px(16.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar);
        let (Some(left), Some(right)) = (
            build_rca_input(roster, player),
            build_rca_input(roster, other),
        ) else {
            return panel.child(self.t(
                "Both players need observed attributes for a role comparison.",
                "Cần có dữ liệu chỉ số của cả hai cầu thủ để so sánh vai trò.",
            ));
        };
        let view = self.live.analysis.dev_view_for_player(&left, uid);
        let Some(target) = view.target() else {
            return panel.child(self.t(
                "Choose a role in Tactics.",
                "Hãy chọn vai trò ở mục Chiến thuật.",
            ));
        };
        let Some(pair) = roles::comparison::compare(
            "FM2013",
            &target,
            |k| observed(left.attributes.get(k)),
            |k| observed(right.attributes.get(k)),
        ) else {
            return panel.child(self.t("Role unavailable.", "Chưa có dữ liệu vai trò."));
        };
        let title = self.t(pair.title, guide::role(target.role_id()).0);
        let mut controls = div().flex().flex_wrap().items_center().gap_1().child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{} · {title}", target.position())),
        );
        if let Some(role) = roles::role_choices().find(|role| role.id == target.role_id()) {
            for (i, duty) in role.duties.iter().enumerate() {
                if RoleTarget::new(target.position(), role.id, duty).is_none() {
                    continue;
                }
                let selected = duty == target.duty();
                let value = duty.clone();
                let button = Button::new(("compare-duty", i))
                    .small()
                    .label(guide::duty(duty, self.vi()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch_live_dev_action(
                            key,
                            uid,
                            DevAction::SelectDuty(value.clone()),
                            cx,
                        );
                    }));
                controls = controls.child(if selected {
                    button.primary()
                } else {
                    button.ghost()
                });
            }
        }
        controls = controls.child(
            Button::new("compare-change-role")
                .small()
                .outline()
                .label(self.t("Change role in Tactics", "Đổi vai trò ở Chiến thuật"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(Admission::Observed(obs)) = &this.live_admission
                        && analysis_key(obs) == key
                        && !obs.ticket().expired()
                        && this.live.selected == Some(uid)
                    {
                        this.live.tab = LiveTab::Tactics;
                        cx.notify();
                    }
                })),
        );
        let (en, vi) = guide::supplement(target.role_id(), target.duty());
        panel = panel
            .child(controls)
            .child(div().text_sm().child(self.t(en, vi)))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{} {:.1}%",
                        self.t("Shared attribute coverage", "Độ phủ chỉ số chung"),
                        pair.coverage * 100.0
                    )),
            );
        if !pair.excluded.is_empty() {
            let names = pair
                .excluded
                .iter()
                .map(|k| self.live_attribute_label(k, k))
                .collect::<Vec<_>>()
                .join(", ");
            panel = panel.child(div().text_xs().child(format!(
                "{} · {names}",
                self.t("Excluded for missing data", "Bỏ qua do thiếu dữ liệu")
            )));
        }
        let Some((a, b)) = pair.scores else {
            return panel.child(self.t(
                "Under 65% shared weight. There is too little evidence to rank these players.",
                "Các chỉ số chung chiếm dưới 65% trọng số. Chưa đủ dữ liệu để so sánh điểm.",
            ));
        };
        let message = match a.cmp(&b) {
            std::cmp::Ordering::Equal => self
                .t(
                    "Equal fit scores. Check the individual strengths below.",
                    "Điểm phù hợp bằng nhau. Hãy xem thế mạnh riêng của từng cầu thủ.",
                )
                .to_owned(),
            _ => {
                let name = if a > b { player.name() } else { other.name() };
                let gap = a.abs_diff(b);
                if self.vi() {
                    format!("{name} hơn {gap} điểm phù hợp với nhiệm vụ này.")
                } else {
                    format!("{name} leads by {gap} on duty fit.")
                }
            }
        };
        panel = panel.child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(message),
        );
        let mut cards = div().flex().flex_wrap().gap_2();
        for (name, score, input, first) in [
            (player.name(), a, &left, true),
            (other.name(), b, &right, false),
        ] {
            let mut card = div()
                .flex_1()
                .min_w(px(200.))
                .flex()
                .flex_col()
                .gap_1()
                .rounded_md()
                .p_2()
                .bg(cx.theme().muted)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name.to_owned()),
                )
                .child(
                    div()
                        .text_lg()
                        .text_color(cx.theme().primary)
                        .child(format!("{score}/100")),
                )
                .child(div().text_xs().child(format!(
                    "{} · {} {}",
                    target.position(),
                    self.t("Familiarity", "Độ quen thuộc"),
                    familiarity(input, target.position())
                )));
            let mut shown = false;
            for row in pair
                .differences
                .iter()
                .filter(|r| (r.delta() > 0) == first)
                .take(3)
            {
                let (own, peer) = if first {
                    (row.left, row.right)
                } else {
                    (row.right, row.left)
                };
                card = card.child(property(
                    self.live_attribute_label(row.attribute, row.attribute),
                    format!("{own} / {peer} (+{})", own - peer),
                    cx,
                ));
                shown = true;
            }
            if !shown {
                card = card.child(div().text_xs().child(self.t(
                    "No higher rating on the shared attributes.",
                    "Không có chỉ số chung nào cao hơn cầu thủ còn lại.",
                )));
            }
            cards = cards.child(card);
        }
        panel.child(cards).child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
            "Each card shows the player’s rating first, then the other player’s. Advantages are ordered by the gap × duty weight. Familiarity is shown separately.",
            "Mỗi thẻ ghi điểm của cầu thủ đó trước, rồi đến người còn lại. Ưu thế xếp theo chênh lệch × trọng số nhiệm vụ. Độ quen vị trí được hiển thị riêng.",
        )))
    }
}

// Compare shares of each duty's total weight. Raw weights from two distinct
// demand lists are not directly comparable.
fn emphasis(primary: &roles::ScoredRole<'_>, other: &roles::ScoredRole<'_>) -> Vec<(String, u8)> {
    let sum = |role: &roles::ScoredRole<'_>| {
        role.evidence()
            .iter()
            .map(|e| i32::from(e.weight()))
            .sum::<i32>()
    };
    let a = sum(primary);
    let b = sum(other);
    let mut keys = Vec::new();
    for row in primary.evidence() {
        let peer = other
            .evidence()
            .iter()
            .find(|p| p.attribute() == row.attribute())
            .map_or(0, |p| i32::from(p.weight()));
        let extra = i32::from(row.weight()) * b - peer * a;
        if extra > 0 {
            keys.push((
                std::cmp::Reverse(extra),
                row.attribute().to_owned(),
                row.value(),
            ));
        }
    }
    keys.sort();
    keys.into_iter()
        .take(3)
        .map(|(_, key, rating)| (key, rating))
        .collect()
}

impl AppView {
    pub(super) fn role_alternative(
        &self,
        input: &RcaPlayerInput,
        current: &ConcreteRoleEval,
        choices: &[ConcreteRoleEval],
        cx: &App,
    ) -> Option<Div> {
        if current.coverage < 1.0 {
            return None;
        }
        let peer = choices.iter().find(|row| {
            row.position == current.position
                && row.role_id != current.role_id
                && row.coverage == 1.0
                && row.fit_score.is_some()
        })?;
        let score = |row: &ConcreteRoleEval| {
            let target = RoleTarget::new(row.position, row.role_id, &row.duty)?;
            roles::score_duty("FM2013", &target, |k| observed(input.attributes.get(k)))
        };
        let a = score(current)?;
        let b = score(peer)?;
        let mut card = div().flex().flex_col().gap_1().p_2().rounded_md().bg(cx.theme().muted)
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "How the role changes at this position",
                "Khác biệt giữa hai vai trò ở cùng vị trí",
            )))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Compared with the highest-scoring other role with complete data. Each row highlights attributes that carry more weight in that role.",
                "Đối chiếu với vai trò khác có điểm cao nhất trong số vai trò đủ dữ liệu. Mỗi dòng nêu các chỉ số được coi trọng hơn ở vai trò đó.",
            )));
        for (role, skills) in [(current, emphasis(&a, &b)), (peer, emphasis(&b, &a))] {
            let label = self.t(role.role_title, guide::role(role.role_id).0);
            let duty = guide::duty(&role.duty, self.vi());
            let values = skills
                .iter()
                .map(|(k, v)| format!("{} {v}", self.live_attribute_label(k, k)))
                .collect::<Vec<_>>()
                .join(" · ");
            card = card.child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{label} · {duty} · {}/100", role.fit_score?)),
            );
            if !values.is_empty() {
                card = card.child(div().text_sm().child(values));
            }
        }
        Some(card)
    }
}
