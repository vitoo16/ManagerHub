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
impl SelectionSession {
    fn workbench_binding(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
    ) -> Result<Binding, SessionError> {
        let active = self.active(id)?;
        let club = active
            .selection
            .context
            .managed_club
            .as_ref()
            .ok_or(SessionError::InvalidQuery)?
            .uid;
        active.validate_club_plan(club, &request.plan)?;
        let (_, _, mut solutions) =
            active.evaluate_plans(Some(club), std::slice::from_ref(&request.plan), &[])?;
        let solution = solutions
            .pop()
            .filter(|s| s.complete && s.lineup.len() == 11)
            .ok_or(SessionError::InvalidQuery)?;
        let starters: BTreeSet<_> = solution
            .lineup
            .iter()
            .map(|r| r.player_id.clone())
            .collect();
        if starters.len() != 11 {
            return Err(SessionError::InvalidQuery);
        }
        let mut leaders = BTreeSet::new();
        for player in &starters {
            let uid = active
                .club_player_uid(club, player)
                .ok_or(SessionError::InvalidQuery)?;
            let football = active.football(uid).ok_or(SessionError::InvalidQuery)?;
            if ["leadership", "teamwork"].iter().all(|key| {
                football
                    .attribute(key)
                    .is_some_and(|v| (1..=20).contains(&v))
            }) {
                leaders.insert(player.clone());
            }
        }
        let scope = digest(&json_bytes(&(
            "managerhub.native-workbench.scope.v1",
            &active.selection.source.sha256,
            club,
            request.active,
        ))?);
        let mut plan = request.plan.clone();
        plan.excluded_player_ids.sort();
        let lineup: BTreeMap<_, _> = solution
            .lineup
            .iter()
            .map(|r| (r.slot.id.clone(), r.player_id.clone()))
            .collect();
        if lineup.len() != 11 {
            return Err(SessionError::InvalidQuery);
        }
        let mut hash = Sha256::new();
        hash.update(json_bytes(&(
            "managerhub.native-workbench.revision.v1",
            &scope,
            plan,
            &lineup,
        ))?);
        if active.selection.context.mode == ReadMode::Editor {
            for change in active.drafts.current_changes() {
                let key = change.key;
                if key.kind == DraftEntity::Player
                    && (key.field.starts_with("attributes.")
                        || key.field.starts_with("positions.")
                        || matches!(key.field, "weeklyWageGbp" | "contractExpiresAt"))
                    && active
                        .index
                        .public_football(key.uid)
                        .is_some_and(|p| p.identity.club_uid == Some(club))
                {
                    hash.update(json_bytes(change)?);
                    hash.update(b"\n");
                }
            }
        }
        let revision = format!("{:x}", hash.finalize());
        let path = root.join(format!("workbench-{}-{}.json", scope, request.kind.name()));
        Ok(Binding {
            scope,
            revision,
            starters,
            lineup,
            leaders,
            club,
            path,
        })
    }
    fn validate_workbench(
        &self,
        id: &str,
        kind: WorkbenchKind,
        binding: &Binding,
        library: &Library,
    ) -> Result<(), SessionError> {
        if library.schema != SCHEMA
            || library.scope != binding.scope
            || library.kind != kind
            || library.records.len() > MAX_WORKBENCH_RECORDS
        {
            return Err(SessionError::InvalidQuery);
        }
        let active = self.active(id)?;
        let mut ids = BTreeSet::new();
        for r in &library.records {
            let current = r.revision == binding.revision;
            if !record_id(&r.id)
                || !ids.insert(&r.id)
                || !timestamp(&r.saved_at)
                || !hex_digest(&r.revision)
            {
                return Err(SessionError::InvalidQuery);
            }
            let member = |id: &str| active.club_player_uid(binding.club, id).is_some();
            let valid = match kind {
                WorkbenchKind::Contingency => {
                    exact::<Contingency>(&r.value, &["absentIds", "strategy"]).is_some_and(|p| {
                        p.absent_ids.len() <= MAX_ABSENCES
                            && p.absent_ids.iter().collect::<BTreeSet<_>>().len()
                                == p.absent_ids.len()
                            && p.absent_ids
                                .iter()
                                .all(|id| member(id) && (!current || binding.starters.contains(id)))
                    })
                }
                WorkbenchKind::Leadership => {
                    exact::<Leadership>(&r.value, &["captainId", "viceId"]).is_some_and(|p| {
                        (p.vice_id.is_empty() || p.vice_id != p.captain_id)
                            && [&p.captain_id, &p.vice_id].iter().all(|id| {
                                id.is_empty()
                                    || (member(id) && (!current || binding.leaders.contains(*id)))
                            })
                    })
                }
                WorkbenchKind::Training => r.value.as_u64().is_some_and(|n| (1..=20).contains(&n)),
                WorkbenchKind::Continuity => exact::<ContinuityCriteria>(
                    &r.value,
                    &[
                        "years",
                        "maxAge",
                        "maximumWeeklyWageGbp",
                        "minimumAverageFit",
                    ],
                )
                .is_some_and(ContinuityCriteria::valid),
                WorkbenchKind::Review => valid_review(&r.value),
                WorkbenchKind::Opposition => {
                    OpponentTrialAssumption::parse(&r.value).is_some_and(|p| {
                        p.opponent_uid != binding.club
                            && active
                                .index
                                .opponent_club(p.opponent_uid)
                                .is_some_and(|club| club.full_name == p.opponent_name)
                    })
                }
            };
            if !valid {
                return Err(SessionError::InvalidQuery);
            }
        }
        Ok(())
    }
    fn read_workbench_library(
        &self,
        id: &str,
        kind: WorkbenchKind,
        binding: &Binding,
        root: &Path,
    ) -> Result<(Library, Option<String>), SessionError> {
        let raw = read_record(root, &binding.path, MAX_BYTES)?;
        let library = match &raw {
            Some(raw) if raw.encode_utf16().count() <= MAX_CHARS => {
                serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?
            }
            Some(_) => return Err(SessionError::InvalidQuery),
            None => Library {
                schema: SCHEMA.to_owned(),
                scope: binding.scope.clone(),
                kind,
                records: Vec::new(),
            },
        };
        self.validate_workbench(id, kind, binding, &library)?;
        Ok((library, raw))
    }
    pub fn read_workbench(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
    ) -> Result<WorkbenchSnapshot, SessionError> {
        let binding = self.workbench_binding(id, request, root)?;
        let (_, raw) = self.read_workbench_library(id, request.kind, &binding, root)?;
        Ok(snapshot(id, binding, raw))
    }
    fn legacy_binding(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        binding: &Binding,
    ) -> Result<Binding, SessionError> {
        if request.kind == WorkbenchKind::Opposition {
            return Err(SessionError::InvalidQuery);
        }
        let (scope, revision) =
            self.active(id)?
                .legacy_workbench_revision(binding.club, request, &binding.lineup)?;
        Ok(Binding {
            scope,
            revision,
            ..binding.clone()
        })
    }

    /// Validate the complete old catalogue, then copy only the exact current
    /// Browser revision into the independently derived native revision.
    fn rebind_legacy_records(
        &self,
        id: &str,
        kind: WorkbenchKind,
        binding: &Binding,
        legacy: &Binding,
        incoming: Library,
    ) -> Result<(Vec<Record>, usize), SessionError> {
        self.validate_workbench(id, kind, legacy, &incoming)?;
        let total = incoming.records.len();
        let records: Vec<_> = incoming
            .records
            .into_iter()
            .filter(|record| record.revision == legacy.revision)
            .map(|record| Record {
                revision: binding.revision.clone(),
                ..record
            })
            .collect();
        let skipped = total - records.len();
        Ok((records, skipped))
    }

    pub fn workbench_legacy_binding(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
    ) -> Result<WorkbenchLegacyBinding, SessionError> {
        if request.kind == WorkbenchKind::Opposition {
            return Err(SessionError::InvalidQuery);
        }
        let binding = self.workbench_binding(id, request, root)?;
        let legacy = self.legacy_binding(id, request, &binding)?;
        Ok(WorkbenchLegacyBinding {
            id: id.to_owned(),
            scope: binding.scope,
            revision: binding.revision,
            legacy_scope: legacy.scope,
            legacy_revision: legacy.revision,
        })
    }

    fn evaluate_saved_opposition(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        scenario: &OpponentTrialAssumption,
    ) -> Result<SessionMatchday, SessionError> {
        let report = self.matchday(id, scenario.request(request))?;
        if !matches!(report.data(), MatchdayData::OpponentTrial(result)
            if result.trial.is_some()
            && result.baseline.opposition.club.full_name == scenario.opponent_name
            && result.model == scenario.model)
        {
            return Err(SessionError::InvalidQuery);
        }
        Ok(report)
    }

    /// Restore by record identity from the exact reviewed library token and
    /// current plan revision, not a renderer-provided scenario or cached XI.
    pub fn restore_opponent_trial(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        expected_revision: &str,
        expected_token: &str,
        saved_id: &str,
    ) -> Result<SessionMatchday, SessionError> {
        let mut records = self.reviewed_opponent_trials(
            id,
            request,
            root,
            expected_revision,
            expected_token,
            &[saved_id.to_owned()],
        )?;
        let (_, _, scenario) = records.pop().ok_or(SessionError::InvalidQuery)?;
        self.evaluate_saved_opposition(id, request, &scenario)
    }

    fn reviewed_opponent_trials(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        expected_revision: &str,
        expected_token: &str,
        saved_ids: &[String],
    ) -> Result<Vec<(String, String, OpponentTrialAssumption)>, SessionError> {
        if request.kind != WorkbenchKind::Opposition
            || !(1..=MAX_COMPARED_OPPONENT_TRIALS).contains(&saved_ids.len())
            || saved_ids.iter().any(|id| !record_id(id))
            || saved_ids.iter().collect::<BTreeSet<_>>().len() != saved_ids.len()
        {
            return Err(SessionError::InvalidQuery);
        }
        let snapshot = self.read_workbench(id, request, root)?;
        if snapshot.revision() != expected_revision || snapshot.token() != Some(expected_token) {
            return Err(SessionError::StorageConflict);
        }
        let records = snapshot.records()?;
        saved_ids
            .iter()
            .map(|id| {
                let record = records
                    .iter()
                    .find(|r| r.id == *id && r.current)
                    .ok_or(SessionError::InvalidQuery)?;
                let WorkbenchValue::Opposition(scenario) = &record.value else {
                    return Err(SessionError::InvalidQuery);
                };
                Ok((record.id.clone(), record.saved_at.clone(), scenario.clone()))
            })
            .collect()
    }

    /// Compare two or three exact current records against a common hypothetical
    /// opponent XI and own baseline. Recompute them together, with no writes.
    pub fn compare_opponent_trials(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        expected_revision: &str,
        expected_token: &str,
        saved_ids: &[String],
    ) -> Result<SavedOpponentTrialComparison, SessionError> {
        if saved_ids.len() < 2 {
            return Err(SessionError::InvalidQuery);
        }
        let records = self.reviewed_opponent_trials(
            id,
            request,
            root,
            expected_revision,
            expected_token,
            saved_ids,
        )?;
        let first = &records[0].2;
        if records.iter().any(|(_, _, scenario)| {
            scenario.opponent_uid != first.opponent_uid
                || scenario.formation != first.formation
                || scenario.model != first.model
        }) {
            return Err(SessionError::InvalidQuery);
        }
        let active = self.active(id)?;
        let club = active
            .selection
            .context
            .managed_club
            .as_ref()
            .ok_or(SessionError::InvalidQuery)?
            .uid;
        let priorities: Vec<_> = records
            .iter()
            .map(|(_, _, scenario)| scenario.priority.clone())
            .collect();
        let (baseline, results) = active.evaluate_opponent_trials(
            club,
            first.opponent_uid,
            first.formation,
            &request.plan,
            request.active,
            &priorities,
        )?;
        if baseline.opposition.club.full_name != first.opponent_name
            || results.len() != records.len()
        {
            return Err(SessionError::InvalidQuery);
        }
        let trials = records
            .into_iter()
            .zip(results)
            .map(|((record_id, saved_at, scenario), evaluation)| {
                Ok(ComparedOpponentTrial {
                    record_id,
                    saved_at,
                    scenario,
                    evaluation: evaluation.ok_or(SessionError::InvalidQuery)?,
                })
            })
            .collect::<Result<_, SessionError>>()?;
        Ok(SavedOpponentTrialComparison {
            id: id.into(),
            baseline,
            trials,
        })
    }

    /// Export the exact native assumptions catalogue, including prior revisions,
    /// not calculated lineups or any source/save bytes.
    pub fn export_workbench_archive(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        expected_revision: &str,
        expected_token: &str,
    ) -> Result<(String, WorkbenchSnapshot), SessionError> {
        let snapshot = self.read_workbench(id, request, root)?;
        if snapshot.revision() != expected_revision || snapshot.token() != Some(expected_token) {
            return Err(SessionError::StorageConflict);
        }
        let raw = snapshot.raw.as_ref().ok_or(SessionError::InvalidQuery)?;
        let library: Library = serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?;
        if encode_library(&library)? != *raw {
            return Err(SessionError::InvalidQuery);
        }
        let archive = Archive {
            schema: ARCHIVE_SCHEMA.into(),
            storage: "native".into(),
            kind: request.kind,
            sha256: digest(&json_bytes(&(
                ARCHIVE_SCHEMA,
                "native",
                request.kind,
                &raw,
            ))?),
            raw: raw.clone(),
        };
        let encoded = serde_json::to_string(&archive).map_err(|_| SessionError::InvalidQuery)?;
        if encoded.len() > MAX_ARCHIVE_BYTES {
            return Err(SessionError::StorageLimit);
        }
        Ok((encoded, snapshot))
    }

    /// Preview an explicitly selected local file, bound to the displayed
    /// library and working plan. The candidate is frozen, never reread at
    /// confirmation. Current opposition additions must pass the canonical
    /// complete solve; older revisions remain historical assumptions only.
    pub fn review_workbench_archive(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        expected_revision: &str,
        expected_token: Option<&str>,
        path: &Path,
    ) -> Result<(ReviewedWorkbenchArchive, WorkbenchSnapshot), SessionError> {
        let binding = self.workbench_binding(id, request, root)?;
        let (mut local, raw) = self.read_workbench_library(id, request.kind, &binding, root)?;
        let token = raw.as_ref().map(|s| digest(s.as_bytes()));
        if binding.revision != expected_revision || token.as_deref() != expected_token {
            return Err(SessionError::StorageConflict);
        }
        // A hand-edited or ambiguous local catalogue must not be silently
        // normalized as a side effect of importing new records.
        if let Some(raw) = &raw
            && encode_library(&local)? != *raw
        {
            return Err(SessionError::InvalidQuery);
        }
        let encoded = crate::read_bounded_json_path(path, MAX_ARCHIVE_BYTES)?;
        let archive = parse_archive(&encoded, request.kind)?;
        let (records, legacy) = match archive.storage.as_str() {
            "native" => {
                let incoming = decode_archive_payload(&archive, true)?;
                self.validate_workbench(id, request.kind, &binding, &incoming)?;
                (incoming.records, None)
            }
            "browser" => {
                let legacy = self.legacy_binding(id, request, &binding)?;
                // Browser JSON property order differs from the native writer.
                // Reject duplicate keys without requiring native byte ordering.
                let strict: crate::portable_json::StrictValue =
                    serde_json::from_str(&archive.raw).map_err(|_| SessionError::InvalidQuery)?;
                let incoming: Library =
                    serde_json::from_value(strict.0).map_err(|_| SessionError::InvalidQuery)?;
                let (records, skipped) =
                    self.rebind_legacy_records(id, request.kind, &binding, &legacy, incoming)?;
                (
                    records,
                    Some(LegacyArchiveReview {
                        scope: legacy.scope,
                        revision: legacy.revision,
                        skipped,
                    }),
                )
            }
            _ => return Err(SessionError::InvalidQuery),
        };
        let total = records.len();
        let before = local.records.len();
        let count = merge_records(&mut local, records)?;
        self.validate_workbench(id, request.kind, &binding, &local)?;
        let mut added = Vec::with_capacity(count);
        for record in &local.records[before..] {
            let current = record.revision == binding.revision;
            let value = WorkbenchValue::parse(request.kind, record.value.clone())?;
            if current && let WorkbenchValue::Opposition(scenario) = &value {
                self.evaluate_saved_opposition(id, request, scenario)?;
            }
            added.push(SavedWorkbenchRecord {
                id: record.id.clone(),
                saved_at: record.saved_at.clone(),
                current,
                value,
            });
        }
        let candidate = if count == 0 {
            None
        } else {
            Some(encode_library(&local)?)
        };
        let review = ReviewedWorkbenchArchive {
            id: id.into(),
            kind: request.kind,
            path: binding.path.clone(),
            scope: binding.scope.clone(),
            revision: binding.revision.clone(),
            token,
            candidate,
            added,
            duplicates: total - count,
            legacy,
        };
        Ok((review, snapshot(id, binding, raw)))
    }

    /// Consume the exact review under the existing catalogue lock. Never
    /// overwrite a competing update, import across A/B or rebind a revision.
    pub fn confirm_workbench_archive(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        review: ReviewedWorkbenchArchive,
    ) -> Result<WorkbenchSnapshot, SessionError> {
        if review.kind != request.kind || review.id != id {
            return Err(SessionError::InvalidQuery);
        }
        let binding = self.workbench_binding(id, request, root)?;
        if binding.scope != review.scope
            || binding.revision != review.revision
            || binding.path != review.path
        {
            return Err(SessionError::StorageConflict);
        }
        if let Some(legacy) = &review.legacy {
            let current = self.legacy_binding(id, request, &binding)?;
            if current.scope != legacy.scope || current.revision != legacy.revision {
                return Err(SessionError::StorageConflict);
            }
        }
        let _lock = lock_catalogue(root, "workbench.lock")?;
        let (_, raw) = self.read_workbench_library(id, request.kind, &binding, root)?;
        if raw.as_ref().map(|s| digest(s.as_bytes())) != review.token {
            return Err(SessionError::StorageConflict);
        }
        if let Some(next) = review.candidate {
            persist_record(root, &binding.path, &next, false)?;
            Ok(snapshot(id, binding, Some(next)))
        } else {
            Ok(snapshot(id, binding, raw))
        }
    }

    pub fn change_workbench(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        expected_revision: &str,
        expected_token: Option<&str>,
        change: WorkbenchChange,
    ) -> Result<WorkbenchSnapshot, SessionError> {
        let binding = self.workbench_binding(id, request, root)?;
        if binding.revision != expected_revision {
            return Err(SessionError::StorageConflict);
        }
        let _lock = lock_catalogue(root, "workbench.lock")?;
        let (mut library, raw) = self.read_workbench_library(id, request.kind, &binding, root)?;
        if raw.as_ref().map(|s| digest(s.as_bytes())).as_deref() != expected_token {
            return Err(SessionError::StorageConflict);
        }
        match change {
            WorkbenchChange::Save {
                record_id,
                saved_at,
                value,
            } => {
                if library.records.len() >= MAX_WORKBENCH_RECORDS {
                    return Err(SessionError::StorageLimit);
                }
                if request.kind == WorkbenchKind::Opposition {
                    let scenario =
                        OpponentTrialAssumption::parse(&value).ok_or(SessionError::InvalidQuery)?;
                    self.evaluate_saved_opposition(id, request, &scenario)?;
                }
                library.records.insert(
                    0,
                    Record {
                        id: record_id,
                        saved_at,
                        revision: binding.revision.clone(),
                        value,
                    },
                );
            }
            WorkbenchChange::Remove { record_id } => {
                let i = library
                    .records
                    .iter()
                    .position(|record| record.id == record_id)
                    .ok_or(SessionError::InvalidQuery)?;
                library.records.remove(i);
            }
            WorkbenchChange::Import { archive } => {
                if request.kind == WorkbenchKind::Opposition {
                    return Err(SessionError::InvalidQuery);
                }
                let incoming = decode_archive(&archive, "native", request.kind)?;
                self.validate_workbench(id, request.kind, &binding, &incoming)?;
                if merge_records(&mut library, incoming.records)? == 0 {
                    return Ok(snapshot(id, binding, raw));
                }
            }
            WorkbenchChange::ImportLegacy {
                archive,
                expected_legacy_revision,
            } => {
                if request.kind == WorkbenchKind::Opposition {
                    return Err(SessionError::InvalidQuery);
                }
                let legacy = self.legacy_binding(id, request, &binding)?;
                if legacy.revision != expected_legacy_revision {
                    return Err(SessionError::StorageConflict);
                }
                let incoming = decode_archive(&archive, "browser", request.kind)?;
                let (records, _) =
                    self.rebind_legacy_records(id, request.kind, &binding, &legacy, incoming)?;
                if merge_records(&mut library, records)? == 0 {
                    return Ok(snapshot(id, binding, raw));
                }
            }
        }
        self.validate_workbench(id, request.kind, &binding, &library)?;
        let next = encode_library(&library)?;
        persist_record(root, &binding.path, &next, false)?;
        Ok(snapshot(id, binding, Some(next)))
    }
}
fn encode_library(library: &Library) -> Result<String, SessionError> {
    let next = serde_json::to_string(library).map_err(|_| SessionError::InvalidQuery)?;
    if next.len() > MAX_BYTES || next.encode_utf16().count() > MAX_CHARS {
        return Err(SessionError::StorageLimit);
    }
    Ok(next)
}

fn parse_archive(encoded: &str, kind: WorkbenchKind) -> Result<Archive, SessionError> {
    if encoded.is_empty() || encoded.len() > MAX_ARCHIVE_BYTES {
        return Err(SessionError::StorageLimit);
    }
    let archive: Archive = serde_json::from_str(encoded).map_err(|_| SessionError::InvalidQuery)?;
    if archive.schema != ARCHIVE_SCHEMA
        || !matches!(archive.storage.as_str(), "native" | "browser")
        || archive.kind != kind
        || archive.raw.len() > MAX_BYTES
        || archive.raw.encode_utf16().count() > MAX_CHARS
        || archive.sha256
            != digest(&json_bytes(&(
                ARCHIVE_SCHEMA,
                &archive.storage,
                kind,
                &archive.raw,
            ))?)
    {
        return Err(SessionError::InvalidQuery);
    }
    Ok(archive)
}

fn decode_archive_payload(archive: &Archive, strict_native: bool) -> Result<Library, SessionError> {
    let library: Library =
        serde_json::from_str(&archive.raw).map_err(|_| SessionError::InvalidQuery)?;
    // Reviewed native archives use the exact compact writer representation.
    // This also rejects ambiguous duplicate keys in nested JSON Value payloads.
    if strict_native && encode_library(&library)? != archive.raw {
        return Err(SessionError::InvalidQuery);
    }
    Ok(library)
}

fn decode_archive(
    encoded: &str,
    storage: &str,
    kind: WorkbenchKind,
) -> Result<Library, SessionError> {
    let archive = parse_archive(encoded, kind)?;
    if archive.storage != storage {
        return Err(SessionError::InvalidQuery);
    }
    decode_archive_payload(&archive, false)
}

fn merge_records(
    library: &mut Library,
    incoming: impl IntoIterator<Item = Record>,
) -> Result<usize, SessionError> {
    let mut added = 0;
    for record in incoming {
        if let Some(existing) = library.records.iter().find(|old| old.id == record.id) {
            if existing != &record {
                return Err(SessionError::StorageConflict);
            }
        } else {
            if library.records.len() >= MAX_WORKBENCH_RECORDS {
                return Err(SessionError::StorageLimit);
            }
            library.records.push(record);
            added += 1;
        }
    }
    Ok(added)
}

fn snapshot(id: &str, binding: Binding, raw: Option<String>) -> WorkbenchSnapshot {
    let token = raw.as_ref().map(|s| digest(s.as_bytes()));
    WorkbenchSnapshot {
        id: id.to_owned(),
        scope: binding.scope,
        revision: binding.revision,
        starter_ids: binding.starters,
        lineup: binding.lineup,
        leader_ids: binding.leaders,
        raw,
        token,
    }
}
