//! FM-Arena inspired Match Engine Meta Score (`0..=100`) and CA Efficiency Gap analysis.
//!
//! Pure, edition-agnostic (`FM2013` & `FM2026`) calculation highlighting players whose
//! physical + decision-speed match-engine profile overperforms or underperforms their raw CA.

/// Classification comparing a player's match-engine Meta Score against their CA baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetaTier {
    /// Exceptional match-engine profile (`score >= 82`, or `score >= 76 && gap >= +6`).
    MetaMonster,
    /// Significantly outperforms CA expectation (`gap >= +5`).
    Overperformer,
    /// Matches expected CA efficiency (`-4..=+4`).
    Balanced,
    /// Raw CA inflated by lower-impact attributes (`gap <= -5`).
    CaBloat,
}

impl MetaTier {
    pub const fn label_en(self) -> &'static str {
        match self {
            Self::MetaMonster => "Meta Monster",
            Self::Overperformer => "Overperformer",
            Self::Balanced => "Balanced",
            Self::CaBloat => "CA Bloat",
        }
    }

    pub const fn label_vi(self) -> &'static str {
        match self {
            Self::MetaMonster => "Quái vật Meta",
            Self::Overperformer => "Vượt chuẩn CA",
            Self::Balanced => "Cân bằng",
            Self::CaBloat => "CA ảo",
        }
    }
}

/// Result of evaluating a player's match-engine Meta Score.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetaScoreReport {
    /// Weighted match-engine Meta Score (`0..=100`).
    pub score: u8,
    /// Expected Meta Score baseline for the player's current CA (when CA is available).
    pub expected_from_ca: Option<u8>,
    /// `score - expected_from_ca` (positive = overperforms CA, negative = CA bloat).
    pub efficiency_gap: Option<i16>,
    /// Human-readable efficiency tier.
    pub tier: MetaTier,
}

const OUTFIELD_META_WEIGHTS: &[(&str, f32)] = &[
    // Tier S: Physical pace dominance in FM Match Engine
    ("pace", 3.0),
    ("acceleration", 3.0),
    // Tier A: Core athleticism & decision speed
    ("jumping", 2.2),
    ("stamina", 2.2),
    ("agility", 2.2),
    ("balance", 2.2),
    ("anticipation", 2.2),
    ("decisions", 2.2),
    // Tier B: Composure, duels & technical control under pressure
    ("strength", 1.6),
    ("concentration", 1.6),
    ("composure", 1.6),
    ("workrate", 1.6),
    ("dribbling", 1.6),
    ("firstTouch", 1.6),
    // Tier C: Tactical positioning & end-product
    ("offTheBall", 1.0),
    ("positioning", 1.0),
    ("passing", 1.0),
    ("tackling", 1.0),
    ("finishing", 1.0),
    ("technique", 1.0),
];

const GK_META_WEIGHTS: &[(&str, f32)] = &[
    // Tier S: Shot-stopping & 1v1 dominance
    ("reflexes", 3.0),
    ("agility", 3.0),
    ("oneOnOnes", 2.8),
    // Tier A: Box control & consistency
    ("aerialAbility", 2.2),
    ("handling", 2.2),
    ("commandOfArea", 2.2),
    ("positioning", 2.2),
    ("concentration", 2.2),
    ("anticipation", 2.0),
    // Tier B: Sweeping & distribution
    ("decisions", 1.6),
    ("composure", 1.6),
    ("jumping", 1.5),
    ("acceleration", 1.5),
    ("kicking", 1.2),
    ("throwing", 1.0),
];

/// Calibrated expected Meta Score baseline for a given Current Ability (`1..=200`).
#[must_use]
pub fn expected_meta_from_ca(ca: i16) -> Option<u8> {
    if ca <= 0 {
        return None;
    }
    let expected = (f32::from(ca) - 28.0) * 0.56 + 12.0;
    Some(expected.round().clamp(15.0, 92.0) as u8)
}

/// Computes FM-Arena Match Engine Meta Score (`0..=100`) and CA efficiency gap.
///
/// Requires at least 60% of the weight table to be observed (`1..=20`) so incomplete profiles
/// never invent misleading scores.
#[must_use]
pub fn compute_meta_score(
    is_goalkeeper: bool,
    ca: Option<i16>,
    mut get_attr: impl FnMut(&str) -> Option<u8>,
) -> Option<MetaScoreReport> {
    let table = if is_goalkeeper {
        GK_META_WEIGHTS
    } else {
        OUTFIELD_META_WEIGHTS
    };
    let total_weight: f32 = table.iter().map(|(_, w)| *w).sum();
    let mut observed_weight = 0.0_f32;
    let mut weighted_sum = 0.0_f32;

    for &(key, weight) in table {
        if let Some(v) = get_attr(key).filter(|&v| (1..=20).contains(&v)) {
            observed_weight += weight;
            weighted_sum += weight * ((f32::from(v) - 1.0) / 19.0);
        }
    }
    if observed_weight < total_weight * 0.60 {
        return None;
    }

    let score = ((weighted_sum / observed_weight) * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8;
    let expected_from_ca = ca.and_then(expected_meta_from_ca);
    let efficiency_gap = expected_from_ca.map(|exp| i16::from(score) - i16::from(exp));
    let tier = classify_meta_tier(score, efficiency_gap);

    Some(MetaScoreReport {
        score,
        expected_from_ca,
        efficiency_gap,
        tier,
    })
}

fn classify_meta_tier(score: u8, gap: Option<i16>) -> MetaTier {
    if score >= 82 || (score >= 76 && gap.is_some_and(|g| g >= 6)) {
        MetaTier::MetaMonster
    } else if let Some(g) = gap {
        if g >= 5 {
            MetaTier::Overperformer
        } else if g <= -5 {
            MetaTier::CaBloat
        } else {
            MetaTier::Balanced
        }
    } else if score >= 72 {
        MetaTier::Overperformer
    } else {
        MetaTier::Balanced
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn fast_physical_monster_scores_as_meta_monster_overperforming_ca() {
        let mut attrs = BTreeMap::new();
        for &(k, _) in OUTFIELD_META_WEIGHTS {
            attrs.insert(k, 16u8);
        }
        attrs.insert("pace", 19);
        attrs.insert("acceleration", 19);
        attrs.insert("jumping", 17);
        attrs.insert("agility", 18);
        let rep = compute_meta_score(false, Some(140), |k| attrs.get(k).copied()).unwrap();
        assert!(rep.score >= 82, "got {}", rep.score);
        assert_eq!(rep.tier, MetaTier::MetaMonster);
        assert!(rep.efficiency_gap.unwrap() >= 5);
    }

    #[test]
    fn slow_high_ca_player_is_flagged_as_ca_bloat() {
        let mut attrs = BTreeMap::new();
        for &(k, _) in OUTFIELD_META_WEIGHTS {
            attrs.insert(k, 11u8);
        }
        attrs.insert("pace", 8);
        attrs.insert("acceleration", 8);
        attrs.insert("agility", 9);
        let rep = compute_meta_score(false, Some(160), |k| attrs.get(k).copied()).unwrap();
        assert_eq!(rep.tier, MetaTier::CaBloat);
        assert!(rep.efficiency_gap.unwrap() <= -10);
    }

    #[test]
    fn goalkeeper_uses_dedicated_gk_meta_weights() {
        let mut attrs = BTreeMap::new();
        for &(k, _) in GK_META_WEIGHTS {
            attrs.insert(k, 16u8);
        }
        attrs.insert("reflexes", 19);
        attrs.insert("agility", 18);
        attrs.insert("oneOnOnes", 19);
        let rep = compute_meta_score(true, Some(150), |k| attrs.get(k).copied()).unwrap();
        assert!(rep.score >= 82, "gk got {}", rep.score);
        assert_eq!(rep.tier, MetaTier::MetaMonster);
    }

    #[test]
    fn missing_attributes_fail_closed_with_none() {
        assert!(compute_meta_score(false, Some(150), |_| None).is_none());
    }
}
