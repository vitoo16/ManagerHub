//! Inline Live Role Presets strip (for `Attributes & Presets`) and live 9-department
//! Staff specialty ranking helper (for the Staff Overview Top 5 Specialties visual bars).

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

/// Returns all 9 FM2013 staff department scores sorted highest-first for Overview visual bars.
pub(super) fn ranked_staff_specialties(
    sa: &StaffAbilityAndRatings,
) -> Vec<(&'static str, &'static str, u8)> {
    let mut list = vec![
        (
            "Attacking",
            "Tấn công",
            ((u16::from(sa.attacking) * 2 + u16::from(sa.tactical)) / 3) as u8,
        ),
        (
            "Defending",
            "Phòng ngự",
            ((u16::from(sa.defending) * 2 + u16::from(sa.tactical)) / 3) as u8,
        ),
        (
            "Tactics",
            "Chiến thuật",
            ((u16::from(sa.tactical) + u16::from(sa.tactical_knowledge)) / 2) as u8,
        ),
        ("Technical", "Kỹ thuật", sa.technical),
        ("Fitness", "Thể lực", sa.fitness),
        ("Goalkeepers", "Thủ môn", sa.goalkeepers),
        ("Youth", "Đào tạo trẻ", sa.working_with_youngsters),
        (
            "Scouting",
            "Tuyển trạch",
            ((u16::from(sa.judging_player_ability) + u16::from(sa.judging_player_potential)) / 2)
                as u8,
        ),
        ("Physio", "Y tế", sa.physiotherapy),
    ];
    list.sort_by_key(|&(_, _, score)| std::cmp::Reverse(score));
    list
}

impl AppView {
    /// Compact inline Role Preset bar embedded directly above the 3-column Staff attributes grid.
    pub(super) fn live_staff_role_preset_strip(
        &self,
        target: Option<EntityTarget>,
        sa_opt: Option<StaffAbilityAndRatings>,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        if !is_editor {
            return div();
        }
        let vi = self.language == Language::Vietnamese;
        let active_role = self.live.staff_preset_role;
        let can_stage = target.is_some() && sa_opt.is_some();

        div()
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
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(self.t("ROLE PRESETS (LIVE)", "BỘ CÀI VAI TRÒ (LIVE)")),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(active_role.preserved_summary(vi)),
                            ),
                    )
                    .child(
                        Button::new("staff-preset-apply-role-live")
                            .xsmall()
                            .primary()
                            .disabled(!can_stage || self.busy)
                            .label(self.t(
                                "Stage Role 20/20 + CA/PA 200",
                                "Nạp Vai trò 20/20 + CA/PA 200",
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
                        (_, Some(20)) => format!("✓ {lbl}: 20"),
                        (Some(b), _) => format!("{lbl}: {b}→20"),
                        _ => format!("{lbl}→20"),
                    };
                    div()
                        .px(px(6.))
                        .py(px(1.))
                        .rounded_sm()
                        .bg(col.opacity(if self.dark { 0.18 } else { 0.11 }))
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(text)
                }),
            ))
    }
}
