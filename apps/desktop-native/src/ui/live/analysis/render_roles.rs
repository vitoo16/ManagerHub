//! GPUI rendering for Live Player Roles/Tactics and Compare tabs.
use super::super::*;
use super::guide;
use super::scoring::{
    ConcreteRoleEval, build_rca_input, concrete_role_duties_for_edition,
    concrete_role_duties_for_position_edition, inspect_live_ability,
};
use super::state::{DevAction, LiveAnalysisKey, analysis_key};
use crate::live_review::model_key;
use managerhub_domain::roles::{self, RoleTarget};
use std::collections::BTreeMap;

impl AppView {
    pub(in crate::ui::live) fn dispatch_live_dev_action(
        &mut self,
        expected_key: LiveAnalysisKey,
        uid: u32,
        action: DevAction,
        cx: &mut Context<Self>,
    ) {
        if let Some(Admission::Observed(obs)) = &self.live_admission {
            let current_key = analysis_key(obs);
            if self.live.analysis.apply_dev_action(
                expected_key,
                current_key,
                obs.roster(),
                self.live.selected,
                uid,
                obs.build(),
                action,
            ) {
                cx.notify();
            }
        }
    }

    pub(in crate::ui::live) fn recruitment_duty_label(&self, duty: &str) -> &'static str {
        guide::duty(duty, self.vi())
    }

    pub(in crate::ui::live) fn recruitment_role_label(&self, target: &RoleTarget) -> String {
        let title = roles::role_choices()
            .find(|role| role.id == target.role_id())
            .map_or("—", |role| role.title);
        format!(
            "{} · {} · {}",
            target.position(),
            self.t(title, guide::role(target.role_id()).0),
            guide::duty(target.duty(), self.vi())
        )
    }

    fn describe_role(&self, active: &ConcreteRoleEval) -> String {
        let (_, en, vi) = guide::role(active.role_id);
        let (extra_en, extra_vi) = guide::supplement(active.role_id, &active.duty);
        format!(
            "{}\n{} · {}",
            self.t(en, vi),
            guide::duty(&active.duty, self.vi()),
            self.t(extra_en, extra_vi),
        )
    }

    pub(in crate::ui::live) fn live_player_roles_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        filter_position: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let expected_key = analysis_key(observation);
        let p_uid = player.uid();
        let mut panel = div().flex().flex_col().gap_3();
        if let Some(ratings) = roster.ratings(player.uid()) {
            let attr_map: BTreeMap<&str, u8> = ratings
                .map(|(def, val)| (model_key(def.key()), val))
                .collect();

            let section_heading = match filter_position {
                Some(pos) => format!(
                    "{} · {pos}",
                    self.t("Best Roles & Duties", "Vai trò & Nhiệm vụ phù hợp nhất")
                ),
                None => self
                    .t("Best Roles & Duties", "Vai trò & Nhiệm vụ phù hợp nhất")
                    .to_owned(),
            };
            panel = panel.child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .child(section_heading),
            );
            let score_badge = |score: Option<u8>| {
                let Some(s) = score else {
                    return div()
                        .flex_none()
                        .w(px(64.))
                        .text_right()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("—");
                };
                let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
                let scaled = i64::from((u16::from(s) / 5).clamp(1, 20));
                let tier_color: Hsla = attribute_tier(scaled, false)
                    .map(|tier| rgb(palette[tier]).into())
                    .unwrap_or(cx.theme().foreground);
                div().flex_none().w(px(64.)).flex().justify_end().child(
                    div()
                        .px_2()
                        .py(px(2.))
                        .rounded_sm()
                        .bg(tier_color.opacity(if self.dark { 0.16 } else { 0.12 }))
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tier_color)
                        .child(format!("{s}/100")),
                )
            };
            if let Some(input) = build_rca_input(roster, player) {
                let edition_code = observation.edition().short_name();
                let concrete: Vec<_> = match filter_position {
                    Some(pos) => {
                        concrete_role_duties_for_position_edition(edition_code, &input, pos)
                    }
                    None => concrete_role_duties_for_edition(edition_code, &input),
                };
                if concrete.is_empty() {
                    panel = panel.child(div().text_sm().child(self.t(
                        "No position with familiarity ≥ 10 in this snapshot.",
                        "Không có vị trí nào đạt độ quen thuộc ≥ 10 trong bản chụp này.",
                    )));
                } else {
                    let view = self.live.analysis.dev_view_for_player(&input, p_uid);
                    let sel_idx = concrete
                        .iter()
                        .position(|row| {
                            row.role_id == view.role_id
                                && row.duty == view.duty
                                && row.position == view.position
                        })
                        .unwrap_or(0);
                    let active_item = &concrete[sel_idx];
                    let active_score = active_item.fit_score.unwrap_or(0);
                    let active_fam = active_item.familiarity.unwrap_or(0);
                    let active_cov = (active_item.coverage * 100.0).round() as u32;
                    let score_ratio = (f32::from(active_score.min(100)) / 100.0).clamp(0.0, 1.0);
                    let fam_ratio = (f32::from(active_fam.min(20)) / 20.0).clamp(0.0, 1.0);
                    let matched_evidence: Vec<(String, u8, u8)> = RoleTarget::new_for_edition(
                        edition_code,
                        active_item.position,
                        active_item.role_id,
                        &active_item.duty,
                    )
                    .and_then(|target| {
                        roles::score_duty(edition_code, &target, |key| attr_map.get(key).copied())
                    })
                    .map(|r| {
                        let mut ev: Vec<_> = r
                            .evidence()
                            .iter()
                            .map(|e| {
                                (
                                    self.live_attribute_label(e.attribute(), e.attribute()),
                                    e.value(),
                                    e.weight(),
                                )
                            })
                            .collect();
                        ev.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.1.cmp(&a.1)));
                        ev.truncate(8);
                        ev
                    })
                    .unwrap_or_default();
                    let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
                    let explanation = self.describe_role(active_item);
                    let role_spotlight = div()
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(cx.theme().primary.opacity(0.55))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(2.))
                                                .rounded_sm()
                                                .bg(cx.theme().primary)
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(cx.theme().primary_foreground)
                                                .child(active_item.position),
                                        )
                                        .child(
                                            div().text_base().font_weight(FontWeight::BOLD).child(
                                                self.t(active_item.role_title, guide::role(active_item.role_id).0),
                                            ),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t(
                                        "The selected duty determines which attributes matter most.",
                                        "Nhiệm vụ đang chọn quyết định mức độ quan trọng của từng chỉ số.",
                                    )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_3()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(180.))
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .flex()
                                                .justify_between()
                                                .text_xs()
                                                .child(
                                                    div()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(self.t(
                                                            "Attribute Fit",
                                                            "Độ phù hợp thuộc tính",
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(cx.theme().primary)
                                                        .child(format!(
                                                            "{} ({active_cov}%)", active_item.fit_score.map_or_else(|| "—".to_owned(), |v| format!("{v}/100"))
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(8.))
                                                .rounded_full()
                                                .bg(cx.theme().muted)
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(relative(score_ratio))
                                                        .rounded_full()
                                                        .bg(cx.theme().primary),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(180.))
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .flex()
                                                .justify_between()
                                                .text_xs()
                                                .child(
                                                    div()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(self.t(
                                                            "Position Familiarity",
                                                            "Độ quen vị trí",
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::BOLD)
                                                        .child(active_item.familiarity.map_or_else(|| "—".to_owned(), |v| format!("{v}/20"))),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(8.))
                                                .rounded_full()
                                                .bg(cx.theme().muted)
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(relative(fam_ratio))
                                                        .rounded_full()
                                                        .bg(rgb(0x22c55e)),
                                                ),
                                        ),
                                ),
                        )
                        .child(div().text_sm().child(explanation))
                        .when(!matched_evidence.is_empty(), |card| {
                            card.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().muted_foreground)
                                            .child(self.t(
                                                "Key Role Attributes",
                                                "Thuộc tính then chốt của vai trò",
                                            )),
                                    )
                                    .child(div().flex().flex_wrap().gap_2().children(
                                        matched_evidence.into_iter().map(|(name, val, _w)| {
                                            let tier_col: Hsla =
                                                attribute_tier(i64::from(val), false)
                                                    .map(|t| rgb(palette[t]).into())
                                                    .unwrap_or(cx.theme().foreground);
                                            div()
                                                .px_2()
                                                .py(px(3.))
                                                .rounded_md()
                                                .bg(tier_col.opacity(if self.dark {
                                                    0.16
                                                } else {
                                                    0.12
                                                }))
                                                .border_1()
                                                .border_color(tier_col.opacity(0.4))
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().foreground)
                                                        .child(name),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(tier_col)
                                                        .child(val.to_string()),
                                                )
                                        }),
                                    )),
                            )
                        });
                    let mut seen = std::collections::BTreeSet::new();
                    let mut choices = div().flex().flex_wrap().gap_2();
                    let mut duties = div().flex().flex_wrap().items_center().gap_2();
                    for (idx, item) in concrete.iter().enumerate() {
                        let selected = item.role_id == active_item.role_id
                            && item.position == active_item.position;
                        if seen.insert((item.position, item.role_id)) {
                            let role = item.role_id;
                            let pos = item.position;
                            let duty = item.duty.clone();
                            let title = self.t(item.role_title, guide::role(role).0);
                            let label = item.fit_score.map_or_else(
                                || title.to_owned(),
                                |score| format!("{title} · {score}"),
                            );
                            let btn = Button::new(("role-group", idx))
                                .small()
                                .label(label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if selected {
                                        return;
                                    }
                                    if let Some(target) = RoleTarget::new(pos, role, &duty) {
                                        this.dispatch_live_dev_action(
                                            expected_key,
                                            p_uid,
                                            DevAction::SelectTarget(target),
                                            cx,
                                        );
                                    }
                                }));
                            choices = choices.child(if selected {
                                btn.primary()
                            } else {
                                btn.outline()
                            });
                        }
                        if selected {
                            let duty = item.duty.clone();
                            let btn = Button::new(("role-duty", idx))
                                .small()
                                .label(guide::duty(&duty, self.vi()))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.dispatch_live_dev_action(
                                        expected_key,
                                        p_uid,
                                        DevAction::SelectDuty(duty.clone()),
                                        cx,
                                    );
                                }));
                            duties = duties
                                .child(if idx == sel_idx {
                                    btn.primary()
                                } else {
                                    btn.ghost()
                                })
                                .child(score_badge(item.fit_score));
                        }
                    }
                    let action_row = div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .when_some(
                            recruitment::RoleBrief::new(p_uid, active_item),
                            |row, brief| {
                                row.child(
                                    Button::new("role-find-replacement")
                                        .xsmall()
                                        .primary()
                                        .icon(IconName::Search)
                                        .label(self.t("Find replacements", "Tìm người thay thế"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(Admission::Observed(obs)) =
                                                &this.live_admission
                                                && analysis_key(obs) == expected_key
                                                && !obs.ticket().expired()
                                                && this.live.selected == Some(p_uid)
                                                && this.live.tab == LiveTab::Tactics
                                                && this.live.object == LiveObject::Player
                                                && !this.busy
                                            {
                                                this.live.stats.cancel();
                                                this.live.recruitment.select_brief(brief);
                                                this.live.assistant.tab =
                                                    assistant::AssistantTab::Targets;
                                                this.live.object = LiveObject::Assistant;
                                                this.live.compact_detail = false;
                                                cx.notify();
                                            }
                                        })),
                                )
                            },
                        )
                        .child(
                            Button::new("role-open-comparison")
                                .xsmall()
                                .outline()
                                .label(self.t("Compare player", "So sánh cầu thủ"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(Admission::Observed(obs)) = &this.live_admission
                                        && analysis_key(obs) == expected_key
                                        && !obs.ticket().expired()
                                        && this.live.selected == Some(p_uid)
                                    {
                                        this.live.tab = LiveTab::Compare;
                                        cx.notify();
                                    }
                                })),
                        );
                    panel = panel
                        .child(choices)
                        .child(duties)
                        .child(role_spotlight)
                        .when_some(
                            self.role_alternative(&input, active_item, &concrete, cx),
                            |panel, card| panel.child(card),
                        )
                        .child(action_row);
                }
            }
        } else {
            panel = panel.child(self.t(
                "Role analysis requires exact attributes (withheld in public Realism mode).",
                "Phân tích vai trò cần chỉ số chính xác (được ẩn trong chế độ Realism công khai).",
            ));
        }
        panel
    }

    pub(in crate::ui::live) fn live_player_compare_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let key = analysis_key(observation);
        let mut panel = div().flex().flex_col().gap_3();
        if roster.mode() != ObservationMode::EditorPreview {
            return panel.child(self.t(
                "Attribute comparison is restricted to Editor Preview mode.",
                "So sánh thuộc tính chỉ khả dụng trong chế độ Xem trước Editor.",
            ));
        }
        let uid = player.uid();
        panel = panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("live-pin-compare")
                        .small()
                        .outline()
                        .label(self.t("Pin as comparison baseline", "Ghim làm cầu thủ đối chiếu"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(Admission::Observed(obs)) = &this.live_admission {
                                let k = analysis_key(obs);
                                if k == key && this.live.selected == Some(uid) {
                                    this.live.analysis.sync_observation(k);
                                    if this.live.analysis.pin_compare(k, obs.roster(), uid) {
                                        cx.notify();
                                    }
                                }
                            }
                        })),
                )
                .when(self.live.analysis.compare_uid.is_some(), |bar| {
                    bar.child(
                        Button::new("live-clear-compare")
                            .small()
                            .ghost()
                            .label(self.t("Clear baseline", "Bỏ ghim"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Admission::Observed(obs)) = &this.live_admission
                                    && analysis_key(obs) == key
                                {
                                    this.live.analysis.compare_uid = None;
                                    cx.notify();
                                }
                            })),
                    )
                }),
        );
        if self
            .live
            .recruitment
            .has_return_path(observation.ticket(), uid)
        {
            panel = panel.child(
                Button::new("comparison-return-shortlist")
                    .small()
                    .outline()
                    .label(self.t("Back to shortlist", "Về danh sách ứng viên"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(Admission::Observed(obs)) = &this.live_admission
                            && analysis_key(obs) == key
                            && this.live.selected == Some(uid)
                            && this.live.recruitment.has_return_path(obs.ticket(), uid)
                        {
                            this.live.assistant.tab = assistant::AssistantTab::Targets;
                            this.live.object = LiveObject::Assistant;
                            this.live.compact_detail = false;
                            cx.notify();
                        }
                    })),
            );
        }
        let Some(other_uid) = self.live.analysis.compare_uid else {
            return panel.child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Pin a player from this live observation, then select another player to compare attributes and RCA side-by-side.",
                    "Ghim một cầu thủ từ quan sát trực tiếp này, sau đó chọn cầu thủ khác để so sánh chỉ số và RCA.",
                ),
            ));
        };
        if other_uid == uid {
            return panel.child(div().text_sm().child(self.t(
                "Pinned. Open another player and choose Compare. Their selected role applies to both players.",
                "Đã ghim. Mở cầu thủ khác và chọn So sánh. Vai trò của cầu thủ đang mở sẽ áp dụng cho cả hai.",
            )));
        }
        let Some(other) = self.live.analysis.resolve_compare(key, roster, uid) else {
            return panel.child(self.t(
                "Pinned baseline is from another observation or no longer present.",
                "Cầu thủ ghim thuộc lượt quan sát khác hoặc không còn tồn tại.",
            ));
        };
        panel = panel.child(self.compare_duty(observation, player, other, cx));
        if let Some(radar_cmp) = self.live_compare_radar_card(roster, player, other, cx) {
            panel = panel.child(radar_cmp);
        }
        let a_snap = inspect_live_ability(roster, player, observation.build());
        let b_snap = inspect_live_ability(roster, other, observation.build());
        panel = panel
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                "{} vs {}",
                player.name(),
                other.name()
            )))
            .child(property(
                "CA / PA".into(),
                format!(
                    "{} / {}  vs  {} / {}",
                    a_snap
                        .as_ref()
                        .and_then(|s| s.ca)
                        .map_or("—".into(), |v| v.to_string()),
                    a_snap
                        .as_ref()
                        .and_then(|s| s.pa)
                        .map_or("—".into(), |v| v.to_string()),
                    b_snap
                        .as_ref()
                        .and_then(|s| s.ca)
                        .map_or("—".into(), |v| v.to_string()),
                    b_snap
                        .as_ref()
                        .and_then(|s| s.pa)
                        .map_or("—".into(), |v| v.to_string()),
                ),
                cx,
            ))
            .child(property(
                self.t("Advisory RCA", "RCA tham khảo").into(),
                format!(
                    "{}  vs  {}",
                    a_snap
                        .as_ref()
                        .and_then(|s| s.advisory_rca)
                        .map_or("—".into(), |v| v.to_string()),
                    b_snap
                        .as_ref()
                        .and_then(|s| s.advisory_rca)
                        .map_or("—".into(), |v| v.to_string()),
                ),
                cx,
            ));
        if let (Some(r_a), Some(r_b)) = (roster.ratings(uid), roster.ratings(other_uid)) {
            let peer: BTreeMap<_, _> = r_b
                .filter(|(_, value)| (1..=20).contains(value))
                .map(|(def, value)| (model_key(def.key()), value))
                .collect();
            let mut diffs: Vec<(String, u8, u8, i16)> = r_a
                .filter_map(|(def, va)| {
                    let vb = *peer.get(model_key(def.key()))?;
                    if !(1..=20).contains(&va) || va == vb {
                        return None;
                    }
                    Some((
                        self.live_attribute_label(def.key(), def.source_name()),
                        va,
                        vb,
                        i16::from(va) - i16::from(vb),
                    ))
                })
                .collect();
            diffs.sort_by(|x, y| y.3.abs().cmp(&x.3.abs()).then_with(|| x.0.cmp(&y.0)));
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Largest attribute differences",
                    "Chênh lệch chỉ số lớn nhất",
                )))
                .children(diffs.into_iter().take(15).map(|(label, va, vb, delta)| {
                    property(label, format!("{va} vs {vb} ({delta:+})"), cx)
                }));
        }
        panel
    }
}
