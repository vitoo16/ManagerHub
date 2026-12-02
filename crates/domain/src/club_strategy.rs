//! Observed-player youth and retention models; no growth, contract renewal,
//! future match fitness, negotiated wages or future fees are assumed.
use crate::{
    calendar::{calendar_age, calendar_day},
    club_planning::nonnegative,
    roles::score_baseline,
    squad::{Formation, Slot, slots},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const CONTINUITY_YEARS: [u16; 3] = [1, 3, 5];
pub const YOUTH_PAGE_SIZE: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContinuityCriteria {
    pub years: u16,
    pub max_age: u16,
    pub maximum_weekly_wage_gbp: Option<i32>,
    pub minimum_average_fit: u8,
}
impl ContinuityCriteria {
    pub fn valid(self) -> bool {
        CONTINUITY_YEARS.contains(&self.years)
            && (18..=45).contains(&self.max_age)
            && self.minimum_average_fit <= 100
            && self
                .maximum_weekly_wage_gbp
                .is_none_or(|n| (0..=10_000_000).contains(&n))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RetentionIssue {
    LoanedIn,
    ContractUnknown,
    ContractEnding,
    AgeUnknown,
    AgeLimit,
    WageUnknown,
    WageLimit,
    Excluded,
}

pub struct Retention {
    pub age: Option<u16>,
    pub wage: Option<i64>,
    pub issues: Vec<RetentionIssue>,
}

/// Explicit hard constraints: unknown contract or age cannot imply retention.
pub fn evaluate_retention(
    birth: Option<&str>,
    expiry: Option<&str>,
    wage: Option<i32>,
    loaned: bool,
    excluded: bool,
    horizon: &str,
    criteria: ContinuityCriteria,
) -> Retention {
    use RetentionIssue::*;
    let mut issues = Vec::new();
    if loaned {
        issues.push(LoanedIn);
    }
    match expiry.and_then(calendar_day) {
        None => issues.push(ContractUnknown),
        Some(date) if calendar_day(horizon).is_some_and(|end| date <= end) => {
            issues.push(ContractEnding)
        }
        _ => {}
    }
    let age = birth.and_then(|birth| calendar_age(birth, horizon));
    match age {
        None => issues.push(AgeUnknown),
        Some(n) if n > criteria.max_age => issues.push(AgeLimit),
        _ => {}
    }
    let wage = nonnegative(wage);
    if let Some(limit) = criteria.maximum_weekly_wage_gbp {
        match wage {
            None => issues.push(WageUnknown),
            Some(w) if w > i64::from(limit) => issues.push(WageLimit),
            _ => {}
        }
    }
    if excluded {
        issues.push(Excluded);
    }
    Retention { age, wage, issues }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YouthRole {
    pub slot: &'static Slot,
    pub role_title: &'static str,
    pub score: u8,
    pub coverage: f64,
}

/// The browser ranks current eligible roles by score, coverage, then slot ID.
pub fn best_youth_role(
    formation: Formation,
    positions: &BTreeSet<&str>,
    value: impl Fn(&str) -> Option<u8>,
) -> Option<YouthRole> {
    slots(formation)
        .iter()
        .filter(|slot| positions.contains(slot.position.as_str()))
        .filter_map(|slot| {
            let role = score_baseline(&slot.role_id, &value)?;
            Some(YouthRole {
                slot,
                role_title: role.title,
                score: role.score?,
                coverage: role.coverage,
            })
        })
        .min_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| b.coverage.total_cmp(&a.coverage))
                .then_with(|| a.slot.id.cmp(&b.slot.id))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknowns_and_inclusive_retention_boundaries() {
        let criteria = ContinuityCriteria {
            years: 3,
            max_age: 34,
            maximum_weekly_wage_gbp: Some(1000),
            minimum_average_fit: 60,
        };
        let unknown = evaluate_retention(None, None, None, true, true, "2015-07-01", criteria);
        assert_eq!(
            unknown.issues,
            [
                RetentionIssue::LoanedIn,
                RetentionIssue::ContractUnknown,
                RetentionIssue::AgeUnknown,
                RetentionIssue::WageUnknown,
                RetentionIssue::Excluded
            ]
        );
        let equal = evaluate_retention(
            Some("1981-07-01"),
            Some("2015-07-01"),
            Some(1000),
            false,
            false,
            "2015-07-01",
            criteria,
        );
        assert_eq!(equal.issues, [RetentionIssue::ContractEnding]);
        let retained = evaluate_retention(
            Some("1981-07-01"),
            Some("2015-07-02"),
            Some(1000),
            false,
            false,
            "2015-07-01",
            criteria,
        );
        assert!(retained.issues.is_empty());
        let too_old = evaluate_retention(
            Some("1980-07-01"),
            Some("2015-07-02"),
            Some(1001),
            false,
            false,
            "2015-07-01",
            criteria,
        );
        assert_eq!(
            too_old.issues,
            [RetentionIssue::AgeLimit, RetentionIssue::WageLimit]
        );
    }
}
