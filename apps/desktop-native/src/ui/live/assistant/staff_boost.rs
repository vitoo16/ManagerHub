//! Department visual metadata, 4-chip contributing attributes, and 1-click `★ Boost 5★`
//! live Editor staging helpers for the 5★ Coach Card Grid.

use super::staff_advisor::StaffDeptId;
use crate::ui::live::entity_edit::EntityEditorState;
use managerhub_fm_live::StaffAbilityAndRatings;
use managerhub_fm_live::writer::entity_writer::{EntityField, EntityTarget, StaffField};

/// Category tag text and hex accent for each department card.
pub(super) fn dept_category_tag(dept: StaffDeptId, vi: bool) -> (&'static str, u32) {
    match dept {
        StaffDeptId::GkShotStopping | StaffDeptId::GkHandling => {
            if vi {
                ("TM", 0xf59e0b)
            } else {
                ("GK", 0xf59e0b)
            }
        }
        StaffDeptId::Fitness => {
            if vi {
                ("THỂ LỰC", 0x10b981)
            } else {
                ("FITNESS", 0x10b981)
            }
        }
        StaffDeptId::DefendingTactical | StaffDeptId::DefendingTechnical => {
            if vi {
                ("PHÒNG NGỰ", 0x38bdf8)
            } else {
                ("DEFENDING", 0x38bdf8)
            }
        }
        StaffDeptId::PossessionTactical | StaffDeptId::PossessionTechnical => {
            if vi {
                ("KIỂM SOÁT", 0xa78bfa)
            } else {
                ("POSSESSION", 0xa78bfa)
            }
        }
        StaffDeptId::AttackingTactical | StaffDeptId::AttackingTechnical => {
            if vi {
                ("TẤN CÔNG", 0xf43f5e)
            } else {
                ("ATTACKING", 0xf43f5e)
            }
        }
        StaffDeptId::Physio => {
            if vi {
                ("Y TẾ", 0x14b8a6)
            } else {
                ("MEDICAL", 0x14b8a6)
            }
        }
        StaffDeptId::Scouting => {
            if vi {
                ("TUYỂN TRẠCH", 0x38bdf8)
            } else {
                ("SCOUTING", 0x38bdf8)
            }
        }
        StaffDeptId::YouthDev => {
            if vi {
                ("ĐÀO TẠO TRẺ", 0x22c55e)
            } else {
                ("YOUTH", 0x22c55e)
            }
        }
        StaffDeptId::AssistantTactics => {
            if vi {
                ("TRỢ LÝ", 0xeab308)
            } else {
                ("ASSISTANT", 0xeab308)
            }
        }
    }
}

/// Exact 4 primary contributing raw attributes for a department card.
pub(super) fn dept_attr_chips(
    dept: StaffDeptId,
    r: StaffAbilityAndRatings,
    vi: bool,
) -> [(&'static str, u8); 4] {
    let lbl = |en: &'static str, v: &'static str| if vi { v } else { en };
    match dept {
        StaffDeptId::GkShotStopping => [
            (lbl("GK", "TM"), r.goalkeepers),
            (lbl("DET", "QT"), r.determination),
            (lbl("DIS", "KL"), r.level_of_discipline),
            (lbl("MOT", "ĐV"), r.motivating),
        ],
        StaffDeptId::GkHandling => [
            (lbl("GK", "TM"), r.goalkeepers),
            (lbl("TAC", "ChTh"), r.tactical),
            (lbl("DIS", "KL"), r.level_of_discipline),
            (lbl("MOT", "ĐV"), r.motivating),
        ],
        StaffDeptId::Fitness => [
            (lbl("FIT", "TL"), r.fitness),
            (lbl("DET", "QT"), r.determination),
            (lbl("DIS", "KL"), r.level_of_discipline),
            (lbl("MOT", "ĐV"), r.motivating),
        ],
        StaffDeptId::DefendingTactical => [
            (lbl("DEF", "PN"), r.defending),
            (lbl("TAC", "ChTh"), r.tactical),
            (lbl("DIS", "KL"), r.level_of_discipline),
            (lbl("MOT", "ĐV"), r.motivating),
        ],
        StaffDeptId::DefendingTechnical => [
            (lbl("DEF", "PN"), r.defending),
            (lbl("TEC", "KT"), r.technical),
            (lbl("DIS", "KL"), r.level_of_discipline),
            (lbl("MOT", "ĐV"), r.motivating),
        ],
        StaffDeptId::PossessionTactical => [
            (lbl("MEN", "TT"), r.mental),
            (lbl("TAC", "ChTh"), r.tactical),
            (lbl("DIS", "KL"), r.level_of_discipline),
            (lbl("MOT", "ĐV"), r.motivating),
        ],
        StaffDeptId::PossessionTechnical => [
            (lbl("TEC", "KT"), r.technical),
            (lbl("MEN", "TT"), r.mental),
            (lbl("DIS", "KL"), r.level_of_discipline),
            (lbl("MOT", "ĐV"), r.motivating),
        ],
        StaffDeptId::AttackingTactical => [
            (lbl("ATT", "TC"), r.attacking),
            (lbl("TAC", "ChTh"), r.tactical),
            (lbl("DIS", "KL"), r.level_of_discipline),
            (lbl("MOT", "ĐV"), r.motivating),
        ],
        StaffDeptId::AttackingTechnical => [
            (lbl("ATT", "TC"), r.attacking),
            (lbl("TEC", "KT"), r.technical),
            (lbl("DIS", "KL"), r.level_of_discipline),
            (lbl("MOT", "ĐV"), r.motivating),
        ],
        StaffDeptId::Physio => [
            (lbl("PHY", "YT"), r.physiotherapy),
            (lbl("DET", "QT"), r.determination),
            (lbl("FIT", "TL"), r.fitness),
            (lbl("MOT", "ĐV"), r.motivating),
        ],
        StaffDeptId::Scouting => [
            (lbl("JPA", "ĐGNL"), r.judging_player_ability),
            (lbl("JPP", "ĐGTN"), r.judging_player_potential),
            (lbl("ADP", "TN"), r.adaptability),
            (lbl("DET", "QT"), r.determination),
        ],
        StaffDeptId::YouthDev => [
            (lbl("WWY", "Trẻ"), r.working_with_youngsters),
            (lbl("JPP", "ĐGTN"), r.judging_player_potential),
            (lbl("DET", "QT"), r.determination),
            (lbl("MOT", "ĐV"), r.motivating),
        ],
        StaffDeptId::AssistantTactics => [
            (lbl("TK", "KTCT"), r.tactical_knowledge),
            (lbl("MAN", "QNS"), r.man_management),
            (lbl("JPA", "ĐGNL"), r.judging_player_ability),
            (lbl("MOT", "ĐV"), r.motivating),
        ],
    }
}

/// Returns the `(StaffField, current_val, target_val)` patches needed to guarantee 5.0★ in `dept`.
pub(super) fn dept_five_star_patches(
    dept: StaffDeptId,
    r: StaffAbilityAndRatings,
) -> Vec<(StaffField, i32, i32)> {
    let mut fields: Vec<(StaffField, i32)> = match dept {
        StaffDeptId::GkShotStopping => vec![
            (StaffField::Goalkeepers, i32::from(r.goalkeepers)),
            (StaffField::Determination, i32::from(r.determination)),
            (
                StaffField::LevelOfDiscipline,
                i32::from(r.level_of_discipline),
            ),
            (StaffField::Motivating, i32::from(r.motivating)),
        ],
        StaffDeptId::GkHandling => vec![
            (StaffField::Goalkeepers, i32::from(r.goalkeepers)),
            (StaffField::Tactical, i32::from(r.tactical)),
            (StaffField::Determination, i32::from(r.determination)),
            (
                StaffField::LevelOfDiscipline,
                i32::from(r.level_of_discipline),
            ),
            (StaffField::Motivating, i32::from(r.motivating)),
        ],
        StaffDeptId::Fitness => vec![
            (StaffField::Fitness, i32::from(r.fitness)),
            (StaffField::Determination, i32::from(r.determination)),
            (
                StaffField::LevelOfDiscipline,
                i32::from(r.level_of_discipline),
            ),
            (StaffField::Motivating, i32::from(r.motivating)),
        ],
        StaffDeptId::DefendingTactical => vec![
            (StaffField::Defending, i32::from(r.defending)),
            (StaffField::Tactical, i32::from(r.tactical)),
            (StaffField::Determination, i32::from(r.determination)),
            (
                StaffField::LevelOfDiscipline,
                i32::from(r.level_of_discipline),
            ),
            (StaffField::Motivating, i32::from(r.motivating)),
        ],
        StaffDeptId::DefendingTechnical => vec![
            (StaffField::Defending, i32::from(r.defending)),
            (StaffField::Technical, i32::from(r.technical)),
            (StaffField::Determination, i32::from(r.determination)),
            (
                StaffField::LevelOfDiscipline,
                i32::from(r.level_of_discipline),
            ),
            (StaffField::Motivating, i32::from(r.motivating)),
        ],
        StaffDeptId::PossessionTactical => vec![
            (StaffField::Mental, i32::from(r.mental)),
            (StaffField::Tactical, i32::from(r.tactical)),
            (StaffField::Determination, i32::from(r.determination)),
            (
                StaffField::LevelOfDiscipline,
                i32::from(r.level_of_discipline),
            ),
            (StaffField::Motivating, i32::from(r.motivating)),
        ],
        StaffDeptId::PossessionTechnical => vec![
            (StaffField::Technical, i32::from(r.technical)),
            (StaffField::Mental, i32::from(r.mental)),
            (StaffField::Determination, i32::from(r.determination)),
            (
                StaffField::LevelOfDiscipline,
                i32::from(r.level_of_discipline),
            ),
            (StaffField::Motivating, i32::from(r.motivating)),
        ],
        StaffDeptId::AttackingTactical => vec![
            (StaffField::Attacking, i32::from(r.attacking)),
            (StaffField::Tactical, i32::from(r.tactical)),
            (StaffField::Determination, i32::from(r.determination)),
            (
                StaffField::LevelOfDiscipline,
                i32::from(r.level_of_discipline),
            ),
            (StaffField::Motivating, i32::from(r.motivating)),
        ],
        StaffDeptId::AttackingTechnical => vec![
            (StaffField::Attacking, i32::from(r.attacking)),
            (StaffField::Technical, i32::from(r.technical)),
            (StaffField::Determination, i32::from(r.determination)),
            (
                StaffField::LevelOfDiscipline,
                i32::from(r.level_of_discipline),
            ),
            (StaffField::Motivating, i32::from(r.motivating)),
        ],
        StaffDeptId::Physio => vec![
            (StaffField::Physiotherapy, i32::from(r.physiotherapy)),
            (StaffField::Determination, i32::from(r.determination)),
            (StaffField::Fitness, i32::from(r.fitness)),
        ],
        StaffDeptId::Scouting => vec![
            (
                StaffField::JudgingPlayerAbility,
                i32::from(r.judging_player_ability),
            ),
            (
                StaffField::JudgingPlayerPotential,
                i32::from(r.judging_player_potential),
            ),
            (StaffField::Adaptability, i32::from(r.adaptability)),
            (StaffField::Determination, i32::from(r.determination)),
        ],
        StaffDeptId::YouthDev => vec![
            (
                StaffField::WorkingWithYoungsters,
                i32::from(r.working_with_youngsters),
            ),
            (
                StaffField::JudgingPlayerPotential,
                i32::from(r.judging_player_potential),
            ),
            (StaffField::Determination, i32::from(r.determination)),
            (StaffField::Motivating, i32::from(r.motivating)),
        ],
        StaffDeptId::AssistantTactics => vec![
            (
                StaffField::TacticalKnowledge,
                i32::from(r.tactical_knowledge),
            ),
            (StaffField::ManManagement, i32::from(r.man_management)),
            (
                StaffField::JudgingPlayerAbility,
                i32::from(r.judging_player_ability),
            ),
            (StaffField::Motivating, i32::from(r.motivating)),
        ],
    };

    let mut patches: Vec<(StaffField, i32, i32)> = fields
        .drain(..)
        .filter(|&(_, cur)| cur < 20)
        .map(|(f, cur)| (f, cur, 20))
        .collect();
    if i32::from(r.current_ability) < 190 {
        patches.push((
            StaffField::CurrentAbility,
            i32::from(r.current_ability),
            190,
        ));
    }
    if i32::from(r.potential_ability) < 200 {
        patches.push((
            StaffField::PotentialAbility,
            i32::from(r.potential_ability),
            200,
        ));
    }
    patches
}

/// Stages 5.0★ department boost edits for `target` in `EntityEditorState`. Returns patch count.
pub(super) fn stage_dept_five_star_boost(
    editor: &mut EntityEditorState,
    target: EntityTarget,
    dept: StaffDeptId,
    r: StaffAbilityAndRatings,
) -> usize {
    let patches = dept_five_star_patches(dept, r);
    for &(field, old_val, new_val) in &patches {
        editor.stage(target, EntityField::Staff(field), old_val, new_val);
    }
    patches.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::live::assistant::staff_advisor::department_score_and_stars;

    fn apply_patches(
        mut r: StaffAbilityAndRatings,
        patches: &[(StaffField, i32, i32)],
    ) -> StaffAbilityAndRatings {
        for &(f, _, v) in patches {
            let u = v as u8;
            match f {
                StaffField::Attacking => r.attacking = u,
                StaffField::Defending => r.defending = u,
                StaffField::Fitness => r.fitness = u,
                StaffField::Goalkeepers => r.goalkeepers = u,
                StaffField::ManManagement => r.man_management = u,
                StaffField::Mental => r.mental = u,
                StaffField::Tactical => r.tactical = u,
                StaffField::Technical => r.technical = u,
                StaffField::WorkingWithYoungsters => r.working_with_youngsters = u,
                StaffField::Adaptability => r.adaptability = u,
                StaffField::Determination => r.determination = u,
                StaffField::JudgingPlayerAbility => r.judging_player_ability = u,
                StaffField::JudgingPlayerPotential => r.judging_player_potential = u,
                StaffField::LevelOfDiscipline => r.level_of_discipline = u,
                StaffField::Motivating => r.motivating = u,
                StaffField::Physiotherapy => r.physiotherapy = u,
                StaffField::TacticalKnowledge => r.tactical_knowledge = u,
                StaffField::CurrentAbility => r.current_ability = v as i16,
                StaffField::PotentialAbility => r.potential_ability = v as i16,
                _ => {}
            }
        }
        r
    }

    #[test]
    fn five_star_boost_reaches_5_0_stars_for_every_department() {
        let base = StaffAbilityAndRatings {
            current_ability: 100,
            potential_ability: 120,
            home_reputation: 4000,
            current_reputation: 4000,
            world_reputation: 3000,
            attacking: 8,
            defending: 8,
            fitness: 8,
            goalkeepers: 8,
            man_management: 8,
            mental: 8,
            player_coaching: 8,
            tactical: 8,
            technical: 8,
            working_with_youngsters: 8,
            adaptability: 8,
            determination: 8,
            judging_player_ability: 8,
            judging_player_potential: 8,
            level_of_discipline: 8,
            motivating: 8,
            physiotherapy: 8,
            tactical_knowledge: 8,
        };
        for dept in StaffDeptId::COACHING_ALL
            .into_iter()
            .chain(StaffDeptId::SUPPORT_ALL)
        {
            let patches = dept_five_star_patches(dept, base);
            let boosted = apply_patches(base, &patches);
            let (score, stars) = department_score_and_stars(dept, boosted);
            assert_eq!(stars, 50, "dept {dept:?} scored {score}, expected 5.0★");
            assert_eq!(dept_attr_chips(dept, boosted, false).len(), 4);
        }
    }
}
