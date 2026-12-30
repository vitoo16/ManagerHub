//! Pure Live Editor ability, RCA, strength/weakness, and concrete role-duty scoring adapters.
use super::super::*;
use super::state::LiveDevState;
use crate::live_review::model_key;
use managerhub_domain::{
    rca::{self, AbilitySnapshot, RcaPlayerInput},
    roles::{self, RoleTarget},
};
use managerhub_fm_live::{AttributeCategory, RosterObservation};
use std::collections::BTreeMap;

pub(in crate::ui::live) struct ConcreteRoleEval {
    pub(in crate::ui::live) position: &'static str,
    pub(in crate::ui::live) role_id: &'static str,
    pub(in crate::ui::live) role_title: &'static str,
    pub(in crate::ui::live) duty: String,
    pub(in crate::ui::live) fit_score: Option<u8>,
    pub(in crate::ui::live) coverage: f64,
    pub(in crate::ui::live) familiarity: Option<u8>,
}

pub(in crate::ui::live) fn build_rca_input(
    roster: &RosterObservation,
    player: &CandidatePlayer,
) -> Option<RcaPlayerInput> {
    if roster.mode() != ObservationMode::EditorPreview {
        return None;
    }
    let values = player.editor_values()?;
    let ratings = roster.ratings_for(player)?;
    let familiarity = roster.familiarity_for(player)?;
    let mut attributes = BTreeMap::new();
    let mut left_foot = None;
    let mut right_foot = None;
    for (def, val) in ratings {
        if !(1..=20).contains(&val) {
            continue;
        }
        match model_key(def.key()) {
            "leftFoot" => left_foot = Some(f64::from(val)),
            "rightFoot" => right_foot = Some(f64::from(val)),
            key => {
                attributes.insert(key.to_owned(), f64::from(val));
            }
        }
    }
    let mut positions = BTreeMap::new();
    for (def, val) in familiarity {
        if val <= 20 {
            positions.insert(def.native_code().to_owned(), f64::from(val));
        }
    }
    let (actual_ca, potential_ability) = values
        .ability()
        .map(|a| {
            (
                Some(f64::from(a.current_ability)),
                Some(f64::from(a.potential_ability)),
            )
        })
        .unwrap_or((None, None));
    Some(RcaPlayerInput {
        attributes,
        positions,
        left_foot,
        right_foot,
        actual_ca,
        potential_ability,
    })
}

pub(in crate::ui::live) fn inspect_live_ability(
    roster: &RosterObservation,
    player: &CandidatePlayer,
    build: &str,
) -> Option<AbilitySnapshot> {
    let input = build_rca_input(roster, player)?;
    let edition = if build.starts_with("26.") {
        "FM2026"
    } else {
        "FM2013"
    };
    Some(rca::inspect_edition_ability(&input, edition, build))
}

pub(in crate::ui::live) type RankedAttribute<'a> = (&'a str, &'a str, u8);

pub(in crate::ui::live) fn strengths_and_weaknesses<'a>(
    roster: &'a RosterObservation,
    player: &CandidatePlayer,
) -> Option<(Vec<RankedAttribute<'a>>, Vec<RankedAttribute<'a>>)> {
    if roster.mode() != ObservationMode::EditorPreview {
        return None;
    }
    let is_gk = roster
        .familiarity(player.uid())?
        .any(|(pos, val)| pos.native_code() == "GK" && val >= 15);
    let mut items: Vec<(&'a str, &'a str, u8)> = roster
        .ratings(player.uid())?
        .filter(|(def, val)| {
            (1..=20).contains(val)
                && !matches!(def.key(), "leftFoot" | "rightFoot")
                && if is_gk {
                    def.category() != AttributeCategory::Technical
                } else {
                    def.category() != AttributeCategory::Goalkeeping
                }
        })
        .map(|(def, val)| (def.key(), def.source_name(), val))
        .collect();
    if items.is_empty() {
        return None;
    }
    items.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(b.0)));
    let strengths = items.iter().take(3).copied().collect();
    items.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(b.0)));
    let weaknesses = items.iter().take(3).copied().collect();
    Some((strengths, weaknesses))
}

#[cfg(test)]
pub(super) fn concrete_role_duties(input: &RcaPlayerInput) -> Vec<ConcreteRoleEval> {
    concrete_role_duties_for_edition("FM2013", input)
}

/// Evaluates all concrete Position × Role × Duty combinations with familiarity ≥ 10
/// directly via `roles::score_duty` (zero `RcaPlayerInput` cloning).
pub(in crate::ui::live) fn concrete_role_duties_for_edition(
    edition: &str,
    input: &RcaPlayerInput,
) -> Vec<ConcreteRoleEval> {
    let mut evals = Vec::new();
    let value = |key: &str| {
        input
            .attributes
            .get(key)
            .filter(|v| v.fract() == 0.0 && (1.0..=20.0).contains(*v))
            .map(|v| *v as u8)
    };
    for choice in roles::role_choices_for(edition) {
        for pos in choice.positions {
            let fam = input.positions.get(pos.as_str()).copied().map(|v| v as u8);
            if fam.unwrap_or(0) < 10 {
                continue;
            }
            for duty in choice.duties {
                let Some(target) = RoleTarget::new_for_edition(edition, pos, choice.id, duty)
                else {
                    continue;
                };
                if let Some(scored) = roles::score_duty(edition, &target, value) {
                    evals.push(ConcreteRoleEval {
                        position: pos.as_str(),
                        role_id: choice.id,
                        role_title: choice.title,
                        duty: duty.clone(),
                        fit_score: scored.score,
                        coverage: scored.coverage,
                        familiarity: fam,
                    });
                }
            }
        }
    }
    evals.sort_by(|a, b| {
        b.fit_score
            .cmp(&a.fit_score)
            .then_with(|| b.familiarity.cmp(&a.familiarity))
            .then_with(|| a.role_title.cmp(b.role_title))
    });
    evals
}

pub(in crate::ui::live) fn concrete_role_duties_for_position(
    input: &RcaPlayerInput,
    position: &str,
) -> Vec<ConcreteRoleEval> {
    concrete_role_duties_for_position_edition("FM2013", input, position)
}

pub(in crate::ui::live) fn concrete_role_duties_for_position_edition(
    edition: &str,
    input: &RcaPlayerInput,
    position: &str,
) -> Vec<ConcreteRoleEval> {
    let mut evals = Vec::new();
    let value = |key: &str| {
        input
            .attributes
            .get(key)
            .filter(|v| v.fract() == 0.0 && (1.0..=20.0).contains(*v))
            .map(|v| *v as u8)
    };
    let fam = input.positions.get(position).copied().map(|v| v as u8);
    for choice in roles::role_choices_for(edition) {
        if !choice.positions.iter().any(|p| p == position) {
            continue;
        }
        for duty in choice.duties {
            if let Some(target) = RoleTarget::new_for_edition(edition, position, choice.id, duty)
                && let Some(scored) = roles::score_duty(edition, &target, value)
            {
                evals.push(ConcreteRoleEval {
                    position: choice
                        .positions
                        .iter()
                        .find(|p| p.as_str() == position)
                        .map(String::as_str)
                        .unwrap_or("MC"),
                    role_id: choice.id,
                    role_title: choice.title,
                    duty: duty.clone(),
                    fit_score: scored.score,
                    coverage: scored.coverage,
                    familiarity: fam,
                });
            }
        }
    }
    evals.sort_by(|a, b| {
        b.fit_score
            .cmp(&a.fit_score)
            .then_with(|| a.role_title.cmp(b.role_title))
    });
    evals
}

pub(in crate::ui::live) type PositionBreakdown = (Vec<(String, u8)>, Vec<(String, u8)>);

/// Top 4 strengths and bottom 4 weaknesses for playing at a specific pitch position.
pub(in crate::ui::live) fn position_strengths_weaknesses(
    roster: &RosterObservation,
    player: &CandidatePlayer,
    view: &LiveDevState,
) -> PositionBreakdown {
    let Some(ratings) = roster.ratings(player.uid()) else {
        return (Vec::new(), Vec::new());
    };
    let attr_map: BTreeMap<&str, u8> = ratings
        .map(|(def, val)| (model_key(def.key()), val))
        .collect();
    let mut keys: Vec<(String, u8)> = Vec::new();
    if let Some(target) = view.target()
        && let Some(scored) = roles::score_duty("FM2013", &target, |k| attr_map.get(k).copied())
    {
        for ev in scored.evidence() {
            if !keys.iter().any(|(k, _)| k == ev.attribute()) {
                keys.push((ev.attribute().to_owned(), ev.value()));
            }
        }
    }
    if keys.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let mut best = keys.clone();
    best.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    best.retain(|(_, value)| *value >= view.benchmark);
    best.truncate(4);
    let mut weak = keys;
    weak.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    weak.retain(|(_, value)| *value < view.benchmark);
    weak.truncate(4);
    (best, weak)
}
