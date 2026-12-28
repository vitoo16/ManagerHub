//! Source/plan/revision-bound local manager assumptions, never decoded match facts.
use super::{
    DraftEntity, MAX_COMPARED_OPPONENT_TRIALS, MatchdayData, MatchdayPlanKey, MatchdayRequest,
    OpponentMatchupReport, OpponentTrialEvaluation, OpponentTrialReport, ReadMode,
    SelectionSession, SessionError, SessionMatchday,
    artifacts::{lock_catalogue, persist_record, read_record, timestamp},
};
use managerhub_domain::{
    calendar::calendar_day,
    club_strategy::ContinuityCriteria,
    matchday::{MAX_ABSENCES, Strategy},
    opposition::{PRIORITY_MODEL, Priority},
    squad::{Formation, Plan},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

const SCHEMA: &str = "managerhub.football-workbench.v1";
const MAX_CHARS: usize = 96_000;
const MAX_BYTES: usize = 288_000;
pub const MAX_WORKBENCH_RECORDS: usize = 12;
const ARCHIVE_SCHEMA: &str = "managerhub.football-workbench-archive.v1";
const MAX_ARCHIVE_BYTES: usize = 600_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkbenchKind {
    Contingency,
    Leadership,
    Training,
    Continuity,
    Review,
    Opposition,
}
impl WorkbenchKind {
    fn name(self) -> &'static str {
        match self {
            Self::Contingency => "contingency",
            Self::Leadership => "leadership",
            Self::Training => "training",
            Self::Continuity => "continuity",
            Self::Review => "review",
            Self::Opposition => "opposition",
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkbenchRequest {
    pub kind: WorkbenchKind,
    pub active: MatchdayPlanKey,
    pub plan: Plan,
}
#[derive(Debug, Deserialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum WorkbenchChange {
    Save {
        record_id: String,
        saved_at: String,
        value: Value,
    },
    Remove {
        record_id: String,
    },
    Import {
        archive: String,
    },
    ImportLegacy {
        archive: String,
        expected_legacy_revision: String,
    },
}
#[derive(Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    id: String,
    saved_at: String,
    revision: String,
    value: Value,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Library {
    schema: String,
    scope: String,
    kind: WorkbenchKind,
    records: Vec<Record>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    schema: String,
    storage: String,
    kind: WorkbenchKind,
    raw: String,
    sha256: String,
}
/// Single-use native import review. Only the bounded display summary is
/// exposed; the validated candidate, selection and CAS token remain private.
pub struct ReviewedWorkbenchArchive {
    id: String,
    kind: WorkbenchKind,
    path: PathBuf,
    scope: String,
    revision: String,
    token: Option<String>,
    candidate: Option<String>,
    added: Vec<SavedWorkbenchRecord>,
    duplicates: usize,
    legacy: Option<LegacyArchiveReview>,
}

struct LegacyArchiveReview {
    scope: String,
    revision: String,
    skipped: usize,
}
impl ReviewedWorkbenchArchive {
    pub fn added(&self) -> &[SavedWorkbenchRecord] {
        &self.added
    }
    pub fn duplicates(&self) -> usize {
        self.duplicates
    }
    /// Browser records from other revisions cannot be rebound. None denotes
    /// a native archive; Some(n) denotes the number left in the old archive.
    pub fn legacy_skipped(&self) -> Option<usize> {
        self.legacy.as_ref().map(|legacy| legacy.skipped)
    }
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkbenchSnapshot {
    id: String,
    scope: String,
    revision: String,
    starter_ids: BTreeSet<String>,
    lineup: BTreeMap<String, String>,
    leader_ids: BTreeSet<String>,
    raw: Option<String>,
    token: Option<String>,
}
/// Proof for explicit Browser migration only. No roster, attributes or hidden fields cross IPC.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkbenchLegacyBinding {
    id: String,
    scope: String,
    revision: String,
    legacy_scope: String,
    legacy_revision: String,
}
#[derive(Clone)]
struct Binding {
    scope: String,
    revision: String,
    starters: BTreeSet<String>,
    lineup: BTreeMap<String, String>,
    leaders: BTreeSet<String>,
    club: i32,
    path: PathBuf,
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn json_bytes(value: &impl Serialize) -> Result<Vec<u8>, SessionError> {
    serde_json::to_vec(value).map_err(|_| SessionError::InvalidQuery)
}
fn hex_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn record_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
fn exact<T: DeserializeOwned>(value: &Value, keys: &[&str]) -> Option<T> {
    let fields = value.as_object()?;
    if fields.len() != keys.len() || keys.iter().any(|key| !fields.contains_key(*key)) {
        return None;
    }
    serde_json::from_value(value.clone()).ok()
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Contingency {
    absent_ids: Vec<String>,
    strategy: Strategy,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Leadership {
    captain_id: String,
    vice_id: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManualMatchReview {
    pub opponent: String,
    pub match_date: String,
    pub goals_for: Option<u8>,
    pub goals_against: Option<u8>,
    pub shots_for: Option<u16>,
    pub shots_against: Option<u16>,
    pub possession: Option<u8>,
    pub intention: String,
    pub observation: String,
    pub next_adjustment: String,
}
pub(crate) fn js_whitespace(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000d}' | '\u{0020}' | '\u{00a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}
fn js_trim(s: &str) -> &str {
    s.trim_matches(js_whitespace)
}
/// Native-only, user-selected inputs to a complete hypothetical opponent trial.
/// No derived XI, attributes or result are persisted; restore re-evaluates the
/// original model against the exact current source and plan revision.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpponentTrialAssumption {
    pub opponent_uid: i32,
    pub opponent_name: String,
    pub formation: Formation,
    pub priority: Priority,
    pub model: String,
}
impl OpponentTrialAssumption {
    pub fn from_report(report: &OpponentTrialReport) -> Option<Self> {
        report.trial.as_ref()?;
        Some(Self {
            opponent_uid: report.baseline.opposition.club.uid,
            opponent_name: report.baseline.opposition.club.full_name.clone(),
            formation: report.baseline.opposition.solution.formation,
            priority: report.priority.clone(),
            model: report.model.into(),
        })
    }
    fn parse(value: &Value) -> Option<Self> {
        let scenario = exact::<Self>(
            value,
            &[
                "opponentUid",
                "opponentName",
                "formation",
                "priority",
                "model",
            ],
        )?;
        (scenario.model == PRIORITY_MODEL && scenario.priority.valid_for(scenario.formation))
            .then_some(scenario)
    }
    fn request(&self, context: &WorkbenchRequest) -> MatchdayRequest {
        MatchdayRequest::OpponentTrial {
            uid: self.opponent_uid,
            formation: self.formation,
            plan: context.plan.clone(),
            active: context.active,
            priority: self.priority.clone(),
        }
    }
}

/// Current-revision saved assumptions recomputed together, never persisted as results.
#[derive(Debug)]
pub struct ComparedOpponentTrial {
    pub record_id: String,
    pub saved_at: String,
    pub scenario: OpponentTrialAssumption,
    pub evaluation: OpponentTrialEvaluation,
}

#[derive(Debug)]
pub struct SavedOpponentTrialComparison {
    id: String,
    pub baseline: OpponentMatchupReport,
    pub trials: Vec<ComparedOpponentTrial>,
}

impl SavedOpponentTrialComparison {
    pub fn id(&self) -> &str {
        &self.id
    }
}

/// Typed native presentation of a validated v1 record, including prior revisions.
#[derive(Debug, Clone)]
pub enum WorkbenchValue {
    Contingency {
        absent_ids: Vec<String>,
        strategy: Strategy,
    },
    Leadership {
        captain_id: String,
        vice_id: String,
    },
    Training(u8),
    Continuity(ContinuityCriteria),
    Review(ManualMatchReview),
    Opposition(OpponentTrialAssumption),
}
impl WorkbenchValue {
    pub fn kind(&self) -> WorkbenchKind {
        match self {
            Self::Contingency { .. } => WorkbenchKind::Contingency,
            Self::Leadership { .. } => WorkbenchKind::Leadership,
            Self::Training(_) => WorkbenchKind::Training,
            Self::Continuity(_) => WorkbenchKind::Continuity,
            Self::Review(_) => WorkbenchKind::Review,
            Self::Opposition(_) => WorkbenchKind::Opposition,
        }
    }
    pub fn into_json(self) -> Result<Value, SessionError> {
        match self {
            Self::Contingency {
                absent_ids,
                strategy,
            } => Ok(serde_json::json!({"absentIds":absent_ids,"strategy":strategy})),
            Self::Leadership {
                captain_id,
                vice_id,
            } => Ok(serde_json::json!({"captainId":captain_id,"viceId":vice_id})),
            Self::Training(value) => Ok(Value::from(value)),
            Self::Continuity(value) => {
                serde_json::to_value(value).map_err(|_| SessionError::InvalidQuery)
            }
            Self::Review(value) => {
                serde_json::to_value(value).map_err(|_| SessionError::InvalidQuery)
            }
            Self::Opposition(value) => {
                serde_json::to_value(value).map_err(|_| SessionError::InvalidQuery)
            }
        }
    }
    fn parse(kind: WorkbenchKind, value: Value) -> Result<Self, SessionError> {
        let invalid = |_| SessionError::InvalidQuery;
        match kind {
            WorkbenchKind::Contingency => {
                let v: Contingency = serde_json::from_value(value).map_err(invalid)?;
                Ok(Self::Contingency {
                    absent_ids: v.absent_ids,
                    strategy: v.strategy,
                })
            }
            WorkbenchKind::Leadership => {
                let v: Leadership = serde_json::from_value(value).map_err(invalid)?;
                Ok(Self::Leadership {
                    captain_id: v.captain_id,
                    vice_id: v.vice_id,
                })
            }
            WorkbenchKind::Training => Ok(Self::Training(
                serde_json::from_value(value).map_err(invalid)?,
            )),
            WorkbenchKind::Continuity => Ok(Self::Continuity(
                serde_json::from_value(value).map_err(invalid)?,
            )),
            WorkbenchKind::Review => Ok(Self::Review(
                serde_json::from_value(value).map_err(invalid)?,
            )),
            WorkbenchKind::Opposition => Ok(Self::Opposition(
                serde_json::from_value(value).map_err(invalid)?,
            )),
        }
    }
}
#[derive(Debug)]
pub struct SavedWorkbenchRecord {
    pub id: String,
    pub saved_at: String,
    pub current: bool,
    pub value: WorkbenchValue,
}
impl WorkbenchSnapshot {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn revision(&self) -> &str {
        &self.revision
    }
    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }
    pub fn records(&self) -> Result<Vec<SavedWorkbenchRecord>, SessionError> {
        let Some(raw) = self.raw.as_ref() else {
            return Ok(vec![]);
        };
        let library: Library = serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?;
        library
            .records
            .into_iter()
            .map(|record| {
                Ok(SavedWorkbenchRecord {
                    id: record.id,
                    saved_at: record.saved_at,
                    current: record.revision == self.revision,
                    value: WorkbenchValue::parse(library.kind, record.value)?,
                })
            })
            .collect()
    }
}
fn valid_review(value: &Value) -> bool {
    let Some(r) = exact::<ManualMatchReview>(
        value,
        &[
            "opponent",
            "matchDate",
            "goalsFor",
            "goalsAgainst",
            "shotsFor",
            "shotsAgainst",
            "possession",
            "intention",
            "observation",
            "nextAdjustment",
        ],
    ) else {
        return false;
    };
    r.valid()
}
impl ManualMatchReview {
    pub fn normalize(mut self) -> Option<Self> {
        if [&self.intention, &self.observation, &self.next_adjustment]
            .iter()
            .any(|s| s.encode_utf16().count() > 2000)
        {
            return None;
        }
        self.opponent = js_trim(&self.opponent).into();
        self.intention = js_trim(&self.intention).into();
        self.observation = js_trim(&self.observation).into();
        self.next_adjustment = js_trim(&self.next_adjustment).into();
        self.valid().then_some(self)
    }
    pub fn valid(&self) -> bool {
        let r = self;
        !r.opponent.is_empty()
            && r.opponent.encode_utf16().count() <= 120
            && js_trim(&r.opponent) == r.opponent
            && calendar_day(&r.match_date).is_some()
            && r.goals_for.is_none_or(|n| n <= 99)
            && r.goals_against.is_none_or(|n| n <= 99)
            && r.goals_for.is_some() == r.goals_against.is_some()
            && r.shots_for.is_none_or(|n| n <= 999)
            && r.shots_against.is_none_or(|n| n <= 999)
            && r.possession.is_none_or(|n| n <= 100)
            && [&r.intention, &r.observation, &r.next_adjustment]
                .iter()
                .all(|s| s.encode_utf16().count() <= 2000 && js_trim(s) == s.as_str())
            && (r.goals_for.is_some()
                || r.shots_for.is_some()
                || r.shots_against.is_some()
                || r.possession.is_some()
                || !r.observation.is_empty())
    }
}

mod session;
