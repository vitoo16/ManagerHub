//! Observed development gaps using the shared baseline role catalogue and priority model.
use crate::{development::priority, roles::score_baseline, squad::Assignment};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AttributePriority {
    key: &'static str,
    value: u8,
    priority: u16,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlayerPriority {
    assignment: Assignment,
    native_id: i32,
    role_title: &'static str,
    missing: usize,
    priorities: Vec<AttributePriority>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct TeamPriority {
    key: &'static str,
    priority: u32,
    affected: usize,
    observed: usize,
    missing: usize,
}

/// Only the eleven assigned players contribute; no unknown value is imputed.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingFocus {
    benchmark: u8,
    rows: Vec<PlayerPriority>,
    team: Vec<TeamPriority>,
}

impl TrainingFocus {
    pub fn new(benchmark: u8) -> Option<Self> {
        (1..=20).contains(&benchmark).then(|| Self {
            benchmark,
            rows: Vec::with_capacity(11),
            team: Vec::new(),
        })
    }

    pub fn build<'a>(
        benchmark: u8,
        players: impl IntoIterator<Item = (&'a Assignment, i32, impl Fn(&str) -> Option<u8>)>,
    ) -> Option<Self> {
        let mut report = Self::new(benchmark)?;
        let mut team = BTreeMap::<&'static str, TeamPriority>::new();
        for (assignment, uid, value) in players {
            let fit = score_baseline(&assignment.slot.role_id, value)?;
            let role_title = fit.title;
            let (evidence, missing) = fit.into_inputs();
            let mut priorities = Vec::new();
            for row in evidence {
                let gap = priority(row.value, benchmark, row.weight);
                let group = team.entry(row.attribute).or_insert_with(|| TeamPriority {
                    key: row.attribute,
                    ..Default::default()
                });
                group.observed += 1;
                group.priority += u32::from(gap);
                if gap > 0 {
                    group.affected += 1;
                    priorities.push(AttributePriority {
                        key: row.attribute,
                        value: row.value,
                        priority: gap,
                    });
                }
            }
            for key in &missing {
                team.entry(key)
                    .or_insert_with(|| TeamPriority {
                        key,
                        ..Default::default()
                    })
                    .missing += 1;
            }
            priorities.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.key.cmp(b.key)));
            report.rows.push(PlayerPriority {
                assignment: assignment.clone(),
                native_id: uid,
                role_title,
                missing: missing.len(),
                priorities,
            });
        }
        if report.rows.len() != 11 {
            return None;
        }
        report.team = team.into_values().collect();
        report
            .team
            .sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.key.cmp(b.key)));
        Some(report)
    }
}
