pub mod comparison;

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

type Demands = Vec<(String, u8)>;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Role {
    id: String,
    title: String,
    slot: String,
    native_title: String,
    positions: Vec<String>,
    duties: Vec<String>,
    demands: Demands,
    duty_importance: BTreeMap<String, Demands>,
    baseline: bool,
}

fn catalogue() -> &'static [Role] {
    static ROLES: OnceLock<Vec<Role>> = OnceLock::new();
    ROLES.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../packages/domain/src/fm2013-roles.json"
        ))
        .expect("Embedded FM2013 role catalogue must be valid")
    })
}

fn catalogue_fm26() -> &'static [Role] {
    static ROLES: OnceLock<Vec<Role>> = OnceLock::new();
    ROLES.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../packages/domain/src/fm2026-roles.json"
        ))
        .expect("Embedded FM2026 role catalogue must be valid")
    })
}

fn catalogue_for_edition(edition: &str) -> Option<&'static [Role]> {
    match edition {
        "FM2013" => Some(catalogue()),
        "FM2026" | "FM26" => Some(catalogue_fm26()),
        _ => None,
    }
}

#[derive(Debug, Serialize)]
pub struct RoleEvidence<'a> {
    pub(crate) attribute: &'a str,
    pub(crate) value: u8,
    pub(crate) weight: u8,
}

impl RoleEvidence<'_> {
    pub fn attribute(&self) -> &str {
        self.attribute
    }
    pub fn value(&self) -> u8 {
        self.value
    }
    pub fn weight(&self) -> u8 {
        self.weight
    }
}

#[derive(Debug, Serialize)]
pub struct ScoredRole<'a> {
    pub id: &'a str,
    pub title: &'a str,
    slot: &'a str,
    pub score: Option<u8>,
    pub coverage: f64,
    pub(crate) evidence: Vec<RoleEvidence<'a>>,
    missing: Vec<&'a str>,
}

#[derive(Debug, Clone, Copy)]
pub struct RoleFit {
    pub score: Option<u8>,
    pub coverage: f64,
}

fn measure<'a>(
    demands: impl IntoIterator<Item = (&'a str, u8)>,
    value: impl Fn(&str) -> Option<u8>,
    mut observe: impl FnMut(&'a str, u8, Option<u8>),
) -> RoleFit {
    let mut total = 0_u32;
    let mut seen = 0_u32;
    let mut sum = 0.0;
    for (attribute, weight) in demands {
        total += u32::from(weight);
        let known = value(attribute).filter(|v| (1..=20).contains(v));
        observe(attribute, weight, known);
        if let Some(v) = known {
            seen += u32::from(weight);
            sum += (f64::from(v - 1) / 19.0) * f64::from(weight);
        }
    }
    let coverage = if total == 0 {
        0.0
    } else {
        f64::from(seen) / f64::from(total)
    };
    let score =
        (coverage >= 0.65 && seen > 0).then(|| ((sum / f64::from(seen)) * 100.0).round() as u8);
    RoleFit { score, coverage }
}

pub(crate) fn score<'a>(
    id: &'a str,
    title: &'a str,
    slot: &'a str,
    demands: impl IntoIterator<Item = (&'a str, u8)>,
    value: impl Fn(&str) -> Option<u8>,
) -> ScoredRole<'a> {
    let mut evidence = Vec::new();
    let mut missing = Vec::new();
    let fit = measure(demands, value, |attribute, weight, known| match known {
        Some(v) => evidence.push(RoleEvidence {
            attribute,
            value: v,
            weight,
        }),
        None => missing.push(attribute),
    });
    ScoredRole {
        id,
        title,
        slot,
        score: fit.score,
        coverage: fit.coverage,
        evidence,
        missing,
    }
}

/// Same baseline score as detailed role analysis, without allocating evidence arrays.
pub fn baseline_role_fit(
    edition: &str,
    role_id: &str,
    value: impl Fn(&str) -> Option<u8>,
) -> Option<RoleFit> {
    let role = catalogue_for_edition(edition)?
        .iter()
        .find(|role| role.baseline && role.id == role_id)?;
    Some(measure(
        role.demands
            .iter()
            .map(|(key, weight)| (key.as_str(), *weight)),
        value,
        |_, _, _| {},
    ))
}

/// Detailed baseline role evidence from exactly the same catalogue as the optimizer.
pub fn score_baseline(
    role_id: &str,
    value: impl Fn(&str) -> Option<u8>,
) -> Option<ScoredRole<'static>> {
    let role = catalogue()
        .iter()
        .find(|role| role.baseline && role.id == role_id)?;
    Some(score(
        &role.id,
        &role.title,
        &role.slot,
        role.demands
            .iter()
            .map(|(key, weight)| (key.as_str(), *weight)),
        value,
    ))
}
impl<'a> ScoredRole<'a> {
    pub fn evidence(&self) -> &[RoleEvidence<'a>] {
        &self.evidence
    }
    pub fn missing(&self) -> &[&'a str] {
        &self.missing
    }
    pub fn into_inputs(self) -> (Vec<RoleEvidence<'a>>, Vec<&'a str>) {
        (self.evidence, self.missing)
    }
}

/// ManagerHub's existing weighted attribute-fit index, not a native FM ability or match prediction.
pub fn analyze_roles(
    edition: &str,
    value: impl Fn(&str) -> Option<u8>,
) -> Vec<ScoredRole<'static>> {
    let Some(roles) = catalogue_for_edition(edition) else {
        return Vec::new();
    };
    let mut results: Vec<_> = roles
        .iter()
        .filter(|role| role.baseline)
        .map(|role| {
            score(
                &role.id,
                &role.title,
                &role.slot,
                role.demands
                    .iter()
                    .map(|(key, weight)| (key.as_str(), *weight)),
                &value,
            )
        })
        .collect();
    results.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| b.coverage.total_cmp(&a.coverage))
    });
    results
}

/// A concrete role/duty request; no renderer-supplied player attributes.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoleTarget {
    role_id: String,
    pub(crate) position: String,
    duty: String,
}

impl RoleTarget {
    /// Validate a concrete edition-specific role/duty without duplicating the catalogue.
    pub fn new(position: &str, role_id: &str, duty: &str) -> Option<Self> {
        Self::new_for_edition("FM2013", position, role_id, duty)
    }

    /// Validate a concrete role/duty for either `"FM2013"` or `"FM2026"`.
    pub fn new_for_edition(
        edition: &str,
        position: &str,
        role_id: &str,
        duty: &str,
    ) -> Option<Self> {
        let target = Self {
            role_id: role_id.into(),
            position: position.into(),
            duty: duty.into(),
        };
        resolve_duty(edition, &target)?;
        Some(target)
    }
    pub fn position(&self) -> &str {
        &self.position
    }
    pub fn role_id(&self) -> &str {
        &self.role_id
    }
    pub fn duty(&self) -> &str {
        &self.duty
    }
}

/// Read-only role catalogue metadata; scoring remains in the canonical engine.
pub struct RoleChoice {
    pub id: &'static str,
    pub title: &'static str,
    pub positions: &'static [String],
    pub duties: &'static [String],
    pub baseline: bool,
}
pub fn role_choices() -> impl Iterator<Item = RoleChoice> {
    role_choices_for("FM2013")
}

/// Edition-aware role catalogue metadata (`"FM2013"` or `"FM2026"`).
pub fn role_choices_for(edition: &str) -> impl Iterator<Item = RoleChoice> {
    let slice = catalogue_for_edition(edition).unwrap_or(&[]);
    slice.iter().map(|role| RoleChoice {
        id: &role.id,
        title: &role.native_title,
        positions: &role.positions,
        duties: &role.duties,
        baseline: role.baseline,
    })
}

/// Resolve the canonical role/duty once for both fit and development priorities.
pub(crate) struct ResolvedDuty {
    id: &'static str,
    title: &'static str,
    position: &'static str,
    pub demands: Vec<(&'static str, u8)>,
}

impl ResolvedDuty {
    pub fn score(&self, value: impl Fn(&str) -> Option<u8>) -> ScoredRole<'static> {
        score(
            self.id,
            self.title,
            self.position,
            self.demands.iter().copied(),
            value,
        )
    }
}

pub(crate) fn resolve_duty(edition: &str, target: &RoleTarget) -> Option<ResolvedDuty> {
    if target.duty == "automatic" {
        return None;
    }
    let role = catalogue_for_edition(edition)?
        .iter()
        .find(|role| role.id == target.role_id)?;
    let position = role
        .positions
        .iter()
        .find(|p| *p == &target.position)?
        .as_str();
    if !role.duties.contains(&target.duty) {
        return None;
    }
    let overrides = role
        .duty_importance
        .get(&target.duty)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let demands = role
        .demands
        .iter()
        .map(|(key, weight)| {
            (
                key.as_str(),
                overrides
                    .iter()
                    .find(|(k, _)| k == key)
                    .map_or(*weight, |(_, v)| *v),
            )
        })
        .chain(
            overrides
                .iter()
                .filter(|(key, _)| !role.demands.iter().any(|(k, _)| k == key))
                .map(|(key, weight)| (key.as_str(), *weight)),
        );
    Some(ResolvedDuty {
        id: &role.id,
        title: &role.native_title,
        position,
        demands: demands.collect(),
    })
}

/// Resolve once per shortlist. Each candidate uses the same weights as the
/// detailed profile without allocating its evidence or missing-attribute lists.
pub struct DutyScorer(ResolvedDuty);

impl DutyScorer {
    pub fn new(edition: &str, target: &RoleTarget) -> Option<Self> {
        resolve_duty(edition, target).map(Self)
    }

    pub fn fit(&self, value: impl Fn(&str) -> Option<u8>) -> RoleFit {
        measure(self.0.demands.iter().copied(), value, |_, _, _| {})
    }
}

/// Score an edition-compatible concrete duty. Overrides retain baseline order.
pub fn score_duty(
    edition: &str,
    target: &RoleTarget,
    value: impl Fn(&str) -> Option<u8>,
) -> Option<ScoredRole<'static>> {
    Some(resolve_duty(edition, target)?.score(value))
}
