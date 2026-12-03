//! FM2013 draft-only field registry and sparse reversible transactions.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::OnceLock,
};

pub const MAX_TRANSACTION_FIELDS: usize = 2_048;
pub const MAX_DRAFT_FIELDS: usize = 20_000;
pub const MAX_HISTORY_TRANSACTIONS: usize = 100;
const MAX_HISTORY_DELTAS: usize = 50_000;
pub const MAX_CHANGE_PAGE: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftEntity {
    Player,
    Staff,
    Club,
    Stadium,
}

#[derive(Debug, Deserialize)]
pub struct FieldSpec {
    path: String,
    range: Option<[i32; 2]>,
    alias: Option<String>,
    mass: Option<bool>,
}

type Registry = BTreeMap<DraftEntity, BTreeMap<String, FieldSpec>>;

pub fn registry(kind: DraftEntity) -> &'static BTreeMap<String, FieldSpec> {
    static FIELDS: OnceLock<Registry> = OnceLock::new();
    &FIELDS.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../packages/domain/src/fm2013-draft-fields.json"
        ))
        .expect("Embedded FM2013 field registry must be valid")
    })[&kind]
}

impl FieldSpec {
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn range(&self) -> Option<[i32; 2]> {
        self.range
    }
    pub fn canonical(&self) -> bool {
        self.alias.is_none()
    }
    pub fn mass_editable(&self) -> bool {
        self.canonical() && self.range.is_some() && self.mass != Some(false)
    }
    pub fn valid(&self, value: &DraftValue) -> bool {
        match (self.range, value) {
            (Some([min, max]), DraftValue::Number(value)) => (min..=max).contains(value),
            (None, DraftValue::Date(value)) => valid_date(value),
            _ => false,
        }
    }
}

pub(crate) fn valid_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return false;
    }
    // ASCII and exact width guaranteed above.
    let year = value[..4].parse::<u32>().unwrap_or(0);
    let month = value[5..7].parse::<u32>().unwrap_or(0);
    let day = value[8..].parse::<u32>().unwrap_or(0);
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    };
    (1850..=2200).contains(&year) && (1..=days).contains(&day)
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum DraftValue {
    Number(i32),
    Date(String),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DraftInput {
    pub kind: DraftEntity,
    pub uid: i32,
    pub field: String,
    pub value: DraftValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct DraftKey {
    pub kind: DraftEntity,
    pub uid: i32,
    pub field: &'static str,
}

impl DraftKey {
    pub fn resolve(kind: DraftEntity, uid: i32, field: &str) -> Option<Self> {
        let fields = registry(kind);
        let (id, spec) = fields.get_key_value(field)?;
        let canonical = match &spec.alias {
            Some(alias) => fields.get_key_value(alias)?.0,
            None => id,
        };
        Some(Self {
            kind,
            uid,
            field: canonical,
        })
    }
    pub fn spec(self) -> &'static FieldSpec {
        &registry(self.kind)[self.field]
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DraftChange {
    #[serde(flatten)]
    pub key: DraftKey,
    pub original: DraftValue,
    pub before: DraftValue,
    pub after: DraftValue,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DraftFieldChange {
    #[serde(flatten)]
    pub key: DraftKey,
    pub original: DraftValue,
    pub value: DraftValue,
}

#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DraftStatus {
    pub changed_fields: usize,
    pub undo_count: usize,
    pub redo_count: usize,
    pub history_truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftError {
    InvalidField,
    Unavailable,
    InvalidValue,
    ConflictingFields,
    Limit,
    InvalidCapacity,
}

pub struct PreparedDraft(Vec<DraftChange>);
impl PreparedDraft {
    pub fn changes(&self) -> &[DraftChange] {
        &self.0
    }
}

#[derive(Default)]
pub struct DraftBook {
    overlay: BTreeMap<DraftKey, DraftFieldChange>,
    past: VecDeque<Vec<DraftChange>>,
    future: Vec<Vec<DraftChange>>,
    history_deltas: usize,
    history_truncated: bool,
}

impl DraftBook {
    pub fn status(&self) -> DraftStatus {
        DraftStatus {
            changed_fields: self.overlay.len(),
            undo_count: self.past.len(),
            redo_count: self.future.len(),
            history_truncated: self.history_truncated,
        }
    }
    pub fn has_work(&self) -> bool {
        !self.overlay.is_empty() || !self.past.is_empty() || !self.future.is_empty()
    }
    pub fn has_entity(&self, kind: DraftEntity, uid: i32) -> bool {
        self.overlay
            .range(
                DraftKey {
                    kind,
                    uid,
                    field: "",
                }..,
            )
            .next()
            .is_some_and(|(key, _)| key.kind == kind && key.uid == uid)
    }

    pub fn get(&self, key: DraftKey) -> Option<&DraftValue> {
        self.overlay.get(&key).map(|value| &value.value)
    }
    pub fn current_changes(&self) -> impl Iterator<Item = &DraftFieldChange> {
        self.overlay.values()
    }
    pub fn changes(&self, offset: usize, limit: usize) -> Option<Vec<DraftFieldChange>> {
        (limit > 0 && limit <= MAX_CHANGE_PAGE && offset <= self.overlay.len()).then(|| {
            self.overlay
                .values()
                .skip(offset)
                .take(limit)
                .cloned()
                .collect()
        })
    }
    pub fn preview(
        &self,
        inputs: Vec<DraftInput>,
        mut read: impl FnMut(DraftKey) -> Option<DraftValue>,
    ) -> Result<PreparedDraft, DraftError> {
        if inputs.is_empty() || inputs.len() > MAX_TRANSACTION_FIELDS {
            return Err(DraftError::Limit);
        }
        let mut proposed = BTreeMap::new();
        for input in inputs {
            let key = DraftKey::resolve(input.kind, input.uid, &input.field)
                .ok_or(DraftError::InvalidField)?;
            if !key.spec().valid(&input.value) {
                return Err(DraftError::InvalidValue);
            }
            if let Some(previous) = proposed.insert(key, input.value.clone())
                && previous != input.value
            {
                return Err(DraftError::ConflictingFields);
            }
        }
        // Validate jointly proposed capacity/seating changes, including already staged values.
        for key in proposed.keys().filter(|key| {
            key.kind == DraftEntity::Stadium && matches!(key.field, "capacity" | "seatingCapacity")
        }) {
            let number = |field: &str, read: &mut dyn FnMut(DraftKey) -> Option<DraftValue>| {
                let key = DraftKey::resolve(key.kind, key.uid, field)?;
                match proposed
                    .get(&key)
                    .or_else(|| self.get(key))
                    .cloned()
                    .or_else(|| read(key))?
                {
                    DraftValue::Number(value) => Some(value),
                    _ => None,
                }
            };
            let capacity = number("capacity", &mut read).ok_or(DraftError::Unavailable)?;
            let seats = number("seatingCapacity", &mut read).ok_or(DraftError::Unavailable)?;
            if seats > capacity {
                return Err(DraftError::InvalidCapacity);
            }
        }
        let mut count = self.overlay.len();
        let mut changes = Vec::new();
        for (key, after) in proposed {
            let existing = self.overlay.get(&key);
            let original = existing
                .map(|change| change.original.clone())
                .or_else(|| read(key))
                .ok_or(DraftError::Unavailable)?;
            let before = existing
                .map(|change| change.value.clone())
                .unwrap_or_else(|| original.clone());
            if before == after {
                continue;
            }
            match (existing.is_some(), original == after) {
                (true, true) => count -= 1,
                (false, false) => count += 1,
                _ => {}
            }
            changes.push(DraftChange {
                key,
                original,
                before,
                after,
            });
        }
        if count > MAX_DRAFT_FIELDS {
            return Err(DraftError::Limit);
        }
        Ok(PreparedDraft(changes))
    }
    fn project(&mut self, changes: &[DraftChange], undo: bool) {
        for change in changes {
            let value = if undo { &change.before } else { &change.after };
            if value == &change.original {
                self.overlay.remove(&change.key);
            } else {
                self.overlay.insert(
                    change.key,
                    DraftFieldChange {
                        key: change.key,
                        original: change.original.clone(),
                        value: value.clone(),
                    },
                );
            }
        }
    }
    // Only validated preview deltas are accepted by the session, never renderer-supplied originals.
    pub fn apply(&mut self, prepared: PreparedDraft) -> bool {
        let changes = prepared.0;
        if changes.is_empty() {
            return false;
        }
        self.project(&changes, false);
        self.history_deltas -= self
            .future
            .drain(..)
            .map(|entry| entry.len())
            .sum::<usize>();
        self.history_deltas += changes.len();
        self.past.push_back(changes);
        while self.past.len() > MAX_HISTORY_TRANSACTIONS || self.history_deltas > MAX_HISTORY_DELTAS
        {
            if let Some(oldest) = self.past.pop_front() {
                self.history_deltas -= oldest.len();
                self.history_truncated = true;
            }
        }
        true
    }
    pub fn undo(&mut self) -> bool {
        let Some(changes) = self.past.pop_back() else {
            return false;
        };
        self.project(&changes, true);
        self.future.push(changes);
        true
    }
    pub fn redo(&mut self) -> bool {
        let Some(changes) = self.future.pop() else {
            return false;
        };
        self.project(&changes, false);
        self.past.push_back(changes);
        true
    }
    pub fn discard(&mut self) {
        *self = Self::default();
    }
}
