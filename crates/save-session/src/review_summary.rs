//! Manual review totals are not observed match events or a verified season.
use crate::{ManualMatchReview, workbench::js_whitespace};
use icu_normalizer::ComposingNormalizer;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualReviewSummary {
    pub snapshots: usize,
    pub distinct_groups: usize,
    pub invalid: usize,
    pub ambiguous: usize,
    pub missing_score: usize,
    pub scored: usize,
    pub wins: usize,
    pub draws: usize,
    pub losses: usize,
    pub goals_for: Option<u32>,
    pub goals_against: Option<u32>,
}

/// Match the original browser contract: NFKC, Unicode lowercase and JS-space
/// collapse. Exclude the whole date/opponent group whenever it repeats, not
/// just extra snapshots. The caller supplies one scoped workbench library.
pub fn summarize_manual_reviews<'a>(
    reviews: impl IntoIterator<Item = &'a ManualMatchReview>,
) -> ManualReviewSummary {
    let normalizer = ComposingNormalizer::new_nfkc();
    let mut summary = ManualReviewSummary::default();
    let mut groups = BTreeMap::<(String, String), Option<ManualMatchReview>>::new();
    for input in reviews {
        summary.snapshots += 1;
        let Some(review) = input.clone().normalize() else {
            summary.invalid += 1;
            continue;
        };
        let name = normalizer.normalize(&review.opponent).to_lowercase();
        // JS replaces whitespace runs with a single space, including leading
        // and trailing runs introduced by compatibility decomposition.
        let mut folded = String::new();
        let mut previous_space = false;
        for ch in name.chars() {
            if js_whitespace(ch) {
                if !previous_space {
                    folded.push(' ');
                }
                previous_space = true;
            } else {
                folded.push(ch);
                previous_space = false;
            }
        }
        groups
            .entry((review.match_date.clone(), folded))
            .and_modify(|group| *group = None)
            .or_insert(Some(review));
    }
    summary.distinct_groups = groups.len();
    let mut goals_for = 0;
    let mut goals_against = 0;
    for group in groups.values() {
        let Some(review) = group else {
            summary.ambiguous += 1;
            continue;
        };
        let (Some(gf), Some(ga)) = (review.goals_for, review.goals_against) else {
            summary.missing_score += 1;
            continue;
        };
        summary.scored += 1;
        match gf.cmp(&ga) {
            std::cmp::Ordering::Greater => summary.wins += 1,
            std::cmp::Ordering::Equal => summary.draws += 1,
            std::cmp::Ordering::Less => summary.losses += 1,
        }
        goals_for += u32::from(gf);
        goals_against += u32::from(ga);
    }
    if summary.scored > 0 {
        summary.goals_for = Some(goals_for);
        summary.goals_against = Some(goals_against);
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review(name: &str, day: &str, score: Option<(u8, u8)>) -> ManualMatchReview {
        ManualMatchReview {
            opponent: name.into(),
            match_date: day.into(),
            goals_for: score.map(|s| s.0),
            goals_against: score.map(|s| s.1),
            shots_for: None,
            shots_against: None,
            possession: None,
            intention: String::new(),
            observation: "Manual note".into(),
            next_adjustment: String::new(),
        }
    }

    #[test]
    fn aggregates_distinct_manual_scores_and_excludes_nfkc_duplicates() {
        let records = [
            review(" HARBOR  CITY ", "2013-03-07", Some((3, 1))),
            review("Ｈａｒｂｏｒ\u{00a0}City", "2013-03-07", Some((2, 1))),
            review("Đội Việt", "2013-03-08", Some((0, 0))),
            review("Đội Việt", "2013-03-10", Some((0, 2))),
            review("Đội Việt", "2013-03-11", None),
            review("Đội Việt", "2013-03-12", Some((2, 1))),
            review("Đội Việt", "invalid", Some((9, 0))),
        ];
        assert_eq!(
            summarize_manual_reviews(&records),
            ManualReviewSummary {
                snapshots: 7,
                distinct_groups: 5,
                invalid: 1,
                ambiguous: 1,
                missing_score: 1,
                scored: 3,
                wins: 1,
                draws: 1,
                losses: 1,
                goals_for: Some(2),
                goals_against: Some(3),
            }
        );
        let same = [
            review("Đội Việt", "2013-03-08", Some((1, 0))),
            review(
                "Đo\u{0323}\u{0302}i Vie\u{0323}\u{0302}t",
                "2013-03-08",
                Some((1, 1)),
            ),
        ];
        let summary = summarize_manual_reviews(&same);
        assert_eq!(summary.ambiguous, 1);
        assert_eq!(summary.goals_for, None);
        assert_eq!(summary.goals_against, None);
    }
}
