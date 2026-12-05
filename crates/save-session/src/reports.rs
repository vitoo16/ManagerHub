//! Bounded CSV reports derived from the active Rust revision. This is formatting,
//! not a second football model, save encoder, or arbitrary record dump.
use super::{
    ManualMatchReview, MatchdayData, MatchdayPlanKey, MatchdayRequest, ReadMode, ScoutRequest,
    ScoutResult, Selection, SelectionSession, SessionError,
};
use managerhub_domain::{
    development::Scenario as DevelopmentScenario,
    roles::role_choices,
    squad::{Formation, Plan, slots},
    tactical::Scenario,
};
use serde::Serialize;

#[derive(Debug, Clone)]
pub enum ReportRequest {
    Squad {
        plans: Box<[Plan; 2]>,
    },
    Tactical {
        plan: Plan,
        active: MatchdayPlanKey,
        scenario: Scenario,
    },
    Scout {
        ids: Vec<String>,
    },
    Development {
        uid: i32,
        scenarios: Box<[DevelopmentScenario; 2]>,
    },
    Briefing {
        plan: Plan,
        active: MatchdayPlanKey,
        scenario: Scenario,
    },
    Review {
        plan: Plan,
        active: MatchdayPlanKey,
        observation: ManualMatchReview,
    },
}
impl ReportRequest {
    fn suffix(&self) -> &'static str {
        match self {
            Self::Squad { .. } => "plans",
            Self::Tactical {
                active: MatchdayPlanKey::A,
                ..
            } => "tactical-A",
            Self::Tactical {
                active: MatchdayPlanKey::B,
                ..
            } => "tactical-B",
            Self::Scout { .. } => "shortlist",
            Self::Development { .. } => "development",
            Self::Briefing { .. } => "staff-briefing",
            Self::Review { .. } => "match-review",
        }
    }
    pub fn filename(&self, filename: &str) -> String {
        let stem = filename
            .rsplit_once('.')
            .filter(|(_, ext)| !ext.is_empty())
            .map_or(filename, |(stem, _)| stem);
        let mut out = String::new();
        let mut separator = false;
        for ch in stem.chars() {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                if separator && !out.is_empty() {
                    out.push('-');
                }
                out.push(ch);
                separator = false;
            } else {
                separator = true;
            }
        }
        let base = out.trim_matches('-');
        let base = if base.is_empty() {
            "roster"
        } else {
            &base[..base.len().min(48)]
        };
        format!("ManagerHub-{base}-{}.csv", self.suffix())
    }
}
pub struct ReportArtifact {
    pub csv: String,
    pub rows: usize,
}
pub(super) struct Csv {
    text: String,
    rows: usize,
}
impl Csv {
    pub(super) fn new(columns: &[&str]) -> Self {
        let mut value = Self {
            text: "\u{feff}".into(),
            rows: 0,
        };
        value.row(columns.iter().copied());
        value.rows = 0;
        value
    }
    pub(super) fn row<S: AsRef<str>>(&mut self, values: impl IntoIterator<Item = S>) {
        for (i, value) in values.into_iter().enumerate() {
            if i > 0 {
                self.text.push(',');
            }
            let value = value.as_ref();
            self.text.push('"');
            if value
                .trim_start_matches(|c: char| (c as u32) <= 32)
                .starts_with(['=', '+', '@', '-'])
            {
                self.text.push('\'');
            }
            for ch in value.chars() {
                if ch == '"' {
                    self.text.push('"');
                }
                self.text.push(ch);
            }
            self.text.push('"');
        }
        self.text.push_str("\r\n");
        self.rows += 1;
    }
    pub(super) fn finish(self) -> Result<ReportArtifact, SessionError> {
        // These reports contain only bounded native DTOs; do not allow accidental bulk export.
        if self.text.len() > 1024 * 1024 || self.rows > 1000 {
            return Err(SessionError::StorageLimit);
        }
        Ok(ReportArtifact {
            csv: self.text,
            rows: self.rows,
        })
    }
}
fn opt<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map_or_else(String::new, |v| v.to_string())
}
fn serialized<T: Serialize>(value: T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}
fn role(id: &str) -> String {
    role_choices()
        .find(|r| r.id == id)
        .map_or_else(|| id.to_owned(), |r| r.title.to_owned())
}
fn plan_key(key: MatchdayPlanKey) -> String {
    match key {
        MatchdayPlanKey::A => "A",
        MatchdayPlanKey::B => "B",
    }
    .into()
}
fn formation(key: Formation) -> String {
    serialized(key)
}
fn build(s: &Selection) -> String {
    s.source
        .summary
        .as_ref()
        .map(|v| v.game_version.trim())
        .filter(|v| !v.is_empty())
        .map_or_else(
            || format!("game_db-0x{:x}", s.source.database.game_db_version),
            str::to_owned,
        )
}
fn game_date(s: &Selection) -> String {
    s.source
        .summary
        .as_ref()
        .and_then(|v| v.game_date.clone())
        .or_else(|| s.source.database.header_game_date.clone())
        .unwrap_or_default()
}
fn mode(s: &Selection) -> &'static str {
    if s.context.mode == ReadMode::Editor {
        "editor"
    } else {
        "realism"
    }
}
fn source(s: &Selection) -> String {
    format!("decoded_save (FM2013 {} · {})", build(s), mode(s))
}
fn context(s: &Selection, key: MatchdayPlanKey, f: Formation) -> Vec<String> {
    vec![
        "decoded_save".into(),
        s.source.file_name.clone(),
        "provisional".into(),
        "FM2013".into(),
        build(s),
        game_date(s),
        s.context
            .managed_club
            .as_ref()
            .map_or_else(String::new, |c| c.name.clone()),
        plan_key(key),
        formation(f),
    ]
}
const ROLE_LIMIT: &str = "Visible attributes decoded offline from .fm save; role-fit heuristic only. Not CA/PA or predicted match performance.";
const DEV_LIMIT: &str = "Hypothetical attributes and role-fit heuristic; not predicted training, native RCA, or certified CA feasibility. No save changes.";
const TACTIC_LIMIT: &str =
    "Manager-authored scenario, not native FM2013 tactics, CA/PA or predicted match outcomes.";

impl SelectionSession {
    pub fn report(&self, id: &str, request: ReportRequest) -> Result<ReportArtifact, SessionError> {
        let active = self.active(id)?;
        let s = &active.selection;
        match request {
            ReportRequest::Squad { plans } => {
                let result = self.squad(id, *plans)?;
                let mut csv = Csv::new(&[
                    "Plan",
                    "Formation",
                    "Status",
                    "Slot",
                    "Player",
                    "Role",
                    "Role fit (heuristic)",
                    "Attribute coverage (%)",
                    "Data source",
                    "Interpretation",
                ]);
                for (i, solution) in result.solutions().iter().enumerate() {
                    for slot in slots(solution.formation) {
                        let assigned = solution
                            .complete
                            .then(|| solution.lineup.iter().find(|a| a.slot.id == slot.id))
                            .flatten();
                        csv.row([
                            if i == 0 { "A" } else { "B" }.into(),
                            formation(solution.formation),
                            if solution.complete {
                                "Complete"
                            } else {
                                "Incomplete"
                            }
                            .into(),
                            slot.label().into(),
                            assigned.map_or_else(String::new, |a| a.name.clone()),
                            role(&slot.role_id),
                            opt(assigned.map(|a| a.role_score)),
                            opt(assigned.map(|a| (a.coverage * 100.).round() as u8)),
                            source(s),
                            ROLE_LIMIT.into(),
                        ]);
                    }
                }
                csv.finish()
            }
            ReportRequest::Tactical {
                plan,
                active: key,
                scenario,
            } => {
                if scenario.formation != plan.formation || !scenario.valid() {
                    return Err(SessionError::InvalidQuery);
                }
                let result = self.squad(id, [plan.clone(), plan])?;
                let solution = &result.solutions()[0];
                let lineup = if solution.complete {
                    solution
                        .lineup
                        .iter()
                        .map(|a| (a.slot.id.clone(), a.player_id.clone()))
                        .collect()
                } else {
                    Default::default()
                };
                let report = self.tactical(id, scenario.clone(), lineup)?;
                let report = report.report();
                let mut csv = Csv::new(&[
                    "Plan",
                    "Formation",
                    "Section",
                    "Phase",
                    "Slot",
                    "Player",
                    "Value",
                    "Evidence",
                    "Model",
                    "Limitations",
                ]);
                let mut add = |section: &str,
                               phase: &str,
                               slot: &str,
                               player: &str,
                               value: String,
                               evidence: &str| {
                    csv.row([
                        plan_key(key),
                        formation(scenario.formation),
                        section.into(),
                        phase.into(),
                        slot.into(),
                        player.into(),
                        value,
                        evidence.into(),
                        "native-tactical-geometry-v1".into(),
                        TACTIC_LIMIT.into(),
                    ]);
                };
                add(
                    "Lineup",
                    "",
                    "",
                    "",
                    if report.complete {
                        "Complete eligible XI"
                    } else {
                        "Incomplete XI"
                    }
                    .into(),
                    &source(s),
                );
                let instructions = &scenario.instructions;
                for (name, value) in [
                    ("width", serialized(instructions.width)),
                    ("tempo", serialized(instructions.tempo)),
                    ("pressing", serialized(instructions.pressing)),
                    ("defensiveLine", serialized(instructions.defensive_line)),
                ] {
                    add(
                        "Instruction",
                        "",
                        "",
                        "",
                        format!("{name}={value}"),
                        "manager-authored",
                    );
                }
                for (attacking, phase) in [(true, "possession"), (false, "defending")] {
                    for slot in slots(scenario.formation) {
                        let p = scenario
                            .position(attacking, &slot.id)
                            .ok_or(SessionError::InvalidQuery)?;
                        let name = solution
                            .complete
                            .then(|| solution.lineup.iter().find(|a| a.slot.id == slot.id))
                            .flatten()
                            .map_or("Unassigned", |a| a.name.as_str());
                        add(
                            "Position",
                            phase,
                            slot.label(),
                            name,
                            format!("x={};y={}", p.x, p.y),
                            "manager-authored pitch grid 1..19",
                        );
                    }
                }
                for shape in &report.shape {
                    add(
                        "Diagnostic",
                        "",
                        "",
                        "",
                        serialized(shape),
                        "deterministic tactical geometry rule",
                    );
                }
                for finding in &report.roles {
                    add(
                        "Diagnostic",
                        "",
                        &finding.slot_ids.join(","),
                        "",
                        serialized(finding.id),
                        "deterministic tactical role rule",
                    );
                }
                if report.shape.is_empty() && report.roles.is_empty() {
                    add(
                        "Diagnostic",
                        "",
                        "",
                        "",
                        "No risks detected by this rule set; other risks are not assessed.".into(),
                        "deterministic tactical geometry rule",
                    );
                }
                csv.finish()
            }
            ReportRequest::Scout { ids } => {
                let result = self.scout(id, ScoutRequest::Shortlist { ids })?;
                let ScoutResult::Shortlist { rows } = result.data() else {
                    return Err(SessionError::InvalidQuery);
                };
                let mut csv = Csv::new(&[
                    "Player",
                    "Position",
                    "Club",
                    "Age",
                    "Best observed role (heuristic)",
                    "Role fit / 100 (heuristic)",
                    "Attribute coverage (%)",
                    "Source",
                    "Interpretation",
                ]);
                for row in rows {
                    csv.row([row.player.name.clone(),row.player.position.clone(),row.player.club.clone().unwrap_or_default(),opt(row.player.age),row.best_role.as_ref().map_or_else(String::new,|r|role(r.id)),opt(row.best_role.as_ref().map(|r|r.score)),opt(row.best_role.as_ref().map(|r|(r.coverage*100.).round() as u8)),source(s),"Visible attributes decoded offline from .fm save; role-fit heuristic only. CA/PA and hidden attributes are never exported here.".into()]);
                }
                csv.finish()
            }
            ReportRequest::Development { uid, scenarios } => {
                let result = self.development(id, uid, (*scenarios).clone(), None)?;
                let football = active.football(uid).ok_or(SessionError::InvalidQuery)?;
                let name = football.source.identity.name.as_deref().unwrap_or("");
                let source = self.development_source(id, uid)?;
                let editor = s.context.mode == ReadMode::Editor;
                let mut columns = vec![
                    "Source",
                    "Source ID",
                    "Verification",
                    "Edition",
                    "Build",
                    "Mode",
                    "Player",
                    "Scenario",
                    "Role",
                    "Position",
                    "Duty",
                    "Reference",
                    "Model",
                    "Role fit before",
                    "Role fit after",
                    "Coverage (%)",
                    "Attribute",
                    "Current",
                    "Proposed",
                    "Change",
                    "Locked",
                    "Priority",
                ];
                if editor {
                    columns.extend([
                        "CA value",
                        "CA status",
                        "PA value",
                        "PA status",
                        "Advisory RCA before",
                        "Advisory RCA after",
                    ]);
                }
                columns.push("Limitations");
                let mut csv = Csv::new(&columns);
                for (i, (scenario, r)) in scenarios.iter().zip(&result.results).enumerate() {
                    if !r.rejected.is_empty() {
                        return Err(SessionError::InvalidQuery);
                    }
                    let ctx = vec![
                        "decoded_save".into(),
                        s.source.sha256.clone(),
                        "provisional".into(),
                        "FM2013".into(),
                        build(s),
                        mode(s).into(),
                        name.into(),
                        if i == 0 { "A" } else { "B" }.into(),
                        scenario.target.role_id().into(),
                        scenario.target.position().into(),
                        scenario.target.duty().into(),
                        scenario.benchmark.to_string(),
                        r.model.into(),
                        opt(r.before.score),
                        opt(r.after.score),
                        ((r.before.coverage * 100.).round() as u8).to_string(),
                    ];
                    for row in &r.rows {
                        let mut cols = ctx.clone();
                        cols.extend([
                            row.key.into(),
                            opt(row.current),
                            opt(row.proposed),
                            opt(row.change),
                            if row.locked { "Yes" } else { "No" }.into(),
                            opt(row.priority),
                        ]);
                        if editor {
                            let ability =
                                source.ability.as_ref().ok_or(SessionError::InvalidQuery)?;
                            let status = |v: Option<u16>, draft: Option<bool>| {
                                if v.is_none() {
                                    "Unavailable"
                                } else if draft == Some(true) {
                                    "Draft"
                                } else {
                                    "Source"
                                }
                            };
                            let advisory = r.editor.as_ref().ok_or(SessionError::InvalidQuery)?;
                            cols.extend([
                                opt(ability.ca),
                                status(ability.ca, source.draft_ca).into(),
                                opt(ability.pa),
                                status(ability.pa, source.draft_pa).into(),
                                opt(advisory.advisory_rca_before),
                                opt(advisory.advisory_rca_after),
                            ]);
                        }
                        cols.push(DEV_LIMIT.into());
                        csv.row(cols);
                    }
                }
                csv.finish()
            }
            ReportRequest::Briefing {
                plan,
                active: key,
                scenario,
            } => {
                let ctx = context(s, key, plan.formation);
                let result = self.matchday(
                    id,
                    MatchdayRequest::Briefing {
                        plan,
                        active: key,
                        scenario,
                    },
                )?;
                let MatchdayData::Briefing(r) = result.data() else {
                    return Err(SessionError::InvalidQuery);
                };
                let mut csv = Csv::new(&[
                    "Source",
                    "Filename",
                    "Verification",
                    "Edition",
                    "Build",
                    "Game date",
                    "Club",
                    "Plan",
                    "Formation",
                    "Perspective",
                    "Metric",
                    "Value",
                    "Unit",
                    "Limitations",
                ]);
                let mut add =
                    |perspective: &str, metric: &str, value: String, unit: &str, limit: &str| {
                        let mut row = ctx.clone();
                        row.extend([
                            perspective.into(),
                            metric.into(),
                            value,
                            unit.into(),
                            limit.into(),
                        ]);
                        csv.row(row);
                    };
                let limit = "Rule checks on the proposed shape only; no match outcome estimate.";
                add(
                    "Assistant Manager",
                    "Current cautions",
                    opt(r.cautions),
                    "",
                    limit,
                );
                add(
                    "Assistant Manager",
                    "Assigned starting eleven",
                    opt(r.cautions.map(|_| 11)),
                    "",
                    limit,
                );
                let limit = "Coverage counts are not a confirmed recruitment need or a feasible reserve XI.";
                add(
                    "Head Scout",
                    "Slots with no scored candidate",
                    r.no_scored_candidate.to_string(),
                    "",
                    limit,
                );
                add(
                    "Head Scout",
                    "Slots with one scored candidate",
                    r.one_scored_candidate.to_string(),
                    "",
                    limit,
                );
                let limit =
                    "Observed age and role fit only; future growth and minutes are not predicted.";
                add(
                    "Development Coach",
                    "Prospects aged 21 or younger",
                    r.prospects.to_string(),
                    "",
                    limit,
                );
                add(
                    "Development Coach",
                    "Prospects with observed role fit",
                    r.prospects_with_fit.to_string(),
                    "",
                    limit,
                );
                add(
                    "Development Coach",
                    "Unknown age",
                    r.unknown_age.to_string(),
                    "",
                    limit,
                );
                let limit = "Current contract observations only; unknown wages, revenue and board allocation are not inferred.";
                for (name, value, unit) in [
                    (
                        "Expiring within 365 days",
                        r.contracts.expiring_within_year.to_string(),
                        "",
                    ),
                    ("Expired contracts", r.contracts.expired.to_string(), ""),
                    (
                        "Expiry dates missing",
                        r.contracts.missing_expiry.to_string(),
                        "",
                    ),
                    (
                        "Known player wages per week",
                        r.contracts.known_wage.to_string(),
                        "GBP/week",
                    ),
                    ("Wages missing", r.contracts.missing_wage.to_string(), ""),
                ] {
                    add("Sporting Director", name, value, unit, limit);
                }
                csv.finish()
            }
            ReportRequest::Review {
                plan,
                active: key,
                observation,
            } => {
                if !observation.valid() {
                    return Err(SessionError::InvalidQuery);
                }
                let result = self.matchday(id, MatchdayRequest::Review { plan, active: key })?;
                let MatchdayData::Review(Some(r)) = result.data() else {
                    return Err(SessionError::InvalidQuery);
                };
                let ctx = vec![
                    r.source.into(),
                    r.file_name.clone(),
                    r.verification.into(),
                    r.edition.into(),
                    r.build.clone(),
                    r.save_date.clone().unwrap_or_default(),
                    r.club_name.clone(),
                    plan_key(r.plan),
                    formation(r.formation),
                    observation.opponent.clone(),
                    observation.match_date.clone(),
                ];
                let mut csv = Csv::new(&[
                    "Source",
                    "Filename",
                    "Verification",
                    "Edition",
                    "Build",
                    "Save date",
                    "Club",
                    "Plan",
                    "Formation",
                    "Opponent (user)",
                    "Match date (user)",
                    "Section",
                    "Field",
                    "Value",
                    "Provenance",
                ]);
                let mut add = |section: &str, field: &str, value: String, provenance: &str| {
                    let mut row = ctx.clone();
                    row.extend([section.into(), field.into(), value, provenance.into()]);
                    csv.row(row);
                };
                for row in &r.intended_lineup {
                    add(
                        "Intended XI",
                        &row.slot,
                        row.name.clone(),
                        "Manager-authored lineup; not actual match selection",
                    );
                }
                for (field, value) in [
                    ("Goals for", opt(observation.goals_for)),
                    ("Goals against", opt(observation.goals_against)),
                    ("Shots for", opt(observation.shots_for)),
                    ("Shots against", opt(observation.shots_against)),
                    ("Possession (%)", opt(observation.possession)),
                    ("Observed notes", observation.observation),
                ] {
                    add(
                        "User observation",
                        field,
                        value,
                        "Manual user observation; not verified match data",
                    );
                }
                add(
                    "Manager notes",
                    "Intended approach",
                    observation.intention,
                    "User-authored planning note",
                );
                add(
                    "Manager notes",
                    "Next adjustment",
                    observation.next_adjustment,
                    "User-authored planning note",
                );
                csv.finish()
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_quotes_and_formula_guards_identically_to_browser() {
        let mut csv = Csv::new(&["a", "b", "c", "d", "e"]);
        csv.row(["  =A1", "\t+1", "\n@X", "-2", "say \"hi\"\r\nViệt"]);
        let report = csv.finish().unwrap();
        assert_eq!(report.rows, 1);
        assert_eq!(
            report.csv,
            "\u{feff}\"a\",\"b\",\"c\",\"d\",\"e\"\r\n\"'  =A1\",\"'\t+1\",\"'\n@X\",\"'-2\",\"say \"\"hi\"\"\r\nViệt\"\r\n"
        );
        assert_eq!(
            ReportRequest::Scout { ids: vec![] }.filename("Tuyển trạch.fm"),
            "ManagerHub-Tuy-n-tr-ch-shortlist.csv"
        );
    }
}
