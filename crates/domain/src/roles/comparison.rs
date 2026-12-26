//! Two players, one duty and one denominator. Missing ratings never count as zero.
use super::{RoleTarget, resolve_duty};

#[derive(Debug, PartialEq, Eq)]
pub struct Difference {
    pub attribute: &'static str,
    pub left: u8,
    pub right: u8,
    pub weight: u8,
}

impl Difference {
    pub fn delta(&self) -> i16 {
        i16::from(self.left) - i16::from(self.right)
    }

    fn impact(&self) -> u16 {
        self.delta().unsigned_abs() * u16::from(self.weight)
    }
}

pub struct Comparison {
    pub title: &'static str,
    pub scores: Option<(u8, u8)>,
    pub coverage: f64,
    pub differences: Vec<Difference>,
    pub excluded: Vec<&'static str>,
}

pub fn compare(
    edition: &str,
    target: &RoleTarget,
    left: impl Fn(&str) -> Option<u8>,
    right: impl Fn(&str) -> Option<u8>,
) -> Option<Comparison> {
    let duty = resolve_duty(edition, target)?;
    let mut paired = Vec::new();
    let mut excluded = Vec::new();
    for &(attribute, weight) in &duty.demands {
        match (left(attribute), right(attribute)) {
            (Some(a @ 1..=20), Some(b @ 1..=20)) => paired.push(Difference {
                attribute,
                left: a,
                right: b,
                weight,
            }),
            _ => excluded.push(attribute),
        }
    }
    let find = |key: &str| paired.iter().find(|row| row.attribute == key);
    let a = duty.score(|key| find(key).map(|r| r.left));
    let b = duty.score(|key| find(key).map(|r| r.right));
    paired.retain(|row| row.left != row.right && row.weight > 0);
    paired.sort_by_key(|row| (std::cmp::Reverse(row.impact()), row.attribute));
    Some(Comparison {
        title: a.title,
        scores: a.score.zip(b.score),
        coverage: a.coverage,
        differences: paired,
        excluded,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_data_cannot_create_an_advantage() {
        let role = RoleTarget::new("ST", "advanced-forward", "attack").unwrap();
        let full = compare("FM2013", &role, |_| Some(18), |_| Some(12)).unwrap();
        let key = full.differences[0].attribute;
        let partial = compare(
            "FM2013",
            &role,
            |_| Some(12),
            |k| {
                if k == key { Some(0) } else { Some(12) }
            },
        )
        .unwrap();
        assert!(partial.excluded.contains(&key));
        assert!(partial.coverage < 1.0);
        assert!(partial.differences.is_empty());
        assert!(partial.scores.is_none_or(|(a, b)| a == b));
        let empty = compare("FM2013", &role, |_| None, |_| Some(12)).unwrap();
        assert_eq!(empty.scores, None);
    }

    #[test]
    fn changing_only_the_duty_can_reverse_the_advantage() {
        let compare_duty = |duty| {
            let role = RoleTarget::new("ST", "deep-lying-forward", duty).unwrap();
            compare(
                "FM2013",
                &role,
                |key| {
                    Some(if matches!(key, "finishing" | "composure") {
                        8
                    } else {
                        15
                    })
                },
                |key| {
                    Some(if matches!(key, "finishing" | "composure") {
                        19
                    } else {
                        14
                    })
                },
            )
            .unwrap()
        };
        let support = compare_duty("support");
        let attack = compare_duty("attack");
        assert!(support.scores.is_some_and(|(a, b)| a > b));
        assert!(attack.scores.is_some_and(|(a, b)| a < b));
        assert_eq!(attack.differences[0].attribute, "finishing");
    }

    #[test]
    fn swapping_players_reverses_the_scores_and_preserves_priority_order() {
        let role = RoleTarget::new("ST", "deep-lying-forward", "support").unwrap();
        let a = compare("FM2013", &role, |_| Some(17), |_| Some(11)).unwrap();
        let b = compare("FM2013", &role, |_| Some(11), |_| Some(17)).unwrap();
        assert_eq!(a.scores, Some((84, 53)));
        assert_eq!(b.scores, Some((53, 84)));
        assert!(
            a.differences
                .windows(2)
                .all(|w| w[0].impact() >= w[1].impact())
        );
        for (x, y) in a.differences.iter().zip(&b.differences) {
            assert_eq!(x.attribute, y.attribute);
            assert_eq!(x.delta(), -y.delta());
        }
    }
}
