//! Shared rules for live draft previews and fresh checks. No mutation capability.
use managerhub_domain::rca::RcaPlayerInput;
use std::collections::BTreeMap;
pub(crate) const ALL_POSITIONS: &[&str] = &[
    "GK", "SW", "DL", "DC", "DR", "WBL", "WBR", "DM", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST",
];
pub(crate) fn model_key(native: &str) -> &str {
    match native {
        "creativity" => "vision",
        "workrate" => "workRate",
        "influence" => "leadership",
        "jumping" => "jumpingReach",
        "aerialAbility" => "aerialReach",
        "freekicks" => "freeKickTaking",
        "longthrows" => "longThrows",
        _ => native,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Check {
    Matched,
    Changed(u8),
    Invalid,
}

pub(crate) fn check_passing(before: i32, proposed: i32, fresh: Option<u8>) -> Check {
    if !(1..=20).contains(&before) || !(1..=20).contains(&proposed) || before == proposed {
        return Check::Invalid;
    }
    match fresh {
        Some(v @ 1..=20) if i32::from(v) == before => Check::Matched,
        Some(v @ 1..=20) => Check::Changed(v),
        _ => Check::Invalid,
    }
}

pub(crate) fn observed(input: &RcaPlayerInput, key: &str) -> Option<i32> {
    let value = match key {
        "CA" => input.actual_ca?,
        "PA" => input.potential_ability?,
        "leftFoot" => input.left_foot?,
        "rightFoot" => input.right_foot?,
        _ => match key.strip_prefix("pos:") {
            Some(code) => *input.positions.get(code)?,
            None => *input.attributes.get(model_key(key))?,
        },
    };
    let max = if matches!(key, "CA" | "PA") {
        200.0
    } else {
        20.0
    };
    let min = if key.starts_with("pos:") { 0.0 } else { 1.0 };
    (value.fract() == 0.0 && (min..=max).contains(&value)).then_some(value as i32)
}

fn overlay(input: &mut RcaPlayerInput, key: &str, value: i32) -> bool {
    let number = f64::from(value);
    match key {
        "CA" if (1..=200).contains(&value) => input.actual_ca = Some(number),
        "PA" if (1..=200).contains(&value) => input.potential_ability = Some(number),
        "leftFoot" if (1..=20).contains(&value) && input.left_foot.is_some() => {
            input.left_foot = Some(number);
        }
        "rightFoot" if (1..=20).contains(&value) && input.right_foot.is_some() => {
            input.right_foot = Some(number);
        }
        _ => {
            if let Some(position) = key.strip_prefix("pos:") {
                if !(0..=20).contains(&value) || !ALL_POSITIONS.contains(&position) {
                    return false;
                }
                input.positions.insert(position.to_owned(), number);
            } else {
                let Some(attr) = input.attributes.get_mut(model_key(key)) else {
                    return false;
                };
                if !(1..=20).contains(&value) {
                    return false;
                }
                *attr = number;
            }
        }
    }
    true
}

type Edits = BTreeMap<(u32, String), i32>;
type TextEdits = BTreeMap<(u32, String), String>;

#[derive(Default)]
pub(crate) struct DraftHistory(std::collections::VecDeque<Snapshot>);

#[derive(PartialEq)]
struct Snapshot {
    uid: u32,
    originals: Edits,
    numbers: Edits,
    text: TextEdits,
}

fn for_uid<T: Clone>(map: &BTreeMap<(u32, String), T>, uid: u32) -> BTreeMap<(u32, String), T> {
    map.range((uid, String::new())..)
        .take_while(|(k, _)| k.0 == uid)
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

impl DraftHistory {
    pub(crate) fn record(
        &mut self,
        uid: u32,
        originals: &Edits,
        numbers: &Edits,
        text: &TextEdits,
    ) {
        let entry = Snapshot {
            uid,
            originals: for_uid(originals, uid),
            numbers: for_uid(numbers, uid),
            text: for_uid(text, uid),
        };
        if self.0.back() == Some(&entry) {
            return;
        }
        if self.0.len() >= 32 {
            self.0.pop_front();
        }
        self.0.push_back(entry);
    }

    pub(crate) fn has(&self, uid: u32) -> bool {
        self.0.iter().any(|s| s.uid == uid)
    }

    pub(crate) fn undo(
        &mut self,
        uid: u32,
        originals: &mut Edits,
        numbers: &mut Edits,
        text: &mut TextEdits,
    ) -> bool {
        while let Some(i) = self.0.iter().rposition(|s| s.uid == uid) {
            let Some(previous) = self.0.remove(i) else {
                return false;
            };
            if previous.originals == for_uid(originals, uid)
                && previous.numbers == for_uid(numbers, uid)
                && previous.text == for_uid(text, uid)
            {
                continue;
            }
            originals.retain(|k, _| k.0 != uid);
            numbers.retain(|k, _| k.0 != uid);
            text.retain(|k, _| k.0 != uid);
            originals.extend(previous.originals);
            numbers.extend(previous.numbers);
            text.extend(previous.text);
            return true;
        }
        false
    }
}

/// Every proposed value must match its first observation. Never show a partial projection.
pub(crate) fn project(
    uid: u32,
    original: &RcaPlayerInput,
    originals: &Edits,
    drafts: &Edits,
) -> Option<RcaPlayerInput> {
    let mut projected = original.clone();
    let mut changed = false;
    for (key, next) in drafts {
        if key.0 != uid {
            continue;
        }
        let old = originals.get(key)?;
        if old == next
            || observed(original, &key.1) != Some(*old)
            || observed(&projected, &key.1) != Some(*old)
            || !overlay(&mut projected, &key.1, *next)
        {
            return None;
        }
        changed = true;
    }
    changed.then_some(projected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use managerhub_domain::rca;

    #[test]
    fn undo_restores_grouped_edits_and_originals_for_only_the_selected_uid() {
        let mut history = DraftHistory::default();
        let (mut o, mut n, mut t) = (Edits::new(), Edits::new(), TextEdits::new());
        history.record(66, &o, &n, &t);
        let key = (66, "passing".into());
        o.insert(key.clone(), 14);
        n.insert(key.clone(), 15);
        t.insert((66, "contract:expiry".into()), "2016-01-01".into());
        history.record(66, &o, &n, &t);
        o.clear();
        n.clear();
        t.clear();
        n.insert((99, "CA".into()), 110);
        assert!(history.has(66));
        assert!(history.undo(66, &mut o, &mut n, &mut t));
        assert_eq!((o[&key], n[&key], t.len()), (14, 15, 1));
        assert!(history.undo(66, &mut o, &mut n, &mut t));
        assert!(o.is_empty() && t.is_empty() && !history.has(66));
        assert_eq!(n, Edits::from([((99, "CA".into()), 110)]));
        assert!(!history.undo(66, &mut o, &mut n, &mut t));
    }

    #[test]
    fn fresh_passing_must_match_the_original_even_if_fm_now_equals_the_draft() {
        assert_eq!(check_passing(12, 13, Some(12)), Check::Matched);
        assert_eq!(check_passing(12, 13, Some(13)), Check::Changed(13));
        assert_eq!(check_passing(12, 13, None), Check::Invalid);
        assert_eq!(check_passing(12, 12, Some(12)), Check::Invalid);
        assert_eq!(check_passing(12, 21, Some(12)), Check::Invalid);
    }

    #[test]
    fn preview_changes_only_explicit_inputs_and_never_infers_ca_or_pa() {
        let mut original = RcaPlayerInput {
            actual_ca: Some(140.0),
            potential_ability: Some(160.0),
            left_foot: Some(9.0),
            ..Default::default()
        };
        original.attributes.insert("vision".into(), 13.0);
        original.positions.insert("ST".into(), 16.0);
        let mut draft = original.clone();
        assert!(overlay(&mut draft, "creativity", 17));
        assert!(overlay(&mut draft, "leftFoot", 14));
        assert!(overlay(&mut draft, "pos:ST", 19));
        assert_eq!(observed(&draft, "creativity"), Some(17));
        assert_eq!(observed(&draft, "pos:ST"), Some(19));
        assert_eq!(observed(&draft, "leftFoot"), Some(14));
        assert_eq!(observed(&original, "creativity"), Some(13));
        assert!(!overlay(&mut draft, "staff:ca", 200));
        assert!(!overlay(&mut draft, "CA", 201));
        assert!(!overlay(&mut draft, "pos:unknown", 20));
        assert_eq!(draft.actual_ca, original.actual_ca);
        assert_eq!(draft.potential_ability, original.potential_ability);
        let summary = rca::inspect_ability(&draft, Some("FM2013"), Some("13.3.3f359652"));
        assert!(!summary.auto_match_available);
        assert_eq!(summary.recommended_ca, None);
    }

    #[test]
    fn incomplete_or_stale_drafts_never_produce_a_partial_projection() {
        let mut player = RcaPlayerInput {
            actual_ca: Some(120.0),
            potential_ability: Some(150.0),
            ..Default::default()
        };
        player.positions.insert("ST".into(), 0.0);
        let ca = (42, "CA".to_string());
        let st = (42, "pos:ST".to_string());
        let originals = Edits::from([(ca.clone(), 120), (st.clone(), 0)]);
        let mut drafts = Edits::from([(ca.clone(), 123), (st.clone(), 10)]);
        let result = project(42, &player, &originals, &drafts).unwrap();
        assert_eq!(result.potential_ability, Some(150.0));
        assert_eq!(result.positions["ST"], 10.0);
        assert!(project(43, &player, &originals, &drafts).is_none());
        drafts.insert(st.clone(), 21);
        assert!(project(42, &player, &originals, &drafts).is_none());
        drafts.insert(st, 10);
        player.positions.clear();
        assert!(project(42, &player, &originals, &drafts).is_none());
        player.positions.insert("ST".into(), 0.0);
        player.actual_ca = Some(121.0);
        assert!(project(42, &player, &originals, &drafts).is_none());
        assert_eq!(drafts[&ca], 123);
    }
}
