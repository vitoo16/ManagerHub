//! Source-bound Live Editor analysis views (MH-06, MH-09, MH-12, MH-14/MH-25, MH-26).
//! Strictly reuses `managerhub_domain::{rca, roles, development}` with zero duplicate
//! engines, zero native writes, and complete Public/Realism mode isolation.
mod comparison;
mod guide;

use super::*;
use managerhub_domain::{
    development::{self, Allocation, DevelopmentResult, Scenario},
    rca::{self, AbilitySnapshot, RcaPlayerInput},
    roles::{self, RoleTarget},
};
use managerhub_fm_live::{AttributeCategory, RosterObservation};
use std::collections::BTreeMap;

pub(super) use crate::live_review::{ALL_POSITIONS, model_key};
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
        if self.duty == duty {
            return;
        }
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
    SelectTarget(RoleTarget),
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
    // The last parked target is the one to restore when a player regains focus.
    plans: BTreeMap<u32, Vec<LiveDevState>>,
}

impl LiveAnalysisState {
    pub(super) fn forget_player(&mut self, uid: u32) {
        self.plans.remove(&uid);
        if self.dev.player_uid == Some(uid) {
            self.dev = LiveDevState::default();
        }
    }

    fn focus_player(&mut self, input: &RcaPlayerInput, uid: u32) {
        self.restore_player(uid);
        self.dev.ensure_player_defaults(input, uid);
    }

    fn restore_player(&mut self, uid: u32) {
        if self.dev.player_uid != Some(uid) {
            if let Some(previous) = self.dev.player_uid {
                self.plans
                    .entry(previous)
                    .or_default()
                    .push(std::mem::take(&mut self.dev));
            }
            self.dev = self
                .plans
                .get_mut(&uid)
                .and_then(Vec::pop)
                .unwrap_or_default();
        }
    }

    // Recruitment has only identity rows until the two-profile projection arrives.
    pub(super) fn focus_recruit(&mut self, uid: u32, target: RoleTarget) {
        self.restore_player(uid);
        self.switch_target(uid, target);
    }

    fn recent_target(&self, uid: u32, position: &str, role: Option<&str>) -> Option<RoleTarget> {
        self.plans
            .get(&uid)?
            .iter()
            .rev()
            .find(|plan| plan.position == position && role.is_none_or(|id| plan.role_id == id))?
            .target()
    }

    fn switch_target(&mut self, uid: u32, target: RoleTarget) {
        if self.dev.target().as_ref() == Some(&target) {
            return;
        }
        let plans = self.plans.entry(uid).or_default();
        let next = plans
            .iter()
            .position(|plan| {
                plan.position == target.position()
                    && plan.role_id == target.role_id()
                    && plan.duty == target.duty()
            })
            .map(|index| plans.remove(index))
            .unwrap_or_else(|| LiveDevState {
                player_uid: Some(uid),
                position: target.position().into(),
                role_id: target.role_id().into(),
                duty: target.duty().into(),
                ..Default::default()
            });
        let previous = std::mem::replace(&mut self.dev, next);
        if previous.player_uid == Some(uid) {
            plans.push(previous);
        }
    }

    pub(super) fn sync_observation(&mut self, key: LiveAnalysisKey) {
        if self.bound != Some(key) || key.2 != ObservationMode::EditorPreview {
            self.compare_uid = None;
            self.dev.reset_scenario();
            self.plans.clear();
            self.bound = Some(key);
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.bound = None;
        self.plans.clear();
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
            self.forget_player(uid);
            return false;
        }
        let Some(player) = roster.player(uid) else {
            self.forget_player(uid);
            return false;
        };
        let Some(input) = build_rca_input(roster, player) else {
            self.forget_player(uid);
            return false;
        };
        self.focus_player(&input, uid);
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
        self.focus_player(&input, target_uid);
        match action {
            DevAction::SelectTarget(target) => {
                let selected =
                    self.recent_target(target_uid, target.position(), Some(target.role_id()));
                self.switch_target(target_uid, selected.unwrap_or(target));
            }
            DevAction::SelectPosition(pos) => {
                if pos != self.dev.position {
                    let Some(target) = self.recent_target(target_uid, &pos, None).or_else(|| {
                        let mut next = LiveDevState::default();
                        next.select_best(&input, &pos);
                        next.target()
                    }) else {
                        return false;
                    };
                    self.switch_target(target_uid, target);
                }
            }
            DevAction::SelectRole(role_id) => {
                if role_id != self.dev.role_id {
                    let Some(target) = self
                        .recent_target(target_uid, &self.dev.position, Some(&role_id))
                        .or_else(|| {
                            concrete_role_duties_for_position(&input, &self.dev.position)
                                .iter()
                                .find(|row| row.role_id == role_id)
                                .and_then(|row| {
                                    RoleTarget::new(row.position, row.role_id, &row.duty)
                                })
                        })
                    else {
                        return false;
                    };
                    self.switch_target(target_uid, target);
                }
            }
            DevAction::SelectDuty(duty) => {
                let Some(target) = RoleTarget::new(&self.dev.position, &self.dev.role_id, &duty)
                else {
                    return false;
                };
                self.switch_target(target_uid, target);
            }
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
                self.forget_player(target_uid);
                self.focus_player(&input, target_uid);
            }
        }
        true
    }

    pub(super) fn dev_view_for_player(&self, input: &RcaPlayerInput, uid: u32) -> LiveDevState {
        if self.dev.player_uid == Some(uid) && self.dev.target().is_some() {
            self.dev.clone()
        } else if let Some(plan) = self.plans.get(&uid).and_then(|plans| plans.last()) {
            plan.clone()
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
        match model_key(def.key()) {
            "leftFoot" => left_foot = Some(f64::from(val)),
            "rightFoot" => right_foot = Some(f64::from(val)),
            key => {
                attributes.insert(key.to_owned(), f64::from(val));
            }
        }
    }
    let mut positions = BTreeMap::new();
    for (def, val) in familiarity {
        if val <= 20 {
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
    let attr_map: BTreeMap<&str, u8> = ratings
        .map(|(def, val)| (model_key(def.key()), val))
        .collect();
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

    pub(super) fn recruitment_duty_label(&self, duty: &str) -> &'static str {
        guide::duty(duty, self.vi())
    }

    pub(super) fn recruitment_role_label(&self, target: &RoleTarget) -> String {
        let title = roles::role_choices()
            .find(|role| role.id == target.role_id())
            .map_or("—", |role| role.title);
        format!(
            "{} · {} · {}",
            target.position(),
            self.t(title, guide::role(target.role_id()).0),
            guide::duty(target.duty(), self.vi())
        )
    }

    fn describe_role(&self, active: &ConcreteRoleEval) -> String {
        let (_, en, vi) = guide::role(active.role_id);
        let (extra_en, extra_vi) = guide::supplement(active.role_id, &active.duty);
        format!(
            "{}\n{} · {}",
            self.t(en, vi),
            guide::duty(&active.duty, self.vi()),
            self.t(extra_en, extra_vi),
        )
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
            let attr_map: BTreeMap<&str, u8> = ratings
                .map(|(def, val)| (model_key(def.key()), val))
                .collect();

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
                    None => concrete_role_duties(&input),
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
                        .position(|row| {
                            row.role_id == view.role_id
                                && row.duty == view.duty
                                && row.position == view.position
                        })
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
                    let explanation = self.describe_role(active_item);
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
                                                self.t(active_item.role_title, guide::role(active_item.role_id).0),
                                            ),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t(
                                        "The selected duty determines which attributes matter most.",
                                        "Nhiệm vụ đang chọn quyết định mức độ quan trọng của từng chỉ số.",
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
                    let mut seen = std::collections::BTreeSet::new();
                    let mut choices = div().flex().flex_wrap().gap_2();
                    let mut duties = div().flex().flex_wrap().items_center().gap_2();
                    for (idx, item) in concrete.iter().enumerate() {
                        let selected = item.role_id == active_item.role_id
                            && item.position == active_item.position;
                        if seen.insert((item.position, item.role_id)) {
                            let role = item.role_id;
                            let pos = item.position;
                            let duty = item.duty.clone();
                            let title = self.t(item.role_title, guide::role(role).0);
                            let label = item.fit_score.map_or_else(
                                || title.to_owned(),
                                |score| format!("{title} · {score}"),
                            );
                            let btn = Button::new(("role-group", idx))
                                .small()
                                .label(label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if selected {
                                        return;
                                    }
                                    if let Some(target) = RoleTarget::new(pos, role, &duty) {
                                        this.dispatch_live_dev_action(
                                            expected_key,
                                            p_uid,
                                            DevAction::SelectTarget(target),
                                            cx,
                                        );
                                    }
                                }));
                            choices = choices.child(if selected {
                                btn.primary()
                            } else {
                                btn.outline()
                            });
                        }
                        if selected {
                            let duty = item.duty.clone();
                            let btn = Button::new(("role-duty", idx))
                                .small()
                                .label(guide::duty(&duty, self.vi()))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.dispatch_live_dev_action(
                                        expected_key,
                                        p_uid,
                                        DevAction::SelectDuty(duty.clone()),
                                        cx,
                                    );
                                }));
                            duties = duties
                                .child(if idx == sel_idx {
                                    btn.primary()
                                } else {
                                    btn.ghost()
                                })
                                .child(score_badge(item.fit_score));
                        }
                    }
                    panel = panel.child(choices)
                        .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                            "Each role shows its best duty score. Select a duty to inspect the differences.",
                            "Điểm bên cạnh vai trò là điểm nhiệm vụ cao nhất. Chọn nhiệm vụ để xem khác biệt."
                        )))
                        .child(duties)
                        .child(role_spotlight)
                        .when_some(self.role_alternative(&input, active_item, &concrete, cx),
                            |panel, card| panel.child(card))
                        .when_some(recruitment::RoleBrief::new(p_uid, active_item), |panel, brief| {
                            panel.child(Button::new("role-find-replacement").small().primary()
                                .label(self.t("Find replacements in this role", "Tìm người thay thế ở vai trò này"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(Admission::Observed(obs)) = &this.live_admission
                                        && analysis_key(obs) == expected_key && !obs.ticket().expired()
                                        && this.live.selected == Some(p_uid)
                                        && this.live.tab == LiveTab::Tactics
                                        && this.live.object == LiveObject::Player
                                        && !this.busy
                                    {
                                        this.live.stats.cancel();
                                        this.live.recruitment.select_brief(brief);
                                        this.live.object = LiveObject::Recruitment;
                                        this.live.compact_detail = false;
                                        cx.notify();
                                    }
                                })))
                        })
                        .child(Button::new("role-open-comparison").small().outline()
                            .label(self.t("Compare in this role", "So sánh ở vai trò này"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Admission::Observed(obs)) = &this.live_admission
                                    && analysis_key(obs) == expected_key && !obs.ticket().expired()
                                    && this.live.selected == Some(p_uid)
                                {
                                    this.live.tab = LiveTab::Compare;
                                    cx.notify();
                                }
                            })));
                }
            }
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
        if self
            .live
            .recruitment
            .has_return_path(observation.ticket(), uid)
        {
            panel = panel.child(
                Button::new("comparison-return-shortlist")
                    .small()
                    .outline()
                    .label(self.t("Back to shortlist", "Về danh sách ứng viên"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(Admission::Observed(obs)) = &this.live_admission
                            && analysis_key(obs) == key
                            && this.live.selected == Some(uid)
                            && this.live.recruitment.has_return_path(obs.ticket(), uid)
                        {
                            this.live.object = LiveObject::Recruitment;
                            this.live.compact_detail = false;
                            cx.notify();
                        }
                    })),
            );
        }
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
                "Pinned. Open another player and choose Compare. Their selected role applies to both players.",
                "Đã ghim. Mở cầu thủ khác và chọn So sánh. Vai trò của cầu thủ đang mở sẽ áp dụng cho cả hai.",
            )));
        }
        let Some(other) = self.live.analysis.resolve_compare(key, roster, uid) else {
            return panel.child(self.t(
                "Pinned baseline is from another observation or no longer present.",
                "Cầu thủ ghim thuộc lượt quan sát khác hoặc không còn tồn tại.",
            ));
        };
        panel = panel.child(self.compare_duty(observation, player, other, cx));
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
            let peer: BTreeMap<_, _> = r_b
                .filter(|(_, value)| (1..=20).contains(value))
                .map(|(def, value)| (model_key(def.key()), value))
                .collect();
            let mut diffs: Vec<(String, u8, u8, i16)> = r_a
                .filter_map(|(def, va)| {
                    let vb = *peer.get(model_key(def.key()))?;
                    if !(1..=20).contains(&va) || va == vb {
                        return None;
                    }
                    Some((
                        self.live_attribute_label(def.key(), def.source_name()),
                        va,
                        vb,
                        i16::from(va) - i16::from(vb),
                    ))
                })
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
                    "Each duty keeps its own plan while this profile is open. Close the tab to discard these plans.",
                    "Mỗi nhiệm vụ có kế hoạch riêng. Bạn có thể đổi vai trò rồi quay lại. Đóng thẻ cầu thủ sẽ xóa các kế hoạch này.",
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
                            .label(self.t(choice.title, guide::role(choice.id).0))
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
                            .label(guide::duty(duty, self.vi()))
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
                            .label(self.t("Reset player plans", "Đặt lại mọi kế hoạch của cầu thủ"))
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

        let pathway = player.editor_values().and_then(|values| {
            let context = development::pathway::Context {
                age: values.calendar_age(observation.candidate_game_date())?,
                size: values
                    .vitals()
                    .filter(|v| v.height_cm > 0 && v.weight_kg > 0)
                    .map(|v| (v.height_cm, v.weight_kg)),
                susceptibility: values
                    .hidden()
                    .map(|v| v.injury_proneness)
                    .filter(|v| (1..=20).contains(v)),
                budget: cur_budget,
            };
            development::pathway::project(
                &input,
                &dev_view.scenario()?,
                context,
                observation.build(),
            )
        });
        panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
            "Three-season outlook · simulated CA",
            "Lộ trình ba mùa · CA giả lập",
        )));
        if let Some(seasons) = pathway
            && let Some(last) = seasons.last()
            && let (Some(ca), Some(pa)) = (input.actual_ca, input.potential_ability)
        {
            let used = cur_budget.saturating_sub(last.remaining);
            let gain = f64::from(last.virtual_ca) - ca;
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .text_sm()
                    .child(format!("CA {ca:.0} → {} ({gain:+.0})", last.virtual_ca))
                    .child(format!("PA {pa:.0}"))
                    .child(format!(
                        "{used}/{cur_budget} {}",
                        self.t("attribute points used", "điểm thuộc tính đã dùng")
                    ))
                    .child(format!(
                        "{} {}",
                        dev_view.locked.len(),
                        self.t("locked", "chỉ số đã khóa")
                    )),
            );
            let familiarity = last
                .familiarity
                .map_or_else(|| "—".to_owned(), |n| format!("{n}/20"));
            let transition = match last.familiarity {
                None => self.t(
                    "Unknown familiarity. The plan reserves time for retraining as a precaution.",
                    "Chưa rõ độ quen vị trí. Kế hoạch dự phòng thời gian làm quen trong mùa đầu.",
                ),
                Some(0..=9) => self.t(
                    "New position. First-season practice reduces time available for attribute gains.",
                    "Vị trí mới. Mùa đầu dành một phần thời gian tập để làm quen vị trí.",
                ),
                Some(_) => self.t(
                    "The forecast keeps position familiarity unchanged.",
                    "Dự phóng giữ nguyên độ quen vị trí.",
                ),
            };
            panel = panel.child(div().text_sm().child(format!(
                "{cur_pos} · {} {familiarity} · {transition}",
                self.t("Familiarity", "Độ quen vị trí"),
            )));
            let mut previous = ca;
            for (index, season) in seasons.iter().enumerate() {
                let delta = f64::from(season.virtual_ca) - previous;
                previous = f64::from(season.virtual_ca);
                let fit = season
                    .fit
                    .map_or_else(|| "—".to_owned(), |n| format!("{n}/100"));
                let mut card = div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().sidebar)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!(
                                "{} {} · {} {}",
                                self.t("Season", "Mùa"),
                                index + 1,
                                self.t("Age", "Tuổi"),
                                season.age
                            ))
                            .child(format!("CA {} ({delta:+.0})", season.virtual_ca))
                            .child(format!("{} {fit}", self.t("Fit", "Phù hợp"))),
                    );
                if !season.changes.is_empty() {
                    card = card.child(div().flex().flex_wrap().gap_2().text_xs().children(
                        season.changes.iter().map(|&(key, from, to)| {
                            div().child(format!(
                                "{} {from} → {to}",
                                self.live_attribute_label(key, key)
                            ))
                        }),
                    ));
                }
                let note = if season.at_potential {
                    Some(self.t("PA reached", "Đã chạm trần PA"))
                } else if season.remaining == 0 {
                    Some(self.t("All training points used", "Đã dùng hết điểm tập luyện"))
                } else if season.retraining {
                    Some(self.t(
                        "One workload unit reserved for retraining",
                        "Dành một đơn vị tải tập để làm quen vị trí",
                    ))
                } else if season.changes.is_empty() {
                    Some(self.t(
                        "No further gain within this season’s limits",
                        "Không thể tăng thêm trong giới hạn mùa này",
                    ))
                } else {
                    None
                };
                if let Some(note) = note {
                    card = card.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(note),
                    );
                }
                panel = panel.child(card);
            }
            if !last.gaps.is_empty() {
                panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{} ({})", self.t("Goals still open after three seasons", "Mục tiêu chưa đạt sau ba mùa"), last.gaps.len(),
                )))
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                    "Up to three largest weighted gaps. Current → season three / target.",
                    "Tối đa ba khoảng cách lớn nhất theo trọng số. Hiện tại → mùa ba / mục tiêu.",
                )));
                for gap in last.gaps.iter().take(3) {
                    let mut label = self.live_attribute_label(gap.key, gap.key);
                    if gap.locked {
                        label.push_str(self.t(" · Locked", " · Đã khóa"));
                    }
                    panel = panel.child(property(
                        label,
                        format!("{} → {} / {}", gap.initial, gap.projected, gap.target,),
                        cx,
                    ));
                }
                if last.gaps.iter().any(|gap| gap.target == 20) {
                    panel = panel.child(div().text_xs().child(self.t(
                        "The forecast stops new gains at 19. Existing ratings of 20 are preserved.",
                        "Mô phỏng chỉ tăng đến 19. Chỉ số đã đạt 20 được giữ nguyên.",
                    )));
                }
            } else if last.missing_goals == 0 {
                panel = panel
                    .child(self.t("All attribute targets met.", "Đã đạt mọi mục tiêu chỉ số."));
            }
            if last.missing_goals > 0 {
                panel = panel.child(div().text_xs().child(format!(
                    "{} {}",
                    last.missing_goals,
                    self.t("attributes lack data", "chỉ số chưa đủ dữ liệu")
                )));
            }
            for (condition, en, vi) in [
                (
                    seasons.iter().any(|s| s.maintenance),
                    "Physical maintenance takes priority at older ages.",
                    "Ở tuổi cao hơn, ưu tiên duy trì thể lực.",
                ),
                (
                    seasons.iter().any(|s| s.demanding_build),
                    "High power profile. Avoid stacking strength and speed gains.",
                    "Thể chất mạnh. Hạn chế tăng đồng thời sức mạnh và tốc độ.",
                ),
                (
                    last.reduced_load,
                    "Higher injury proneness. Reduce workload and defer physical gains in season one.",
                    "Chỉ số dễ chấn thương cao. Giảm tải và hoãn tăng thể chất trong mùa đầu.",
                ),
                (
                    last.missing_context,
                    "Missing body measurements or injury proneness. Allow at most one physical gain per season.",
                    "Thiếu số đo thể hình hoặc chỉ số dễ chấn thương. Mỗi mùa chỉ tăng tối đa một điểm thể chất.",
                ),
                (
                    true,
                    "Illustrative estimates from advisory RCA changes, capped by PA. No game changes.",
                    "Ước tính theo thay đổi RCA tham khảo, tối đa bằng PA. Không ghi vào game.",
                ),
            ] {
                if condition {
                    panel = panel.child(div().text_xs().child(self.t(en, vi)));
                }
            }
        } else {
            panel = panel.child(self.t(
                "Insufficient age, CA, PA or reliable role data for a projection.",
                "Chưa đủ tuổi, CA, PA hoặc dữ liệu vai trò đáng tin cậy để dự phóng.",
            ));
        }
        panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
            "Manual targets · the forecast may only reach some of them",
            "Mục tiêu tự đặt · dự phóng có thể chỉ đạt một phần",
        )));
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
                        self.t("Projected RCA can exceed PA", "RCA dự kiến có thể vượt PA")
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
                        .text_color(
                            if matches!(warn, FeasibilityWarning::ExceedsPotentialAbility { .. }) {
                                cx.theme().muted_foreground
                            } else {
                                cx.theme().warning_foreground
                            },
                        )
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
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let d = roster.diagnostics();
        let stop = match roster.stop() {
            ScanStop::SelectedMappingsExhausted => {
                self.t("Selected mappings exhausted", "Đã quét hết vùng được chọn")
            }
            ScanStop::ByteLimit => self.t("Byte limit", "Giới hạn dung lượng"),
            ScanStop::TimeLimit => self.t("Time limit", "Giới hạn thời gian"),
            ScanStop::RecordLimit => self.t("Record limit", "Giới hạn số bản ghi"),
            ScanStop::MatchLimit => self.t("Match limit", "Giới hạn dấu hiệu"),
            ScanStop::QueryFailed => self.t("Memory query stopped", "Truy vấn bộ nhớ bị dừng"),
        };
        let mode_str = if roster.mode() == ObservationMode::EditorPreview {
            self.t("Editor preview", "Xem trước Editor")
        } else {
            self.t("Public data only", "Chỉ dữ liệu công khai")
        };
        let kpi_card = |cx: &App, label: &'static str, value: String, sub: String, accent: bool| {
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
                            .child(self.t("Category", "Nhóm dữ liệu")),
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
            .child(div().flex().flex_col().gap_3()
            .child(self.dashboard_finder(observation, cx))
            .when(roster.mode() == ObservationMode::EditorPreview && self.live.total_draft_count() > 0,
                |panel| panel.child(self.dashboard_drafts(observation, cx)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(kpi_card(cx,
                        self.t("People", "Cầu thủ và nhân sự"),
                        d.unique_persons().to_string(),
                        format!(
                            "{} {} · {} {}",
                            d.player.accepted, self.t("players", "cầu thủ"), d.player_staff.accepted, self.t("dual roles", "kiêm nhân sự")
                        ),
                        true,
                    ))
                    .child(kpi_card(cx,
                        self.t("Linked Clubs", "CLB liên kết"),
                        d.clubs_indexed.to_string(),
                        format!(
                            "{} {}",
                            d.clubs_conflicted,
                            self.t("conflicts", "mâu thuẫn")
                        ),
                        false,
                    ))
                    .child(kpi_card(cx,
                        self.t("Teams", "Đội bóng"),
                        d.team.accepted.to_string(),
                        format!(
                            "{} {}",
                            d.competition.accepted,
                            self.t("competitions", "giải đấu")
                        ),
                        false,
                    ))
                    .child(kpi_card(cx,
                        self.t("Stadiums", "Sân vận động"),
                        d.stadium.accepted.to_string(),
                        format!("{} {}", d.nation.accepted, self.t("nations", "quốc gia")),
                        false,
                    )),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Index coverage by category",
                "Phạm vi dữ liệu theo nhóm",
            )))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!(
                "{:.1} MiB · {stop} · {} {} · {} {} · {} {} · {} {}",
                roster.attempted_bytes() as f64 / 1_048_576.,
                roster.matches(), self.t("matches", "dấu hiệu"),
                roster.rejected(), self.t("rejected", "bị loại"),
                roster.duplicate_records(), self.t("duplicates", "bản ghi trùng"),
                roster.read_faults(), self.t("read errors", "lỗi đọc"),
            )))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Checks every 5 seconds. The snapshot expires in 2 minutes. Reloads with the same save marker can be missed.",
                "Kiểm tra mỗi 5 giây. Dữ liệu hết hạn sau 2 phút. Có thể bỏ sót lần tải lại nếu dấu hiệu nhận diện save giữ nguyên.",
            )))
            .child(div().text_sm().child(format!(
                "{} {} · {} {} · {} {} · {} {}",
                d.standalone_staff.accepted + d.player_staff.accepted, self.t("staff", "nhân sự"),
                roster.teams().len(), self.t("teams", "đội bóng"),
                roster.stadiums().len(), self.t("stadiums", "sân vận động"),
                roster.competitions().len(), self.t("competitions", "giải đấu"),
            )))
            .child(diag_table)
            .child(
                div()
                    .flex()
                    .when(!compact, |row| row.items_start())
                    .when(compact, |row| row.flex_col())
                    .gap_3()
                    .child(
                        div()
                            .when(!compact, |card| card.flex_1())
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
                                self.t("PID / Build / Date", "PID / Phiên bản / Ngày").into(),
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
                            .when(!compact, |card| card.flex_1())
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
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ALL_POSITIONS, DevAction, FeasibilityWarning, LiveAnalysisState, LiveDevState,
        build_rca_input, concrete_role_duties, concrete_role_duties_for_position,
        inspect_live_ability, position_strengths_weaknesses, strengths_and_weaknesses,
    };
    use managerhub_domain::roles::{self, RoleTarget};
    use managerhub_fm_live::{
        AbilitySummary, CandidateKind, ObservationMode, RosterObservation, SyntheticPlayerFixture,
    };

    const BUILD: &str = "13.3.3f359652";

    /// Cross-sectional diagnostic only. Stored CA is not the engine's target RCA.
    #[cfg(windows)]
    #[test]
    #[ignore = "requires a disposable FM2013 career in a local Windows QA session"]
    fn live_rca_diagnostic() {
        use managerhub_fm_live::{Admission, PlayerFields, discover_with_mode};
        use std::sync::atomic::AtomicBool;
        let cancel = AtomicBool::new(false);
        let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
        else {
            panic!("expected one supported QA career");
        };
        assert_eq!(obs.build(), BUILD);
        let roster = obs.roster();
        let mut ids: Vec<_> = roster.players().iter().map(|p| p.uid()).collect();
        ids.sort_unstable();
        let fields = PlayerFields::RATINGS.with(PlayerFields::ABILITY);
        // A difference from stored CA measures the impact of replacing it,
        // not error against an independent recommended-ability label.
        #[derive(Default)]
        struct Impact {
            same: usize,
            increased: usize,
            decreased: usize,
            gaps: Vec<u16>,
        }
        let (mut errors, above_pa, mut impact) = obs
            .fold_player_projections(
                &ids,
                fields,
                (Vec::new(), 0usize, Impact::default()),
                &cancel,
                |(errors, above, impact), batch| {
                    for player in batch.rows() {
                        let Some(mut input) = build_rca_input(roster, player) else {
                            continue;
                        };
                        let (result, choice) = super::rca::inspect_fm2013_draft(&input, BUILD);
                        match choice {
                            super::rca::DraftCa::AlreadyMatched => impact.same += 1,
                            super::rca::DraftCa::Estimate(next) => {
                                let ca = result.ca.expect("fixed CA required for estimate");
                                assert!(result.pa.is_some_and(|pa| next <= pa));
                                assert_eq!(Some(next), result.advisory_rca);
                                assert_ne!(next, ca);
                                impact.increased += usize::from(next > ca);
                                impact.decreased += usize::from(next < ca);
                                impact.gaps.push(ca.abs_diff(next));
                            }
                            _ => {}
                        }
                        assert!(!result.auto_match_available && result.recommended_ca.is_none());
                        input.actual_ca = None;
                        input.potential_ability = None;
                        let blind =
                            super::rca::inspect_ability(&input, Some("FM2013"), Some(BUILD));
                        assert_eq!(result.advisory_rca, blind.advisory_rca);
                        if let (Some(ca), Some(prediction)) = (result.ca, blind.advisory_rca) {
                            errors.push(ca.abs_diff(prediction));
                            *above += usize::from(result.pa.is_some_and(|pa| prediction > pa));
                        }
                    }
                    Ok(())
                },
            )
            .expect("stable live data throughout the fold");
        errors.sort_unstable();
        let n = errors.len();
        assert!(n > 0);
        let exact = errors.partition_point(|e| *e == 0);
        let within_one = errors.partition_point(|e| *e <= 1);
        let mae = errors.iter().map(|e| usize::from(*e)).sum::<usize>() as f64 / n as f64;
        println!(
            "date={} roster={} compared={n} exact={exact} within_one={within_one} mae={mae:.3} p95={} max={} above_known_pa={above_pa}",
            obs.candidate_game_date(),
            ids.len(),
            errors[(95 * n).div_ceil(100) - 1],
            errors[n - 1]
        );
        impact.gaps.sort_unstable();
        let changed = impact.gaps.len();
        assert_eq!(changed, impact.increased + impact.decreased);
        assert!(impact.same + changed <= n);
        println!(
            "estimated draft impact eligible={} unchanged={} increases={} decreases={} gap_ge_5={} gap_ge_10={} largest_gap={:?}",
            impact.same + changed,
            impact.same,
            impact.increased,
            impact.decreased,
            changed - impact.gaps.partition_point(|v| *v < 5),
            changed - impact.gaps.partition_point(|v| *v < 10),
            impact.gaps.last()
        );
    }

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
        for key in ["vision", "workRate", "leadership", "jumpingReach"] {
            assert_eq!(input.attributes.get(key), Some(&14.0));
        }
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
        // The live fixture supplies a complete position array, including known zeroes.
        assert_eq!(retrain_res.familiarity, Some(0));
        let mut missing_st = input.clone();
        assert_eq!(missing_st.positions.remove("ST"), Some(0.0));
        let (unknown, warnings) = dev.evaluate(&missing_st, BUILD).expect("missing ST eval");
        assert_eq!(unknown.familiarity, None);
        assert!(warnings.iter().any(|w| matches!(
            w,
            FeasibilityWarning::PositionalRetraining { position, familiarity: None } if position == "ST"
        )));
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
    fn recruitment_restores_the_exact_duty_without_replacing_other_plans() {
        let mut state = LiveAnalysisState::default();
        let target = |duty| RoleTarget::new("ST", "deep-lying-forward", duty).unwrap();
        state.focus_recruit(7, target("support"));
        state.dev.set_budget(20);
        state.focus_recruit(8, target("attack"));
        assert_eq!(state.dev.player_uid, Some(8));
        assert!(state.plans.get(&8).is_none_or(Vec::is_empty));
        state.focus_recruit(7, target("attack"));
        assert_eq!(state.dev.duty, "attack");
        assert_eq!(state.dev.budget, 10);
        state.focus_recruit(7, target("support"));
        assert_eq!(state.dev.budget, 20);
    }

    #[test]
    fn player_and_duty_plans_survive_navigation_until_closed_or_invalidated() {
        let roster = synthetic_roster(ObservationMode::EditorPreview);
        let key = (1, 9001, ObservationMode::EditorPreview);
        let mut state = LiveAnalysisState::default();
        state.sync_observation(key);
        assert!(state.sync_dev_player(key, &roster, 1001));
        let target = |duty| RoleTarget::new("ST", "deep-lying-forward", duty).unwrap();
        state.switch_target(1001, target("support"));
        state.dev.set_budget(15);
        state.dev.toggle_lock("passing");
        let saved = state.dev.clone();
        state.switch_target(1001, target("attack"));
        assert_eq!(
            state.recent_target(1001, "ST", None),
            Some(target("support"))
        );
        assert!(state.dev.locked.is_empty());
        state.switch_target(1001, target("support"));
        assert_eq!(state.dev, saved);
        assert!(state.sync_dev_player(key, &roster, 1002));
        assert!(state.sync_dev_player(key, &roster, 1001));
        assert_eq!(state.dev, saved);
        state.forget_player(1001);
        assert!(!state.plans.contains_key(&1001));
        assert!(state.sync_dev_player(key, &roster, 1001));
        assert_eq!(state.dev.position, "MC");
        state.invalidate();
        assert!(state.plans.is_empty());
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
