//! Conservative three-season scenarios. Policy assumptions, not calibrated FM growth.
use super::{RcaPlayerInput, Scenario, evaluate, priority};
use crate::rca::evaluate_player_rca;

#[derive(Clone, Copy)]
pub struct Context {
    pub age: u32,
    pub size: Option<(i16, i16)>,
    pub susceptibility: Option<u8>,
    pub budget: u8,
}

pub struct GoalGap {
    pub key: &'static str,
    pub initial: u8,
    pub projected: u8,
    pub target: u8,
    pub locked: bool,
    pub priority: u16,
}

pub struct Season {
    pub gaps: Vec<GoalGap>,
    pub missing_goals: usize,
    pub familiarity: Option<u8>,
    pub age: u32,
    pub changes: Vec<(&'static str, u8, u8)>,
    pub virtual_ca: u16,
    pub fit: Option<u8>,
    pub maintenance: bool,
    pub reduced_load: bool,
    pub missing_context: bool,
    pub retraining: bool,
    pub remaining: u8,
    pub at_potential: bool,
    pub demanding_build: bool,
}

fn physical(key: &str) -> bool {
    matches!(
        key,
        "strength" | "pace" | "acceleration" | "agility" | "stamina" | "jumpingReach" | "balance"
    )
}

fn physical_slots(age: u32, season: u32, cautious: bool) -> u8 {
    let slots: u8 = match age {
        15..=21 => 2,
        22..=26 => 1,
        27..=30 if season.is_multiple_of(2) => 1,
        _ => 0,
    };
    if cautious { slots.min(1) } else { slots }
}

fn high_power(player: &RcaPlayerInput, size: Option<(i16, i16)>) -> bool {
    let high = |key: &str| player.attributes.get(key).is_some_and(|v| *v >= 16.0);
    let large = size.is_some_and(|(cm, kg)| cm >= 185 && kg >= 85);
    high("strength") && (large || high("pace") || high("acceleration") || high("agility"))
}

fn ability(value: Option<f64>) -> Option<u16> {
    value
        .filter(|v| v.fract() == 0.0 && (1.0..=200.0).contains(v))
        .map(|v| v as u16)
}

/// Manual overrides are goals, never free improvements. A cumulative budget
/// counts attribute increments, not CA. Missing or inconsistent evidence stops projection.
pub fn project(
    player: &RcaPlayerInput,
    scenario: &Scenario,
    context: Context,
    build: &str,
) -> Option<Vec<Season>> {
    let ca = ability(player.actual_ca)?;
    let pa = ability(player.potential_ability)?;
    if ca > pa || !(15..=50).contains(&context.age) || context.budget > super::MAX_POINTS {
        return None;
    }
    let plan = evaluate(player, Some("FM2013"), Some(build), scenario, true)?;
    if !plan.rejected.is_empty() || plan.before.score.is_none() {
        return None;
    }
    let target = scenario.target.position();
    let rca = |input: &RcaPlayerInput| {
        evaluate_player_rca(input, Some("FM2013"), Some(build), Some(target)).advisory_rca
    };
    let baseline = rca(player)?;
    if baseline > pa && ca < pa {
        return None;
    }
    let mut forecast = player.clone();
    let mut remaining = context.budget;
    let fragile = context
        .susceptibility
        .is_some_and(|n| (15..=20).contains(&n));
    let unknown = context.size.is_none() || context.susceptibility.is_none();
    let retraining = plan.familiarity.unwrap_or(0) < 10;
    let mut result = Vec::new();
    let mut virtual_ca = ca;
    for year in 0..3_u32 {
        let age = context.age + year;
        let mut slots: u8 = match age {
            15..=21 => 5,
            22..=25 => 4,
            26..=29 => 2,
            30..=32 => 1,
            _ => 0,
        };
        slots = slots.saturating_sub(u8::from(fragile) + u8::from(year == 0 && retraining));
        let mut changes = Vec::new();
        let mut physical_left = physical_slots(age, year, fragile || unknown);
        let mut demanding_build = high_power(&forecast, context.size);
        let mut power_added = false;
        let mut speed_added = false;
        let mut candidates: Vec<_> = plan.rows.iter().filter(|r| !r.locked).collect();
        let value = |key: &str| super::rating(forecast.attributes.get(key), 1);
        candidates.sort_by_key(|row| {
            let goal = scenario
                .overrides
                .get(row.key)
                .copied()
                .unwrap_or(scenario.benchmark);
            let gap = value(row.key).map_or(0, |v| priority(v, goal, row.weight));
            (std::cmp::Reverse(gap), row.key)
        });
        for row in candidates {
            if remaining == 0 || slots == 0 || virtual_ca >= pa {
                break;
            }
            let key = row.key;
            let Some(before) = super::rating(forecast.attributes.get(key), 1) else {
                continue;
            };
            let goal = scenario
                .overrides
                .get(key)
                .copied()
                .unwrap_or(scenario.benchmark);
            let speed = matches!(key, "pace" | "acceleration" | "agility");
            let cost = if before >= 16 || (speed && demanding_build) {
                2
            } else {
                1
            };
            if before >= goal
                || before >= 19
                || cost > slots
                || (physical(key) && physical_left == 0)
                || (speed
                    && (speed_added
                        || power_added
                        || age >= 29
                        || (before >= 15
                            && forecast
                                .attributes
                                .get("strength")
                                .is_some_and(|v| *v >= 16.0))))
                || (key == "strength"
                    && (speed_added
                        || demanding_build
                        || (before >= 15
                            && ["pace", "acceleration", "agility"]
                                .iter()
                                .any(|k| forecast.attributes.get(*k).is_some_and(|v| *v >= 16.0)))))
                || (physical(key) && fragile && year == 0)
                || row.rca_weight.is_none_or(|w| w <= 0.0)
            {
                continue;
            }
            // Track both directions of the trade-off, including across seasons.
            let mut next = forecast.clone();
            next.attributes
                .insert(key.to_owned(), f64::from(before + 1));
            let Some(after_rca) = rca(&next) else {
                continue;
            };
            let Some(delta) = after_rca.checked_sub(baseline) else {
                continue;
            };
            if after_rca > pa || ca + delta > pa || ca + delta < virtual_ca {
                continue;
            }
            virtual_ca = ca + delta;
            forecast = next;
            changes.push((key, before, before + 1));
            slots -= cost;
            remaining -= 1;
            speed_added |= speed;
            power_added |= key == "strength";
            physical_left -= u8::from(physical(key));
            demanding_build |= high_power(&forecast, context.size);
        }
        let fit = crate::roles::score_duty("FM2013", &scenario.target, |key| {
            super::rating(forecast.attributes.get(key), 1)
        })?
        .score;
        let mut gaps = Vec::new();
        let mut missing_goals = 0;
        for row in &plan.rows {
            let Some(initial) = row.current else {
                missing_goals += 1;
                continue;
            };
            let projected = super::rating(forecast.attributes.get(row.key), 1)?;
            let target = scenario
                .overrides
                .get(row.key)
                .copied()
                .unwrap_or(scenario.benchmark);
            if projected < target {
                gaps.push(GoalGap {
                    key: row.key,
                    initial,
                    projected,
                    target,
                    locked: row.locked,
                    priority: priority(projected, target, row.weight),
                });
            }
        }
        gaps.sort_by_key(|gap| (std::cmp::Reverse(gap.priority), gap.key));
        result.push(Season {
            gaps,
            missing_goals,
            familiarity: plan.familiarity,
            age,
            changes,
            virtual_ca,
            fit,
            maintenance: age >= 31,
            reduced_load: fragile,
            missing_context: unknown,
            retraining: year == 0 && retraining,
            remaining,
            at_potential: virtual_ca == pa,
            demanding_build,
        });
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_growth_slows_and_preserves_existing_exceptional_profiles() {
        assert_eq!(physical_slots(18, 0, false), 2);
        assert_eq!(physical_slots(18, 0, true), 1);
        assert_eq!(physical_slots(28, 1, false), 0);
        assert_eq!(physical_slots(32, 0, false), 0);
        assert_eq!(ability(Some(-9.0)), None);
        assert_eq!(ability(Some(170.5)), None);
        let mut player = RcaPlayerInput::default();
        player.attributes.insert("strength".into(), 17.0);
        assert!(high_power(&player, Some((191, 90))));
        assert!(!high_power(&player, Some((172, 70))));
        player.attributes.insert("pace".into(), 18.0);
        assert!(high_power(&player, None));
    }

    #[test]
    fn real_projection_obeys_age_locks_budget_and_pa() {
        let mut player = RcaPlayerInput {
            actual_ca: Some(130.0),
            potential_ability: Some(150.0),
            left_foot: Some(11.0),
            right_foot: Some(19.0),
            ..Default::default()
        };
        let model: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../packages/domain/src/rca-model.json"
        ))
        .unwrap();
        for key in model["archetypes"]["Striker"]["attributeWeights"]
            .as_object()
            .unwrap()
            .keys()
        {
            player.attributes.insert(key.clone(), 12.0);
        }
        player.positions.insert("ST".into(), 20.0);
        let scenario = Scenario {
            target: crate::roles::RoleTarget::new("ST", "advanced-forward", "attack").unwrap(),
            locked: vec!["finishing".to_owned()],
            overrides: Default::default(),
            benchmark: 18,
        };
        let mut context = Context {
            age: 18,
            size: Some((175, 70)),
            susceptibility: Some(6),
            budget: 8,
        };
        let run = |input: &RcaPlayerInput, ctx| project(input, &scenario, ctx, "13.3.3f359652");
        let youth = run(&player, context).unwrap();
        assert_eq!(youth.len(), 3);
        let last = &youth[2];
        assert_eq!(last.familiarity, Some(20));
        assert!(
            last.gaps
                .iter()
                .all(|g| g.projected < g.target && g.projected >= g.initial)
        );
        assert!(last.gaps.windows(2).all(|w| w[0].priority >= w[1].priority));
        assert!(
            last.gaps
                .iter()
                .any(|g| g.key == "finishing" && g.locked && g.projected == 12)
        );
        let count = youth.iter().map(|s| s.changes.len()).sum::<usize>();
        assert!((1..=8).contains(&count));
        assert_eq!(usize::from(youth[2].remaining) + count, 8);
        assert!(!youth[0].missing_context);
        assert!(!youth[0].reduced_load);
        assert!(youth.iter().all(|s| (130..=150).contains(&s.virtual_ca)));
        assert!(
            youth
                .iter()
                .flat_map(|s| &s.changes)
                .all(|&(k, a, b)| k != "finishing" && b == a + 1)
        );
        context.susceptibility = Some(19);
        let cautious = run(&player, context).unwrap();
        assert!(cautious[0].reduced_load);
        assert!(cautious[0].changes.iter().all(|(k, _, _)| !physical(k)));
        context.age = 34;
        assert!(
            run(&player, context)
                .unwrap()
                .iter()
                .all(|s| s.changes.is_empty())
        );
        context.age = 18;
        player.potential_ability = Some(130.0);
        assert!(
            run(&player, context)
                .unwrap()
                .iter()
                .all(|s| s.at_potential && s.virtual_ca == 130 && s.changes.is_empty())
        );
        player.potential_ability = Some(-9.0);
        assert!(run(&player, context).is_none());
    }
}
