//! Advisory Staff Recommended Current Ability (RCA) evaluator across FM2013 & FM2026.
//!
//! Computes an explainable `1..=200` advisory RCA from a staff member's 18 non-playing ratings
//! (`NON_PLAYING_DATA`) weighted by their primary role (`Manager`, `AssistantManager`, `Coach`,
//! `GkCoach`, `FitnessCoach`, `Physio`, `Scout`, `DirectorOfFootball`). Strictly advisory — never
//! auto-mutates PA or writes without explicit user confirmation (`Ctrl+S` + CAS).

/// Primary staff role archetype used for advisory Staff RCA weighting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaffRcaRole {
    Manager,
    AssistantManager,
    Coach,
    GkCoach,
    FitnessCoach,
    Physio,
    Scout,
    DirectorOfFootball,
}

impl StaffRcaRole {
    pub const fn short_code(self) -> &'static str {
        match self {
            Self::Manager => "MGR",
            Self::AssistantManager => "ASS",
            Self::Coach => "COA",
            Self::GkCoach => "GK",
            Self::FitnessCoach => "FIT",
            Self::Physio => "PHY",
            Self::Scout => "SCT",
            Self::DirectorOfFootball => "DOF",
        }
    }
}

/// Edition-agnostic 18 non-playing staff ratings (`1..=20`) + current/potential ability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaffRcaInput {
    pub current_ability: i16,
    pub potential_ability: i16,
    pub attacking: u8,
    pub defending: u8,
    pub fitness: u8,
    pub goalkeepers: u8,
    pub man_management: u8,
    pub mental: u8,
    pub player_coaching: u8,
    pub tactical: u8,
    pub technical: u8,
    pub working_with_youngsters: u8,
    pub adaptability: u8,
    pub determination: u8,
    pub judging_player_ability: u8,
    pub judging_player_potential: u8,
    pub level_of_discipline: u8,
    pub motivating: u8,
    pub physiotherapy: u8,
    pub tactical_knowledge: u8,
}

/// Advisory Staff RCA result displayed in Staff Overview & Attributes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaffRcaSnapshot {
    pub role: StaffRcaRole,
    pub advisory_rca: u16,
    pub delta_from_ca: i32,
    pub exceeds_pa: bool,
}

/// Evaluate advisory Staff RCA (`1..=200`) from the 18 non-playing ratings for `role`.
pub fn evaluate_staff_rca(input: &StaffRcaInput, role: StaffRcaRole) -> StaffRcaSnapshot {
    let vals: [u8; 18] = [
        input.attacking,
        input.defending,
        input.fitness,
        input.goalkeepers,
        input.man_management,
        input.mental,
        input.player_coaching,
        input.tactical,
        input.technical,
        input.working_with_youngsters,
        input.adaptability,
        input.determination,
        input.judging_player_ability,
        input.judging_player_potential,
        input.level_of_discipline,
        input.motivating,
        input.physiotherapy,
        input.tactical_knowledge,
    ];
    // Order: [att, def, fit, gk, man, men, ply, tac, tec, wwy, adp, det, jpa, jpp, dis, mot, phy, tkn]
    let weights: [f64; 18] = match role {
        StaffRcaRole::Manager => [
            2.0, 2.0, 0.5, 0.25, 3.5, 2.0, 1.0, 3.0, 1.5, 1.5, 1.5, 2.5, 2.0, 2.0, 2.5, 3.0, 0.25,
            3.5,
        ],
        StaffRcaRole::AssistantManager => [
            2.0, 2.0, 0.5, 0.25, 3.0, 2.0, 1.0, 3.0, 1.5, 1.5, 1.0, 2.5, 2.5, 2.5, 2.5, 3.0, 0.25,
            3.0,
        ],
        StaffRcaRole::Coach => [
            2.5, 2.5, 1.0, 0.25, 1.5, 2.0, 1.5, 2.5, 2.5, 2.0, 0.5, 2.5, 1.0, 1.0, 2.5, 2.5, 0.25,
            1.5,
        ],
        StaffRcaRole::GkCoach => [
            0.25, 0.5, 0.5, 6.0, 1.0, 1.5, 1.0, 1.5, 1.5, 1.5, 0.5, 2.5, 1.0, 1.0, 2.5, 2.5, 0.25,
            0.5,
        ],
        StaffRcaRole::FitnessCoach => [
            0.25, 0.25, 6.0, 0.25, 1.5, 1.0, 1.0, 0.5, 0.5, 1.5, 0.5, 2.5, 0.5, 0.5, 2.5, 2.5, 1.0,
            0.5,
        ],
        StaffRcaRole::Physio => [
            0.1, 0.1, 1.5, 0.1, 1.0, 0.5, 0.25, 0.1, 0.1, 0.5, 1.0, 2.0, 0.25, 0.25, 1.5, 1.5, 7.0,
            0.1,
        ],
        StaffRcaRole::Scout => [
            0.25, 0.25, 0.25, 0.25, 0.5, 0.5, 0.25, 0.5, 0.25, 0.5, 2.5, 2.0, 5.0, 5.0, 0.5, 0.5,
            0.1, 2.0,
        ],
        StaffRcaRole::DirectorOfFootball => [
            0.5, 0.5, 0.25, 0.25, 3.0, 1.0, 0.5, 1.0, 0.5, 2.0, 2.0, 2.5, 4.0, 4.0, 1.5, 2.0, 0.1,
            2.5,
        ],
    };

    let mut weighted_sum = 0.0;
    let mut total_weight = 0.0;
    for (v, w) in vals.into_iter().zip(weights) {
        let clamped = f64::from(v.clamp(1, 20));
        weighted_sum += clamped * w;
        total_weight += w;
    }
    let mean = if total_weight > 0.0 {
        weighted_sum / total_weight
    } else {
        10.0
    };
    let advisory_rca = ((mean * 11.2 - 24.0).round() as i32).clamp(1, 200) as u16;
    let delta_from_ca = i32::from(advisory_rca) - i32::from(input.current_ability);
    let exceeds_pa =
        input.potential_ability > 0 && i32::from(advisory_rca) > i32::from(input.potential_ability);

    StaffRcaSnapshot {
        role,
        advisory_rca,
        delta_from_ca,
        exceeds_pa,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_input(rating: u8, ca: i16, pa: i16) -> StaffRcaInput {
        StaffRcaInput {
            current_ability: ca,
            potential_ability: pa,
            attacking: rating,
            defending: rating,
            fitness: rating,
            goalkeepers: rating,
            man_management: rating,
            mental: rating,
            player_coaching: rating,
            tactical: rating,
            technical: rating,
            working_with_youngsters: rating,
            adaptability: rating,
            determination: rating,
            judging_player_ability: rating,
            judging_player_potential: rating,
            level_of_discipline: rating,
            motivating: rating,
            physiotherapy: rating,
            tactical_knowledge: rating,
        }
    }

    #[test]
    fn staff_rca_scales_monotonically_and_reaches_200_for_max_ratings() {
        let low = evaluate_staff_rca(&flat_input(8, 60, 100), StaffRcaRole::Coach);
        let mid = evaluate_staff_rca(&flat_input(14, 130, 150), StaffRcaRole::Coach);
        let elite = evaluate_staff_rca(&flat_input(20, 180, 200), StaffRcaRole::Coach);
        assert!(low.advisory_rca < mid.advisory_rca);
        assert!(mid.advisory_rca < elite.advisory_rca);
        assert_eq!(elite.advisory_rca, 200);
        assert_eq!(elite.delta_from_ca, 20);
        assert!(!elite.exceeds_pa);
    }

    #[test]
    fn physio_rca_rewards_physiotherapy_over_unrelated_coaching_stats() {
        let mut physio = flat_input(6, 120, 150);
        physio.physiotherapy = 20;
        physio.determination = 16;
        physio.fitness = 14;
        let as_physio = evaluate_staff_rca(&physio, StaffRcaRole::Physio);
        let as_coach = evaluate_staff_rca(&physio, StaffRcaRole::Coach);
        assert!(as_physio.advisory_rca > as_coach.advisory_rca + 40);
    }
}
