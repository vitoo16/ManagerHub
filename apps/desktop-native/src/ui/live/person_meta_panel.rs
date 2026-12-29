//! Shared GPUI Studio cards for FM2013 Spoken Languages (`1..=10`) and Person Relations
//! (Favoured/Disliked Personnel & Clubs, Rivals, Second Nationalities, Homegrown Status)
//! with clickable entity jumps and CAS-verified live editing for both Players and Staff.

use super::*;
use managerhub_fm_live::writer::entity_writer::{EntityField, EntityTarget, StaffField};
use managerhub_fm_live::{
    PersonRelation, RelationKind, RelationObjectKind, RosterObservation, SpokenLanguage,
};

#[derive(Clone, Copy)]
pub(super) enum PersonMetaTarget {
    Player(u32),
    Staff(Option<EntityTarget>),
}

impl AppView {
    /// Lazily loads spoken languages & relations for the currently opened Standalone Staff
    /// (0 ms overhead on Load Game; refreshes cleanly after edits or session changes).
    pub(super) fn sync_staff_person_meta(&mut self, cx: &mut Context<Self>) {
        if self.live.object != LiveObject::Staff || self.live.staff_tab != StaffTab::Overview {
            return;
        }
        let Some(uid) = self.live.staff_selected else {
            return;
        };
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }
        let Some(facet) = obs.roster().staff(uid) else {
            return;
        };
        // Dual PlayerStaff already carries spoken_languages & relations via PlayerProjection.
        if facet.kind() == managerhub_fm_live::StaffKind::PlayerStaff {
            return;
        }
        let generation = obs.ticket().generation();
        if self
            .live
            .staff_meta_cache
            .as_ref()
            .is_some_and(|(g, u, _)| *g == generation && *u == uid)
            || self.live.staff_meta_loading == Some((generation, uid))
        {
            return;
        }
        self.live.staff_meta_loading = Some((generation, uid));
        let obs_clone = (**obs).clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let cancel = AtomicBool::new(false);
                    obs_clone.read_staff_person_meta(uid, &cancel)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.live.staff_meta_loading == Some((generation, uid)) {
                    this.live.staff_meta_loading = None;
                }
                if let Ok(meta) = result {
                    this.live.staff_meta_cache = Some((generation, uid, meta));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Renders Spoken Languages and Person Relations side-by-side Studio cards for a Player or Staff.
    pub(super) fn live_person_meta_cards(
        &self,
        roster: &RosterObservation,
        languages: &[SpokenLanguage],
        relations: &[PersonRelation],
        target: PersonMetaTarget,
        editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let card_shell = |title: String, cx: &App| {
            div()
                .flex_1()
                .min_w(px(280.))
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .pb_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().primary)
                        .child(title),
                )
        };

        // 1. Spoken Languages card
        let lang_title = format!(
            "{} ({})",
            self.t("SPOKEN LANGUAGES (ADDITIONAL)", "NGÔN NGỮ GIAO TIẾP"),
            languages.len()
        );
        let mut lang_card = card_shell(lang_title, cx);
        if languages.is_empty() {
            lang_card = lang_card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Native language only (no additional spoken languages recorded).",
                        "Chỉ có ngôn ngữ mẹ đẻ theo quốc tịch (chưa ghi nhận thêm ngoại ngữ).",
                    )),
            );
        } else {
            for lang in languages {
                let idx = lang.index;
                let base_flu = i32::from(lang.fluency);
                let cur_flu = match target {
                    PersonMetaTarget::Player(uid) => {
                        self.live
                            .draft_value(uid, &format!("lang_fluency:{idx}"), base_flu)
                    }
                    PersonMetaTarget::Staff(Some(t)) => self.live.entity_editor.current_value(
                        t,
                        EntityField::Staff(StaffField::LanguageFluency(idx)),
                        base_flu,
                    ),
                    PersonMetaTarget::Staff(None) => base_flu,
                };
                let dirty = cur_flu != base_flu;
                let badge_col: Hsla = if cur_flu >= 10 {
                    cx.theme().primary
                } else if cur_flu >= 7 {
                    rgb(0x38bdf8).into()
                } else {
                    cx.theme().muted_foreground
                };
                let fluency_txt = if cur_flu >= 10 {
                    format!("{cur_flu}/10 · {}", self.t("Fluent", "Thành thạo"))
                } else if cur_flu >= 7 {
                    format!("{cur_flu}/10 · {}", self.t("Good", "Khá"))
                } else {
                    format!("{cur_flu}/10 · {}", self.t("Basic", "Cơ bản"))
                };

                let mut row = div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .py(px(3.))
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
                    .text_xs()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if dirty {
                                        cx.theme().primary
                                    } else {
                                        cx.theme().foreground
                                    })
                                    .child(lang.name.clone()),
                            )
                            .child(
                                div()
                                    .px(px(6.))
                                    .py(px(1.))
                                    .rounded_sm()
                                    .bg(badge_col.opacity(if self.dark { 0.18 } else { 0.12 }))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(badge_col)
                                    .child(fluency_txt),
                            ),
                    );

                if editor {
                    let can_edit = match target {
                        PersonMetaTarget::Player(_) => true,
                        PersonMetaTarget::Staff(t) => t.is_some(),
                    };
                    if can_edit {
                        row =
                            row.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(3.))
                                    .child(
                                        Button::new(("meta-lang-dec", usize::from(idx)))
                                            .xsmall()
                                            .ghost()
                                            .disabled(self.busy || cur_flu <= 1)
                                            .label("−")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.stage_language_fluency(
                                                    target,
                                                    idx,
                                                    base_flu,
                                                    (cur_flu - 1).clamp(1, 10),
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new(("meta-lang-inc", usize::from(idx)))
                                            .xsmall()
                                            .ghost()
                                            .disabled(self.busy || cur_flu >= 10)
                                            .label("+")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.stage_language_fluency(
                                                    target,
                                                    idx,
                                                    base_flu,
                                                    (cur_flu + 1).clamp(1, 10),
                                                    cx,
                                                );
                                            })),
                                    )
                                    .when(cur_flu < 10, |bar| {
                                        bar.child(
                                            Button::new(("meta-lang-max", usize::from(idx)))
                                                .xsmall()
                                                .outline()
                                                .disabled(self.busy)
                                                .label("10")
                                                .tooltip(self.t(
                                                    "Set Fluent (10/10)",
                                                    "Đặt Thành thạo (10/10)",
                                                ))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.stage_language_fluency(
                                                        target, idx, base_flu, 10, cx,
                                                    );
                                                })),
                                        )
                                    }),
                            );
                    }
                }
                lang_card = lang_card.child(row);
            }
        }

        // 2. Person Relations card
        let rel_title = format!(
            "{} ({})",
            self.t("RELATIONS & BACKGROUND", "QUAN HỆ & NỀN TẢNG"),
            relations.len()
        );
        let mut rel_card = card_shell(rel_title, cx);
        if relations.is_empty() {
            rel_card = rel_card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No personal relations or second nationalities recorded.",
                        "Chưa có quan hệ cá nhân, CLB yêu/ghét hay quốc tịch thứ 2.",
                    )),
            );
        } else {
            let vi = self.language == Language::Vietnamese;
            for rel in relations.iter().take(16) {
                let raw_idx = rel.raw_index;
                let kind = rel.kind;
                let kind_label = if vi { kind.label_vi() } else { kind.label_en() };
                let badge_col: Hsla = if kind.is_negative() {
                    cx.theme().danger
                } else if matches!(
                    kind,
                    RelationKind::FavouredPersonnel | RelationKind::FavouredClub
                ) {
                    cx.theme().primary
                } else if matches!(
                    kind,
                    RelationKind::SecondNationality
                        | RelationKind::TrainedAtClub
                        | RelationKind::TrainedInNation
                ) {
                    rgb(0x38bdf8).into()
                } else {
                    cx.theme().muted_foreground
                };

                let jump_action = rel.target_uid.and_then(|t_uid| match rel.target_kind {
                    RelationObjectKind::Club | RelationObjectKind::Team => roster
                        .clubs()
                        .club(t_uid)
                        .map(|_| (RelationObjectKind::Club, t_uid)),
                    RelationObjectKind::Person => {
                        if roster.player(t_uid).is_some() {
                            Some((RelationObjectKind::Person, t_uid))
                        } else if roster.staff(t_uid).is_some() {
                            Some((RelationObjectKind::Other(99), t_uid))
                        } else {
                            None
                        }
                    }
                    RelationObjectKind::Nation => roster
                        .nations()
                        .iter()
                        .any(|n| n.uid() == t_uid)
                        .then_some((RelationObjectKind::Nation, t_uid)),
                    RelationObjectKind::Other(_) => None,
                });

                let name_el: AnyElement = if let Some((j_kind, j_uid)) = jump_action {
                    Button::new(("meta-rel-jump", usize::from(raw_idx)))
                        .xsmall()
                        .ghost()
                        .label(format!("{} ↗", rel.target_name))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            match j_kind {
                                RelationObjectKind::Club => this.live.open_club(j_uid),
                                RelationObjectKind::Person => this.live.open_player(j_uid),
                                RelationObjectKind::Other(99) => this.live.open_staff(j_uid),
                                RelationObjectKind::Nation => {
                                    this.live.object = LiveObject::Nation;
                                    this.live.nation_selected = Some(j_uid);
                                }
                                _ => {}
                            }
                            this.sync_live_queries(cx);
                            cx.notify();
                        }))
                        .into_any_element()
                } else {
                    div()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(rel.target_name.clone())
                        .into_any_element()
                };

                let mut row = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .py(px(3.))
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
                    .text_xs()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(
                                div()
                                    .flex_none()
                                    .px(px(5.))
                                    .py(px(1.))
                                    .rounded_sm()
                                    .bg(badge_col.opacity(if self.dark { 0.18 } else { 0.12 }))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(badge_col)
                                    .child(kind_label),
                            )
                            .child(name_el),
                    );

                if kind.has_strength_score() {
                    let base_val = i32::from(rel.value);
                    let cur_val = match target {
                        PersonMetaTarget::Player(uid) => {
                            self.live
                                .draft_value(uid, &format!("rel_strength:{raw_idx}"), base_val)
                        }
                        PersonMetaTarget::Staff(Some(t)) => self.live.entity_editor.current_value(
                            t,
                            EntityField::Staff(StaffField::RelationStrength(raw_idx)),
                            base_val,
                        ),
                        PersonMetaTarget::Staff(None) => base_val,
                    };
                    let dirty = cur_val != base_val;
                    let can_edit = editor
                        && match target {
                            PersonMetaTarget::Player(_) => true,
                            PersonMetaTarget::Staff(t) => t.is_some(),
                        };
                    let mut right = div().flex_none().flex().items_center().gap(px(3.)).child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(if dirty { cx.theme().primary } else { badge_col })
                            .child(format!("{cur_val}/100")),
                    );
                    if can_edit {
                        right = right
                            .child(
                                Button::new(("meta-rel-dec", usize::from(raw_idx)))
                                    .xsmall()
                                    .ghost()
                                    .disabled(self.busy || cur_val <= 1)
                                    .label("−10")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.stage_relation_strength(
                                            target,
                                            raw_idx,
                                            base_val,
                                            (cur_val - 10).clamp(1, 100),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new(("meta-rel-inc", usize::from(raw_idx)))
                                    .xsmall()
                                    .ghost()
                                    .disabled(self.busy || cur_val >= 100)
                                    .label("+10")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.stage_relation_strength(
                                            target,
                                            raw_idx,
                                            base_val,
                                            (cur_val + 10).clamp(1, 100),
                                            cx,
                                        );
                                    })),
                            );
                    }
                    row = row.child(right);
                }
                rel_card = rel_card.child(row);
            }
            if relations.len() > 16 {
                rel_card = rel_card.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "+{} {}",
                            relations.len() - 16,
                            self.t("more relations", "quan hệ khác")
                        )),
                );
            }
        }

        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap_3()
            .child(lang_card)
            .child(rel_card)
    }

    fn stage_language_fluency(
        &mut self,
        target: PersonMetaTarget,
        idx: u8,
        base: i32,
        next: i32,
        cx: &mut Context<Self>,
    ) {
        match target {
            PersonMetaTarget::Player(uid) => {
                self.live
                    .set_draft_value(uid, format!("lang_fluency:{idx}"), base, next, 1, 10);
            }
            PersonMetaTarget::Staff(Some(t)) => {
                self.live.entity_editor.stage(
                    t,
                    EntityField::Staff(StaffField::LanguageFluency(idx)),
                    base,
                    next,
                );
            }
            PersonMetaTarget::Staff(None) => return,
        }
        cx.notify();
    }

    fn stage_relation_strength(
        &mut self,
        target: PersonMetaTarget,
        raw_idx: u8,
        base: i32,
        next: i32,
        cx: &mut Context<Self>,
    ) {
        match target {
            PersonMetaTarget::Player(uid) => {
                self.live.set_draft_value(
                    uid,
                    format!("rel_strength:{raw_idx}"),
                    base,
                    next,
                    1,
                    100,
                );
            }
            PersonMetaTarget::Staff(Some(t)) => {
                self.live.entity_editor.stage(
                    t,
                    EntityField::Staff(StaffField::RelationStrength(raw_idx)),
                    base,
                    next,
                );
            }
            PersonMetaTarget::Staff(None) => return,
        }
        cx.notify();
    }
}
