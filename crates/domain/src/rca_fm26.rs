//! Calibrated FM2026 Advisory RCA evaluator (`26.3.2+2329565` / `26.3.2`).
//!
//! Reuses the 630 verified FMRTE 26 archetype attribute weights embedded in `rca-model.json`
//! (`settingsVersion: "24.4.0.35"`) paired with linear `(intercept, slope)` scaling calibrated
//! on 20,568 live single-natural-20 FM26 players (MAE 2.88–4.36 CA across all 10 archetypes).
//!
//! Strictly advisory (never authorizes uncertified automatic CA writes); `evaluate_player_rca`
//! for FM2013 and all TypeScript differential parity tests remain completely unchanged.

use crate::rca::{
    AbilitySnapshot, AutoMatchDecision, DraftCa, RcaCandidate, RcaDiagnosticReport, RcaPlayerInput,
    build_fm26_snapshot, fm26_archetype_weights, fm26_profile,
};
use std::collections::BTreeMap;

/// Supported FM2026 live builds for calibrated advisory RCA.
const FM26_SUPPORTED_BUILDS: &[&str] = &["26.3.2+2329565", "26.3.2", "26.3.2-build41"];

/// Empirically calibrated `(intercept, slope)` per FM26 archetype (n = 20,568 live players).
fn fm26_coefficients(archetype: &str) -> Option<(f64, f64)> {
    Some(match archetype {
        "AttackingMidfielderCentral" => (-96.683, 18.0658),
        "DefenderCentral" => (-99.814, 18.2850),
        "DefensiveMidfielder" => (-94.906, 17.9754),
        "FullBack" => (-99.111, 18.4386),
        "Goalkeeper" => (-100.972, 18.3245),
        "MidfielderCentral" => (-97.735, 18.1885),
        "Striker" => (-102.670, 18.5504),
        "WideMidfielder" => (-92.342, 17.8769),
        "WingBack" => (-99.526, 18.5930),
        "Winger" => (-100.927, 18.5590),
        _ => return None,
    })
}

fn valid_rating(value: Option<f64>) -> Option<u16> {
    let v = value?;
    (v.is_finite() && v.fract() == 0.0 && (1.0..=20.0).contains(&v)).then_some(v as u16)
}

fn valid_ability(value: Option<f64>) -> Option<u16> {
    let v = value?;
    (v.is_finite() && v.fract() == 0.0 && (0.0..=200.0).contains(&v)).then_some(v as u16)
}

/// Evaluates calibrated advisory RCA for a verified FM2026 build without altering FM2013 parity.
pub(crate) fn inspect_fm26_ability(player: &RcaPlayerInput, build: &str) -> AbilitySnapshot {
    let report = evaluate_fm26_rca(player, build);
    build_fm26_snapshot(player, report)
}

/// Evaluates live FM2026 draft preview alongside advisory RCA eligibility.
pub(crate) fn inspect_fm26_draft(
    player: &RcaPlayerInput,
    build: &str,
) -> (AbilitySnapshot, DraftCa) {
    let report = evaluate_fm26_rca(player, build);
    let choice = match (
        valid_ability(player.actual_ca),
        valid_ability(player.potential_ability),
        report.advisory_rca,
    ) {
        (Some(ca), Some(pa), Some(next)) if ca <= pa && next <= pa => {
            if ca == next {
                DraftCa::AlreadyMatched
            } else {
                DraftCa::Estimate(next)
            }
        }
        (Some(_), Some(_), Some(_)) => DraftCa::OutsidePotential,
        _ => DraftCa::Incomplete,
    };
    (build_fm26_snapshot(player, report), choice)
}

fn evaluate_fm26_rca(player: &RcaPlayerInput, build: &str) -> RcaDiagnosticReport {
    let profile = fm26_profile();
    if !FM26_SUPPORTED_BUILDS.contains(&build) {
        return RcaDiagnosticReport::empty(
            profile,
            "unsupported-build",
            format!("FM2026 RCA unavailable for unverified build '{build}'."),
        );
    }
    let Some(profile) = profile else {
        return RcaDiagnosticReport::empty(
            None,
            "unsupported-edition",
            "Missing FM2026 profile.".into(),
        );
    };

    // FM2026 removed Sweeper (SW); consider only the 14 supported native positions.
    let all_valid: Vec<(&'static str, u16)> = profile
        .supported_positions()
        .iter()
        .filter_map(|pos| {
            valid_rating(player.positions.get(pos.as_str()).copied()).map(|v| (pos.as_str(), v))
        })
        .collect();

    let natural: Vec<&'static str> = all_valid
        .iter()
        .filter(|(_, v)| *v == 20)
        .map(|(p, _)| *p)
        .collect();
    let accomplished: Vec<&'static str> = all_valid
        .iter()
        .filter(|(_, v)| (15..20).contains(v))
        .map(|(p, _)| *p)
        .collect();

    let (candidates, basis): (Vec<(&'static str, Option<u16>)>, &'static str) = if !natural
        .is_empty()
    {
        (
            natural.iter().map(|p| (*p, Some(20))).collect(),
            "natural-20",
        )
    } else if let Some(max) = all_valid.iter().map(|(_, v)| *v).max() {
        (
            all_valid
                .iter()
                .filter(|(_, v)| *v == max)
                .map(|(p, v)| (*p, Some(*v)))
                .collect(),
            "highest-familiarity",
        )
    } else {
        let handling = valid_rating(player.attributes.get("handling").copied());
        let finishing = valid_rating(player.attributes.get("finishing").copied());
        let likely_gk = handling.is_some_and(|h| h >= 12 && finishing.is_none_or(|f| h > f + 4));
        (
            vec![(if likely_gk { "GK" } else { "MC" }, None)],
            "default-mc",
        )
    };

    let mut evaluated: Vec<(RcaCandidate, f64)> = Vec::new();
    let mut best_cov = 0.0_f64;

    for (pos, fam) in candidates {
        let Some(archetype) = profile.archetype_for(pos) else {
            continue;
        };
        let Some((weights, wf_weight, total_weight)) = fm26_archetype_weights(archetype) else {
            continue;
        };
        let Some((intercept, slope)) = fm26_coefficients(archetype) else {
            continue;
        };

        let mut observed_weight = 0.0;
        let mut sum = 0.0;
        for (key, weight) in weights {
            if let Some(v) = valid_rating(player.attributes.get(key).copied()) {
                observed_weight += weight;
                sum += weight * f64::from(v);
            }
        }
        if let (Some(l), Some(r)) = (
            valid_rating(player.left_foot),
            valid_rating(player.right_foot),
        ) {
            observed_weight += wf_weight;
            sum += wf_weight * f64::from(l.min(r));
        }

        let cov = if total_weight > 0.0 {
            observed_weight / total_weight
        } else {
            0.0
        };
        best_cov = best_cov.max(cov);
        if cov >= 0.7 && observed_weight > 0.0 {
            let mean = sum / observed_weight;
            let advisory = (intercept + slope * mean).round().clamp(1.0, 200.0) as u16;
            evaluated.push((
                RcaCandidate {
                    position: pos,
                    familiarity: fam,
                    archetype,
                    weighted_mean: (mean * 10_000.0).round() / 10_000.0,
                    observed_weight,
                    raw_weighted_sum: (sum * 100.0).round() / 100.0,
                    advisory_rca: advisory,
                    is_fallback_mapping: false,
                },
                cov,
            ));
        }
    }

    let mut report = RcaDiagnosticReport::empty(
        Some(profile),
        "insufficient-attributes",
        "Insufficient observed 1–20 attributes (<70% weight coverage) to compute FM2026 advisory RCA."
            .into(),
    );
    report.position_selection_basis = basis;
    report.natural_positions = natural;
    report.accomplished_positions = accomplished;
    report.observed_weight_coverage = best_cov;

    evaluated.sort_by(|(a, _), (b, _)| {
        b.advisory_rca
            .cmp(&a.advisory_rca)
            .then_with(|| b.weighted_mean.total_cmp(&a.weighted_mean))
            .then_with(|| a.position.cmp(b.position))
    });

    let Some((winner, cov)) = evaluated.first() else {
        return report;
    };
    report.status = "evaluated";
    report.selected_position = Some(winner.position);
    report.selected_archetype = Some(winner.archetype);
    report.observed_weight_coverage = *cov;
    report.weighted_mean_rating = Some(winner.weighted_mean);
    report.raw_weighted_sum = Some(winner.raw_weighted_sum);
    report.advisory_rca = Some(winner.advisory_rca);
    report.ca_minus_advisory_rca =
        valid_ability(player.actual_ca).map(|c| i32::from(c) - i32::from(winner.advisory_rca));
    report.pa_minus_advisory_rca = valid_ability(player.potential_ability)
        .map(|p| i32::from(p) - i32::from(winner.advisory_rca));
    report.exceeds_potential_ability = report.pa_minus_advisory_rca.is_some_and(|d| d < 0);
    report.group_weighted_totals = Some(BTreeMap::new());
    report.auto_match_decision = AutoMatchDecision::unverified_fm26();
    report.provenance_summary = format!(
        "FM2026 calibrated advisory RCA ({build}, FMRTE 26 weights, MAE 2.9–4.4 CA). Not certified for automatic write."
    );
    report.candidate_scores = evaluated.into_iter().map(|(c, _)| c).collect();
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_outfield(ca: f64, pos: &str, rating_val: f64) -> RcaPlayerInput {
        let keys = [
            "crossing",
            "dribbling",
            "finishing",
            "firstTouch",
            "heading",
            "longShots",
            "marking",
            "passing",
            "tackling",
            "technique",
            "anticipation",
            "composure",
            "concentration",
            "decisions",
            "offTheBall",
            "positioning",
            "teamwork",
            "vision",
            "workRate",
            "acceleration",
            "agility",
            "balance",
            "jumpingReach",
            "pace",
            "stamina",
            "strength",
        ];
        RcaPlayerInput {
            attributes: keys
                .into_iter()
                .map(|k| (k.to_owned(), rating_val))
                .collect(),
            positions: BTreeMap::from([
                (pos.to_owned(), 20.0),
                ("SW".to_owned(), 1.0), // SW present in 15-slot array must not reject FM26!
            ]),
            left_foot: Some(12.0),
            right_foot: Some(20.0),
            actual_ca: Some(ca),
            potential_ability: Some(180.0),
        }
    }

    #[test]
    fn computes_fm26_advisory_rca_even_when_sw_slot_present() {
        let input = sample_outfield(150.0, "ST", 14.0);
        let snap = inspect_fm26_ability(&input, "26.3.2+2329565");
        assert_eq!(snap.rca_diagnostics.status, "evaluated");
        assert_eq!(snap.rca_diagnostics.selected_position, Some("ST"));
        let rca = snap.advisory_rca.expect("FM26 advisory RCA");
        assert!(
            (140..=165).contains(&rca),
            "expected realistic RCA near 150, got {rca}"
        );
        assert!(!snap.auto_match_available);
    }

    #[test]
    fn rejects_unknown_fm26_build_fail_closed() {
        let input = sample_outfield(150.0, "MC", 14.0);
        let snap = inspect_fm26_ability(&input, "26.9.9-unknown");
        assert_eq!(snap.advisory_rca, None);
        assert_eq!(snap.rca_diagnostics.status, "unsupported-build");
    }
}
