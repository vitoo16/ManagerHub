//! Realistic FM2013 Peak CA = PA attribute growth planner.
//!
//! Instead of naively setting `CA = PA` (which leaves FM2013's background rebalancer to
//! spray random attribute points over subsequent weeks) or flat-boosting every attribute
//! equally, this planner distributes attribute improvements strictly along the player's
//! natural FM2013 RCA position weights while preserving their existing playing archetype.

use crate::rca::{self, RcaPlayerInput};
use std::collections::BTreeMap;

/// Planned peak attribute upgrades plus target CA (`PA`) for a player with `CA < PA`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeakAttributePlan {
    pub current_ca: u16,
    pub target_ca: u16,
    pub starting_rca: u16,
    pub projected_rca: u16,
    pub selected_position: &'static str,
    /// `(domain_attribute_key, old_value, new_value)` for every attribute increased.
    pub attribute_deltas: Vec<(String, u8, u8)>,
}

/// Realistic per-attribute soft growth cap given a player's current rating (`1..=20`).
/// Weak off-profile traits (e.g. a centre-back's Finishing = 4) stay grounded while core
/// attributes (10..=15) have realistic prime-year upside.
const fn initial_soft_cap(initial: u8) -> u8 {
    match initial {
        0..=5 => 2,
        6..=9 => 4,
        10..=14 => 6,
        _ => 20,
    }
}

/// Compute a realistic FM2013 peak-development attribute plan that lifts both `CA` to `PA`
/// and position-weighted playing attributes so `advisory_rca` tracks `PA` naturally.
///
/// Returns `None` when `CA >= PA`, ability is invalid, or FM2013 RCA inputs are unavailable.
#[must_use]
pub fn plan_realistic_peak_attributes(
    player: &RcaPlayerInput,
    build: &str,
) -> Option<PeakAttributePlan> {
    plan_realistic_peak_attributes_for_edition(player, "FM2013", build)
}

/// Edition-aware realistic Peak CA = PA attribute planner (`"FM2013"` and `"FM2026"`).
///
/// Uses the verified 630-weight position archetype catalogue shared by FM2013 and FM2026.
#[must_use]
pub fn plan_realistic_peak_attributes_for_edition(
    player: &RcaPlayerInput,
    edition: &str,
    build: &str,
) -> Option<PeakAttributePlan> {
    let current_ca = player
        .actual_ca
        .filter(|v| v.fract() == 0.0 && (1.0..=200.0).contains(v))
        .map(|v| v as u16)?;
    let target_ca = player
        .potential_ability
        .filter(|v| v.fract() == 0.0 && (1.0..=200.0).contains(v))
        .map(|v| v as u16)?;
    if current_ca >= target_ca {
        return None;
    }

    // For FM2026, map the player's 14-position profile through the verified 630-weight
    // archetype model (dropping unused SW) so Peak CA = PA works identically on FM26.
    let (selected_position, archetype, starting_rca) = if edition == "FM2026" || edition == "FM26" {
        let mut normalized = player.clone();
        normalized.positions.remove("SW");
        let report =
            rca::evaluate_player_rca(&normalized, Some("FM2013"), Some("13.3.3f359652"), None);
        (
            report.selected_position?,
            report.selected_archetype?,
            report.advisory_rca?,
        )
    } else {
        let report = rca::evaluate_player_rca(player, Some("FM2013"), Some(build), None);
        (
            report.selected_position?,
            report.selected_archetype?,
            report.advisory_rca?,
        )
    };
    let (weights, weaker_foot_weight, intercept, slope) =
        rca::fm2013_archetype_weights_and_coeffs(archetype)?;

    // Gather observed positive-weight attributes for the player's natural FM2013 archetype.
    let mut initial_vals: BTreeMap<String, u8> = BTreeMap::new();
    let mut current_vals: BTreeMap<String, u8> = BTreeMap::new();
    let mut observed_weight = 0.0_f64;
    let mut weighted_sum = 0.0_f64;

    for (key, &weight) in weights {
        if let Some(val) = player
            .attributes
            .get(key)
            .copied()
            .filter(|v| v.fract() == 0.0 && (1.0..=20.0).contains(v))
            .map(|v| v as u8)
        {
            observed_weight += weight;
            weighted_sum += weight * f64::from(val);
            if weight > 0.0 {
                initial_vals.insert(key.clone(), val);
                current_vals.insert(key.clone(), val);
            }
        }
    }

    // Include weaker foot in the denominator/sum exactly like `rca::score`, without mutating feet.
    if let (Some(l), Some(r)) = (
        player
            .left_foot
            .filter(|v| v.fract() == 0.0 && (1.0..=20.0).contains(v)),
        player
            .right_foot
            .filter(|v| v.fract() == 0.0 && (1.0..=20.0).contains(v)),
    ) {
        observed_weight += weaker_foot_weight;
        weighted_sum += weaker_foot_weight * l.min(r);
    }

    if observed_weight <= 0.0 || current_vals.is_empty() {
        return None;
    }

    let eval_rca = |sum: f64| -> u16 {
        let mean = sum / observed_weight;
        (intercept + slope * mean).round().clamp(1.0, 200.0) as u16
    };

    // If attributes ALREADY exceed or equal PA, only CA catches up — never over-inflate past PA.
    let mut projected_rca = eval_rca(weighted_sum);
    let mut cap_relaxation: u8 = 0;
    let mut guard_steps = 0usize;

    while projected_rca < target_ca && guard_steps < 500 {
        guard_steps += 1;
        let remaining_rca = f64::from(target_ca - projected_rca);

        let mut best_key: Option<String> = None;
        let mut best_score = f64::NEG_INFINITY;

        for (key, &cur) in &current_vals {
            if cur >= 20 {
                continue;
            }
            let init = initial_vals[key];
            let gain = cur - init;
            let allowed_gain = initial_soft_cap(init).saturating_add(cap_relaxation);
            if gain >= allowed_gain {
                continue;
            }
            let weight = weights[key];
            let step_rca = (weight / observed_weight) * slope;

            // Avoid big overshoot when only 1-2 RCA points remain.
            if remaining_rca <= 2.5 && step_rca > remaining_rca + 1.5 {
                continue;
            }

            // Preserve the player's football archetype while maintaining smooth bell-curve growth.
            let affinity = 0.55 + 0.45 * (f64::from(init) / 20.0);
            let diminishing = 1.0 / (1.0 + 0.42 * f64::from(gain));
            let saturation = if cur >= 18 {
                0.42
            } else if cur >= 16 {
                0.72
            } else {
                1.0
            };
            let score = weight * affinity * diminishing * saturation;

            let tie_break = score.total_cmp(&best_score);
            if tie_break == std::cmp::Ordering::Greater
                || (tie_break == std::cmp::Ordering::Equal
                    && best_key.as_ref().is_some_and(|prev| key < prev))
            {
                best_score = score;
                best_key = Some(key.clone());
            }
        }

        if let Some(key) = best_key {
            let weight = weights[&key];
            let next_sum = weighted_sum + weight;
            let next_rca = eval_rca(next_sum);
            // Stop if this single step would overshoot PA further than staying at current RCA.
            if next_rca > target_ca && (next_rca - target_ca) > (target_ca - projected_rca) {
                break;
            }
            *current_vals.get_mut(&key).expect("key exists") += 1;
            weighted_sum = next_sum;
            projected_rca = next_rca;
        } else if cap_relaxation < 14 {
            // Extreme wonderkid growth (e.g. CA 80 -> PA 190): smoothly widen cap by +2 per pass.
            cap_relaxation += 2;
        } else {
            break;
        }
    }

    let mut attribute_deltas: Vec<(String, u8, u8)> = current_vals
        .into_iter()
        .filter_map(|(key, new_val)| {
            let old_val = initial_vals[&key];
            (new_val > old_val).then_some((key, old_val, new_val))
        })
        .collect();
    attribute_deltas.sort_by(|a, b| (b.2 - b.1).cmp(&(a.2 - a.1)).then_with(|| a.0.cmp(&b.0)));

    Some(PeakAttributePlan {
        current_ca,
        target_ca,
        starting_rca,
        projected_rca,
        selected_position,
        attribute_deltas,
    })
}

#[cfg(test)]
mod tests {
    use super::plan_realistic_peak_attributes;
    use crate::rca::RcaPlayerInput;
    use std::collections::BTreeMap;

    fn sample_outfield_striker(ca: f64, pa: f64) -> RcaPlayerInput {
        let mut attributes = BTreeMap::new();
        for (k, v) in [
            ("corners", 6.0),
            ("crossing", 9.0),
            ("dribbling", 12.0),
            ("finishing", 13.0),
            ("firstTouch", 12.0),
            ("freeKickTaking", 7.0),
            ("heading", 11.0),
            ("longShots", 9.0),
            ("longThrows", 4.0),
            ("marking", 4.0),
            ("passing", 10.0),
            ("penaltyTaking", 11.0),
            ("tackling", 5.0),
            ("technique", 12.0),
            ("aggression", 10.0),
            ("anticipation", 12.0),
            ("bravery", 10.0),
            ("composure", 12.0),
            ("concentration", 10.0),
            ("vision", 10.0),
            ("decisions", 11.0),
            ("determination", 14.0),
            ("flair", 13.0),
            ("leadership", 8.0),
            ("offTheBall", 13.0),
            ("positioning", 6.0),
            ("teamwork", 10.0),
            ("workRate", 11.0),
            ("acceleration", 14.0),
            ("agility", 13.0),
            ("balance", 11.0),
            ("jumpingReach", 10.0),
            ("naturalFitness", 12.0),
            ("pace", 14.0),
            ("stamina", 11.0),
            ("strength", 10.0),
            ("handling", 2.0),
            ("reflexes", 2.0),
            ("oneOnOnes", 2.0),
            ("aerialReach", 2.0),
            ("commandOfArea", 2.0),
            ("communication", 2.0),
            ("eccentricity", 2.0),
            ("kicking", 2.0),
            ("rushingOut", 2.0),
            ("tendencyToPunch", 2.0),
            ("throwing", 2.0),
        ] {
            attributes.insert(k.to_owned(), v);
        }
        let mut positions = BTreeMap::new();
        for code in [
            "GK", "SW", "DL", "DC", "DR", "WBL", "WBR", "DM", "ML", "MC", "MR", "AML", "AMC",
            "AMR", "ST",
        ] {
            positions.insert(code.to_owned(), if code == "ST" { 20.0 } else { 0.0 });
        }
        RcaPlayerInput {
            attributes,
            positions,
            left_foot: Some(10.0),
            right_foot: Some(20.0),
            actual_ca: Some(ca),
            potential_ability: Some(pa),
        }
    }

    #[test]
    fn striker_peak_growth_tracks_pa_and_never_touches_gk_or_zero_cost_stats() {
        let player = sample_outfield_striker(120.0, 165.0);
        let plan =
            plan_realistic_peak_attributes(&player, "13.3.3f359652").expect("valid peak plan");

        assert_eq!(plan.selected_position, "ST");
        assert_eq!(plan.target_ca, 165);
        assert!(
            plan.projected_rca.abs_diff(165) <= 2,
            "projected RCA {} should closely match PA 165",
            plan.projected_rca
        );
        assert!(!plan.attribute_deltas.is_empty());

        for (key, old_val, new_val) in &plan.attribute_deltas {
            assert!(new_val > old_val && *new_val <= 20);
            // Zero-cost / GK attributes must never be touched for a striker.
            assert!(
                !matches!(
                    key.as_str(),
                    "handling"
                        | "reflexes"
                        | "oneOnOnes"
                        | "aerialReach"
                        | "determination"
                        | "flair"
                        | "naturalFitness"
                ),
                "unexpected attribute boosted for striker: {key}"
            );
        }

        // Core striker strengths (finishing/acceleration/pace/offTheBall) should lead growth.
        let boosted: BTreeMap<&str, u8> = plan
            .attribute_deltas
            .iter()
            .map(|(k, old, new)| (k.as_str(), new - old))
            .collect();
        assert!(boosted.get("finishing").copied().unwrap_or(0) >= 2);
        assert!(boosted.get("marking").copied().unwrap_or(0) <= 2);
    }

    #[test]
    fn goalkeeper_peak_growth_never_boosts_outfield_finishing_or_crossing() {
        let mut gk = sample_outfield_striker(110.0, 155.0);
        gk.positions.insert("ST".to_owned(), 0.0);
        gk.positions.insert("GK".to_owned(), 20.0);
        for k in [
            "handling",
            "reflexes",
            "oneOnOnes",
            "aerialReach",
            "commandOfArea",
            "communication",
            "kicking",
            "rushingOut",
            "throwing",
        ] {
            gk.attributes.insert(k.to_owned(), 12.0);
        }
        gk.attributes.insert("finishing".to_owned(), 2.0);
        gk.attributes.insert("crossing".to_owned(), 2.0);

        let plan = plan_realistic_peak_attributes(&gk, "13.3.3f359652").expect("valid gk plan");
        assert_eq!(plan.selected_position, "GK");
        assert!(plan.projected_rca.abs_diff(155) <= 2);
        for (key, _, _) in &plan.attribute_deltas {
            assert!(
                !matches!(
                    key.as_str(),
                    "finishing" | "crossing" | "dribbling" | "marking" | "tackling" | "longShots"
                ),
                "GK must never receive outfield attribute boost: {key}"
            );
        }
    }

    #[test]
    fn returns_none_when_already_at_or_above_pa() {
        let maxed = sample_outfield_striker(165.0, 165.0);
        assert!(plan_realistic_peak_attributes(&maxed, "13.3.3f359652").is_none());
    }
}
