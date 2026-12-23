//! Live Player profile view (Overview, Attributes, Tactics, Compare, Season, Contract tabs).
use super::*;

mod attributes;
mod overview;
mod tactics;

impl AppView {
    pub(super) fn live_player_detail(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let editor = player.editor_values();
        let tabs = [
            LiveTab::Overview,
            LiveTab::Attributes,
            LiveTab::Tactics,
            LiveTab::Compare,
            LiveTab::Season,
            LiveTab::Contract,
        ];
        let content = match self.live.tab {
            _ if self.live.queries.projection_pending() => div().into_any_element(),
            LiveTab::Overview => self.live_player_overview_tab(observation, player, cx),
            LiveTab::Attributes => self.live_player_attributes_tab(observation, player, cx),
            LiveTab::Tactics => self.live_player_tactics_tab(observation, player, cx),
            LiveTab::Compare => self
                .live_player_compare_tab(observation, player, cx)
                .into_any_element(),
            LiveTab::Season => {
                let mut season_box = div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.live_player_season_stats(player, cx));
                if let Some(values) = editor
                    && let Some(v) = values.vitals()
                {
                    season_box =
                        season_box.child(
                            div()
                                .p_3()
                                .rounded(cx.theme().radius)
                                .bg(cx.theme().sidebar)
                                .border_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                    self.t(
                                        "Career International Record (Historical)",
                                        "Thành tích ĐTQG (Lịch sử sự nghiệp)",
                                    ),
                                ))
                                .child(property(
                                    self.t("Senior Caps / Goals", "Trận / Bàn ĐTQG").into(),
                                    format!("{} / {}", v.int_caps, v.int_goals),
                                    cx,
                                ))
                                .child(property(
                                    self.t("U21 Caps / Goals", "Trận / Bàn U21").into(),
                                    format!("{} / {}", v.u21_caps, v.u21_goals),
                                    cx,
                                )),
                        );
                }
                season_box
                    .child(self.live_season_stats(StatKind::Player, cx))
                    .into_any_element()
            }
            LiveTab::Contract => self
                .live_player_contracts(observation, player, cx)
                .into_any_element(),
        };
        let p_uid = player.uid();
        let draft_count = self.live.player_draft_count(p_uid);
        let has_fitness_preset = self
            .live
            .draft_edits
            .contains_key(&(p_uid, "fitness:condition".into()));
        let club_name = player.club().map(|c| c.club().name().to_owned());
        let club_uid_link = player
            .club()
            .filter(|link| {
                roster
                    .clubs()
                    .club(link.club().uid())
                    .is_some_and(|club| club.club() == link.club())
            })
            .map(|link| link.club().uid());
        let age_nation = editor.and_then(|v| {
            let age = v.calendar_age(observation.candidate_game_date());
            let nat = v.primary_nation().map(|n| n.name().to_owned());
            match (age, nat) {
                (Some(a), Some(n)) => Some(format!("{a} {} · {n}", self.t("yo", "tuổi"))),
                (Some(a), None) => Some(format!("{a} {}", self.t("yo", "tuổi"))),
                (None, Some(n)) => Some(n),
                (None, None) => None,
            }
        });
        let identity_card = profiles::identity_surface(cx)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .child(player.name().to_owned()),
                    )
                    .when_some(club_name, |row, cname| {
                        row.child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded_sm()
                                .bg(cx
                                    .theme()
                                    .primary
                                    .opacity(if self.dark { 0.18 } else { 0.12 }))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().primary)
                                .child(cname),
                        )
                    })
                    .when_some(age_nation, |row, meta| {
                        row.child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded_sm()
                                .bg(cx.theme().muted)
                                .text_xs()
                                .text_color(cx.theme().foreground)
                                .child(meta),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "UID #{p_uid} · {}",
                                if player.kind() == CandidateKind::PlayerStaff {
                                    self.t("Player & staff", "Cầu thủ kiêm nhân sự")
                                } else {
                                    self.t("Player", "Cầu thủ")
                                }
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("player-preset-max-fitness")
                            .disabled(roster.mode() != ObservationMode::EditorPreview)
                            .small()
                            .outline()
                            .label(self.t("Max Fitness & Sharpness", "Max Thể lực & Phong độ"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.apply_player_fitness_preset(p_uid);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("player-preset-renew-header")
                            .disabled(roster.mode() != ObservationMode::EditorPreview)
                            .small()
                            .outline()
                            .label(self.t("Review renewal", "Xem gia hạn"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.tab = LiveTab::Contract;
                                this.sync_live_queries(cx);
                                cx.notify();
                            })),
                    )
                    .when_some(club_uid_link, |bar, c_uid| {
                        bar.child(
                            Button::new("live-open-linked-club")
                                .small()
                                .outline()
                                .label(self.t("Open Club", "Mở CLB"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_club(c_uid);
                                    cx.notify();
                                })),
                        )
                    })
                    .when(roster.staff(p_uid).is_some(), |bar| {
                        bar.child(
                            Button::new("live-open-staff-facet")
                                .small()
                                .outline()
                                .label(self.t("Staff Profile", "Hồ sơ nhân sự"))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_staff(p_uid);
                                    cx.notify();
                                })),
                        )
                    }),
            );
        let header = div().min_w_0().flex().flex_col().gap_2()
            .child(identity_card)
            .when(has_fitness_preset, |root| {
                let cond = self.live.draft_value(p_uid, "fitness:condition", 100);
                let sharp = self.live.draft_value(p_uid, "fitness:sharpness", 100);
                let morale = self.live.draft_value(p_uid, "fitness:morale", 20);
                let jade = self.live.draft_value(p_uid, "fitness:jadedness", 0);
                root.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(cx.theme().border)
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_4()
                        .text_xs()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().primary)
                                .child(self.t(
                                    "Condition & Sharpness Preset:",
                                    "Preset Thể lực & Phong độ:",
                                )),
                        )
                        .child(format!("{}: {cond}%", self.t("Condition", "Thể lực")))
                        .child(format!("{}: {sharp}%", self.t("Match Sharpness", "Phong độ trận")))
                        .child(format!("{}: {morale}/20", self.t("Morale", "Tinh thần")))
                        .child(format!("{}: {jade}", self.t("Jadedness", "Mệt mỏi"))),
                )
            })
            .when(self.live.review.history.has(p_uid), |root| root.child(self.undo_draft_button(cx)))
            .when(draft_count > 0, |root| {
                let can_review = roster.mode() == ObservationMode::EditorPreview
                    && player.kind() == CandidateKind::Player && !observation.ticket().expired();
                let root = if can_review && self.live.review.unverified(p_uid) {
                    root.child(div().text_sm().text_color(cx.theme().danger).child(self.t(
                        "CA estimate paused. FM inputs could not be verified, including unrounded values and other fields. Draft kept. Check again with Ctrl+S.",
                        "Tạm dừng ước tính CA vì chưa xác minh được dữ liệu FM, kể cả giá trị chưa làm tròn và các trường khác. Đã giữ bản nháp. Nhấn Ctrl+S để kiểm tra lại.",
                    )))
                } else if can_review && matches!(self.live.tab, LiveTab::Overview | LiveTab::Attributes | LiveTab::Tactics)
                    && let Some((preview,decision)) = self.live.preview_ability(observation, player)
                {
                    root.child(self.ability_preview_card(p_uid, &preview, decision, cx))
                } else {
                    root
                };
                let title = format!("{} ({draft_count})", self.t("Local changes", "Thay đổi cục bộ"));
                let (root, heading) = if can_review && let Some(table) = self.live_field_review(p_uid, cx) {
                    (root.child(table), title)
                } else {
                    let summary = self.local_draft_summary(p_uid, draft_count);
                    (root, format!("{title} · {summary}"))
                };
                root.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().primary.opacity(if self.dark { 0.14 } else { 0.10 }))
                        .border_1()
                        .border_color(cx.theme().primary.opacity(0.6))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().primary)
                                        .child(heading),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t(
                                            "Local draft only. Switching career or disconnecting clears these changes.",
                                            "Bản nháp cục bộ. Khi đổi phiên hoặc ngắt kết nối, các thay đổi này sẽ bị xóa.",
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .when(draft_count > 0, |bar| {
                                    bar.child(
                                        Button::new("save-player-drafts")
                                            .small()
                                            .primary()
                                            .disabled(self.live.review.pending() || self.busy)
                                            .label(self.t("Review (Ctrl+S)", "Kiểm tra (Ctrl+S)"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.check_live_apply(cx);
                                            })),
                                    )
                                })
                                .child(
                                    Button::new("reset-player-drafts")
                                        .small()
                                        .outline()
                                        .label(self.t("Clear local overrides", "Xóa điều chỉnh cục bộ"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.clear_player_all_edits(p_uid);
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(tabs.into_iter().enumerate().map(|(i, tab)| {
                        let button = Button::new(("live-profile-tab", i))
                            .small()
                            .label(self.live_tab_label(tab))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.stats.cancel();
                                this.live.tab = tab;
                                if tab == LiveTab::Season {
                                    this.ensure_live_layouts(cx);
                                } else if tab == LiveTab::Tactics
                                    && let Some(Admission::Observed(obs)) = &this.live_admission
                                    && let Some(uid) = this.live.selected
                                {
                                    this.live.analysis.sync_dev_player(
                                        analysis::analysis_key(obs),
                                        obs.roster(),
                                        uid,
                                    );
                                }
                                cx.notify();
                            }));
                        profiles::section_button(button, self.live.tab == tab, cx)
                    })),
            );
        profiles::profile_frame(
            "live-player-profile",
            p_uid,
            self.live.tab as usize,
            compact || draft_count > 0,
            header,
            content,
        )
    }
}
