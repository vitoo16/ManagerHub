//! Edition-scoped advisory RCA. This module cannot authorize or perform CA/PA writes.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RcaProfile {
    pub profile_id: String,
    pub edition: String,
    supported_builds: Vec<String>,
    settings_version: String,
    weight_status: String,
    formula_status: String,
    compatibility_status: String,
    certified_for_auto_match: bool,
    positions_supported: Vec<String>,
    position_archetype_map: BTreeMap<String, String>,
    position_fallback_notes: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Archetype {
    weaker_foot_weight: f64,
    attribute_weights: BTreeMap<String, f64>,
}

impl Archetype {
    fn total_weight(&self) -> f64 {
        self.attribute_weights.values().sum::<f64>() + self.weaker_foot_weight
    }
}

#[derive(Deserialize)]
struct Coefficients {
    intercept: f64,
    slope: f64,
}

#[derive(Deserialize)]
struct PositionZeros {
    goalkeeper: Vec<String>,
    outfield: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Model {
    profiles: BTreeMap<String, RcaProfile>,
    fm2013_coefficients: BTreeMap<String, Coefficients>,
    archetypes: BTreeMap<String, Archetype>,
    attribute_groups: BTreeMap<String, String>,
    zero_cost_visible_attributes: Vec<String>,
    zero_cost_hidden_traits: Vec<String>,
    zero_cost_personality_traits: Vec<String>,
    position_zero_attributes: PositionZeros,
}

fn model() -> &'static Model {
    static MODEL: OnceLock<Model> = OnceLock::new();
    MODEL.get_or_init(|| {
        serde_json::from_str(include_str!("../../../packages/domain/src/rca-model.json"))
            .expect("Embedded RCA model must be valid")
    })
}

fn profile(edition: Option<&str>) -> Option<&'static RcaProfile> {
    let edition = edition?;
    model()
        .profiles
        .get(if edition == "FM26" { "FM2026" } else { edition })
}

pub(crate) fn fm2013_archetype_weights_and_coeffs(
    archetype: &str,
) -> Option<(&'static BTreeMap<String, f64>, f64, f64, f64)> {
    let m = model();
    let spec = m.archetypes.get(archetype)?;
    let coeff = m.fm2013_coefficients.get(archetype)?;
    Some((
        &spec.attribute_weights,
        spec.weaker_foot_weight,
        coeff.intercept,
        coeff.slope,
    ))
}

fn reference_weight(archetype: &str, key: &str) -> Option<f64> {
    let model = model();
    model.archetypes[archetype]
        .attribute_weights
        .get(key)
        .copied()
        .or_else(|| {
            let zeros = if archetype == "Goalkeeper" {
                &model.position_zero_attributes.goalkeeper
            } else {
                &model.position_zero_attributes.outfield
            };
            (model
                .zero_cost_visible_attributes
                .iter()
                .chain(zeros)
                .any(|value| value == key))
            .then_some(0.0)
        })
}

/// Position CA-cost weights, which are not tactical-role demand weights.
pub fn attribute_weight(
    position: &str,
    attribute: &str,
    edition: Option<&str>,
    build: Option<&str>,
) -> Option<f64> {
    let profile = profile(edition)?;
    if !profile
        .supported_builds
        .iter()
        .any(|item| Some(item.as_str()) == build)
        || !profile
            .positions_supported
            .iter()
            .any(|item| item == position)
    {
        return None;
    }
    reference_weight(profile.position_archetype_map.get(position)?, attribute)
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct RcaPlayerInput {
    pub attributes: BTreeMap<String, f64>,
    pub positions: BTreeMap<String, f64>,
    pub left_foot: Option<f64>,
    pub right_foot: Option<f64>,
    pub actual_ca: Option<f64>,
    pub potential_ability: Option<f64>,
}

fn valid_integer(value: Option<f64>, max: u16) -> Option<u16> {
    value
        .filter(|value| value.fract() == 0.0 && (1.0..=f64::from(max)).contains(value))
        .map(|value| value as u16)
}

fn rating(value: Option<f64>) -> Option<u16> {
    valid_integer(value, 20)
}

pub fn remaining_potential(player: &RcaPlayerInput) -> Option<i32> {
    Some(
        i32::from(valid_integer(player.potential_ability, 200)?)
            - i32::from(valid_integer(player.actual_ca, 200)?),
    )
}

// Match ECMAScript toFixed for non-negative diagnostic values, including exact ties.
// If multiplication rounded to a half, use the residual to distinguish a true tie from a value just below it.
fn decimal(value: f64, places: i32) -> f64 {
    let factor = 10_f64.powi(places);
    let scaled = value * factor;
    let rounded = if scaled.fract() == 0.5 && value.mul_add(factor, -scaled) < 0.0 {
        scaled.floor()
    } else {
        scaled.round()
    };
    rounded / factor
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RcaFootDiagnostics {
    pub left_foot: Option<u16>,
    pub right_foot: Option<u16>,
    pub preferred_foot: &'static str,
    pub preferred_foot_rating: Option<u16>,
    pub weaker_foot_rating: Option<u16>,
    pub is_two_footed: Option<bool>,
    pub weaker_foot_weight: f64,
    pub weighted_points: Option<f64>,
    pub marginal_advisory_ca_per_step: Option<f64>,
}

fn foot_diagnostics(
    player: &RcaPlayerInput,
    weight: f64,
    slope: f64,
    denominator: f64,
) -> RcaFootDiagnostics {
    let left = rating(player.left_foot);
    let right = rating(player.right_foot);
    let mut result = RcaFootDiagnostics {
        left_foot: left,
        right_foot: right,
        preferred_foot: "unknown",
        preferred_foot_rating: None,
        weaker_foot_rating: None,
        is_two_footed: None,
        weaker_foot_weight: weight,
        weighted_points: None,
        marginal_advisory_ca_per_step: None,
    };
    if let (Some(left), Some(right)) = (left, right) {
        let two_footed = left >= 15 && right >= 15;
        let weaker = left.min(right);
        result.preferred_foot = if left == right || (two_footed && left.abs_diff(right) <= 2) {
            "both"
        } else if left > right {
            "left"
        } else {
            "right"
        };
        result.preferred_foot_rating = Some(left.max(right));
        result.weaker_foot_rating = Some(weaker);
        result.is_two_footed = Some(two_footed);
        result.weighted_points = Some(decimal(weight * f64::from(weaker), 3));
        result.marginal_advisory_ca_per_step = Some(decimal(weight / denominator * slope, 3));
    }
    result
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RcaAttributeRow {
    pub key: &'static str,
    pub group: &'static str,
    pub value: Option<u16>,
    pub weight: Option<f64>,
    pub zero_cost: Option<bool>,
    pub weighted_points: Option<f64>,
    pub marginal_advisory_ca_per_step: Option<f64>,
}

fn attribute_diagnostics(
    player: &RcaPlayerInput,
    archetype: &str,
    denominator: f64,
    slope: f64,
) -> Vec<RcaAttributeRow> {
    let mut rows: Vec<_> = model()
        .attribute_groups
        .iter()
        .map(|(key, group)| {
            let value = rating(player.attributes.get(key).copied());
            let weight = reference_weight(archetype, key);
            RcaAttributeRow {
                key,
                group,
                value,
                weight,
                zero_cost: weight.map(|w| w == 0.0),
                weighted_points: value.zip(weight).map(|(v, w)| decimal(f64::from(v) * w, 2)),
                marginal_advisory_ca_per_step: value
                    .zip(weight)
                    .map(|(_, w)| decimal(w / denominator * slope, 3)),
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.weight
            .unwrap_or(-1.0)
            .total_cmp(&a.weight.unwrap_or(-1.0))
            .then_with(|| a.key.cmp(b.key))
    });
    rows
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RcaCandidate {
    pub position: &'static str,
    pub familiarity: Option<u16>,
    pub archetype: &'static str,
    pub weighted_mean: f64,
    pub observed_weight: f64,
    pub raw_weighted_sum: f64,
    pub advisory_rca: u16,
    pub is_fallback_mapping: bool,
}

type GroupTotals = BTreeMap<&'static str, f64>;

struct Attempt {
    candidate: Option<RcaCandidate>,
    coverage: f64,
    groups: GroupTotals,
}

fn score(
    player: &RcaPlayerInput,
    position: &'static str,
    familiarity: Option<u16>,
    profile: &'static RcaProfile,
) -> Attempt {
    let archetype = profile.position_archetype_map[position].as_str();
    let spec = &model().archetypes[archetype];
    let mut groups = BTreeMap::from([
        ("Technical", 0.0),
        ("Mental", 0.0),
        ("Physical", 0.0),
        ("Goalkeeping", 0.0),
        ("WeakerFoot", 0.0),
    ]);
    let mut observed_weight = 0.0;
    let mut sum = 0.0;
    for (key, weight) in &spec.attribute_weights {
        if let Some(value) = rating(player.attributes.get(key).copied()) {
            observed_weight += weight;
            let points = weight * f64::from(value);
            sum += points;
            *groups
                .get_mut(model().attribute_groups[key].as_str())
                .expect("Known RCA group") += points;
        }
    }
    if let (Some(left), Some(right)) = (rating(player.left_foot), rating(player.right_foot)) {
        let points = spec.weaker_foot_weight * f64::from(left.min(right));
        observed_weight += spec.weaker_foot_weight;
        sum += points;
        *groups.get_mut("WeakerFoot").expect("Defined group") = points;
    }
    let coverage = observed_weight / spec.total_weight();
    let candidate = (coverage >= 0.7).then(|| {
        let mean = sum / observed_weight;
        let coefficients = &model().fm2013_coefficients[archetype];
        RcaCandidate {
            position,
            familiarity,
            archetype,
            weighted_mean: decimal(mean, 4),
            observed_weight,
            raw_weighted_sum: decimal(sum, 2),
            advisory_rca: (coefficients.intercept + coefficients.slope * mean)
                .round()
                .clamp(1.0, 200.0) as u16,
            is_fallback_mapping: profile.position_fallback_notes.contains_key(position),
        }
    });
    Attempt {
        candidate,
        coverage,
        groups,
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoMatchDecision {
    allowed: bool,
    next_ca: Option<u16>,
    preserves_pa: bool,
    reason: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RcaDiagnosticReport {
    pub status: &'static str,
    pub profile: Option<&'static RcaProfile>,
    pub selected_position: Option<&'static str>,
    pub selected_archetype: Option<&'static str>,
    pub position_selection_basis: &'static str,
    pub natural_positions: Vec<&'static str>,
    pub accomplished_positions: Vec<&'static str>,
    pub multi_position_penalty_note: Option<String>,
    pub candidate_scores: Vec<RcaCandidate>,
    pub observed_weight_coverage: f64,
    pub weighted_mean_rating: Option<f64>,
    pub raw_weighted_sum: Option<f64>,
    pub total_archetype_weight: Option<f64>,
    pub advisory_rca: Option<u16>,
    pub ca_minus_advisory_rca: Option<i32>,
    pub pa_minus_advisory_rca: Option<i32>,
    pub exceeds_potential_ability: bool,
    pub foot: Option<RcaFootDiagnostics>,
    pub group_weighted_totals: Option<GroupTotals>,
    pub attribute_rows: Vec<RcaAttributeRow>,
    pub zero_cost_visible_attributes: &'static [String],
    pub zero_cost_hidden_traits: &'static [String],
    pub zero_cost_personality_traits: &'static [String],
    pub auto_match_decision: AutoMatchDecision,
    pub provenance_summary: String,
}

impl RcaDiagnosticReport {
    fn empty(
        profile: Option<&'static RcaProfile>,
        status: &'static str,
        provenance: String,
    ) -> Self {
        Self {
            status,
            profile,
            selected_position: None,
            selected_archetype: None,
            position_selection_basis: "none",
            natural_positions: Vec::new(),
            accomplished_positions: Vec::new(),
            multi_position_penalty_note: None,
            candidate_scores: Vec::new(),
            observed_weight_coverage: 0.0,
            weighted_mean_rating: None,
            raw_weighted_sum: None,
            total_archetype_weight: None,
            advisory_rca: None,
            ca_minus_advisory_rca: None,
            pa_minus_advisory_rca: None,
            exceeds_potential_ability: false,
            foot: None,
            group_weighted_totals: None,
            attribute_rows: Vec::new(),
            zero_cost_visible_attributes: &[],
            zero_cost_hidden_traits: &[],
            zero_cost_personality_traits: &[],
            auto_match_decision: AutoMatchDecision {
                allowed: false,
                next_ca: None,
                preserves_pa: true,
                reason: status,
            },
            provenance_summary: provenance,
        }
    }
}

fn unavailable(
    player: &RcaPlayerInput,
    edition: Option<&str>,
    build: Option<&str>,
    target: Option<&str>,
    profile: Option<&RcaProfile>,
) -> Option<&'static str> {
    if edition.is_none_or(str::is_empty) {
        return Some("unknown-edition");
    }
    let Some(profile) = profile else {
        return Some("unsupported-edition");
    };
    if build.is_none_or(str::is_empty) {
        return Some("unknown-build");
    }
    if !profile
        .supported_builds
        .iter()
        .any(|item| Some(item.as_str()) == build)
    {
        return Some("unsupported-build");
    }
    let supported = |position: &str| {
        profile
            .positions_supported
            .iter()
            .any(|item| item == position)
    };
    if target.is_some_and(|position| !supported(position))
        || player
            .positions
            .iter()
            .any(|(pos, value)| rating(Some(*value)).is_some() && !supported(pos))
    {
        return Some("unsupported-position");
    }
    (profile.edition != "FM2013").then_some("reference-only")
}

/// Presentation of a local what-if. No variant grants permission to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftCa {
    Unavailable,
    Incomplete,
    MultiplePositions,
    Fallback,
    OutsidePotential,
    AlreadyMatched,
    Estimate(u16),
}

fn draft_ca(
    player: &RcaPlayerInput,
    profile: &RcaProfile,
    report: &RcaDiagnosticReport,
) -> DraftCa {
    let (Some(ca), Some(pa), Some(next)) = (
        valid_integer(player.actual_ca, 200),
        valid_integer(player.potential_ability, 200),
        report.advisory_rca,
    ) else {
        return DraftCa::Incomplete;
    };
    if ca > pa || next > pa {
        return DraftCa::OutsidePotential;
    }
    if report.observed_weight_coverage != 1.0
        || !profile.positions_supported.iter().all(|pos| {
            player
                .positions
                .get(pos)
                .is_some_and(|v| v.fract() == 0.0 && (0.0..=20.0).contains(v))
        })
    {
        return DraftCa::Incomplete;
    }
    if report.position_selection_basis != "natural-20"
        || report
            .selected_position
            .is_none_or(|pos| profile.position_fallback_notes.contains_key(pos))
    {
        return DraftCa::Fallback;
    }
    if report.natural_positions.len() != 1 || !report.accomplished_positions.is_empty() {
        return DraftCa::MultiplePositions;
    }
    if ca == next {
        DraftCa::AlreadyMatched
    } else {
        DraftCa::Estimate(next)
    }
}

fn eligible_draft(
    player: &RcaPlayerInput,
    profile: &RcaProfile,
    report: &RcaDiagnosticReport,
) -> bool {
    matches!(draft_ca(player, profile, report), DraftCa::Estimate(_))
}

/// Compute the live draft and its eligibility together from the same inputs.
/// The certified Auto Match decision remains separate from an advisory estimate.
pub fn inspect_fm2013_draft(player: &RcaPlayerInput, build: &str) -> (AbilitySnapshot, DraftCa) {
    let report = evaluate_player_rca(player, Some("FM2013"), Some(build), None);
    let choice = profile(Some("FM2013"))
        .filter(|_| build == "13.3.3f359652")
        .map_or(DraftCa::Unavailable, |p| draft_ca(player, p, &report));
    (snapshot(player, report), choice)
}

pub fn fm2013_ca_draft_estimate(player: &RcaPlayerInput, build: &str) -> Option<u16> {
    match inspect_fm2013_draft(player, build).1 {
        DraftCa::Estimate(value) => Some(value),
        _ => None,
    }
}

/// Pure diagnostic with explicit version and coverage gates.
pub fn evaluate_player_rca(
    player: &RcaPlayerInput,
    edition: Option<&str>,
    build: Option<&str>,
    target: Option<&str>,
) -> RcaDiagnosticReport {
    let target = target.filter(|position| !position.is_empty());
    let profile = profile(edition);
    if let Some(reason) = unavailable(player, edition, build, target, profile) {
        return RcaDiagnosticReport::empty(
            profile,
            reason,
            format!(
                "RCA unavailable: {reason}; edition={}, build={}.",
                edition.unwrap_or("null"),
                build.unwrap_or("null")
            ),
        );
    }
    let profile = profile.expect("Compatibility gate admitted a known profile");
    let all_valid: Vec<_> = profile
        .positions_supported
        .iter()
        .filter_map(|pos| {
            rating(player.positions.get(pos).copied()).map(|value| (pos.as_str(), value))
        })
        .collect();
    let natural: Vec<_> = all_valid
        .iter()
        .filter(|(_, value)| *value == 20)
        .map(|(pos, _)| *pos)
        .collect();
    let accomplished: Vec<_> = all_valid
        .iter()
        .filter(|(_, value)| (15..20).contains(value))
        .map(|(pos, _)| *pos)
        .collect();
    let (candidates, basis): (Vec<(&'static str, Option<u16>)>, _) = if let Some(target) = target {
        let pos = profile
            .positions_supported
            .iter()
            .find(|pos| pos.as_str() == target)
            .expect("Validated position")
            .as_str();
        (
            vec![(pos, rating(player.positions.get(pos).copied()))],
            "explicit-override",
        )
    } else if !natural.is_empty() {
        (
            natural.iter().map(|pos| (*pos, Some(20))).collect(),
            "natural-20",
        )
    } else if let Some(max) = all_valid.iter().map(|(_, val)| *val).max() {
        (
            all_valid
                .iter()
                .filter(|(_, val)| *val == max)
                .map(|(pos, val)| (*pos, Some(*val)))
                .collect(),
            "highest-familiarity",
        )
    } else {
        let handling = rating(player.attributes.get("handling").copied());
        let finishing = rating(player.attributes.get("finishing").copied());
        let likely_gk = handling.is_some_and(|h| h >= 12 && finishing.is_none_or(|f| h > f + 4));
        (
            vec![(if likely_gk { "GK" } else { "MC" }, None)],
            "default-mc",
        )
    };
    let mut evaluated = Vec::new();
    let mut coverage: f64 = 0.0;
    for (pos, familiarity) in candidates {
        let attempt = score(player, pos, familiarity, profile);
        coverage = coverage.max(attempt.coverage);
        if let Some(candidate) = attempt.candidate {
            evaluated.push((candidate, attempt.coverage, attempt.groups));
        }
    }
    let mut report = RcaDiagnosticReport::empty(
        Some(profile),
        "insufficient-attributes",
        "Insufficient observed 1–20 attributes (<70% weight coverage) to compute advisory RCA."
            .into(),
    );
    report.position_selection_basis = basis;
    report.natural_positions = natural;
    report.accomplished_positions = accomplished;
    report.observed_weight_coverage = coverage;
    report.zero_cost_visible_attributes = &model().zero_cost_visible_attributes;
    report.zero_cost_hidden_traits = &model().zero_cost_hidden_traits;
    report.zero_cost_personality_traits = &model().zero_cost_personality_traits;
    evaluated.sort_by(|(a, _, _), (b, _, _)| {
        b.advisory_rca
            .cmp(&a.advisory_rca)
            .then_with(|| b.weighted_mean.total_cmp(&a.weighted_mean))
            .then_with(|| a.position.cmp(b.position))
    });
    let Some((winner, coverage, groups)) = evaluated.first() else {
        return report;
    };
    let spec = &model().archetypes[winner.archetype];
    let slope = model().fm2013_coefficients[winner.archetype].slope;
    report.status = "evaluated";
    report.selected_position = Some(winner.position);
    report.selected_archetype = Some(winner.archetype);
    report.observed_weight_coverage = *coverage;
    report.weighted_mean_rating = Some(winner.weighted_mean);
    report.raw_weighted_sum = Some(winner.raw_weighted_sum);
    report.total_archetype_weight = Some(spec.total_weight());
    report.advisory_rca = Some(winner.advisory_rca);
    let difference = |value| {
        valid_integer(value, 200).map(|ability| i32::from(ability) - i32::from(winner.advisory_rca))
    };
    report.ca_minus_advisory_rca = difference(player.actual_ca);
    report.pa_minus_advisory_rca = difference(player.potential_ability);
    report.exceeds_potential_ability = report.pa_minus_advisory_rca.is_some_and(|diff| diff < 0);
    report.foot = Some(foot_diagnostics(
        player,
        spec.weaker_foot_weight,
        slope,
        winner.observed_weight,
    ));
    report.group_weighted_totals = Some(groups.clone());
    report.attribute_rows =
        attribute_diagnostics(player, winner.archetype, winner.observed_weight, slope);
    report.multi_position_penalty_note = if basis == "explicit-override" {
        Some("Selected target-position hypothesis; no observed familiarity or native position change is inferred.".into())
    } else if report.natural_positions.len() >= 2 {
        Some(format!(
            "Multi-position player ({} = 20): selected highest-cost natural archetype ({}). No additional versatility surcharge is applied; its magnitude is unverified.",
            report.natural_positions.join(", "),
            winner.archetype
        ))
    } else if !report.accomplished_positions.is_empty() {
        Some(format!(
            "Secondary accomplished positions ({} 15–19) observed; secondary versatility CA surcharge is uncertified.",
            report.accomplished_positions.join(", ")
        ))
    } else {
        None
    };
    // A draft recommendation never confers permission to write to FM.
    let allowed = build == Some("13.3.3f359652")
        && profile.edition == "FM2013"
        && profile.certified_for_auto_match
        && profile.formula_status == "CERTIFIED"
        && profile.weight_status == "CERTIFIED"
        && matches!(
            profile.compatibility_status.as_str(),
            "Shared and verified" | "Version-specific"
        )
        && eligible_draft(player, profile, &report);
    report.auto_match_decision = AutoMatchDecision {
        allowed,
        next_ca: allowed.then_some(winner.advisory_rca),
        preserves_pa: true,
        reason: if allowed {
            "certified"
        } else {
            "profile-not-certified"
        },
    };
    report.provenance_summary = format!(
        "Advisory RCA ({}, weights {} from rca.json v{}, scaling {}). Not certified for automatic CA write.",
        profile.profile_id, profile.weight_status, profile.settings_version, profile.formula_status
    );
    report.candidate_scores = evaluated
        .into_iter()
        .map(|(candidate, _, _)| candidate)
        .collect();
    report
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RcaProfileSummary {
    pub profile_id: &'static str,
    pub edition: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RcaMappingSummary {
    pub is_fallback_mapping: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RcaFootSummary {
    pub weaker_foot_rating: Option<u16>,
    pub weaker_foot_weight: f64,
}

/// The selected-record UI requires only this projection, not the weight catalogue or all diagnostic rows.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RcaSummary {
    pub status: &'static str,
    pub profile: Option<RcaProfileSummary>,
    pub selected_position: Option<&'static str>,
    pub position_selection_basis: &'static str,
    pub observed_weight_coverage: f64,
    pub candidate_scores: Vec<RcaMappingSummary>,
    pub foot: Option<RcaFootSummary>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AbilitySnapshot {
    pub ca: Option<u16>,
    pub pa: Option<u16>,
    pub remaining_potential: Option<i32>,
    pub recommended_ca: Option<u16>,
    pub remaining_rca_budget: Option<i32>,
    pub auto_match_available: bool,
    pub advisory_rca: Option<u16>,
    pub ca_minus_advisory_rca: Option<i32>,
    pub pa_minus_advisory_rca: Option<i32>,
    pub exceeds_potential_ability: bool,
    pub rca_diagnostics: RcaSummary,
}

pub fn inspect_ability(
    player: &RcaPlayerInput,
    edition: Option<&str>,
    build: Option<&str>,
) -> AbilitySnapshot {
    snapshot(player, evaluate_player_rca(player, edition, build, None))
}

fn snapshot(player: &RcaPlayerInput, report: RcaDiagnosticReport) -> AbilitySnapshot {
    AbilitySnapshot {
        ca: valid_integer(player.actual_ca, 200),
        pa: valid_integer(player.potential_ability, 200),
        remaining_potential: remaining_potential(player),
        recommended_ca: report.auto_match_decision.next_ca,
        remaining_rca_budget: report
            .auto_match_decision
            .next_ca
            .and(report.pa_minus_advisory_rca),
        auto_match_available: report.auto_match_decision.allowed,
        advisory_rca: report.advisory_rca,
        ca_minus_advisory_rca: report.ca_minus_advisory_rca,
        pa_minus_advisory_rca: report.pa_minus_advisory_rca,
        exceeds_potential_ability: report.exceeds_potential_ability,
        rca_diagnostics: summarize_report(report),
    }
}

/// Compact disclosure shared by native ability and hypothetical development.
pub fn summarize_report(report: RcaDiagnosticReport) -> RcaSummary {
    RcaSummary {
        status: report.status,
        profile: report.profile.map(|profile| RcaProfileSummary {
            profile_id: &profile.profile_id,
            edition: &profile.edition,
        }),
        selected_position: report.selected_position,
        position_selection_basis: report.position_selection_basis,
        observed_weight_coverage: report.observed_weight_coverage,
        candidate_scores: report
            .candidate_scores
            .first()
            .map(|candidate| RcaMappingSummary {
                is_fallback_mapping: candidate.is_fallback_mapping,
            })
            .into_iter()
            .collect(),
        foot: report.foot.map(|foot| RcaFootSummary {
            weaker_foot_rating: foot.weaker_foot_rating,
            weaker_foot_weight: foot.weaker_foot_weight,
        }),
    }
}

#[cfg(test)]
mod admission_tests {
    use super::*;
    #[test]
    fn complete_inputs_are_necessary_but_do_not_certify_the_profile() {
        let profile = profile(Some("FM2013")).unwrap();
        let mut player = RcaPlayerInput {
            attributes: model().archetypes["Striker"]
                .attribute_weights
                .keys()
                .map(|k| (k.clone(), 12.0))
                .collect(),
            positions: profile
                .positions_supported
                .iter()
                .map(|p| (p.clone(), if p == "ST" { 20.0 } else { 0.0 }))
                .collect(),
            actual_ca: Some(80.0),
            potential_ability: Some(200.0),
            left_foot: Some(10.0),
            right_foot: Some(20.0),
        };
        let evaluate = |p: &RcaPlayerInput, target| {
            evaluate_player_rca(p, Some("FM2013"), Some("13.3.3f359652"), target)
        };
        let result = evaluate(&player, None);
        assert!(eligible_draft(&player, profile, &result));
        let (ability, choice) = inspect_fm2013_draft(&player, "13.3.3f359652");
        let estimate = result.advisory_rca.unwrap();
        assert_eq!(choice, DraftCa::Estimate(estimate));
        assert!(!ability.auto_match_available && ability.recommended_ca.is_none());
        let mut what_if = player.clone();
        what_if.actual_ca = Some(estimate.into());
        assert_eq!(
            inspect_fm2013_draft(&what_if, "13.3.3f359652").1,
            DraftCa::AlreadyMatched
        );
        what_if.actual_ca = Some(1.0);
        what_if.potential_ability = Some(2.0);
        let (over, reason) = inspect_fm2013_draft(&what_if, "13.3.3f359652");
        assert_eq!(reason, DraftCa::OutsidePotential);
        assert_eq!(
            (over.ca, over.pa, over.advisory_rca),
            (Some(1), Some(2), Some(estimate))
        );
        assert_eq!(
            inspect_fm2013_draft(&player, "other").1,
            DraftCa::Unavailable
        );
        assert_eq!(
            fm2013_ca_draft_estimate(&player, "13.3.3f359652"),
            result.advisory_rca
        );
        assert_eq!(fm2013_ca_draft_estimate(&player, "other"), None);
        let mut dynamic = player.clone();
        dynamic.potential_ability = Some(-7.0);
        assert_eq!(fm2013_ca_draft_estimate(&dynamic, "13.3.3f359652"), None);
        let mut sweeper = player.clone();
        sweeper.positions.insert("ST".into(), 0.0);
        sweeper.positions.insert("SW".into(), 20.0);
        sweeper.attributes.extend(
            model().archetypes["DefenderCentral"]
                .attribute_weights
                .keys()
                .map(|k| (k.clone(), 12.0)),
        );
        let fallback = evaluate(&sweeper, None);
        assert_eq!(fallback.selected_position, Some("SW"));
        assert_eq!(fallback.observed_weight_coverage, 1.0);
        assert!(fallback.advisory_rca.is_some_and(|ca| ca != 80));
        assert!(!eligible_draft(&sweeper, profile, &fallback));
        assert_eq!(fm2013_ca_draft_estimate(&sweeper, "13.3.3f359652"), None);
        assert!(!result.auto_match_decision.allowed);
        assert_eq!(result.auto_match_decision.next_ca, None);
        assert!(!eligible_draft(
            &player,
            profile,
            &evaluate(&player, Some("ST"))
        ));
        for pa in [None, Some(-9.0), Some(80.0), Some(79.0), Some(201.0)] {
            player.potential_ability = pa;
            assert!(!eligible_draft(&player, profile, &evaluate(&player, None)));
        }
        player.potential_ability = Some(200.0);
        for pos in [15.0, 20.0, 21.0] {
            player.positions.insert("MC".into(), pos);
            assert!(!eligible_draft(&player, profile, &evaluate(&player, None)));
        }
        player.positions.insert("MC".into(), 15.0);
        assert_eq!(
            inspect_fm2013_draft(&player, "13.3.3f359652").1,
            DraftCa::MultiplePositions
        );
        player.positions.remove("MC");
        assert_eq!(
            inspect_fm2013_draft(&player, "13.3.3f359652").1,
            DraftCa::Incomplete
        );
        assert!(!eligible_draft(&player, profile, &evaluate(&player, None)));
        player.positions.insert("MC".into(), 0.0);
        player.left_foot = None;
        assert!(!eligible_draft(&player, profile, &evaluate(&player, None)));
    }
}
