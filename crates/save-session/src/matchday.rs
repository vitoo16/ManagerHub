//! Bounded, revision-bound reports on the shared native career. No writes.
use super::{ActiveSelection, ReadMode, SelectionSession, SessionError};
use managerhub_domain::{
    matchday::{
        Contingency, Leadership, LeadershipRow, MAX_ABSENCES, Strategy, contingency_plan,
        contingency_report, leadership_report, reserve_trial_plan,
    },
    opposition::{LaneMatchup, PRIORITY_BONUS_MAX, PRIORITY_MODEL, Priority, compare_lineups},
    squad::{
        Comparison, Formation, Optimizer, Plan, ReserveDepth, ReserveDepthBuilder, Solution,
        candidate, compare, declared_positions, slots,
    },
    training::TrainingFocus,
};
use managerhub_fm_save::OpponentClub;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum MatchdayRequest {
    Contingency {
        plan: Plan,
        absent_ids: Vec<String>,
        strategy: Strategy,
    },
    Leadership {
        plan: Plan,
    },
    Reserves {
        plan: Plan,
    },
    ReserveTrial {
        plan: Plan,
        slot_id: String,
        reserve_id: String,
    },
    Training {
        plan: Plan,
        benchmark: u8,
    },
    Review {
        plan: Plan,
        active: PlanKey,
    },
    Briefing {
        plan: Plan,
        active: PlanKey,
        scenario: managerhub_domain::tactical::Scenario,
    },
    OpponentSearch {
        query: String,
    },
    Opponent {
        uid: i32,
        formation: Formation,
    },
    OpponentMatchups {
        uid: i32,
        formation: Formation,
        plan: Plan,
        active: PlanKey,
    },
    OpponentTrial {
        uid: i32,
        formation: Formation,
        plan: Plan,
        active: PlanKey,
        priority: Priority,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PlanKey {
    A,
    B,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntendedStarter {
    pub slot: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewContext {
    pub source: &'static str,
    pub file_name: String,
    pub verification: &'static str,
    pub edition: &'static str,
    pub build: String,
    pub save_date: Option<String>,
    pub club_name: String,
    pub plan: PlanKey,
    pub formation: Formation,
    pub intended_lineup: Vec<IntendedStarter>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opposition {
    pub club: OpponentClub,
    pub solution: Solution,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentMatchupReport {
    pub active: PlanKey,
    pub own: Solution,
    pub opposition: Opposition,
    pub lanes: Option<Vec<LaneMatchup>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentTrialResult {
    pub alternative: Solution,
    pub comparison: Comparison,
    pub lane: LaneMatchup,
}

pub const MAX_COMPARED_OPPONENT_TRIALS: usize = 3;

/// Full like-for-like public lane evidence for a complete trial. Used only
/// by the native multi-trial comparator; the existing single-trial wire schema stays unchanged.
#[derive(Debug)]
pub struct OpponentTrialEvaluation {
    pub alternative: Solution,
    pub comparison: Comparison,
    pub lanes: Vec<LaneMatchup>,
}

/// An explicit, temporary optimization with no changes to either saved plan.
/// If either hypothetical XI or the selected evidence is incomplete, no trial is published.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentTrialReport {
    pub baseline: OpponentMatchupReport,
    pub priority: Priority,
    pub max_bonus: u8,
    pub model: &'static str,
    pub trial: Option<OpponentTrialResult>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum MatchdayData {
    Contingency(Option<Box<Contingency>>),
    Leadership(Option<Leadership>),
    Reserves(Option<ReserveDepth>),
    ReserveTrial(Option<Box<Contingency>>),
    Training(Option<TrainingFocus>),
    Review(Option<ReviewContext>),
    Briefing(super::staff_briefing::StaffBriefing),
    OpponentSearch(Vec<OpponentClub>),
    Opponent(Box<Opposition>),
    OpponentMatchups(Box<OpponentMatchupReport>),
    OpponentTrial(Box<OpponentTrialReport>),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMatchday {
    id: String,
    mode: ReadMode,
    club_uid: i32,
    request: MatchdayRequest,
    data: MatchdayData,
}

/// Short-lived native-only capability from a complete, reviewed trial.
/// Not deserializable or persistable; the renderer cannot supply an arbitrary XI.
#[derive(Debug)]
pub struct OpponentTrialAdoption {
    id: String,
    club_uid: i32,
    mode: ReadMode,
    active: PlanKey,
    previous: Plan,
    lineup: BTreeMap<String, String>,
}

impl OpponentTrialAdoption {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn plan_index(&self) -> usize {
        match self.active {
            PlanKey::A => 0,
            PlanKey::B => 1,
        }
    }
}

impl SessionMatchday {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn request(&self) -> &MatchdayRequest {
        &self.request
    }
    pub fn data(&self) -> &MatchdayData {
        &self.data
    }

    fn opponent_adoption_parts(&self) -> Option<(&Plan, PlanKey, &Solution)> {
        let MatchdayRequest::OpponentTrial { plan, active, .. } = &self.request else {
            return None;
        };
        let MatchdayData::OpponentTrial(report) = &self.data else {
            return None;
        };
        let solution = &report.trial.as_ref()?.alternative;
        if !solution.complete
            || solution.lineup.len() != 11
            || solution.formation != plan.formation
            || report.baseline.active != *active
            || plan.locked_slots.len() == 11
        {
            return None;
        }
        Some((plan, *active, solution))
    }

    pub fn can_adopt_opponent_trial(&self) -> bool {
        self.opponent_adoption_parts().is_some()
    }

    pub fn opponent_trial_adoption(&self) -> Option<OpponentTrialAdoption> {
        let (plan, active, solution) = self.opponent_adoption_parts()?;
        let lineup = solution
            .lineup
            .iter()
            .map(|row| (row.slot.id.clone(), row.player_id.clone()))
            .collect();
        Some(OpponentTrialAdoption {
            id: self.id.clone(),
            club_uid: self.club_uid,
            mode: self.mode,
            active,
            previous: plan.clone(),
            lineup,
        })
    }
}
impl ActiveSelection {
    fn matchday_baseline(&self, club: i32, plan: &Plan) -> Result<Solution, SessionError> {
        self.validate_club_plan(club, plan)?;
        let (_, _, mut solutions) =
            self.evaluate_plans(Some(club), std::slice::from_ref(plan), &[])?;
        solutions.pop().ok_or(SessionError::InvalidQuery)
    }

    fn matchday_opponent(
        &self,
        club: i32,
        uid: i32,
        formation: Formation,
    ) -> Result<Opposition, SessionError> {
        let opponent = self
            .index
            .opponent_club(uid)
            .filter(|row| row.uid != club)
            .ok_or(SessionError::InvalidQuery)?;
        let plan = Plan {
            formation,
            locked_slots: Default::default(),
            excluded_player_ids: vec![],
        };
        // Preserve the source-only selection even when the user is in Editor mode.
        let (_, _, mut solutions) = self.evaluate_plans_projected(Some(uid), &[plan], &[], true)?;
        Ok(Opposition {
            club: opponent,
            solution: solutions.pop().ok_or(SessionError::InvalidQuery)?,
        })
    }

    fn matchday_opponent_matchups(
        &self,
        club: i32,
        uid: i32,
        formation: Formation,
        plan: &Plan,
        active: PlanKey,
    ) -> Result<OpponentMatchupReport, SessionError> {
        let own = self.matchday_baseline(club, plan)?;
        let opposition = self.matchday_opponent(club, uid, formation)?;
        let lanes = self.matchday_lanes(club, &own, &opposition);
        Ok(OpponentMatchupReport {
            active,
            own,
            opposition,
            lanes,
        })
    }

    fn matchday_lanes(
        &self,
        club: i32,
        own: &Solution,
        opposition: &Opposition,
    ) -> Option<Vec<LaneMatchup>> {
        compare_lineups(
            own,
            &opposition.solution,
            |assignment, key| {
                let uid = self.club_player_uid(club, &assignment.player_id)?;
                self.football(uid)?.attribute(key)
            },
            |assignment, key| {
                let uid = self.club_player_uid(opposition.club.uid, &assignment.player_id)?;
                self.index.public_football(uid)?.attribute(key)
            },
        )
    }

    fn matchday_opponent_trial(
        &self,
        club: i32,
        uid: i32,
        formation: Formation,
        plan: &Plan,
        active: PlanKey,
        priority: &Priority,
    ) -> Result<OpponentTrialReport, SessionError> {
        let (baseline, mut evaluated) = self.evaluate_opponent_trials(
            club,
            uid,
            formation,
            plan,
            active,
            std::slice::from_ref(priority),
        )?;
        let trial = evaluated
            .pop()
            .ok_or(SessionError::InvalidQuery)?
            .map(|result| {
                let lane = result
                    .lanes
                    .into_iter()
                    .find(|row| row.lane == priority.lane)
                    .ok_or(SessionError::InvalidQuery)?;
                Ok::<_, SessionError>(OpponentTrialResult {
                    alternative: result.alternative,
                    comparison: result.comparison,
                    lane,
                })
            })
            .transpose()?;
        Ok(OpponentTrialReport {
            baseline,
            priority: priority.clone(),
            max_bonus: PRIORITY_BONUS_MAX,
            model: PRIORITY_MODEL,
            trial,
        })
    }

    /// One original opponent solve and one shared managed-club scan for
    /// the baseline and all requested priority objectives.
    pub(super) fn evaluate_opponent_trials(
        &self,
        club: i32,
        uid: i32,
        formation: Formation,
        plan: &Plan,
        active: PlanKey,
        priorities: &[Priority],
    ) -> Result<(OpponentMatchupReport, Vec<Option<OpponentTrialEvaluation>>), SessionError> {
        if !(1..=MAX_COMPARED_OPPONENT_TRIALS).contains(&priorities.len()) {
            return Err(SessionError::InvalidQuery);
        }
        self.validate_club_plan(club, plan)?;
        let mut solvers = vec![Optimizer::new(plan)];
        for priority in priorities {
            solvers
                .push(Optimizer::with_priority(plan, priority).ok_or(SessionError::InvalidQuery)?);
        }
        let opposition = self.matchday_opponent(club, uid, formation)?;
        let (_, _, solutions) =
            self.evaluate_optimizers(Some(club), solvers, &[], false, |_, _, _| Ok(()))?;
        let mut solutions = solutions.into_iter();
        let own = solutions.next().ok_or(SessionError::InvalidQuery)?;
        let lanes = self.matchday_lanes(club, &own, &opposition);
        let observed = |lanes: &[LaneMatchup], priority: &Priority| {
            lanes.iter().any(|lane| {
                lane.lane == priority.lane
                    && lane
                        .attributes
                        .iter()
                        .any(|a| a.key == priority.attribute && a.difference.is_some())
            })
        };
        let mut evaluated = Vec::with_capacity(priorities.len());
        for priority in priorities {
            let alternative = solutions.next().ok_or(SessionError::InvalidQuery)?;
            // Missing selected evidence never becomes an optimization result.
            if !lanes
                .as_ref()
                .is_some_and(|lanes| observed(lanes, priority))
            {
                evaluated.push(None);
                continue;
            }
            let alternative_lanes = self
                .matchday_lanes(club, &alternative, &opposition)
                .filter(|lanes| observed(lanes, priority))
                .ok_or(SessionError::InvalidQuery)?;
            evaluated.push(Some(OpponentTrialEvaluation {
                comparison: compare(&own, &alternative),
                alternative,
                lanes: alternative_lanes,
            }));
        }
        Ok((
            OpponentMatchupReport {
                active,
                own,
                opposition,
                lanes,
            },
            evaluated,
        ))
    }

    fn matchday_contingency(
        &self,
        club: i32,
        plan: &Plan,
        absent_ids: &[String],
        strategy: Strategy,
    ) -> Result<Option<Box<Contingency>>, SessionError> {
        if absent_ids.is_empty()
            || absent_ids.len() > MAX_ABSENCES
            || absent_ids
                .iter()
                .any(|id| id.len() > 24 || self.club_player_uid(club, id).is_none())
            || absent_ids.iter().collect::<BTreeSet<_>>().len() != absent_ids.len()
        {
            return Err(SessionError::InvalidQuery);
        }
        let baseline = self.matchday_baseline(club, plan)?;
        if !baseline.complete {
            return Ok(None);
        }
        let alternate = contingency_plan(plan, &baseline, absent_ids, strategy)
            .ok_or(SessionError::InvalidQuery)?;
        let (_, _, mut solutions) = self.evaluate_plans(Some(club), &[alternate], &[])?;
        let solution = solutions.pop().ok_or(SessionError::InvalidQuery)?;
        Ok(Some(Box::new(contingency_report(
            plan, &baseline, absent_ids, solution,
        ))))
    }

    fn matchday_reserves(
        &self,
        club: i32,
        plan: &Plan,
    ) -> Result<Option<ReserveDepth>, SessionError> {
        let baseline = self.matchday_baseline(club, plan)?;
        let Some(mut depth) = ReserveDepthBuilder::new(plan, &baseline) else {
            return Ok(None);
        };
        // Borrow the same mode-scoped index projection, without a second player store.
        self.evaluate_plans_observed(Some(club), &[], &[], false, |uid, football, positions| {
            let id = self.player_id(uid);
            let name = football
                .source
                .identity
                .name
                .as_deref()
                .filter(|n| !n.is_empty())
                .unwrap_or(&id);
            depth.add(&id, name, positions, |key| football.attribute(key));
            Ok(())
        })?;
        Ok(Some(depth.finish()))
    }

    fn matchday_reserve_trial(
        &self,
        club: i32,
        plan: &Plan,
        slot_id: &str,
        reserve_id: &str,
    ) -> Result<Option<Box<Contingency>>, SessionError> {
        let slot = slots(plan.formation)
            .iter()
            .find(|s| s.id == slot_id)
            .ok_or(SessionError::InvalidQuery)?;
        let uid = self
            .club_player_uid(club, reserve_id)
            .ok_or(SessionError::InvalidQuery)?;
        let baseline = self.matchday_baseline(club, plan)?;
        if !baseline.complete {
            return Ok(None);
        }
        let (alternate, starter) = reserve_trial_plan(plan, &baseline, slot_id, reserve_id)
            .ok_or(SessionError::InvalidQuery)?;
        let football = self.football(uid).ok_or(SessionError::InvalidQuery)?;
        if candidate(
            slot,
            reserve_id.to_owned(),
            "",
            &declared_positions(&football.position_summary()),
            |key| football.attribute(key),
        )
        .is_none()
        {
            return Err(SessionError::InvalidQuery);
        }
        let (_, _, mut solutions) = self.evaluate_plans(Some(club), &[alternate], &[])?;
        let solution = solutions.pop().ok_or(SessionError::InvalidQuery)?;
        Ok(Some(Box::new(contingency_report(
            plan,
            &baseline,
            &[starter],
            solution,
        ))))
    }

    fn matchday_leadership(
        &self,
        club: i32,
        plan: &Plan,
    ) -> Result<Option<Leadership>, SessionError> {
        let baseline = self.matchday_baseline(club, plan)?;
        if !baseline.complete {
            return Ok(None);
        }
        let mut rows = Vec::with_capacity(11);
        for assignment in &baseline.lineup {
            let uid = self
                .club_player_uid(club, &assignment.player_id)
                .ok_or(SessionError::InvalidQuery)?;
            let football = self.football(uid).ok_or(SessionError::InvalidQuery)?;
            rows.push(LeadershipRow::new(
                assignment,
                self.index.public_player_age(uid),
                football.attribute("leadership"),
                football.attribute("teamwork"),
            ));
        }
        Ok(Some(leadership_report(rows)))
    }
    fn matchday_training(
        &self,
        club: i32,
        plan: &Plan,
        benchmark: u8,
    ) -> Result<Option<TrainingFocus>, SessionError> {
        if !(1..=20).contains(&benchmark) {
            return Err(SessionError::InvalidQuery);
        }
        let baseline = self.matchday_baseline(club, plan)?;
        if !baseline.complete {
            return Ok(None);
        }
        let players = baseline
            .lineup
            .iter()
            .map(|assignment| {
                let uid = self.club_player_uid(club, &assignment.player_id)?;
                let football = self.football(uid)?;
                Some((assignment, uid, move |key: &str| football.attribute(key)))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or(SessionError::InvalidQuery)?;
        TrainingFocus::build(benchmark, players)
            .map(Some)
            .ok_or(SessionError::InvalidQuery)
    }

    fn matchday_review(
        &self,
        club: i32,
        plan: &Plan,
        active: PlanKey,
    ) -> Result<Option<ReviewContext>, SessionError> {
        let baseline = self.matchday_baseline(club, plan)?;
        if !baseline.complete {
            return Ok(None);
        }
        let source = &self.selection.source;
        let club_name = self
            .selection
            .context
            .managed_club
            .as_ref()
            .ok_or(SessionError::InvalidQuery)?
            .name
            .clone();
        Ok(Some(ReviewContext {
            source: "decoded_save",
            file_name: source.file_name.clone(),
            verification: "provisional",
            edition: "FM2013",
            build: source
                .summary
                .as_ref()
                .map(|summary| summary.game_version.trim())
                .filter(|version| !version.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("game_db-0x{:x}", source.database.game_db_version)),
            save_date: source
                .summary
                .as_ref()
                .and_then(|summary| summary.game_date.clone())
                .or_else(|| source.database.header_game_date.clone()),
            club_name,
            plan: active,
            formation: plan.formation,
            intended_lineup: baseline
                .lineup
                .iter()
                .map(|row| IntendedStarter {
                    slot: row.slot.label().to_owned(),
                    name: row.name.clone(),
                })
                .collect(),
        }))
    }
}

impl SelectionSession {
    /// Adopt the precise reviewed XI as explicit pins, not a new optimizer objective.
    /// Validate on the shared selection and re-solve both plans before returning any changes.
    /// No library, tactical instructions, draft or save file is changed.
    pub fn adopt_opponent_trial(
        &self,
        preview: OpponentTrialAdoption,
        mut plans: [Plan; 2],
    ) -> Result<([Plan; 2], super::SessionSquad), SessionError> {
        let active = self.active(&preview.id)?;
        let target = preview.plan_index();
        if active.selection.context.mode != preview.mode
            || active
                .selection
                .context
                .managed_club
                .as_ref()
                .map(|club| club.uid)
                != Some(preview.club_uid)
            || plans[target] != preview.previous
            || preview.lineup.len() != 11
            || preview
                .previous
                .locked_slots
                .iter()
                .any(|(slot, player)| preview.lineup.get(slot) != Some(player))
        {
            return Err(SessionError::InvalidQuery);
        }
        plans[target].locked_slots = preview.lineup;
        self.validate_squad_plans(&preview.id, plans.clone())?;
        let result = self.squad(&preview.id, plans.clone())?;
        let solution = &result.solutions()[target];
        if !solution.complete
            || solution.lineup.len() != 11
            || solution
                .lineup
                .iter()
                .any(|row| plans[target].locked_slots.get(&row.slot.id) != Some(&row.player_id))
        {
            return Err(SessionError::InvalidQuery);
        }
        Ok((plans, result))
    }

    pub fn matchday(
        &self,
        id: &str,
        request: MatchdayRequest,
    ) -> Result<SessionMatchday, SessionError> {
        let active = self.active(id)?;
        let club = active
            .selection
            .context
            .managed_club
            .as_ref()
            .ok_or(SessionError::InvalidQuery)?
            .uid;
        let data = match &request {
            MatchdayRequest::Contingency {
                plan,
                absent_ids,
                strategy,
            } => MatchdayData::Contingency(
                active.matchday_contingency(club, plan, absent_ids, *strategy)?,
            ),
            MatchdayRequest::Leadership { plan } => {
                MatchdayData::Leadership(active.matchday_leadership(club, plan)?)
            }
            MatchdayRequest::Reserves { plan } => {
                MatchdayData::Reserves(active.matchday_reserves(club, plan)?)
            }
            MatchdayRequest::ReserveTrial {
                plan,
                slot_id,
                reserve_id,
            } => MatchdayData::ReserveTrial(
                active.matchday_reserve_trial(club, plan, slot_id, reserve_id)?,
            ),
            MatchdayRequest::Training { plan, benchmark } => {
                MatchdayData::Training(active.matchday_training(club, plan, *benchmark)?)
            }
            MatchdayRequest::Review { plan, active: key } => {
                MatchdayData::Review(active.matchday_review(club, plan, *key)?)
            }
            MatchdayRequest::Briefing { plan, scenario, .. } => {
                MatchdayData::Briefing(active.staff_briefing(club, plan, scenario)?)
            }
            MatchdayRequest::OpponentSearch { query } => {
                if !(2..=128).contains(&query.trim().chars().count()) || query.chars().count() > 128
                {
                    return Err(SessionError::InvalidQuery);
                }
                MatchdayData::OpponentSearch(active.index.opponent_candidates(
                    club,
                    &query.trim().to_lowercase(),
                    24,
                ))
            }
            MatchdayRequest::Opponent { uid, formation } => {
                MatchdayData::Opponent(Box::new(active.matchday_opponent(club, *uid, *formation)?))
            }
            MatchdayRequest::OpponentMatchups {
                uid,
                formation,
                plan,
                active: key,
            } => MatchdayData::OpponentMatchups(Box::new(
                active.matchday_opponent_matchups(club, *uid, *formation, plan, *key)?,
            )),
            MatchdayRequest::OpponentTrial {
                uid,
                formation,
                plan,
                active: key,
                priority,
            } => MatchdayData::OpponentTrial(Box::new(
                active.matchday_opponent_trial(club, *uid, *formation, plan, *key, priority)?,
            )),
        };
        Ok(SessionMatchday {
            id: id.to_owned(),
            mode: active.selection.context.mode,
            club_uid: club,
            request,
            data,
        })
    }
}
