//! Edition-specific, declarative preset rules shared with the transitional browser editor.
use crate::drafts::{DraftValue, valid_date};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetTarget {
    Player,
    Squad,
    Club,
}

#[derive(Debug, Deserialize)]
struct Guard {
    field: String,
    min: Option<i32>,
    max: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Operation {
    Set { value: i32 },
    Raise { value: i32 },
    Copy { from: String },
    Extend { years: u16 },
}

#[derive(Debug, Deserialize)]
struct Rule {
    field: String,
    when: Option<Guard>,
    #[serde(flatten)]
    operation: Operation,
}

#[derive(Debug, Deserialize)]
pub struct Preset {
    label: String,
    target: PresetTarget,
    when: Option<Guard>,
    #[serde(default)]
    rules: Vec<Rule>,
    #[serde(rename = "use")]
    alias: Option<String>,
}

fn catalog() -> &'static BTreeMap<String, Preset> {
    static PRESETS: OnceLock<BTreeMap<String, Preset>> = OnceLock::new();
    PRESETS.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../packages/domain/src/fm2013-draft-presets.json"
        ))
        .expect("Embedded FM2013 preset catalogue must be valid")
    })
}

pub fn preset(id: &str) -> Option<&'static Preset> {
    catalog().get(id)
}

pub fn presets() -> impl Iterator<Item = (&'static str, &'static Preset)> {
    catalog()
        .iter()
        .map(|(id, specification)| (id.as_str(), specification))
}

fn guard_matches(guard: Option<&Guard>, read: &mut impl FnMut(&str) -> Option<DraftValue>) -> bool {
    guard.is_none_or(|guard| {
        matches!(read(&guard.field), Some(DraftValue::Number(value))
            if guard.min.is_none_or(|min| value >= min) && guard.max.is_none_or(|max| value <= max))
    })
}

fn extend_date(expiry: &str, game_date: Option<&str>, years: u16) -> Option<String> {
    if !valid_date(expiry) {
        return None;
    }
    let anchor = game_date
        .filter(|date| valid_date(date) && *date > expiry)
        .unwrap_or(expiry);
    let year = anchor[..4].parse::<u16>().ok()?.checked_add(years)?;
    let mut next = format!("{year:04}{}", &anchor[4..]);
    if !valid_date(&next) && anchor.ends_with("-02-29") {
        next = format!("{year:04}-02-28");
    }
    valid_date(&next).then_some(next)
}

impl Preset {
    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn target(&self) -> PresetTarget {
        self.target
    }

    /// Only known fields are proposed; source values are always supplied by the session.
    /// Unchanged values are returned as applicable rules so the batch planner can count no-ops.
    pub fn propose(
        &self,
        game_date: Option<&str>,
        mut read: impl FnMut(&str) -> Option<DraftValue>,
    ) -> Vec<(String, DraftValue)> {
        let rules = self.alias.as_deref().and_then(preset).unwrap_or(self);
        if !guard_matches(rules.when.as_ref(), &mut read) {
            return Vec::new();
        }
        rules
            .rules
            .iter()
            .filter_map(|rule| {
                if !guard_matches(rule.when.as_ref(), &mut read) {
                    return None;
                }
                let current = read(&rule.field)?;
                let proposed = match (&rule.operation, current) {
                    (Operation::Set { value }, DraftValue::Number(_)) => DraftValue::Number(*value),
                    (Operation::Raise { value }, DraftValue::Number(current)) => {
                        DraftValue::Number(current.max(*value))
                    }
                    (Operation::Copy { from }, DraftValue::Number(_)) => read(from)?,
                    (Operation::Extend { years }, DraftValue::Date(expiry)) => {
                        DraftValue::Date(extend_date(&expiry, game_date, *years)?)
                    }
                    _ => return None,
                };
                Some((rule.field.clone(), proposed))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_metadata_matches_canonical_rules() {
        let entries: Vec<_> = presets().collect();
        assert_eq!(entries.len(), 10);
        for (target, count) in [
            (PresetTarget::Player, 6),
            (PresetTarget::Squad, 3),
            (PresetTarget::Club, 1),
        ] {
            assert_eq!(
                entries
                    .iter()
                    .filter(|(_, spec)| spec.target() == target)
                    .count(),
                count
            );
        }
        for (id, spec) in entries {
            assert!(!spec.label().is_empty());
            assert!(std::ptr::eq(spec, preset(id).unwrap()));
        }
    }
}
