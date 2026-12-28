//! Live CAS-verified Staff Role Presets tab (8 FM2013 roles staging real `EntityField::Staff`
//! ratings + CA/PA into `entity_editor` for live apply & bit-exact History Undo).

use super::super::*;
use managerhub_fm_live::StaffAbilityAndRatings;
use managerhub_fm_live::writer::entity_writer::{EntityField, EntityTarget, StaffField};

pub(super) fn staff_field_base_value(sa: &StaffAbilityAndRatings, field: StaffField) -> Option<u8> {
    Some(match field {
        StaffField::Attacking => sa.attacking,
        StaffField::Defending => sa.defending,
        StaffField::Fitness => sa.fitness,
        StaffField::Goalkeepers => sa.goalkeepers,
        StaffField::ManManagement => sa.man_management,
        StaffField::Mental => sa.mental,
        StaffField::PlayerCoaching => sa.player_coaching,
        StaffField::Tactical => sa.tactical,
        StaffField::Technical => sa.technical,
        StaffField::WorkingWithYoungsters => sa.working_with_youngsters,
        StaffField::Adaptability => sa.adaptability,
        StaffField::Determination => sa.determination,
        StaffField::JudgingPlayerAbility => sa.judging_player_ability,
        StaffField::JudgingPlayerPotential => sa.judging_player_potential,
        StaffField::LevelOfDiscipline => sa.level_of_discipline,
        StaffField::Motivating => sa.motivating,
        StaffField::Physiotherapy => sa.physiotherapy,
        StaffField::TacticalKnowledge => sa.tactical_knowledge,
        _ => return None,
    })
}

impl AppView {
    pub(super) fn live_staff_presets_tab(
        &self,
        target: Option<EntityTarget>,
        sa_opt: Option<StaffAbilityAndRatings>,
        cx: &mut Context<Self>,
    ) -> Div {
        let vi = self.language == Language::Vietnamese;
        let active_role = self.live.staff_preset_role;
        let can_stage_role = target.is_some() && sa_opt.is_some();
        let preset_card = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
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
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                self.t(
                                    "Live Role Presets (CAS + Bit-Exact Undo)",
                                    "Bộ cài nhanh theo Vai trò (Ghi Live CAS + Hoàn tác)",
                                ),
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(active_role.preserved_summary(vi)),
                            ),
                    )
                    .child(
                        div().flex().flex_wrap().gap_2().child(
                            Button::new("staff-preset-apply-role-live")
                                .small()
                                .primary()
                                .disabled(!can_stage_role || self.busy)
                                .label(self.t(
                                    "Stage Role 20/20 + CA/PA 200",
                                    "Nạp Role 20/20 + CA/PA 200",
                                ))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let (Some(t), Some(sa)) = (target, sa_opt) else {
                                        return;
                                    };
                                    let role = this.live.staff_preset_role;
                                    this.live.entity_editor.stage(
                                        t,
                                        EntityField::Staff(StaffField::CurrentAbility),
                                        i32::from(sa.current_ability),
                                        200,
                                    );
                                    this.live.entity_editor.stage(
                                        t,
                                        EntityField::Staff(StaffField::PotentialAbility),
                                        i32::from(sa.potential_ability),
                                        200,
                                    );
                                    for &(k, _, _) in role.boosted_attributes() {
                                        if let Some(field) = StaffField::from_draft_key(k)
                                            && let Some(base) = staff_field_base_value(&sa, field)
                                        {
                                            this.live.entity_editor.stage(
                                                t,
                                                EntityField::Staff(field),
                                                i32::from(base),
                                                20,
                                            );
                                        }
                                    }
                                    cx.notify();
                                })),
                        ),
                    ),
            )
            .child(
                div().flex().flex_wrap().gap_1().children(
                    StaffPresetRole::ALL
                        .into_iter()
                        .enumerate()
                        .map(|(i, role)| {
                            let btn = Button::new(("staff-role-pick", i))
                                .xsmall()
                                .label(role.label(vi))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.staff_preset_role = role;
                                    cx.notify();
                                }));
                            if active_role == role {
                                btn.primary()
                            } else {
                                btn.outline()
                            }
                        }),
                ),
            )
            .child(div().flex().flex_wrap().gap_1().children(
                active_role.boosted_attributes().iter().map(|&(k, en, vn)| {
                    let lbl = if vi { vn } else { en };
                    let field = StaffField::from_draft_key(k);
                    let base_val = field
                        .and_then(|f| sa_opt.as_ref().and_then(|sa| staff_field_base_value(sa, f)));
                    let cur_val = match (target, field, base_val) {
                        (Some(t), Some(f), Some(b)) => Some(self.live.entity_editor.current_value(
                            t,
                            EntityField::Staff(f),
                            i32::from(b),
                        )),
                        _ => base_val.map(i32::from),
                    };
                    let at_20 = cur_val == Some(20);
                    let col: Hsla = if at_20 {
                        cx.theme().primary
                    } else {
                        cx.theme().muted_foreground
                    };
                    let text = match (base_val, cur_val) {
                        (_, Some(20)) => format!("✓ {lbl}: 20/20"),
                        (Some(b), _) => format!("{lbl}: {b} → 20"),
                        _ => format!("{lbl} → 20"),
                    };
                    div()
                        .px_2()
                        .py(px(2.))
                        .rounded_sm()
                        .bg(col.opacity(if self.dark { 0.2 } else { 0.12 }))
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(text)
                }),
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Click Stage above, then click Apply to FM2013 in the bar above. Every write is CAS-checked and reversible in History.",
                        "Bấm Nạp ở trên rồi bấm Ghi vào FM2013 trên thanh thao tác. Mọi lần ghi đều kiểm chứng CAS và hoàn tác được trong Lịch sử.",
                    )),
            );
        div().flex().flex_col().gap_2().child(preset_card)
    }
}
