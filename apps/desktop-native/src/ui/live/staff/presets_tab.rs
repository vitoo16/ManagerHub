//! Inline Live Role Presets strip (for `Attributes & Presets`) and live 9-department
//! Staff specialty ranking helper (for the Staff Overview Top 5 Specialties visual bars).

use super::super::*;
use managerhub_domain::rca_staff::{
    StaffRcaInput, StaffRcaRole, StaffRcaSnapshot, evaluate_staff_rca,
};
use managerhub_fm_live::writer::PersonalityField;
use managerhub_fm_live::writer::entity_writer::{
    EntityField, EntityTarget, StaffField, StaffRoleField,
};
use managerhub_fm_live::{
    PersonalityAttributes, StaffAbilityAndRatings, StaffFacet, StaffJobType, StaffRoles,
};

pub(super) fn to_staff_rca_role(role: StaffPresetRole) -> StaffRcaRole {
    match role {
        StaffPresetRole::Manager => StaffRcaRole::Manager,
        StaffPresetRole::AssistantManager => StaffRcaRole::AssistantManager,
        StaffPresetRole::Coach => StaffRcaRole::Coach,
        StaffPresetRole::GkCoach => StaffRcaRole::GkCoach,
        StaffPresetRole::FitnessCoach => StaffRcaRole::FitnessCoach,
        StaffPresetRole::Physio => StaffRcaRole::Physio,
        StaffPresetRole::Scout => StaffRcaRole::Scout,
        StaffPresetRole::DirectorOfFootball => StaffRcaRole::DirectorOfFootball,
    }
}

/// Evaluate live Staff Advisory RCA incorporating any staged `EntityEditorState` drafts.
pub(super) fn live_staff_rca(
    editor: &super::super::entity_edit::EntityEditorState,
    target: Option<EntityTarget>,
    sa: &StaffAbilityAndRatings,
    role: StaffPresetRole,
) -> StaffRcaSnapshot {
    let val_u8 = |field: StaffField, base: u8| -> u8 {
        target.map_or(base, |t| {
            editor
                .current_value(t, EntityField::Staff(field), i32::from(base))
                .clamp(1, 20) as u8
        })
    };
    let cur_ca = target.map_or(sa.current_ability, |t| {
        editor
            .current_value(
                t,
                EntityField::Staff(StaffField::CurrentAbility),
                i32::from(sa.current_ability),
            )
            .clamp(0, 200) as i16
    });
    let cur_pa = target.map_or(sa.potential_ability, |t| {
        editor
            .current_value(
                t,
                EntityField::Staff(StaffField::PotentialAbility),
                i32::from(sa.potential_ability),
            )
            .clamp(-10, 200) as i16
    });
    let input = StaffRcaInput {
        current_ability: cur_ca,
        potential_ability: cur_pa,
        attacking: val_u8(StaffField::Attacking, sa.attacking),
        defending: val_u8(StaffField::Defending, sa.defending),
        fitness: val_u8(StaffField::Fitness, sa.fitness),
        goalkeepers: val_u8(StaffField::Goalkeepers, sa.goalkeepers),
        man_management: val_u8(StaffField::ManManagement, sa.man_management),
        mental: val_u8(StaffField::Mental, sa.mental),
        player_coaching: val_u8(StaffField::PlayerCoaching, sa.player_coaching),
        tactical: val_u8(StaffField::Tactical, sa.tactical),
        technical: val_u8(StaffField::Technical, sa.technical),
        working_with_youngsters: val_u8(
            StaffField::WorkingWithYoungsters,
            sa.working_with_youngsters,
        ),
        adaptability: val_u8(StaffField::Adaptability, sa.adaptability),
        determination: val_u8(StaffField::Determination, sa.determination),
        judging_player_ability: val_u8(StaffField::JudgingPlayerAbility, sa.judging_player_ability),
        judging_player_potential: val_u8(
            StaffField::JudgingPlayerPotential,
            sa.judging_player_potential,
        ),
        level_of_discipline: val_u8(StaffField::LevelOfDiscipline, sa.level_of_discipline),
        motivating: val_u8(StaffField::Motivating, sa.motivating),
        physiotherapy: val_u8(StaffField::Physiotherapy, sa.physiotherapy),
        tactical_knowledge: val_u8(StaffField::TacticalKnowledge, sa.tactical_knowledge),
    };
    evaluate_staff_rca(&input, to_staff_rca_role(role))
}

const ALL_STAFF_RATING_FIELDS: [StaffField; 18] = [
    StaffField::Attacking,
    StaffField::Defending,
    StaffField::Fitness,
    StaffField::Goalkeepers,
    StaffField::ManManagement,
    StaffField::Mental,
    StaffField::PlayerCoaching,
    StaffField::Tactical,
    StaffField::Technical,
    StaffField::WorkingWithYoungsters,
    StaffField::Adaptability,
    StaffField::Determination,
    StaffField::JudgingPlayerAbility,
    StaffField::JudgingPlayerPotential,
    StaffField::LevelOfDiscipline,
    StaffField::Motivating,
    StaffField::Physiotherapy,
    StaffField::TacticalKnowledge,
];

/// Automatically infer the best matching [`StaffPresetRole`] from the staff member's live
/// contract job (FM2013), 10-role proficiency (FM2013), or highest attribute profile (FM2013 & FM2026).
pub(in crate::ui::live) fn infer_staff_preset_role(
    staff: StaffFacet<'_>,
    sa: &StaffAbilityAndRatings,
) -> StaffPresetRole {
    if let Some(jt) = staff.job_type() {
        match jt {
            StaffJobType::Physio | StaffJobType::HeadPhysio => return StaffPresetRole::Physio,
            StaffJobType::Scout | StaffJobType::ChiefScout => return StaffPresetRole::Scout,
            StaffJobType::FitnessCoach => return StaffPresetRole::FitnessCoach,
            StaffJobType::GoalkeepingCoach => return StaffPresetRole::GkCoach,
            StaffJobType::AssistantManager => return StaffPresetRole::AssistantManager,
            StaffJobType::Manager
            | StaffJobType::CaretakerManager
            | StaffJobType::U21Manager
            | StaffJobType::U19Manager => return StaffPresetRole::Manager,
            StaffJobType::DirectorOfFootball
            | StaffJobType::Director
            | StaffJobType::ManagingDirector
            | StaffJobType::GeneralManager => return StaffPresetRole::DirectorOfFootball,
            StaffJobType::Coach
            | StaffJobType::FirstTeamCoach
            | StaffJobType::YouthCoach
            | StaffJobType::HeadOfYouthDevelopment => return StaffPresetRole::Coach,
            _ => {}
        }
    }
    if let Some(roles) = staff.roles() {
        let (en, _, score) = roles.primary_role();
        if score >= 12 {
            return match en {
                "Physio" => StaffPresetRole::Physio,
                "Scout" => StaffPresetRole::Scout,
                "Fitness Coach" => StaffPresetRole::FitnessCoach,
                "Goalkeeping Coach" => StaffPresetRole::GkCoach,
                "Assistant Manager" => StaffPresetRole::AssistantManager,
                "Manager" => StaffPresetRole::Manager,
                "Director of Football" => StaffPresetRole::DirectorOfFootball,
                _ => StaffPresetRole::Coach,
            };
        }
    }
    let max_coach = [
        sa.attacking,
        sa.defending,
        sa.tactical,
        sa.technical,
        sa.mental,
    ]
    .into_iter()
    .max()
    .unwrap_or(0);
    if sa.physiotherapy >= 14 && sa.physiotherapy >= max_coach {
        StaffPresetRole::Physio
    } else if sa.goalkeepers >= 14 && sa.goalkeepers >= max_coach {
        StaffPresetRole::GkCoach
    } else if sa.fitness >= 15 && sa.fitness > max_coach {
        StaffPresetRole::FitnessCoach
    } else if u16::from(sa.judging_player_ability) + u16::from(sa.judging_player_potential)
        >= u16::from(max_coach) * 2 + 4
        && max_coach <= 12
    {
        StaffPresetRole::Scout
    } else if sa.man_management >= 14 && sa.tactical_knowledge >= 14 && sa.tactical >= 13 {
        StaffPresetRole::Manager
    } else {
        StaffPresetRole::Coach
    }
}

fn role_proficiency_field(
    role: StaffPresetRole,
    roles: &StaffRoles,
) -> Option<(StaffRoleField, u8)> {
    Some(match role {
        StaffPresetRole::Physio => (StaffRoleField::Physio, roles.physio),
        StaffPresetRole::Scout => (StaffRoleField::Scout, roles.scout),
        StaffPresetRole::FitnessCoach => (StaffRoleField::FitnessCoach, roles.fitness_coach),
        StaffPresetRole::GkCoach => (StaffRoleField::GoalkeepingCoach, roles.goalkeeping_coach),
        StaffPresetRole::Coach => (StaffRoleField::Coach, roles.coach),
        StaffPresetRole::AssistantManager => {
            (StaffRoleField::AssistantManager, roles.assistant_manager)
        }
        StaffPresetRole::Manager => (StaffRoleField::Manager, roles.manager),
        StaffPresetRole::DirectorOfFootball => (
            StaffRoleField::DirectorOfFootball,
            roles.director_of_football,
        ),
    })
}

/// Stage Full-20/20 attributes + CA/PA 200 + Professionalism/Ambition 20 + Role proficiency 20
/// tailored to `role` into `EntityEditorState` (ready for CAS `Ctrl+S` + Undo).
/// Builds live CAS patches for "Full 20 for Role" (CA/PA 200, key attributes 20, personality 20, role 20).
pub(in crate::ui::live) fn build_staff_role_full_20_patches(
    role: StaffPresetRole,
    sa: &StaffAbilityAndRatings,
    pers: Option<&PersonalityAttributes>,
    roles: Option<&StaffRoles>,
) -> Vec<managerhub_fm_live::writer::entity_writer::EntityFieldPatch> {
    use managerhub_fm_live::writer::entity_writer::EntityFieldPatch;
    let mut patches = Vec::new();
    let mut push = |field: StaffField, old: i32, new: i32| {
        if let Ok(p) = EntityFieldPatch::new(EntityField::Staff(field), old, new) {
            patches.push(p);
        }
    };
    push(
        StaffField::CurrentAbility,
        i32::from(sa.current_ability),
        200,
    );
    push(
        StaffField::PotentialAbility,
        i32::from(sa.potential_ability),
        200,
    );
    for &(k, _, _) in role.boosted_attributes() {
        if let Some(field) = StaffField::from_draft_key(k)
            && let Some(base) = staff_field_base_value(sa, field)
        {
            push(field, i32::from(base), 20);
        }
    }
    if let Some(p) = pers {
        for (pf, base) in [
            (PersonalityField::Professionalism, p.professionalism),
            (PersonalityField::Ambition, p.ambition),
            (PersonalityField::Pressure, p.pressure),
        ] {
            push(StaffField::Personality(pf), i32::from(base), 20);
        }
    }
    if let Some(r) = roles
        && let Some((rf, base)) = role_proficiency_field(role, r)
    {
        push(StaffField::Role(rf), i32::from(base), 20);
    }
    patches
}

/// Builds live CAS patches for "All 18 → 20/20" + CA/PA 200.
pub(in crate::ui::live) fn build_staff_all_20_patches(
    sa: &StaffAbilityAndRatings,
) -> Vec<managerhub_fm_live::writer::entity_writer::EntityFieldPatch> {
    use managerhub_fm_live::writer::entity_writer::EntityFieldPatch;
    let mut patches = Vec::new();
    let mut push = |field: StaffField, old: i32, new: i32| {
        if let Ok(p) = EntityFieldPatch::new(EntityField::Staff(field), old, new) {
            patches.push(p);
        }
    };
    push(
        StaffField::CurrentAbility,
        i32::from(sa.current_ability),
        200,
    );
    push(
        StaffField::PotentialAbility,
        i32::from(sa.potential_ability),
        200,
    );
    for field in ALL_STAFF_RATING_FIELDS {
        if let Some(base) = staff_field_base_value(sa, field) {
            push(field, i32::from(base), 20);
        }
    }
    patches
}

pub(in crate::ui::live) fn stage_staff_role_full_20(
    editor: &mut super::super::entity_edit::EntityEditorState,
    target: EntityTarget,
    role: StaffPresetRole,
    sa: &StaffAbilityAndRatings,
    pers: Option<&PersonalityAttributes>,
    roles: Option<&StaffRoles>,
) {
    for p in build_staff_role_full_20_patches(role, sa, pers, roles) {
        editor.stage(target, p.field(), p.expected_old(), p.proposed_new());
    }
}

/// Stage ALL 18 non-playing ratings to 20/20 + CA/PA 200.
pub(in crate::ui::live) fn stage_staff_all_20(
    editor: &mut super::super::entity_edit::EntityEditorState,
    target: EntityTarget,
    sa: &StaffAbilityAndRatings,
) {
    for p in build_staff_all_20_patches(sa) {
        editor.stage(target, p.field(), p.expected_old(), p.proposed_new());
    }
}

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
        let staff_rca = sa_opt
            .as_ref()
            .map(|sa| live_staff_rca(&self.live.entity_editor, target, sa, active_role));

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
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .when_some(staff_rca, |bar, snap| {
                                let delta_str = if snap.delta_from_ca != 0 {
                                    format!(" {:+}", snap.delta_from_ca)
                                } else {
                                    String::new()
                                };
                                let can_match = can_stage && snap.delta_from_ca != 0 && !self.busy;
                                bar.child(
                                    div()
                                        .flex_none()
                                        .whitespace_nowrap()
                                        .px(px(6.))
                                        .py(px(2.))
                                        .rounded_sm()
                                        .bg(cx.theme().primary.opacity(0.14))
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(cx.theme().primary)
                                        .child(format!(
                                            "RCA {} ({}{delta_str})",
                                            snap.advisory_rca,
                                            snap.role.short_code()
                                        )),
                                )
                                .child(
                                    Button::new("staff-preset-match-ca-rca")
                                        .xsmall()
                                        .outline()
                                        .disabled(!can_match)
                                        .label(format!(
                                            "{} ({})",
                                            self.t("Match CA = RCA", "Khớp CA = RCA"),
                                            snap.advisory_rca
                                        ))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let (Some(t), Some(sa)) = (target, sa_opt) else {
                                                return;
                                            };
                                            this.live.entity_editor.stage(
                                                t,
                                                EntityField::Staff(StaffField::CurrentAbility),
                                                i32::from(sa.current_ability),
                                                i32::from(snap.advisory_rca),
                                            );
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                Button::new("staff-preset-apply-role-live")
                                    .xsmall()
                                    .primary()
                                    .disabled(!can_stage || self.busy)
                                    .label(self.t(
                                        "Full 20 (Selected Role)",
                                        "Full 20 (Vai trò đang chọn)",
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let (Some(t), Some(sa)) = (target, sa_opt) else {
                                            return;
                                        };
                                        let role = this.live.staff_preset_role;
                                        stage_staff_role_full_20(
                                            &mut this.live.entity_editor,
                                            t,
                                            role,
                                            &sa,
                                            None,
                                            None,
                                        );
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("staff-preset-apply-all-20")
                                    .xsmall()
                                    .outline()
                                    .disabled(!can_stage || self.busy)
                                    .label(self.t("All 18 → 20/20", "Tất cả 18 → 20/20"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let (Some(t), Some(sa)) = (target, sa_opt) else {
                                            return;
                                        };
                                        stage_staff_all_20(&mut this.live.entity_editor, t, &sa);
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
