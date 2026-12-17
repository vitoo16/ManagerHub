//! Source-bound Live Editor analysis views (MH-06, MH-09, MH-12, MH-14/MH-25, MH-26).
//! Strictly reuses `managerhub_domain::{rca, roles, development}` with zero duplicate
//! engines, zero native writes, and complete Public/Realism mode isolation.
use super::*;
use managerhub_domain::{
    development::{self, Allocation, DevelopmentResult, Scenario},
    rca::{self, AbilitySnapshot, RcaPlayerInput},
    roles::{self, RoleTarget},
};
use managerhub_fm_live::{AttributeCategory, RosterObservation};
use std::collections::BTreeMap;

pub(super) const ALL_POSITIONS: &[&str] = &[
    "GK", "SW", "DL", "DC", "DR", "WBL", "WBR", "DM", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST",
];
const BUDGET_PRESETS: &[u8] = &[5, 10, 15, 20, 30, development::MAX_POINTS];
const BENCHMARK_PRESETS: &[u8] = &[12, 14, 16, 18, 20];

pub(super) type LiveAnalysisKey = (u64, u32, ObservationMode);

pub(super) fn analysis_key(observation: &Observation) -> LiveAnalysisKey {
    (
        observation.ticket().generation(),
        observation.pid(),
        observation.ticket().mode(),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum FeasibilityWarning {
    ExceedsPotentialAbility {
        advisory_after: u16,
        pa: i16,
    },
    PositionalRetraining {
        position: String,
        familiarity: Option<u8>,
    },
    BudgetUnused {
        used: u8,
        budget: u8,
    },
    RejectedOverrides(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LiveDevState {
    pub(super) player_uid: Option<u32>,
    pub(super) position: String,
    pub(super) role_id: String,
    pub(super) duty: String,
    pub(super) benchmark: u8,
    pub(super) budget: u8,
    pub(super) overrides: BTreeMap<String, u8>,
    pub(super) locked: Vec<String>,
    pub(super) last_alloc_used: Option<u8>,
}

impl Default for LiveDevState {
    fn default() -> Self {
        Self {
            player_uid: None,
            position: "MC".into(),
            role_id: String::new(),
            duty: String::new(),
            benchmark: 16,
            budget: 10,
            overrides: BTreeMap::new(),
            locked: Vec::new(),
            last_alloc_used: None,
        }
    }
}

impl LiveDevState {
    pub(super) fn reset_scenario(&mut self) {
        self.player_uid = None;
        self.overrides.clear();
        self.locked.clear();
        self.last_alloc_used = None;
        self.benchmark = 16;
        self.budget = 10;
    }

    pub(super) fn ensure_player_defaults(&mut self, input: &RcaPlayerInput, uid: u32) {
        if self.player_uid == Some(uid) && self.target().is_some() {
            return;
        }
        self.player_uid = Some(uid);
        self.overrides.clear();
        self.locked.clear();
        self.last_alloc_used = None;
        let best_pos = ALL_POSITIONS
            .iter()
            .copied()
            .max_by_key(|pos| input.positions.get(*pos).copied().unwrap_or(0.0) as u8)
            .unwrap_or("MC");
        self.select_best(input, best_pos);
    }

    fn select_best(&mut self, input: &RcaPlayerInput, pos: &str) {
        self.select_position(pos);
        if let Some(best) = concrete_role_duties_for_position(input, pos).first() {
            self.select_role(best.role_id);
            self.select_duty(&best.duty);
        }
    }

    pub(super) fn select_position(&mut self, pos: &str) {
        if !ALL_POSITIONS.contains(&pos) {
            return;
        }
        self.position = pos.to_owned();
        self.overrides.clear();
        self.locked.clear();
        self.last_alloc_used = None;
        if let Some(choice) = roles::role_choices().find(|c| c.positions.iter().any(|p| p == pos)) {
            self.role_id = choice.id.to_owned();
            self.duty = choice
                .duties
                .iter()
                .find(|d| d.as_str() != "automatic")
                .cloned()
                .unwrap_or_default();
        }
    }

    pub(super) fn select_role(&mut self, role_id: &str) {
        if let Some(choice) = roles::role_choices()
            .find(|c| c.id == role_id && c.positions.iter().any(|p| p == &self.position))
        {
            self.role_id = choice.id.to_owned();
            self.duty = choice
                .duties
                .iter()
                .find(|d| d.as_str() != "automatic")
                .cloned()
                .unwrap_or_default();
            self.overrides.clear();
            self.locked.clear();
            self.last_alloc_used = None;
        }
    }

    pub(super) fn select_duty(&mut self, duty: &str) {
        if RoleTarget::new(&self.position, &self.role_id, duty).is_some() {
            self.duty = duty.to_owned();
            self.overrides.clear();
            self.locked.clear();
            self.last_alloc_used = None;
        }
    }

    pub(super) fn set_benchmark(&mut self, benchmark: u8) {
        self.benchmark = benchmark.clamp(12, 20);
        self.last_alloc_used = None;
    }

    pub(super) fn set_budget(&mut self, budget: u8) {
        self.budget = budget.clamp(1, development::MAX_POINTS);
        self.last_alloc_used = None;
    }

    pub(super) fn toggle_lock(&mut self, key: &str) {
        if let Some(idx) = self.locked.iter().position(|k| k == key) {
            self.locked.remove(idx);
        } else {
            self.locked.push(key.to_owned());
            self.overrides.remove(key);
        }
        self.last_alloc_used = None;
    }

    pub(super) fn step_override(&mut self, key: &str, current: u8, delta: i8) {
        if self.locked.iter().any(|k| k == key) || !(1..=20).contains(&current) {
            return;
        }
        let base = self.overrides.get(key).copied().unwrap_or(current);
        let next = (i16::from(base) + i16::from(delta)).clamp(i16::from(current), 20) as u8;
        if next <= current {
            self.overrides.remove(key);
        } else {
            self.overrides.insert(key.to_owned(), next);
        }
        self.last_alloc_used = None;
    }

    pub(super) fn target(&self) -> Option<RoleTarget> {
        RoleTarget::new(&self.position, &self.role_id, &self.duty)
    }

    pub(super) fn scenario(&self) -> Option<Scenario> {
        Some(Scenario {
            target: self.target()?,
            benchmark: self.benchmark,
            overrides: self.overrides.clone(),
            locked: self.locked.clone(),
        })
    }

    pub(super) fn apply_budget_allocation(
        &mut self,
        input: &RcaPlayerInput,
        build: &str,
    ) -> Option<Allocation> {
        let base = Scenario {
            target: self.target()?,
            benchmark: self.benchmark,
            overrides: BTreeMap::new(),
            locked: self.locked.clone(),
        };
        let alloc = development::allocate(input, Some("FM2013"), Some(build), &base, self.budget)?;
        self.overrides = alloc.scenario.overrides.clone();
        self.last_alloc_used = Some(alloc.used);
        Some(alloc)
    }

    pub(super) fn evaluate(
        &self,
        input: &RcaPlayerInput,
        build: &str,
    ) -> Option<(DevelopmentResult, Vec<FeasibilityWarning>)> {
        let scenario = self.scenario()?;
        let res = development::evaluate(input, Some("FM2013"), Some(build), &scenario, true)?;
        let mut warnings = Vec::new();
        if let Some(adv) = &res.editor
            && adv.advisory_exceeds_pa
            && let (Some(after), Some(pa)) = (adv.advisory_rca_after, input.potential_ability)
        {
            warnings.push(FeasibilityWarning::ExceedsPotentialAbility {
                advisory_after: after,
                pa: pa as i16,
            });
        }
        if res.familiarity.unwrap_or(0) < 10 {
            warnings.push(FeasibilityWarning::PositionalRetraining {
                position: self.position.clone(),
                familiarity: res.familiarity,
            });
        }
        if let Some(used) = self.last_alloc_used
            && used < self.budget
        {
            warnings.push(FeasibilityWarning::BudgetUnused {
                used,
                budget: self.budget,
            });
        }
        if !res.rejected.is_empty() {
            warnings.push(FeasibilityWarning::RejectedOverrides(res.rejected.len()));
        }
        Some((res, warnings))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DevAction {
    SelectPosition(String),
    SelectRole(String),
    SelectDuty(String),
    SetBenchmark(u8),
    SetBudget(u8),
    ToggleLock(String),
    StepOverride { key: String, delta: i8 },
    AllocateBudget,
    ResetScenario,
}

#[derive(Default)]
pub(super) struct LiveAnalysisState {
    bound: Option<LiveAnalysisKey>,
    pub(super) compare_uid: Option<u32>,
    pub(super) dev: LiveDevState,
}

impl LiveAnalysisState {
    pub(super) fn sync_observation(&mut self, key: LiveAnalysisKey) {
        if self.bound != Some(key) || key.2 != ObservationMode::EditorPreview {
            self.compare_uid = None;
            self.dev.reset_scenario();
            self.bound = Some(key);
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.bound = None;
        self.compare_uid = None;
        self.dev.reset_scenario();
    }

    pub(super) fn sync_dev_player(
        &mut self,
        key: LiveAnalysisKey,
        roster: &RosterObservation,
        uid: u32,
    ) -> bool {
        if key.2 != ObservationMode::EditorPreview
            || roster.mode() != ObservationMode::EditorPreview
            || self.bound != Some(key)
        {
            self.dev.reset_scenario();
            return false;
        }
        let Some(player) = roster.player(uid) else {
            self.dev.reset_scenario();
            return false;
        };
        let Some(input) = build_rca_input(roster, player) else {
            self.dev.reset_scenario();
            return false;
        };
        self.dev.ensure_player_defaults(&input, uid);
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_dev_action(
        &mut self,
        expected_key: LiveAnalysisKey,
        current_key: LiveAnalysisKey,
        roster: &RosterObservation,
        selected_uid: Option<u32>,
        target_uid: u32,
        build: &str,
        action: DevAction,
    ) -> bool {
        if expected_key != current_key
            || current_key.2 != ObservationMode::EditorPreview
            || roster.mode() != ObservationMode::EditorPreview
            || self.bound != Some(current_key)
            || selected_uid != Some(target_uid)
        {
            return false;
        }
        let Some(player) = roster.player(target_uid) else {
            return false;
        };
        let Some(input) = build_rca_input(roster, player) else {
            return false;
        };
        // Always initialize persistent state for the authoritative player BEFORE applying any action.
        self.dev.ensure_player_defaults(&input, target_uid);
        match action {
            DevAction::SelectPosition(pos) => self.dev.select_best(&input, &pos),
            DevAction::SelectRole(role_id) => self.dev.select_role(&role_id),
            DevAction::SelectDuty(duty) => self.dev.select_duty(&duty),
            DevAction::SetBenchmark(bm) => self.dev.set_benchmark(bm),
            DevAction::SetBudget(pts) => self.dev.set_budget(pts),
            DevAction::ToggleLock(key) => {
                if let Some((res, _)) = self.dev.evaluate(&input, build)
                    && res.rows.iter().any(|r| r.key == key)
                {
                    self.dev.toggle_lock(&key);
                } else {
                    return false;
                }
            }
            DevAction::StepOverride { key, delta } => {
                if let Some((res, _)) = self.dev.evaluate(&input, build)
                    && let Some(cur) = res
                        .rows
                        .iter()
                        .find(|r| r.key == key)
                        .and_then(|r| r.current)
                {
                    self.dev.step_override(&key, cur, delta);
                } else {
                    return false;
                }
            }
            DevAction::AllocateBudget => {
                return self.dev.apply_budget_allocation(&input, build).is_some();
            }
            DevAction::ResetScenario => {
                self.dev.reset_scenario();
                self.dev.ensure_player_defaults(&input, target_uid);
            }
        }
        true
    }

    pub(super) fn dev_view_for_player(&self, input: &RcaPlayerInput, uid: u32) -> LiveDevState {
        if self.dev.player_uid == Some(uid) && self.dev.target().is_some() {
            self.dev.clone()
        } else {
            let mut defaults = LiveDevState::default();
            defaults.ensure_player_defaults(input, uid);
            defaults
        }
    }

    pub(super) fn pin_compare(
        &mut self,
        key: LiveAnalysisKey,
        roster: &RosterObservation,
        uid: u32,
    ) -> bool {
        if key.2 != ObservationMode::EditorPreview
            || roster.mode() != ObservationMode::EditorPreview
            || self.bound != Some(key)
            || roster.player(uid).is_none()
        {
            return false;
        }
        self.compare_uid = Some(uid);
        true
    }

    pub(super) fn resolve_compare<'a>(
        &self,
        key: LiveAnalysisKey,
        roster: &'a RosterObservation,
        current_uid: u32,
    ) -> Option<&'a CandidatePlayer> {
        if key.2 != ObservationMode::EditorPreview
            || roster.mode() != ObservationMode::EditorPreview
            || self.bound != Some(key)
        {
            return None;
        }
        let other_uid = self.compare_uid?;
        if other_uid == current_uid {
            return None;
        }
        roster.player(other_uid)
    }
}

pub(super) struct ConcreteRoleEval {
    pub(super) position: &'static str,
    pub(super) role_id: &'static str,
    pub(super) role_title: &'static str,
    pub(super) duty: String,
    pub(super) fit_score: Option<u8>,
    pub(super) coverage: f64,
    pub(super) familiarity: Option<u8>,
}

pub(super) fn build_rca_input(
    roster: &RosterObservation,
    player: &CandidatePlayer,
) -> Option<RcaPlayerInput> {
    if roster.mode() != ObservationMode::EditorPreview {
        return None;
    }
    let values = player.editor_values()?;
    let ratings = roster.ratings_for(player)?;
    let familiarity = roster.familiarity_for(player)?;
    let mut attributes = BTreeMap::new();
    let mut left_foot = None;
    let mut right_foot = None;
    for (def, val) in ratings {
        if !(1..=20).contains(&val) {
            continue;
        }
        match def.key() {
            "leftFoot" => left_foot = Some(f64::from(val)),
            "rightFoot" => right_foot = Some(f64::from(val)),
            key => {
                attributes.insert(key.to_owned(), f64::from(val));
            }
        }
    }
    let mut positions = BTreeMap::new();
    for (def, val) in familiarity {
        if (1..=20).contains(&val) {
            positions.insert(def.native_code().to_owned(), f64::from(val));
        }
    }
    let (actual_ca, potential_ability) = values
        .ability()
        .map(|a| {
            (
                Some(f64::from(a.current_ability)),
                Some(f64::from(a.potential_ability)),
            )
        })
        .unwrap_or((None, None));
    Some(RcaPlayerInput {
        attributes,
        positions,
        left_foot,
        right_foot,
        actual_ca,
        potential_ability,
    })
}

pub(super) fn inspect_live_ability(
    roster: &RosterObservation,
    player: &CandidatePlayer,
    build: &str,
) -> Option<AbilitySnapshot> {
    let input = build_rca_input(roster, player)?;
    Some(rca::inspect_ability(&input, Some("FM2013"), Some(build)))
}

pub(super) type RankedAttribute<'a> = (&'a str, &'a str, u8);

pub(super) fn strengths_and_weaknesses<'a>(
    roster: &'a RosterObservation,
    player: &CandidatePlayer,
) -> Option<(Vec<RankedAttribute<'a>>, Vec<RankedAttribute<'a>>)> {
    if roster.mode() != ObservationMode::EditorPreview {
        return None;
    }
    let is_gk = roster
        .familiarity(player.uid())?
        .any(|(pos, val)| pos.native_code() == "GK" && val >= 15);
    let mut items: Vec<(&'a str, &'a str, u8)> = roster
        .ratings(player.uid())?
        .filter(|(def, val)| {
            (1..=20).contains(val)
                && !matches!(def.key(), "leftFoot" | "rightFoot")
                && if is_gk {
                    def.category() != AttributeCategory::Technical
                } else {
                    def.category() != AttributeCategory::Goalkeeping
                }
        })
        .map(|(def, val)| (def.key(), def.source_name(), val))
        .collect();
    if items.is_empty() {
        return None;
    }
    items.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(b.0)));
    let strengths = items.iter().take(3).copied().collect();
    items.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(b.0)));
    let weaknesses = items.iter().take(3).copied().collect();
    Some((strengths, weaknesses))
}

/// Evaluates all concrete FM2013 Position × Role × Duty combinations with familiarity ≥ 10
/// directly via `roles::score_duty` (zero `RcaPlayerInput` cloning).
pub(super) fn concrete_role_duties(input: &RcaPlayerInput) -> Vec<ConcreteRoleEval> {
    let mut evals = Vec::new();
    let value = |key: &str| {
        input
            .attributes
            .get(key)
            .filter(|v| v.fract() == 0.0 && (1.0..=20.0).contains(*v))
            .map(|v| *v as u8)
    };
    for choice in roles::role_choices() {
        for pos in choice.positions {
            let fam = input.positions.get(pos.as_str()).copied().map(|v| v as u8);
            if fam.unwrap_or(0) < 10 {
                continue;
            }
            for duty in choice.duties {
                let Some(target) = RoleTarget::new(pos, choice.id, duty) else {
                    continue;
                };
                if let Some(scored) = roles::score_duty("FM2013", &target, value) {
                    evals.push(ConcreteRoleEval {
                        position: pos.as_str(),
                        role_id: choice.id,
                        role_title: choice.title,
                        duty: duty.clone(),
                        fit_score: scored.score,
                        coverage: scored.coverage,
                        familiarity: fam,
                    });
                }
            }
        }
    }
    evals.sort_by(|a, b| {
        b.fit_score
            .cmp(&a.fit_score)
            .then_with(|| b.familiarity.cmp(&a.familiarity))
            .then_with(|| a.role_title.cmp(b.role_title))
    });
    evals
}

pub(super) fn concrete_role_duties_for_position(
    input: &RcaPlayerInput,
    position: &str,
) -> Vec<ConcreteRoleEval> {
    let mut evals = Vec::new();
    let value = |key: &str| {
        input
            .attributes
            .get(key)
            .filter(|v| v.fract() == 0.0 && (1.0..=20.0).contains(*v))
            .map(|v| *v as u8)
    };
    let fam = input.positions.get(position).copied().map(|v| v as u8);
    for choice in roles::role_choices() {
        if !choice.positions.iter().any(|p| p == position) {
            continue;
        }
        for duty in choice.duties {
            if let Some(target) = RoleTarget::new(position, choice.id, duty)
                && let Some(scored) = roles::score_duty("FM2013", &target, value)
            {
                evals.push(ConcreteRoleEval {
                    position: choice
                        .positions
                        .iter()
                        .find(|p| p.as_str() == position)
                        .map(String::as_str)
                        .unwrap_or("MC"),
                    role_id: choice.id,
                    role_title: choice.title,
                    duty: duty.clone(),
                    fit_score: scored.score,
                    coverage: scored.coverage,
                    familiarity: fam,
                });
            }
        }
    }
    evals.sort_by(|a, b| {
        b.fit_score
            .cmp(&a.fit_score)
            .then_with(|| a.role_title.cmp(b.role_title))
    });
    evals
}

pub(super) type PositionBreakdown = (Vec<(String, u8)>, Vec<(String, u8)>);

/// Top 4 strengths and bottom 4 weaknesses for playing at a specific pitch position.
pub(super) fn position_strengths_weaknesses(
    roster: &RosterObservation,
    player: &CandidatePlayer,
    view: &LiveDevState,
) -> PositionBreakdown {
    let Some(ratings) = roster.ratings(player.uid()) else {
        return (Vec::new(), Vec::new());
    };
    let attr_map: BTreeMap<&str, u8> = ratings.map(|(def, val)| (def.key(), val)).collect();
    let mut keys: Vec<(String, u8)> = Vec::new();
    if let Some(target) = view.target()
        && let Some(scored) = roles::score_duty("FM2013", &target, |k| attr_map.get(k).copied())
    {
        for ev in scored.evidence() {
            if !keys.iter().any(|(k, _)| k == ev.attribute()) {
                keys.push((ev.attribute().to_owned(), ev.value()));
            }
        }
    }
    if keys.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let mut best = keys.clone();
    best.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    best.retain(|(_, value)| *value >= view.benchmark);
    best.truncate(4);
    let mut weak = keys;
    weak.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    weak.retain(|(_, value)| *value < view.benchmark);
    weak.truncate(4);
    (best, weak)
}

impl AppView {
    pub(super) fn dispatch_live_dev_action(
        &mut self,
        expected_key: LiveAnalysisKey,
        uid: u32,
        action: DevAction,
        cx: &mut Context<Self>,
    ) {
        if let Some(Admission::Observed(obs)) = &self.live_admission {
            let current_key = analysis_key(obs);
            if self.live.analysis.apply_dev_action(
                expected_key,
                current_key,
                obs.roster(),
                self.live.selected,
                uid,
                obs.build(),
                action,
            ) {
                cx.notify();
            }
        }
    }

    fn describe_role(
        &self,
        active: &ConcreteRoleEval,
        rows: &[ConcreteRoleEval],
        attributes: &BTreeMap<&str, u8>,
    ) -> String {
        let Some(score) = active.fit_score else {
            return self.t("Insufficient evidence for this duty.", "Chưa đủ dữ liệu để phân tích nhiệm vụ này.").to_owned();
        };
        let (action, keys) = match active.role_id {
            "advanced-forward" | "poacher" => (self.t("Run behind and finish", "Chạy sau lưng hàng thủ và dứt điểm"), ["offTheBall", "finishing"]),
            "deep-lying-forward" => (self.t("Drop between the lines and link play", "Lùi giữa hai tuyến, nhận bóng rồi phối hợp"), ["firstTouch", "passing"]),
            "target-forward" => (self.t("Compete for direct passes", "Tranh chấp bóng dài và làm tường"), ["strength", "heading"]),
            "complete-forward" => (self.t("Alternate link play and finishing", "Luân phiên làm bóng và dứt điểm"), ["firstTouch", "finishing"]),
            "defensive-forward" => (self.t("Close down the first pass", "Áp sát từ đường chuyền đầu tiên"), ["workRate", "teamwork"]),
            "trequartista" | "advanced-playmaker" | "deep-playmaker" => (self.t("Find space to create", "Tìm khoảng trống để kiến tạo"), ["vision", "passing"]),
            "winger" | "wing-back" => (self.t("Stretch play and deliver crosses", "Bám biên và đưa bóng vào trong"), ["pace", "crossing"]),
            "inside-forward" => (self.t("Cut inside and threaten goal", "Cắt vào trung lộ để đe dọa khung thành"), ["dribbling", "finishing"]),
            _ => (self.t("Check the key demands below", "Đối chiếu các yêu cầu chính bên dưới"), ["", ""]),
        };
        let mut parts = vec![format!("{} · {action}", self.t("Tactical hypothesis", "Giả thuyết chiến thuật"))];
        for key in keys {
            if let Some(value) = attributes.get(key).filter(|v| (1..=20).contains(*v)) {
                parts.push(format!("{} {value}/20", self.live_attribute_label(key, key)));
            }
        }
        if let Some((other, baseline)) = rows.iter()
            .filter(|r| r.position == active.position && r.role_id != active.role_id)
            .filter_map(|r| r.fit_score.map(|v| (r, v)))
            .max_by_key(|(_, v)| *v)
        {
            parts.push(format!("{} {} ({}) {:+}/100", self.t("Compared with", "So với"), other.role_title, other.duty, i16::from(score) - i16::from(baseline)));
        }
        parts.join(" · ")
    }

    pub(super) fn live_player_roles_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        filter_position: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let expected_key = analysis_key(observation);
        let p_uid = player.uid();
        let mut panel = div().flex().flex_col().gap_3();
        if let Some(ratings) = roster.ratings(player.uid()) {
            let attr_map: BTreeMap<&str, u8> = ratings.map(|(def, val)| (def.key(), val)).collect();
            let ranked = roles::analyze_roles("FM2013", |key| attr_map.get(key).copied());
            let section_heading = match filter_position {
                Some(pos) => format!(
                    "{} ({pos})",
                    self.t(
                        "2. Roles & Duties at Selected Position",
                        "2. Vai trò & Nhiệm vụ tại vị trí đang chọn"
                    )
                ),
                None => self
                    .t(
                        "Concrete Position × Role × Duty (Familiarity ≥ 10)",
                        "Vị trí × Vai trò × Nhiệm vụ cụ thể (Quen thuộc ≥ 10)",
                    )
                    .to_owned(),
            };
            panel = panel
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                    self.t(
                        "Click any role below to inspect key attributes and sync the Development Planner.",
                        "Bấm vào vai trò bên dưới để xem thuộc tính then chốt và tự động đồng bộ phần Phát triển.",
                    ),
                ))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(section_heading),
                );
            let score_badge = |score: Option<u8>| {
                let Some(s) = score else {
                    return div()
                        .flex_none()
                        .w(px(64.))
                        .text_right()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("—");
                };
                let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
                let scaled = i64::from((u16::from(s) / 5).clamp(1, 20));
                let tier_color: Hsla = attribute_tier(scaled, false)
                    .map(|tier| rgb(palette[tier]).into())
                    .unwrap_or(cx.theme().foreground);
                div().flex_none().w(px(64.)).flex().justify_end().child(
                    div()
                        .px_2()
                        .py(px(2.))
                        .rounded_sm()
                        .bg(tier_color.opacity(if self.dark { 0.16 } else { 0.12 }))
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tier_color)
                        .child(format!("{s}/100")),
                )
            };
            if let Some(input) = build_rca_input(roster, player) {
                let concrete: Vec<_> = match filter_position {
                    Some(pos) => concrete_role_duties_for_position(&input, pos),
                    None => concrete_role_duties(&input).into_iter().take(10).collect(),
                };
                if concrete.is_empty() {
                    panel = panel.child(div().text_sm().child(self.t(
                        "No position with familiarity ≥ 10 in this snapshot.",
                        "Không có vị trí nào đạt độ quen thuộc ≥ 10 trong bản chụp này.",
                    )));
                } else {
                    let view = self.live.analysis.dev_view_for_player(&input, p_uid);
                    let sel_idx = concrete
                        .iter()
                        .position(|row| row.role_id == view.role_id && row.duty == view.duty && row.position == view.position)
                        .unwrap_or(0);
                    let active_item = &concrete[sel_idx];
                    let active_score = active_item.fit_score.unwrap_or(0);
                    let active_fam = active_item.familiarity.unwrap_or(0);
                    let active_cov = (active_item.coverage * 100.0).round() as u32;
                    let score_ratio = (f32::from(active_score.min(100)) / 100.0).clamp(0.0, 1.0);
                    let fam_ratio = (f32::from(active_fam.min(20)) / 20.0).clamp(0.0, 1.0);
                    let matched_evidence: Vec<(String, u8, u8)> = RoleTarget::new(
                        active_item.position,
                        active_item.role_id,
                        &active_item.duty,
                    )
                    .and_then(|target| {
                        roles::score_duty("FM2013", &target, |key| attr_map.get(key).copied())
                    })
                    .map(|r| {
                        let mut ev: Vec<_> = r
                            .evidence()
                            .iter()
                            .map(|e| {
                                (
                                    self.live_attribute_label(e.attribute(), e.attribute()),
                                    e.value(),
                                    e.weight(),
                                )
                            })
                            .collect();
                        ev.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.1.cmp(&a.1)));
                        ev.truncate(12);
                        ev
                    })
                    .unwrap_or_default();
                    let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
                    let explanation = self.describe_role(active_item, &concrete, &attr_map);
                    let role_spotlight = div()
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(cx.theme().primary.opacity(0.55))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(2.))
                                                .rounded_sm()
                                                .bg(cx.theme().primary)
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(cx.theme().primary_foreground)
                                                .child(active_item.position),
                                        )
                                        .child(
                                            div().text_base().font_weight(FontWeight::BOLD).child(
                                                format!(
                                                    "{} ({})",
                                                    active_item.role_title, active_item.duty
                                                ),
                                            ),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t(
                                        "Click any row below to inspect key attributes",
                                        "Bấm vào từng dòng bên dưới để xem thuộc tính then chốt",
                                    )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_3()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(180.))
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .flex()
                                                .justify_between()
                                                .text_xs()
                                                .child(
                                                    div()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(self.t(
                                                            "Attribute Fit",
                                                            "Độ phù hợp thuộc tính",
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(cx.theme().primary)
                                                        .child(format!(
                                                            "{} ({active_cov}%)", active_item.fit_score.map_or_else(|| "—".to_owned(), |v| format!("{v}/100"))
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(8.))
                                                .rounded_full()
                                                .bg(cx.theme().muted)
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(relative(score_ratio))
                                                        .rounded_full()
                                                        .bg(cx.theme().primary),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(180.))
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .flex()
                                                .justify_between()
                                                .text_xs()
                                                .child(
                                                    div()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(self.t(
                                                            "Position Familiarity",
                                                            "Độ quen vị trí",
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::BOLD)
                                                        .child(active_item.familiarity.map_or_else(|| "—".to_owned(), |v| format!("{v}/20"))),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(8.))
                                                .rounded_full()
                                                .bg(cx.theme().muted)
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(relative(fam_ratio))
                                                        .rounded_full()
                                                        .bg(rgb(0x22c55e)),
                                                ),
                                        ),
                                ),
                        )
                        .child(div().text_sm().child(explanation))
                        .when(!matched_evidence.is_empty(), |card| {
                            card.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().muted_foreground)
                                            .child(self.t(
                                                "Key Role Attributes",
                                                "Thuộc tính then chốt của vai trò",
                                            )),
                                    )
                                    .child(div().flex().flex_wrap().gap_2().children(
                                        matched_evidence.into_iter().map(|(name, val, _w)| {
                                            let tier_col: Hsla =
                                                attribute_tier(i64::from(val), false)
                                                    .map(|t| rgb(palette[t]).into())
                                                    .unwrap_or(cx.theme().foreground);
                                            div()
                                                .px_2()
                                                .py(px(3.))
                                                .rounded_md()
                                                .bg(tier_col.opacity(if self.dark {
                                                    0.16
                                                } else {
                                                    0.12
                                                }))
                                                .border_1()
                                                .border_color(tier_col.opacity(0.4))
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().foreground)
                                                        .child(name),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(tier_col)
                                                        .child(val.to_string()),
                                                )
                                        }),
                                    )),
                            )
                        });
                    panel = panel.child(role_spotlight);

                    let mut table = div()
                        .flex()
                        .flex_col()
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().sidebar)
                        .overflow_hidden()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_3()
                                .py_2()
                                .bg(cx.theme().muted)
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(52.))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t("Pos", "Vị trí")),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t("Role & Duty", "Vai trò & Nhiệm vụ")),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(64.))
                                        .text_right()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t("Fit", "Điểm")),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(62.))
                                        .text_right()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t("Cov", "Độ phủ")),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(68.))
                                        .text_right()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t("Fam", "Quen VT")),
                                ),
                        );
                    for (idx, item) in concrete.iter().enumerate() {
                        let is_selected = idx == sel_idx;
                        let row_bg = if is_selected {
                            cx.theme()
                                .primary
                                .opacity(if self.dark { 0.16 } else { 0.10 })
                        } else if idx % 2 == 1 {
                            cx.theme().muted.opacity(0.45)
                        } else {
                            Hsla::transparent_black()
                        };
                        let fam_str = item
                            .familiarity
                            .map(|f| format!("{f}/20"))
                            .unwrap_or_else(|| "—".into());
                        let row_pos = item.position.to_owned();
                        let row_role_id = item.role_id.to_owned();
                        let row_duty = item.duty.clone();
                        table = table.child(
                            div()
                                .id(("role-concrete-row", idx))
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_3()
                                .py(px(6.))
                                .cursor_pointer()
                                .bg(row_bg)
                                .hover(|s| s.bg(cx.theme().accent))
                                .border_b_1()
                                .border_color(cx.theme().border.opacity(0.55))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.dispatch_live_dev_action(
                                        expected_key,
                                        p_uid,
                                        DevAction::SelectPosition(row_pos.clone()),
                                        cx,
                                    );
                                    this.dispatch_live_dev_action(
                                        expected_key,
                                        p_uid,
                                        DevAction::SelectRole(row_role_id.clone()),
                                        cx,
                                    );
                                    this.dispatch_live_dev_action(
                                        expected_key,
                                        p_uid,
                                        DevAction::SelectDuty(row_duty.clone()),
                                        cx,
                                    );
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(52.))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().primary)
                                        .child(item.position),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_sm()
                                        .font_weight(if is_selected {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .child(format!("{} ({})", item.role_title, item.duty)),
                                )
                                .child(score_badge(item.fit_score))
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(62.))
                                        .text_right()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("{:.0}%", item.coverage * 100.0)),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(68.))
                                        .text_right()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(fam_str),
                                ),
                        );
                    }
                    panel = panel.child(table);
                }
            }
            let mut base_table = div()
                .flex()
                .flex_col()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().sidebar)
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .bg(cx.theme().muted)
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("Role", "Vai trò")),
                        )
                        .child(
                            div()
                                .flex_none()
                                .w(px(64.))
                                .text_right()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("Fit", "Điểm")),
                        )
                        .child(
                            div()
                                .flex_none()
                                .w(px(62.))
                                .text_right()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("Cov", "Độ phủ")),
                        ),
                );
            for (idx, role) in ranked.into_iter().take(10).enumerate() {
                let row_bg = if idx % 2 == 1 {
                    cx.theme().muted.opacity(0.45)
                } else {
                    Hsla::transparent_black()
                };
                base_table = base_table.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_1()
                        .bg(row_bg)
                        .border_b_1()
                        .border_color(cx.theme().border.opacity(0.55))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .child(role.title),
                        )
                        .child(score_badge(role.score))
                        .child(
                            div()
                                .flex_none()
                                .w(px(62.))
                                .text_right()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!("{:.0}%", role.coverage * 100.0)),
                        ),
                );
            }
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Baseline FM2013 Roles (Attribute Fit)",
                    "Vai trò FM2013 cơ sở (Theo thuộc tính)",
                )))
                .child(base_table);
        } else {
            panel = panel.child(self.t(
                "Role analysis requires exact attributes (withheld in public Realism mode).",
                "Phân tích vai trò cần chỉ số chính xác (được ẩn trong chế độ Realism công khai).",
            ));
        }
        panel
    }

    pub(super) fn live_player_compare_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let key = analysis_key(observation);
        let mut panel = div().flex().flex_col().gap_3();
        if roster.mode() != ObservationMode::EditorPreview {
            return panel.child(self.t(
                "Attribute comparison is restricted to Editor Preview mode.",
                "So sánh thuộc tính chỉ khả dụng trong chế độ Xem trước Editor.",
            ));
        }
        let uid = player.uid();
        panel = panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("live-pin-compare")
                        .small()
                        .outline()
                        .label(self.t("Pin as comparison baseline", "Ghim làm cầu thủ đối chiếu"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(Admission::Observed(obs)) = &this.live_admission {
                                let k = analysis_key(obs);
                                if k == key && this.live.selected == Some(uid) {
                                    this.live.analysis.sync_observation(k);
                                    if this.live.analysis.pin_compare(k, obs.roster(), uid) {
                                        cx.notify();
                                    }
                                }
                            }
                        })),
                )
                .when(self.live.analysis.compare_uid.is_some(), |bar| {
                    bar.child(
                        Button::new("live-clear-compare")
                            .small()
                            .ghost()
                            .label(self.t("Clear baseline", "Bỏ ghim"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Admission::Observed(obs)) = &this.live_admission
                                    && analysis_key(obs) == key
                                {
                                    this.live.analysis.compare_uid = None;
                                    cx.notify();
                                }
                            })),
                    )
                }),
        );
        let Some(other_uid) = self.live.analysis.compare_uid else {
            return panel.child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Pin a player from this live observation, then select another player to compare attributes and RCA side-by-side.",
                    "Ghim một cầu thủ từ quan sát trực tiếp này, sau đó chọn cầu thủ khác để so sánh chỉ số và RCA.",
                ),
            ));
        };
        if other_uid == uid {
            return panel.child(div().text_sm().child(self.t(
                "This player is pinned as the baseline. Select another player to view deltas.",
                "Cầu thủ này đang được ghim làm mốc. Hãy chọn cầu thủ khác để xem chênh lệch.",
            )));
        }
        let Some(other) = self.live.analysis.resolve_compare(key, roster, uid) else {
            return panel.child(self.t(
                "Pinned baseline is from another observation or no longer present.",
                "Cầu thủ ghim thuộc lượt quan sát khác hoặc không còn tồn tại.",
            ));
        };
        let a_snap = inspect_live_ability(roster, player, observation.build());
        let b_snap = inspect_live_ability(roster, other, observation.build());
        panel = panel
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                "{} vs {}",
                player.name(),
                other.name()
            )))
            .child(property(
                "CA / PA".into(),
                format!(
                    "{} / {}  vs  {} / {}",
                    a_snap
                        .as_ref()
                        .and_then(|s| s.ca)
                        .map_or("—".into(), |v| v.to_string()),
                    a_snap
                        .as_ref()
                        .and_then(|s| s.pa)
                        .map_or("—".into(), |v| v.to_string()),
                    b_snap
                        .as_ref()
                        .and_then(|s| s.ca)
                        .map_or("—".into(), |v| v.to_string()),
                    b_snap
                        .as_ref()
                        .and_then(|s| s.pa)
                        .map_or("—".into(), |v| v.to_string()),
                ),
                cx,
            ))
            .child(property(
                self.t("Advisory RCA", "RCA tham khảo").into(),
                format!(
                    "{}  vs  {}",
                    a_snap
                        .as_ref()
                        .and_then(|s| s.advisory_rca)
                        .map_or("—".into(), |v| v.to_string()),
                    b_snap
                        .as_ref()
                        .and_then(|s| s.advisory_rca)
                        .map_or("—".into(), |v| v.to_string()),
                ),
                cx,
            ));
        if let (Some(r_a), Some(r_b)) = (roster.ratings(uid), roster.ratings(other_uid)) {
            let mut diffs: Vec<(String, u8, u8, i16)> = r_a
                .zip(r_b)
                .map(|((def, va), (_, vb))| {
                    let delta = i16::from(va) - i16::from(vb);
                    (
                        self.live_attribute_label(def.key(), def.source_name()),
                        va,
                        vb,
                        delta,
                    )
                })
                .filter(|(_, _, _, d)| *d != 0)
                .collect();
            diffs.sort_by(|x, y| y.3.abs().cmp(&x.3.abs()).then_with(|| x.0.cmp(&y.0)));
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Largest attribute differences",
                    "Chênh lệch chỉ số lớn nhất",
                )))
                .children(diffs.into_iter().take(15).map(|(label, va, vb, delta)| {
                    property(label, format!("{va} vs {vb} ({delta:+})"), cx)
                }));
        }
        panel
    }

    pub(super) fn live_player_development_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let mut panel = div().flex().flex_col().gap_3();
        let Some(input) = build_rca_input(roster, player) else {
            return panel.child(self.t(
                "Development simulation requires Editor Preview mode (withheld in Realism mode).",
                "Mô phỏng phát triển cần chế độ Xem trước Editor (ẩn trong chế độ Realism).",
            ));
        };
        let uid = player.uid();
        let expected_key = analysis_key(observation);
        let dev_view = self.live.analysis.dev_view_for_player(&input, uid);
        let cur_pos = dev_view.position.clone();
        let cur_role = dev_view.role_id.clone();
        let cur_duty = dev_view.duty.clone();
        let cur_benchmark = dev_view.benchmark;
        let cur_budget = dev_view.budget;

        let pos_roles: Vec<_> = roles::role_choices()
            .filter(|c| c.positions.iter().any(|p| p == &cur_pos))
            .collect();
        let role_duties: Vec<String> = pos_roles
            .iter()
            .find(|c| c.id == cur_role)
            .map(|c| {
                c.duties
                    .iter()
                    .filter(|d| d.as_str() != "automatic")
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();

        panel = panel
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Read-only hypothetical simulator using canonical FM2013 development engine. Retraining hypotheses allowed independently of current familiarity. Auto Match CA & native writes disabled.",
                    "Mô phỏng phát triển chỉ đọc bằng engine FM2013 chuẩn. Hỗ trợ giả lập tập vị trí mới độc lập độ quen hiện tại. Khóa Auto Match CA và ghi trực tiếp.",
                ),
            ))
            // Position selector (supports positional retraining)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Position:", "Vị trí:")),
                    )
                    .children(ALL_POSITIONS.iter().copied().enumerate().map(|(i, pos)| {
                        let active = cur_pos == pos;
                        let btn = Button::new(("live-dev-pos", i))
                            .xsmall()
                            .label(pos)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::SelectPosition(pos.to_owned()),
                                    cx,
                                );
                            }));
                        if active { btn.primary() } else { btn.ghost() }
                    })),
            )
            // Role selector
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Role:", "Vai trò:")),
                    )
                    .children(pos_roles.iter().enumerate().map(|(i, choice)| {
                        let role_id = choice.id;
                        let active = cur_role == role_id;
                        let btn = Button::new(("live-dev-role", i))
                            .xsmall()
                            .label(choice.title)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::SelectRole(role_id.to_owned()),
                                    cx,
                                );
                            }));
                        if active { btn.primary() } else { btn.ghost() }
                    })),
            )
            // Duty selector
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Duty:", "Nhiệm vụ:")),
                    )
                    .children(role_duties.iter().enumerate().map(|(i, duty)| {
                        let duty_val = duty.clone();
                        let active = cur_duty == *duty;
                        let btn = Button::new(("live-dev-duty", i))
                            .xsmall()
                            .label(duty.clone())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::SelectDuty(duty_val.clone()),
                                    cx,
                                );
                            }));
                        if active { btn.primary() } else { btn.ghost() }
                    })),
            )
            // Benchmark + Budget + Allocate + Reset controls
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Target:", "Mục tiêu:")),
                    )
                    .children(BENCHMARK_PRESETS.iter().copied().map(|bm| {
                        let btn = Button::new(("live-dev-bm", bm as usize))
                            .xsmall()
                            .label(format!("{bm}"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::SetBenchmark(bm),
                                    cx,
                                );
                            }));
                        if cur_benchmark == bm {
                            btn.primary()
                        } else {
                            btn.ghost()
                        }
                    }))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Budget:", "Điểm:")),
                    )
                    .children(BUDGET_PRESETS.iter().copied().map(|pts| {
                        let btn = Button::new(("live-dev-budget", pts as usize))
                            .xsmall()
                            .label(format!("+{pts}"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::SetBudget(pts),
                                    cx,
                                );
                            }));
                        if cur_budget == pts {
                            btn.primary()
                        } else {
                            btn.ghost()
                        }
                    }))
                    .child(
                        Button::new("live-dev-allocate")
                            .small()
                            .outline()
                            .label(self.t("Allocate budget", "Phân bổ điểm"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::AllocateBudget,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("live-dev-reset")
                            .small()
                            .ghost()
                            .label(self.t("Reset scenario", "Đặt lại kịch bản"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    uid,
                                    DevAction::ResetScenario,
                                    cx,
                                );
                            })),
                    ),
            );

        let ability_snap = inspect_live_ability(roster, player, observation.build());
        if let Some((res, warnings)) = dev_view.evaluate(&input, observation.build()) {
            panel = panel
                .child(property(
                    self.t(
                        "Role Fit (Before → After)",
                        "Độ phù hợp vai trò (Trước → Sau)",
                    )
                    .into(),
                    format!(
                        "{} ({:.0}%) → {} ({:.0}%)",
                        res.before.score.map_or("—".into(), |v| format!("{v}/100")),
                        res.before.coverage * 100.0,
                        res.after.score.map_or("—".into(), |v| format!("{v}/100")),
                        res.after.coverage * 100.0,
                    ),
                    cx,
                ))
                .child(property(
                    self.t("Observed Familiarity", "Độ quen vị trí hiện tại")
                        .into(),
                    res.familiarity.map_or("—".into(), |f| format!("{f}/20")),
                    cx,
                ))
                .child(property(
                    self.t("Remaining Potential", "Tiềm năng còn lại").into(),
                    ability_snap
                        .as_ref()
                        .and_then(|s| s.remaining_potential)
                        .map_or("—".into(), |rp| format!("{rp:+}")),
                    cx,
                ));
            if let Some(adv) = &res.editor {
                panel = panel.child(property(
                    self.t(
                        "Advisory RCA (Before → After)",
                        "RCA tham khảo (Trước → Sau)",
                    )
                    .into(),
                    format!(
                        "{} → {} ({})",
                        adv.advisory_rca_before
                            .map_or("—".into(), |v| v.to_string()),
                        adv.advisory_rca_after.map_or("—".into(), |v| v.to_string()),
                        adv.advisory_rca_delta
                            .map_or("—".into(), |d| format!("{d:+}")),
                    ),
                    cx,
                ));
            }
            for warn in &warnings {
                let text = match warn {
                    FeasibilityWarning::ExceedsPotentialAbility { advisory_after, pa } => format!(
                        "{} ({advisory_after} > PA {pa})",
                        self.t(
                            "Warning: Projected Advisory RCA exceeds PA",
                            "Cảnh báo: RCA tham khảo dự kiến vượt PA"
                        )
                    ),
                    FeasibilityWarning::PositionalRetraining {
                        position,
                        familiarity,
                    } => format!(
                        "{} ({position}, {} {})",
                        self.t(
                            "Retraining hypothesis: unfamiliar position",
                            "Giả lập tập vị trí mới: vị trí chưa quen"
                        ),
                        self.t("familiarity", "độ quen"),
                        familiarity.map_or("0/20".into(), |f| format!("{f}/20")),
                    ),
                    FeasibilityWarning::BudgetUnused { used, budget } => format!(
                        "{} ({used}/{budget})",
                        self.t(
                            "Budget cap / target reached early",
                            "Đã chạm mục tiêu hoặc giới hạn khóa sớm"
                        )
                    ),
                    FeasibilityWarning::RejectedOverrides(n) => format!(
                        "{} ({n})",
                        self.t(
                            "Rejected invalid attribute targets",
                            "Đã từ chối mục tiêu thuộc tính không hợp lệ"
                        )
                    ),
                };
                panel = panel.child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().warning_foreground)
                        .child(text),
                );
            }
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Demanded Attributes (Lock / Adjust Target)",
                    "Thuộc tính yêu cầu (Khóa / Điều chỉnh mục tiêu)",
                )))
                .children(res.rows.iter().enumerate().map(|(idx, row)| {
                    let key = row.key;
                    let cur_val = row.current;
                    let cur = cur_val.map_or("—".into(), |v| v.to_string());
                    let prop = row.proposed.map_or("—".into(), |v| v.to_string());
                    let chg = row.change.map_or(String::new(), |c| {
                        if c > 0 {
                            format!(" (+{c})")
                        } else {
                            String::new()
                        }
                    });
                    let locked = row.locked;
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().text_sm().child(format!(
                            "{} · {cur} → {prop}{chg} (w{})",
                            self.live_attribute_label(key, key),
                            row.weight
                        )))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new(("live-dev-lock", idx))
                                        .xsmall()
                                        .label(if locked {
                                            self.t("Unlock", "Mở khóa")
                                        } else {
                                            self.t("Lock", "Khóa")
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.dispatch_live_dev_action(
                                                expected_key,
                                                uid,
                                                DevAction::ToggleLock(key.to_owned()),
                                                cx,
                                            );
                                        })),
                                )
                                .when_some(cur_val, |bar, _c| {
                                    bar.child(
                                        Button::new(("live-dev-dec", idx))
                                            .xsmall()
                                            .ghost()
                                            .disabled(locked)
                                            .label("-1")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.dispatch_live_dev_action(
                                                    expected_key,
                                                    uid,
                                                    DevAction::StepOverride {
                                                        key: key.to_owned(),
                                                        delta: -1,
                                                    },
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new(("live-dev-inc", idx))
                                            .xsmall()
                                            .ghost()
                                            .disabled(locked)
                                            .label("+1")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.dispatch_live_dev_action(
                                                    expected_key,
                                                    uid,
                                                    DevAction::StepOverride {
                                                        key: key.to_owned(),
                                                        delta: 1,
                                                    },
                                                    cx,
                                                );
                                            })),
                                    )
                                }),
                        )
                }));
        }
        panel
    }

    pub(super) fn live_dashboard(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let d = roster.diagnostics();
        let mode_str = if roster.mode() == ObservationMode::EditorPreview {
            self.t(
                "Editor Preview (exact read-only)",
                "Xem trước Editor (chỉ đọc chính xác)",
            )
        } else {
            self.t(
                "Public Realism (restricted fields withheld)",
                "Realism công khai (ẩn trường bị hạn chế)",
            )
        };
        let kpi_card = |label: &'static str, value: String, sub: String, accent: bool| {
            div()
                .flex_1()
                .min_w(px(150.))
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(if accent {
                    cx.theme().primary.opacity(0.55)
                } else {
                    cx.theme().border
                })
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if accent {
                            cx.theme().primary
                        } else {
                            cx.theme().foreground
                        })
                        .child(value),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(sub),
                )
        };
        let col_head = |label: &'static str, width: f32| {
            div()
                .flex_none()
                .w(px(width))
                .text_right()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .child(label)
        };
        let col_num = |val: String, width: f32, bold: bool| {
            div()
                .flex_none()
                .w(px(width))
                .text_right()
                .text_sm()
                .font_weight(if bold {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .child(val)
        };
        let families = [
            (self.t("Player", "Cầu thủ"), d.player),
            (
                self.t("PlayerStaff (Dual)", "Cầu thủ kiêm Nhân sự"),
                d.player_staff,
            ),
            (
                self.t("Standalone Staff", "Nhân sự độc lập"),
                d.standalone_staff,
            ),
            (self.t("Team", "Đội bóng"), d.team),
            (self.t("Stadium", "Sân vận động"), d.stadium),
            (self.t("Nation", "Quốc gia"), d.nation),
            (self.t("Competition", "Giải đấu"), d.competition),
        ];
        let mut diag_table = div()
            .flex()
            .flex_col()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar)
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .bg(cx.theme().muted)
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t("Entity Family", "Họ đối tượng")),
                    )
                    .child(col_head(self.t("Accepted", "Chấp nhận"), 86.))
                    .child(col_head(self.t("Seen", "Đã thấy"), 86.))
                    .child(col_head(self.t("Duplicates", "Trùng"), 76.))
                    .child(col_head(self.t("Rejected", "Bị loại"), 76.)),
            );
        for (idx, (label, f)) in families.into_iter().enumerate() {
            let row_bg = if idx % 2 == 1 {
                cx.theme().muted.opacity(0.45)
            } else {
                Hsla::transparent_black()
            };
            let acc = if f.limit_reached {
                format!("{} (MAX)", f.accepted)
            } else {
                f.accepted.to_string()
            };
            diag_table = diag_table.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.55))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(label),
                    )
                    .child(col_num(acc, 86., true))
                    .child(col_num(f.encountered.to_string(), 86., false))
                    .child(col_num(f.duplicates.to_string(), 76., false))
                    .child(col_num(f.rejected.to_string(), 76., false)),
            );
        }
        div()
            .id("live-dashboard-scroll")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .pb_3()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t(
                        "Live Snapshot & Graph Coverage Dashboard (MH-26)",
                        "Bảng điều khiển Bản chụp & Độ phủ Đồ thị Trực tiếp (MH-26)",
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(kpi_card(
                        self.t("Unique Persons", "Nhân sự duy nhất"),
                        d.unique_persons().to_string(),
                        format!(
                            "{} Player · {} Dual",
                            d.player.accepted, d.player_staff.accepted
                        ),
                        true,
                    ))
                    .child(kpi_card(
                        self.t("Linked Clubs", "CLB liên kết"),
                        d.clubs_indexed.to_string(),
                        format!(
                            "{} {}",
                            d.clubs_conflicted,
                            self.t("conflicts", "mâu thuẫn")
                        ),
                        false,
                    ))
                    .child(kpi_card(
                        self.t("Teams", "Đội bóng"),
                        d.team.accepted.to_string(),
                        format!(
                            "{} {}",
                            d.competition.accepted,
                            self.t("competitions", "giải đấu")
                        ),
                        false,
                    ))
                    .child(kpi_card(
                        self.t("Stadiums", "Sân vận động"),
                        d.stadium.accepted.to_string(),
                        format!("{} {}", d.nation.accepted, self.t("nations", "quốc gia")),
                        false,
                    )),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Per-Family Scan Diagnostics",
                "Chẩn đoán quét theo từng họ đối tượng",
            )))
            .child(diag_table)
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .p_3()
                            .rounded(cx.theme().radius)
                            .bg(cx.theme().sidebar)
                            .border_1()
                            .border_color(cx.theme().border)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .pb_1()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.t("Live Session", "Phiên trực tiếp")),
                            )
                            .child(property(
                                "PID / Build / Date".into(),
                                format!(
                                    "PID {} · {} · {}",
                                    observation.pid(),
                                    observation.build(),
                                    observation.candidate_game_date()
                                ),
                                cx,
                            ))
                            .child(property(
                                self.t("Read mode", "Chế độ đọc").into(),
                                mode_str.into(),
                                cx,
                            ))
                            .child(property(
                                self.t("Native writes", "Ghi trực tiếp native").into(),
                                self.t("Disabled (L5 blocked)", "Đã khóa (L5 bị chặn)")
                                    .into(),
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .p_3()
                            .rounded(cx.theme().radius)
                            .bg(cx.theme().sidebar)
                            .border_1()
                            .border_color(cx.theme().border)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .pb_1()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(
                                        self.t("Relationship Integrity", "Tính toàn vẹn liên kết"),
                                    ),
                            )
                            .child(property(
                                self.t(
                                    "Unresolved Player / Staff club links",
                                    "Liên kết CLB chưa rõ (Cầu thủ / Nhân sự)",
                                )
                                .into(),
                                format!(
                                    "{} / {}",
                                    d.unresolved_player_clubs, d.unresolved_staff_clubs
                                ),
                                cx,
                            ))
                            .child(property(
                                self.t(
                                    "Unresolved Comp nations / missing targets",
                                    "Giải đấu không quốc gia / thiếu mục tiêu",
                                )
                                .into(),
                                format!(
                                    "{} / {}",
                                    d.unresolved_comp_nations, d.comp_nation_targets_missing
                                ),
                                cx,
                            ))
                            .child(property(
                                self.t(
                                    "Teams outside player-linked ClubIndex",
                                    "Đội ngoài tập CLB liên kết cầu thủ",
                                )
                                .into(),
                                d.team_club_targets_missing.to_string(),
                                cx,
                            )),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DevAction, FeasibilityWarning, LiveAnalysisState, LiveDevState, build_rca_input,
        ALL_POSITIONS, concrete_role_duties, concrete_role_duties_for_position, inspect_live_ability,
        position_strengths_weaknesses, strengths_and_weaknesses,
    };
    use managerhub_domain::roles;
    use managerhub_fm_live::{
        AbilitySummary, CandidateKind, ObservationMode, RosterObservation, SyntheticPlayerFixture,
    };

    const BUILD: &str = "13.3.3f359652";

    fn outfield_ratings(base: u8, left_foot: u8, right_foot: u8) -> Vec<(&'static str, u8)> {
        vec![
            ("corners", base),
            ("crossing", base),
            ("dribbling", base),
            ("finishing", base),
            ("firstTouch", base),
            ("freekicks", base),
            ("heading", base),
            ("longShots", base),
            ("longthrows", base),
            ("marking", base),
            ("passing", base),
            ("penaltyTaking", base),
            ("tackling", base),
            ("technique", base),
            ("aggression", base),
            ("anticipation", base),
            ("bravery", base),
            ("composure", base),
            ("concentration", base),
            ("creativity", base),
            ("decisions", base),
            ("determination", base),
            ("flair", base),
            ("influence", base),
            ("offTheBall", base),
            ("positioning", base),
            ("teamwork", base),
            ("workrate", base),
            ("acceleration", base),
            ("agility", base),
            ("balance", base),
            ("jumping", base),
            ("naturalFitness", base),
            ("pace", base),
            ("stamina", base),
            ("strength", base),
            ("leftFoot", left_foot),
            ("rightFoot", right_foot),
        ]
    }

    fn gk_ratings(base: u8) -> Vec<(&'static str, u8)> {
        vec![
            ("aerialAbility", base),
            ("commandOfArea", base),
            ("communication", base),
            ("eccentricity", base),
            ("handling", base),
            ("kicking", base),
            ("oneOnOnes", base),
            ("reflexes", base),
            ("rushingOut", base),
            ("tendencyToPunch", base),
            ("throwing", base),
            ("aggression", base),
            ("anticipation", base),
            ("bravery", base),
            ("composure", base),
            ("concentration", base),
            ("creativity", base),
            ("decisions", base),
            ("determination", base),
            ("flair", base),
            ("influence", base),
            ("offTheBall", base),
            ("positioning", base),
            ("teamwork", base),
            ("workrate", base),
            ("acceleration", base),
            ("agility", base),
            ("balance", base),
            ("jumping", base),
            ("naturalFitness", base),
            ("pace", base),
            ("stamina", base),
            ("strength", base),
            ("firstTouch", base),
            ("passing", base),
            ("freekicks", base),
            ("penaltyTaking", base),
            ("leftFoot", 8),
            ("rightFoot", 20),
        ]
    }

    fn synthetic_roster(mode: ObservationMode) -> RosterObservation {
        RosterObservation::synthetic_player_fixture(
            mode,
            vec![
                SyntheticPlayerFixture {
                    uid: 1001,
                    name: "Midfielder One".into(),
                    kind: CandidateKind::Player,
                    ratings: outfield_ratings(14, 12, 20),
                    positions: vec![("MC", 20), ("AMC", 15), ("GK", 1)],
                    ability: Some(AbilitySummary {
                        current_ability: 140,
                        potential_ability: 175,
                    }),
                    ..Default::default()
                },
                SyntheticPlayerFixture {
                    uid: 1002,
                    name: "Keeper One".into(),
                    kind: CandidateKind::Player,
                    ratings: gk_ratings(15),
                    positions: vec![("GK", 20)],
                    ability: Some(AbilitySummary {
                        current_ability: 150,
                        potential_ability: 165,
                    }),
                    ..Default::default()
                },
                SyntheticPlayerFixture {
                    uid: 1003,
                    name: "Dynamic Youth".into(),
                    kind: CandidateKind::Player,
                    ratings: outfield_ratings(11, 10, 18),
                    positions: vec![("AMC", 18)],
                    ability: Some(AbilitySummary {
                        current_ability: 110,
                        potential_ability: -9,
                    }),
                    ..Default::default()
                },
                SyntheticPlayerFixture {
                    uid: 1004,
                    name: "Sparse Missing".into(),
                    kind: CandidateKind::Player,
                    ratings: vec![("passing", 15), ("leftFoot", 12), ("rightFoot", 20)],
                    positions: vec![("MC", 20)],
                    ability: None,
                    ..Default::default()
                },
            ],
        )
    }

    #[test]
    fn adapter_maps_native_attributes_positions_feet_and_ca_pa_from_roster_fixture() {
        let roster = synthetic_roster(ObservationMode::EditorPreview);

        // 1. Outfield adapter mapping
        let mid = roster.player(1001).expect("midfielder present");
        let input = build_rca_input(&roster, mid).expect("editor preview builds RcaPlayerInput");
        assert_eq!(input.left_foot, Some(12.0));
        assert_eq!(input.right_foot, Some(20.0));
        assert!(!input.attributes.contains_key("leftFoot"));
        assert!(!input.attributes.contains_key("rightFoot"));
        assert_eq!(input.attributes.get("passing"), Some(&14.0));
        assert_eq!(input.positions.get("MC"), Some(&20.0));
        assert_eq!(input.positions.get("AMC"), Some(&15.0));
        assert_eq!(input.actual_ca, Some(140.0));
        assert_eq!(input.potential_ability, Some(175.0));

        let snap = inspect_live_ability(&roster, mid, BUILD).expect("ability snapshot");
        assert!(!snap.auto_match_available);
        assert_eq!(snap.ca, Some(140));
        assert_eq!(snap.pa, Some(175));
        assert_eq!(snap.remaining_potential, Some(35));
        assert!(snap.advisory_rca.is_some());
        assert_eq!(snap.rca_diagnostics.selected_position, Some("MC"));

        // 2. Goalkeeper adapter mapping
        let gk = roster.player(1002).expect("keeper present");
        let gk_snap = inspect_live_ability(&roster, gk, BUILD).expect("gk ability snapshot");
        assert_eq!(gk_snap.rca_diagnostics.selected_position, Some("GK"));
        assert!(gk_snap.advisory_rca.is_some());
        assert!(!gk_snap.auto_match_available);

        // 3. Dynamic negative PA (-9) stays None for fixed PA & remaining potential
        let youth = roster.player(1003).expect("youth present");
        let youth_snap = inspect_live_ability(&roster, youth, BUILD).expect("youth snapshot");
        assert_eq!(youth_snap.ca, Some(110));
        assert_eq!(youth_snap.pa, None);
        assert_eq!(youth_snap.remaining_potential, None);

        // 4. Missing attributes & absent ability yield insufficient coverage
        let sparse = roster.player(1004).expect("sparse present");
        let sparse_input = build_rca_input(&roster, sparse).expect("sparse input");
        assert_eq!(sparse_input.attributes.len(), 1);
        assert_eq!(sparse_input.actual_ca, None);
        assert_eq!(sparse_input.potential_ability, None);
        let sparse_snap = inspect_live_ability(&roster, sparse, BUILD).expect("sparse snapshot");
        assert_eq!(sparse_snap.advisory_rca, None);
        assert!(sparse_snap.rca_diagnostics.observed_weight_coverage < 0.85);
    }

    #[test]
    fn adapter_enforces_public_mode_isolation_and_revision_source_rejection() {
        let public_roster = synthetic_roster(ObservationMode::Public);
        let editor_roster = synthetic_roster(ObservationMode::EditorPreview);

        let pub_player = public_roster.player(1001).expect("public player");
        assert!(build_rca_input(&public_roster, pub_player).is_none());
        assert!(inspect_live_ability(&public_roster, pub_player, BUILD).is_none());
        assert!(strengths_and_weaknesses(&public_roster, pub_player).is_none());

        let mut state = LiveAnalysisState::default();
        let rev1_editor = (1, 4242, ObservationMode::EditorPreview);
        let rev2_editor = (2, 4242, ObservationMode::EditorPreview);
        let rev1_public = (1, 4242, ObservationMode::Public);

        // Public mode cannot pin or resolve comparison
        state.sync_observation(rev1_public);
        assert!(!state.pin_compare(rev1_public, &public_roster, 1001));
        assert!(
            state
                .resolve_compare(rev1_public, &public_roster, 1002)
                .is_none()
        );

        // EditorPreview pins cleanly for its exact revision
        state.sync_observation(rev1_editor);
        assert!(state.pin_compare(rev1_editor, &editor_roster, 1001));
        assert_eq!(
            state
                .resolve_compare(rev1_editor, &editor_roster, 1002)
                .map(|p| p.uid()),
            Some(1001)
        );
        // Same player cannot compare against itself
        assert!(
            state
                .resolve_compare(rev1_editor, &editor_roster, 1001)
                .is_none()
        );
        // Mixed revision or mixed mode rejects comparison
        assert!(
            state
                .resolve_compare(rev2_editor, &editor_roster, 1002)
                .is_none()
        );
        assert!(
            state
                .resolve_compare(rev1_public, &editor_roster, 1002)
                .is_none()
        );
        assert!(
            state
                .resolve_compare(rev1_editor, &public_roster, 1002)
                .is_none()
        );

        // Mode switch to Public clears pinned comparison & dev scenario
        state.dev.overrides.insert("passing".into(), 17);
        state.sync_observation(rev1_public);
        assert_eq!(state.compare_uid, None);
        assert!(state.dev.overrides.is_empty());

        // Invalidation clears everything
        state.sync_observation(rev2_editor);
        assert!(state.pin_compare(rev2_editor, &editor_roster, 1001));
        state.invalidate();
        assert_eq!(state.compare_uid, None);
        assert!(
            state
                .resolve_compare(rev2_editor, &editor_roster, 1002)
                .is_none()
        );
    }

    #[test]
    fn development_simulator_supports_retraining_locks_targets_budget_warnings_and_reset() {
        let roster = synthetic_roster(ObservationMode::EditorPreview);
        let mid = roster.player(1001).expect("midfielder");
        let input = build_rca_input(&roster, mid).expect("input");

        // Concrete role duties evaluate directly without cloning
        let duties = concrete_role_duties(&input);
        assert!(!duties.is_empty());
        assert!(duties.iter().all(|d| d.familiarity.unwrap_or(0) >= 10));

        // 1. Default initializes to natural MC
        let mut dev = LiveDevState::default();
        dev.ensure_player_defaults(&input, 1001);
        assert_eq!(dev.position, "MC");

        // 2. Retraining hypothesis to unfamiliar ST triggers PositionalRetraining warning
        dev.select_position("ST");
        assert_eq!(dev.position, "ST");
        let (retrain_res, retrain_warnings) = dev.evaluate(&input, BUILD).expect("ST eval");
        assert_eq!(retrain_res.familiarity, None);
        assert!(retrain_warnings.iter().any(|w| matches!(
            w,
            FeasibilityWarning::PositionalRetraining { position, .. } if position == "ST"
        )));

        // 3. Switch back to MC, lock the top demanded attribute, allocate 15 points
        dev.select_position("MC");
        let (base_res, _) = dev.evaluate(&input, BUILD).expect("MC base eval");
        let locked_key = base_res.rows[0].key;
        dev.toggle_lock(locked_key);
        dev.step_override(locked_key, 14, 2);
        assert!(!dev.overrides.contains_key(locked_key));

        dev.set_benchmark(18);
        dev.set_budget(15);
        let alloc = dev
            .apply_budget_allocation(&input, BUILD)
            .expect("budget allocation");
        assert!(alloc.used > 0);
        assert!(!dev.overrides.contains_key(locked_key));

        let (after_res, _) = dev.evaluate(&input, BUILD).expect("MC after eval");
        assert!(after_res.after.score >= after_res.before.score);
        assert!(after_res.editor.is_some());

        // 4. Exceeds PA warning fires when projected RCA exceeds a tight PA cap
        let mut tight_input = input.clone();
        tight_input.potential_ability = Some(130.0);
        let (_, tight_warnings) = dev.evaluate(&tight_input, BUILD).expect("tight PA eval");
        assert!(
            tight_warnings
                .iter()
                .any(|w| matches!(w, FeasibilityWarning::ExceedsPotentialAbility { .. }))
        );

        // 5. Reset clears overrides, locks, and budget tracking
        dev.reset_scenario();
        assert!(dev.overrides.is_empty());
        assert!(dev.locked.is_empty());
        assert_eq!(dev.last_alloc_used, None);
        assert_eq!(dev.player_uid, None);
    }

    #[test]
    fn pitch_and_planner_share_all_concrete_positions_and_selected_duty() {
        let roster = synthetic_roster(ObservationMode::EditorPreview);
        let player = roster.player(1001).unwrap();
        let input = build_rca_input(&roster, player).unwrap();
        let mut view = LiveDevState::default();
        for &position in ALL_POSITIONS {
            view.select_best(&input, position);
            let choices = concrete_role_duties_for_position(&input, position);
            assert_eq!(view.position, position);
            assert_eq!(view.role_id, choices[0].role_id);
            assert_eq!(view.duty, choices[0].duty);
            assert!(choices.iter().all(|row| row.position == position));
        }
        view.select_role("deep-lying-forward");
        view.select_duty("support");
        let (strong, weak) = position_strengths_weaknesses(&roster, player, &view);
        assert!(strong.iter().all(|(_, v)| *v >= view.benchmark));
        assert!(weak.iter().all(|(_, v)| *v < view.benchmark));
        assert!(strong.iter().chain(&weak).all(|(k, _)| k != "finishing"));
    }

    #[test]
    fn dev_action_ownership_covers_first_open_role_duty_before_position_switching_and_stale_rejection()
     {
        let editor_roster = synthetic_roster(ObservationMode::EditorPreview);
        let public_roster = synthetic_roster(ObservationMode::Public);
        let rev1 = (1, 9001, ObservationMode::EditorPreview);
        let rev2 = (2, 9001, ObservationMode::EditorPreview);
        let rev_reconnected = (3, 9999, ObservationMode::EditorPreview);
        let rev1_pub = (1, 9001, ObservationMode::Public);

        let mut state = LiveAnalysisState::default();
        state.sync_observation(rev1);

        // 1. First opening of Development for GK (uid 1002): selecting Role BEFORE Position
        // must initialize persistent state to GK (not default "MC") first!
        let gk_roles: Vec<_> = roles::role_choices()
            .filter(|c| c.positions.iter().any(|p| p == "GK"))
            .collect();
        assert!(gk_roles.len() >= 2);
        let second_gk_role = gk_roles[1].id;
        assert!(state.apply_dev_action(
            rev1,
            rev1,
            &editor_roster,
            Some(1002),
            1002,
            BUILD,
            DevAction::SelectRole(second_gk_role.to_owned()),
        ));
        assert_eq!(state.dev.player_uid, Some(1002));
        assert_eq!(state.dev.position, "GK");
        assert_eq!(state.dev.role_id, second_gk_role);

        // 2. Fresh state for AMC youth (uid 1003): selecting Duty BEFORE Position initializes AMC
        state.dev.reset_scenario();
        let youth = editor_roster.player(1003).expect("youth");
        let input = build_rca_input(&editor_roster, youth).expect("youth ratings");
        let selected = state.dev_view_for_player(&input, 1003);
        let amc_first = roles::role_choices()
            .find(|c| c.id == selected.role_id)
            .expect("AMC role");
        let amc_duty = amc_first
            .duties
            .iter()
            .rev()
            .find(|d| d.as_str() != "automatic")
            .expect("AMC duty")
            .clone();
        assert!(state.apply_dev_action(
            rev1,
            rev1,
            &editor_roster,
            Some(1003),
            1003,
            BUILD,
            DevAction::SelectDuty(amc_duty.clone()),
        ));
        assert_eq!(state.dev.position, "AMC");
        assert_eq!(state.dev.duty, amc_duty);

        // 3. Benchmark & budget changes before other actions on fresh state
        state.dev.reset_scenario();
        assert!(state.apply_dev_action(
            rev1,
            rev1,
            &editor_roster,
            Some(1002),
            1002,
            BUILD,
            DevAction::SetBenchmark(19),
        ));
        assert_eq!(state.dev.position, "GK");
        assert_eq!(state.dev.benchmark, 19);
        assert!(state.apply_dev_action(
            rev1,
            rev1,
            &editor_roster,
            Some(1002),
            1002,
            BUILD,
            DevAction::SetBudget(20),
        ));
        assert_eq!(state.dev.budget, 20);

        // 4. First attribute adjustment & first attribute lock on fresh state (GK -> reflexes)
        state.dev.reset_scenario();
        assert!(state.apply_dev_action(
            rev1,
            rev1,
            &editor_roster,
            Some(1002),
            1002,
            BUILD,
            DevAction::StepOverride {
                key: "reflexes".into(),
                delta: 1,
            },
        ));
        assert_eq!(state.dev.position, "GK");
        assert_eq!(state.dev.overrides.get("reflexes"), Some(&16));

        // Locking reflexes removes its override and blocks further step/allocation
        assert!(state.apply_dev_action(
            rev1,
            rev1,
            &editor_roster,
            Some(1002),
            1002,
            BUILD,
            DevAction::ToggleLock("reflexes".into()),
        ));
        assert!(!state.dev.overrides.contains_key("reflexes"));
        assert!(state.dev.locked.iter().any(|k| k == "reflexes"));
        assert!(state.apply_dev_action(
            rev1,
            rev1,
            &editor_roster,
            Some(1002),
            1002,
            BUILD,
            DevAction::AllocateBudget,
        ));
        assert!(!state.dev.overrides.contains_key("reflexes"));

        // 5. Switching from GK (1002) to outfield MC (1001) resets GK state cleanly
        assert!(state.sync_dev_player(rev1, &editor_roster, 1001));
        assert_eq!(state.dev.player_uid, Some(1001));
        assert_eq!(state.dev.position, "MC");
        assert!(state.dev.overrides.is_empty());
        assert!(state.dev.locked.is_empty());

        // Switching to AMC (1003) and back to MC (1001)
        assert!(state.sync_dev_player(rev1, &editor_roster, 1003));
        assert_eq!(state.dev.position, "AMC");
        assert!(state.sync_dev_player(rev1, &editor_roster, 1001));
        assert_eq!(state.dev.position, "MC");

        // 6. Scenario reset restores clean defaults for current player
        assert!(state.apply_dev_action(
            rev1,
            rev1,
            &editor_roster,
            Some(1001),
            1001,
            BUILD,
            DevAction::SelectPosition("ST".into()),
        ));
        assert_eq!(state.dev.position, "ST");
        assert!(state.apply_dev_action(
            rev1,
            rev1,
            &editor_roster,
            Some(1001),
            1001,
            BUILD,
            DevAction::ResetScenario,
        ));
        assert_eq!(state.dev.position, "MC");
        assert!(state.dev.overrides.is_empty());

        // 7. Stale callback rejection: wrong selected player, refresh (rev2), invalidation, reconnect
        assert!(!state.apply_dev_action(
            rev1,
            rev1,
            &editor_roster,
            Some(1002), // user switched to 1002
            1001,       // stale callback from 1001
            BUILD,
            DevAction::SetBudget(30),
        ));
        state.sync_observation(rev2); // refresh
        assert!(!state.apply_dev_action(
            rev1, // stale callback from rev1
            rev2,
            &editor_roster,
            Some(1001),
            1001,
            BUILD,
            DevAction::SetBudget(30),
        ));
        state.invalidate(); // disconnect
        assert!(!state.apply_dev_action(
            rev2,
            rev2,
            &editor_roster,
            Some(1001),
            1001,
            BUILD,
            DevAction::SetBudget(30),
        ));
        state.sync_observation(rev_reconnected); // reconnect
        assert!(state.apply_dev_action(
            rev_reconnected,
            rev_reconnected,
            &editor_roster,
            Some(1001),
            1001,
            BUILD,
            DevAction::SetBudget(15),
        ));
        assert_eq!(state.dev.budget, 15);

        // 8. EditorPreview -> Public switching clears state and rejects actions
        state.sync_observation(rev1_pub);
        assert!(state.dev.overrides.is_empty());
        assert_eq!(state.compare_uid, None);
        assert!(!state.apply_dev_action(
            rev1_pub,
            rev1_pub,
            &public_roster,
            Some(1001),
            1001,
            BUILD,
            DevAction::SetBudget(20),
        ));
    }
}
