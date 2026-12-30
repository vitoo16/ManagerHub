//! Source-bound Live Editor analysis views (MH-06, MH-09, MH-12, MH-14/MH-25, MH-26).
//! Strictly reuses `managerhub_domain::{rca, roles, development}` with zero duplicate
//! engines, zero native writes, and complete Public/Realism mode isolation.

use super::super::*;
use super::scoring::{build_rca_input, concrete_role_duties_for_position};
use managerhub_domain::{
    development::{self, Allocation, DevelopmentResult, Scenario},
    rca::RcaPlayerInput,
    roles::{self, RoleTarget},
};
use managerhub_fm_live::RosterObservation;
use std::collections::BTreeMap;

use crate::live_review::ALL_POSITIONS;
pub(in crate::ui::live) const BUDGET_PRESETS: &[u8] = &[5, 10, 15, 20, 30, development::MAX_POINTS];
pub(in crate::ui::live) const BENCHMARK_PRESETS: &[u8] = &[12, 14, 16, 18, 20];

pub(in crate::ui::live) type LiveAnalysisKey = (u64, u32, ObservationMode);

pub(in crate::ui::live) fn analysis_key(observation: &Observation) -> LiveAnalysisKey {
    (
        observation.ticket().generation(),
        observation.pid(),
        observation.ticket().mode(),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui::live) enum FeasibilityWarning {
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
pub(in crate::ui::live) struct LiveDevState {
    pub(in crate::ui::live) player_uid: Option<u32>,
    pub(in crate::ui::live) position: String,
    pub(in crate::ui::live) role_id: String,
    pub(in crate::ui::live) duty: String,
    pub(in crate::ui::live) benchmark: u8,
    pub(in crate::ui::live) budget: u8,
    pub(in crate::ui::live) overrides: BTreeMap<String, u8>,
    pub(in crate::ui::live) locked: Vec<String>,
    pub(in crate::ui::live) last_alloc_used: Option<u8>,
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
    pub(in crate::ui::live) fn reset_scenario(&mut self) {
        self.player_uid = None;
        self.overrides.clear();
        self.locked.clear();
        self.last_alloc_used = None;
        self.benchmark = 16;
        self.budget = 10;
    }

    pub(in crate::ui::live) fn ensure_player_defaults(&mut self, input: &RcaPlayerInput, uid: u32) {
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

    pub(super) fn select_best(&mut self, input: &RcaPlayerInput, pos: &str) {
        self.select_position(pos);
        if let Some(best) = concrete_role_duties_for_position(input, pos).first() {
            self.select_role(best.role_id);
            self.select_duty(&best.duty);
        }
    }

    pub(in crate::ui::live) fn select_position(&mut self, pos: &str) {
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

    pub(in crate::ui::live) fn select_role(&mut self, role_id: &str) {
        if let Some(choice) = roles::role_choices_for("FM2013")
            .chain(roles::role_choices_for("FM2026"))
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

    pub(in crate::ui::live) fn select_duty(&mut self, duty: &str) {
        if self.duty == duty {
            return;
        }
        if RoleTarget::new_for_edition("FM2013", &self.position, &self.role_id, duty)
            .or_else(|| RoleTarget::new_for_edition("FM2026", &self.position, &self.role_id, duty))
            .is_some()
        {
            self.duty = duty.to_owned();
            self.overrides.clear();
            self.locked.clear();
            self.last_alloc_used = None;
        }
    }

    pub(in crate::ui::live) fn set_benchmark(&mut self, benchmark: u8) {
        self.benchmark = benchmark.clamp(12, 20);
        self.last_alloc_used = None;
    }

    pub(in crate::ui::live) fn set_budget(&mut self, budget: u8) {
        self.budget = budget.clamp(1, development::MAX_POINTS);
        self.last_alloc_used = None;
    }

    pub(in crate::ui::live) fn toggle_lock(&mut self, key: &str) {
        if let Some(idx) = self.locked.iter().position(|k| k == key) {
            self.locked.remove(idx);
        } else {
            self.locked.push(key.to_owned());
            self.overrides.remove(key);
        }
        self.last_alloc_used = None;
    }

    pub(in crate::ui::live) fn step_override(&mut self, key: &str, current: u8, delta: i8) {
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

    pub(in crate::ui::live) fn target(&self) -> Option<RoleTarget> {
        RoleTarget::new(&self.position, &self.role_id, &self.duty)
    }

    pub(in crate::ui::live) fn scenario(&self) -> Option<Scenario> {
        Some(Scenario {
            target: self.target()?,
            benchmark: self.benchmark,
            overrides: self.overrides.clone(),
            locked: self.locked.clone(),
        })
    }

    pub(in crate::ui::live) fn apply_budget_allocation(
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

    pub(in crate::ui::live) fn evaluate(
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
pub(in crate::ui::live) enum DevAction {
    SelectTarget(RoleTarget),
    SelectPosition(String),
    #[cfg_attr(not(test), allow(dead_code))]
    SelectRole(String),
    SelectDuty(String),
    SetBenchmark(u8),
    SetBudget(u8),
    ToggleLock(String),
    StepOverride {
        key: String,
        delta: i8,
    },
    AllocateBudget,
    ResetScenario,
}

#[derive(Default)]
pub(in crate::ui::live) struct LiveAnalysisState {
    bound: Option<LiveAnalysisKey>,
    pub(in crate::ui::live) compare_uid: Option<u32>,
    pub(in crate::ui::live) dev: LiveDevState,
    // The last parked target is the one to restore when a player regains focus.
    pub(super) plans: BTreeMap<u32, Vec<LiveDevState>>,
}

impl LiveAnalysisState {
    pub(in crate::ui::live) fn forget_player(&mut self, uid: u32) {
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
    pub(in crate::ui::live) fn focus_recruit(&mut self, uid: u32, target: RoleTarget) {
        self.restore_player(uid);
        self.switch_target(uid, target);
    }

    pub(super) fn recent_target(
        &self,
        uid: u32,
        position: &str,
        role: Option<&str>,
    ) -> Option<RoleTarget> {
        self.plans
            .get(&uid)?
            .iter()
            .rev()
            .find(|plan| plan.position == position && role.is_none_or(|id| plan.role_id == id))?
            .target()
    }

    pub(super) fn switch_target(&mut self, uid: u32, target: RoleTarget) {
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

    pub(in crate::ui::live) fn sync_observation(&mut self, key: LiveAnalysisKey) {
        if self.bound != Some(key) || key.2 != ObservationMode::EditorPreview {
            self.compare_uid = None;
            self.dev.reset_scenario();
            self.plans.clear();
            self.bound = Some(key);
        }
    }

    pub(in crate::ui::live) fn invalidate(&mut self) {
        self.bound = None;
        self.plans.clear();
        self.compare_uid = None;
        self.dev.reset_scenario();
    }

    pub(in crate::ui::live) fn sync_dev_player(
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
    pub(in crate::ui::live) fn apply_dev_action(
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

    pub(in crate::ui::live) fn dev_view_for_player(
        &self,
        input: &RcaPlayerInput,
        uid: u32,
    ) -> LiveDevState {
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

    pub(in crate::ui::live) fn pin_compare(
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

    pub(in crate::ui::live) fn resolve_compare<'a>(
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
