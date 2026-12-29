//! Shared rules for live draft previews and fresh checks. No mutation capability.
use chrono::Datelike;
use managerhub_domain::rca::RcaPlayerInput;
use managerhub_fm_live::writer::{HiddenField, LiveField, PersonalityField, ReputationField};
use managerhub_fm_live::{ContractObservation, EditorValues};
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

pub(crate) fn native_key(model: &str) -> &str {
    match model {
        "vision" => "creativity",
        "workRate" => "workrate",
        "leadership" => "influence",
        "jumpingReach" => "jumping",
        "aerialReach" => "aerialAbility",
        "freeKickTaking" => "freekicks",
        "longThrows" => "longthrows",
        _ => model,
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

pub(crate) fn observed_extended(
    input: &RcaPlayerInput,
    editor: Option<&EditorValues>,
    key: &str,
) -> Option<i32> {
    if let Some(val) = observed(input, key) {
        return Some(val);
    }
    let editor = editor?;
    match LiveField::from_draft_key(key).ok()? {
        LiveField::Hidden(field) => {
            let h = editor.hidden()?;
            let v = match field {
                HiddenField::Dirtiness => h.dirtiness,
                HiddenField::Consistency => h.consistency,
                HiddenField::ImportantMatches => h.important_matches,
                HiddenField::InjuryProneness => h.injury_proneness,
                HiddenField::Versatility => h.versatility,
            };
            (1..=20).contains(&v).then_some(i32::from(v))
        }
        LiveField::Personality(field) => {
            let p = editor.personality()?;
            let v = match field {
                PersonalityField::Adaptability => p.adaptability,
                PersonalityField::Ambition => p.ambition,
                PersonalityField::Loyalty => p.loyalty,
                PersonalityField::Pressure => p.pressure,
                PersonalityField::Professionalism => p.professionalism,
                PersonalityField::Sportsmanship => p.sportsmanship,
                PersonalityField::Temperament => p.temperament,
                PersonalityField::Controversy => p.controversy,
            };
            (1..=20).contains(&v).then_some(i32::from(v))
        }
        LiveField::Reputation(field) => {
            let v = editor.vitals()?;
            let rep = match field {
                ReputationField::Home => v.home_reputation,
                ReputationField::Current => v.current_reputation,
                ReputationField::World => v.world_reputation,
            };
            (0..=10_000).contains(&rep).then_some(i32::from(rep))
        }
        LiveField::WeightKg => {
            let w = editor.vitals()?.weight_kg;
            (0..=200).contains(&w).then_some(i32::from(w))
        }
        LiveField::HeightCm => {
            let h = editor.vitals()?.height_cm;
            (0..=250).contains(&h).then_some(i32::from(h))
        }
        LiveField::IntCaps => Some(i32::from(editor.vitals()?.int_caps)),
        LiveField::U21Caps => Some(i32::from(editor.vitals()?.u21_caps)),
        LiveField::IntGoals => Some(i32::from(editor.vitals()?.int_goals)),
        LiveField::U21Goals => Some(i32::from(editor.vitals()?.u21_goals)),
        LiveField::Condition => Some(i32::from(editor.dynamic()?.condition_x100)),
        LiveField::MatchSharpness => Some(i32::from(editor.dynamic()?.match_sharpness_x100)),
        LiveField::Jadedness => Some(i32::from(editor.dynamic()?.jadedness)),
        LiveField::Morale => Some(i32::from(editor.dynamic()?.morale)),
        LiveField::MarketValue => Some(editor.dynamic()?.market_value_gbp),
        LiveField::AskingPrice => Some(editor.dynamic()?.asking_price_gbp.unwrap_or(-1)),
        LiveField::WeeklyWage => match editor.contracts() {
            ContractObservation::Observed(rows) => rows.first().and_then(|c| c.weekly_wage_gbp()),
            _ => None,
        },
        LiveField::SquadNumber => match editor.contracts() {
            ContractObservation::Observed(rows) => {
                rows.first().and_then(|c| c.squad_number()).map(i32::from)
            }
            _ => None,
        },
        LiveField::ContractExpiryDate => match editor.contracts() {
            ContractObservation::Observed(rows) => rows
                .first()
                .and_then(|c| c.expiry_date())
                .filter(|d| d.year() > 1900)
                .map(|d| d.year() * 10_000 + d.month() as i32 * 100 + d.day() as i32),
            _ => None,
        },
        LiveField::PreferredMovesLow => Some(editor.vitals()?.preferred_moves_low()),
        LiveField::PreferredMovesHigh => Some(editor.vitals()?.preferred_moves_high()),
        LiveField::PrimaryInjuryMinDays => editor
            .active_injuries()
            .first()
            .map(|inj| i32::from(inj.minimum_days)),
        LiveField::PrimaryInjuryExtraDays => editor
            .active_injuries()
            .first()
            .map(|inj| i32::from(inj.extra_days)),
        LiveField::MinimumFeeReleaseClause => match editor.contracts() {
            ContractObservation::Observed(rows) => {
                rows.first().and_then(|c| c.minimum_fee_release_gbp())
            }
            _ => None,
        },
        LiveField::BirthDate => editor
            .birth_date()
            .filter(|d| (1940..=2010).contains(&d.year()))
            .map(|d| d.year() * 10_000 + d.month() as i32 * 100 + d.day() as i32),
        LiveField::ContractSquadStatus => match editor.contracts() {
            ContractObservation::Observed(rows) => {
                rows.first().and_then(|c| c.team_status()).map(i32::from)
            }
            _ => None,
        },
        LiveField::ContractHappiness => match editor.contracts() {
            ContractObservation::Observed(rows) => {
                rows.first().and_then(|c| c.happiness()).map(i32::from)
            }
            _ => None,
        },
        LiveField::LanguageFluency(idx) => editor
            .spoken_languages()
            .iter()
            .find(|l| l.index == idx)
            .map(|l| i32::from(l.fluency)),
        LiveField::RelationStrength(idx) => editor
            .relations()
            .iter()
            .find(|r| r.raw_index == idx && r.kind.has_strength_score())
            .map(|r| i32::from(r.value)),
        LiveField::ActiveBanCount => editor.dynamic().map(|d| i32::from(d.ban_count)),
        LiveField::Attribute(_)
        | LiveField::Position(_)
        | LiveField::CurrentAbility
        | LiveField::PotentialAbility => None,
    }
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
pub(crate) struct DraftHistory {
    entries: std::collections::VecDeque<Snapshot>,
    derived_ca: std::collections::BTreeSet<u32>,
    follow_estimate: std::collections::BTreeSet<u32>,
}

#[derive(PartialEq)]
struct Snapshot {
    uid: u32,
    derived_ca: bool,
    follow_estimate: bool,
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

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct FieldReview {
    pub(crate) key: String,
    pub(crate) original: Option<i32>,
    pub(crate) draft: i32,
    pub(crate) current: Option<i32>,
}

impl FieldReview {
    pub(crate) fn matches(&self) -> bool {
        self.original.is_some() && self.current == self.original
    }
}

/// Compare displayed values only. Raw ratings and unedited inputs still require
/// the independent whole-player comparison before any action can be offered.
#[cfg(test)]
pub(crate) fn compare_fields(
    uid: u32,
    originals: &Edits,
    drafts: &Edits,
    fresh: &RcaPlayerInput,
) -> Vec<FieldReview> {
    compare_fields_extended(uid, originals, drafts, fresh, None)
}

pub(crate) fn compare_fields_extended(
    uid: u32,
    originals: &Edits,
    drafts: &Edits,
    fresh: &RcaPlayerInput,
    fresh_editor: Option<&EditorValues>,
) -> Vec<FieldReview> {
    let mut rows: Vec<_> = for_uid(drafts, uid)
        .into_iter()
        .map(|(k, draft)| FieldReview {
            original: originals.get(&k).copied(),
            current: observed_extended(fresh, fresh_editor, &k.1),
            key: k.1,
            draft,
        })
        .collect();
    rows.sort_by_key(FieldReview::matches);
    rows
}

impl DraftHistory {
    pub(crate) fn follows_estimate(&self, uid: u32) -> bool {
        self.follow_estimate.contains(&uid)
    }

    /// Attach an advisory RCA-derived CA estimate to the input edit just recorded.
    /// Single undo entry, never overrides manual CA/PA edits, and never mutates PA.
    pub(crate) fn follow_draft_ca(
        &mut self,
        uid: u32,
        before: u16,
        next: u16,
        originals: &mut Edits,
        numbers: &mut Edits,
    ) {
        let key = (uid, "CA".to_owned());
        if !(1..=200).contains(&before)
            || !(1..=200).contains(&next)
            || numbers.contains_key(&key)
            || numbers.contains_key(&(uid, "PA".into()))
            || !numbers.keys().any(|(id, _)| *id == uid)
        {
            return;
        }
        self.follow_estimate.insert(uid);
        if next != before {
            originals.insert(key.clone(), before.into());
            numbers.insert(key, next.into());
            self.mark_derived_ca(uid);
        }
    }

    pub(crate) fn mark_derived_ca(&mut self, uid: u32) {
        self.derived_ca.insert(uid);
    }

    pub(crate) fn ca_is_derived(&self, uid: u32) -> bool {
        self.derived_ca.contains(&uid)
    }

    /// Record both the inputs and their provenance in a single undo step.
    /// Any subsequent edit invalidates the dependent estimate. An explicitly
    /// entered CA has no such dependency and must survive other edits.
    pub(crate) fn begin_edit(
        &mut self,
        uid: u32,
        originals: &mut Edits,
        numbers: &mut Edits,
        text: &TextEdits,
    ) {
        self.record(uid, originals, numbers, text);
        self.follow_estimate.remove(&uid);
        if self.derived_ca.remove(&uid) {
            let key = (uid, "CA".to_owned());
            originals.remove(&key);
            numbers.remove(&key);
        }
    }

    pub(crate) fn record(
        &mut self,
        uid: u32,
        originals: &Edits,
        numbers: &Edits,
        text: &TextEdits,
    ) {
        let entry = Snapshot {
            uid,
            derived_ca: self.ca_is_derived(uid),
            follow_estimate: self.follows_estimate(uid),
            originals: for_uid(originals, uid),
            numbers: for_uid(numbers, uid),
            text: for_uid(text, uid),
        };
        if self.entries.back() == Some(&entry) {
            return;
        }
        if self.entries.len() >= 32 {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }

    pub(crate) fn has(&self, uid: u32) -> bool {
        self.entries.iter().any(|s| s.uid == uid)
    }

    pub(crate) fn undo(
        &mut self,
        uid: u32,
        originals: &mut Edits,
        numbers: &mut Edits,
        text: &mut TextEdits,
    ) -> bool {
        while let Some(i) = self.entries.iter().rposition(|s| s.uid == uid) {
            let Some(previous) = self.entries.remove(i) else {
                return false;
            };
            if previous.derived_ca == self.ca_is_derived(uid)
                && previous.follow_estimate == self.follows_estimate(uid)
                && previous.originals == for_uid(originals, uid)
                && previous.numbers == for_uid(numbers, uid)
                && previous.text == for_uid(text, uid)
            {
                continue;
            }
            originals.retain(|k, _| k.0 != uid);
            numbers.retain(|k, _| k.0 != uid);
            text.retain(|k, _| k.0 != uid);
            if previous.follow_estimate {
                self.follow_estimate.insert(uid);
            } else {
                self.follow_estimate.remove(&uid);
            }
            if previous.derived_ca {
                self.mark_derived_ca(uid);
            } else {
                self.derived_ca.remove(&uid);
            }
            originals.extend(previous.originals);
            numbers.extend(previous.numbers);
            text.extend(previous.text);
            return true;
        }
        false
    }
}

/// Every proposed value must match its first observation. Never show a partial projection.
#[cfg(test)]
pub(crate) fn project(
    uid: u32,
    original: &RcaPlayerInput,
    originals: &Edits,
    drafts: &Edits,
) -> Option<RcaPlayerInput> {
    project_extended(uid, original, None, originals, drafts)
}

pub(crate) fn project_extended(
    uid: u32,
    original: &RcaPlayerInput,
    editor: Option<&EditorValues>,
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
        if old == next {
            return None;
        }
        if observed(original, &key.1).is_some() {
            if observed(original, &key.1) != Some(*old)
                || observed(&projected, &key.1) != Some(*old)
                || !overlay(&mut projected, &key.1, *next)
            {
                return None;
            }
        } else {
            let field = LiveField::from_draft_key(&key.1).ok()?;
            if observed_extended(original, editor, &key.1) != Some(*old)
                || !field.valid_range().contains(next)
            {
                return None;
            }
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
    fn review_lists_every_selected_edit_with_conflicts_first() {
        let mut fresh = RcaPlayerInput {
            actual_ca: Some(140.0),
            potential_ability: Some(160.0),
            left_foot: Some(9.0),
            ..Default::default()
        };
        fresh.attributes.insert("vision".into(), 13.0);
        fresh.attributes.insert("passing".into(), 15.0);
        fresh.positions.insert("ST".into(), 0.0);
        let mut originals: Edits = [
            ("CA", 140),
            ("PA", 160),
            ("pos:ST", 0),
            ("leftFoot", 9),
            ("rightFoot", 19),
            ("creativity", 13),
            ("passing", 14),
        ]
        .into_iter()
        .map(|(key, v)| ((42, key.into()), v))
        .collect();
        originals.insert((43, "passing".into()), 9);
        let drafts = originals.iter().map(|(k, v)| (k.clone(), v + 1)).collect();
        let rows = compare_fields(42, &originals, &drafts, &fresh);
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[0].key, "passing");
        assert_eq!(
            (rows[0].original, rows[0].draft, rows[0].current),
            (Some(14), 15, Some(15))
        );
        assert_eq!(rows[1].key, "rightFoot");
        assert_eq!(rows[1].current, None);
        assert!(rows[..2].iter().all(|r| !r.matches()));
        assert!(rows[2..].iter().all(FieldReview::matches));
    }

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
    fn qa_follow_groups_ca_with_each_edit_and_stops_on_manual_ability() {
        let mut h = DraftHistory::default();
        let ca = (42, "CA".to_owned());
        let foot = (42, "leftFoot".to_owned());
        let mut o = Edits::from([(foot.clone(), 5)]);
        let mut n = Edits::from([(foot.clone(), 6)]);
        let mut text = TextEdits::new();
        h.begin_edit(42, &mut o, &mut n, &text);
        h.follow_draft_ca(42, 136, 143, &mut o, &mut n);
        assert!(h.follows_estimate(42) && !h.follows_estimate(43));
        h.begin_edit(42, &mut o, &mut n, &text);
        n.insert(foot.clone(), 7);
        h.follow_draft_ca(42, 136, 144, &mut o, &mut n);
        assert_eq!((o[&ca], n[&ca]), (136, 144));
        assert!(h.undo(42, &mut o, &mut n, &mut text));
        assert_eq!((n[&foot], n[&ca]), (6, 143));
        assert!(h.follows_estimate(42));
        assert!(h.undo(42, &mut o, &mut n, &mut text));
        assert!(!n.contains_key(&ca) && !h.follows_estimate(42));
        h.follow_draft_ca(42, 136, 136, &mut o, &mut n);
        assert!(h.follows_estimate(42) && !n.contains_key(&ca));
        h.begin_edit(42, &mut o, &mut n, &text);
        n.insert(ca.clone(), 155);
        h.follow_draft_ca(42, 136, 143, &mut o, &mut n);
        assert_eq!(n[&ca], 155);
        assert!(!h.follows_estimate(42));
        n.remove(&ca);
        n.insert((42, "PA".into()), 160);
        h.follow_draft_ca(42, 136, 143, &mut o, &mut n);
        assert!(!h.follows_estimate(42) && !n.contains_key(&ca));
    }

    #[test]
    fn stale_ca_estimate_is_removed_and_undo_restores_its_provenance() {
        let mut h = DraftHistory::default();
        let ca = (66, "CA".to_owned());
        let other = (99, "CA".to_owned());
        let passing = (66, "passing".to_owned());
        let mut o = Edits::from([
            (ca.clone(), 144),
            (other.clone(), 99),
            (passing.clone(), 14),
        ]);
        let mut n = Edits::from([
            (ca.clone(), 146),
            (other.clone(), 100),
            (passing.clone(), 16),
        ]);
        let mut t = TextEdits::new();
        h.mark_derived_ca(66);
        h.begin_edit(99, &mut o, &mut n, &t);
        assert_eq!(n[&other], 100);
        assert!(h.ca_is_derived(66));
        h.begin_edit(66, &mut o, &mut n, &t);
        n.insert(passing.clone(), 17);
        assert!(!n.contains_key(&ca) && !o.contains_key(&ca));
        assert!(!h.ca_is_derived(66));
        assert!(h.undo(66, &mut o, &mut n, &mut t));
        assert_eq!((n[&passing], o[&ca], n[&ca]), (16, 144, 146));
        assert!(h.ca_is_derived(66));
        h.begin_edit(66, &mut o, &mut n, &t);
        o.insert(ca.clone(), 144);
        n.insert(ca.clone(), 149);
        h.begin_edit(66, &mut o, &mut n, &t);
        assert_eq!(n[&ca], 149);
        assert!(!h.ca_is_derived(66));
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
