use super::{ActiveSelection, ReadMode, SelectionSession, SessionError, squad::WorkingFootball};
use managerhub_domain::{
    recruitment::{
        CandidateDepth, ClubScenario, Contribution, SlotDepth, candidate_depth, club_scenario,
        contribution, slot_depth,
    },
    roles::{RoleEvidence, ScoredRole, analyze_roles, score_baseline},
    squad::{Assignment, Formation, Plan, Slot, Solution, declared_positions, slots},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_SHORTLIST: usize = 50;
#[derive(Debug, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ScoutRequest {
    Shortlist {
        ids: Vec<String>,
    },
    Roles {
        ids: Vec<String>,
        role_id: String,
        reference_id: Option<String>,
    },
    Contribution {
        player_id: String,
        club_uid: Option<i32>,
        formation: Formation,
    },
    Club {
        ids: Vec<String>,
        club_uid: i32,
        formation: Formation,
        slot_id: String,
        candidate_id: Option<String>,
    },
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: String,
    pub name: String,
    pub position: String,
    pub club: Option<String>,
    pub club_uid: Option<i32>,
    pub age: Option<u16>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub player: Player,
    pub best_role: Option<BestRole>,
}
#[derive(Debug, Serialize)]
pub struct BestRole {
    pub id: &'static str,
    pub score: u8,
    pub coverage: f64,
}
#[derive(Debug, Serialize)]
pub struct RoleRow {
    pub player: Player,
    pub result: ScoredRole<'static>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotCandidate<P = String> {
    pub candidate_id: String,
    pub name: String,
    pub club: Option<String>,
    pub position: P,
    pub status: &'static str,
    pub role_fit: Option<u8>,
    pub coverage: Option<f64>,
    pub difference_from_incumbent: Option<i16>,
    pub evidence: Vec<RoleEvidence<'static>>,
    pub missing: Vec<&'static str>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotNeed<P = String> {
    pub slot: &'static Slot,
    pub club_player_count: usize,
    pub baseline: Option<Solution>,
    pub incumbent: Option<Assignment>,
    pub internal_depth: Option<SlotDepth>,
    pub candidate_depth_trial: Option<CandidateDepth>,
    pub candidates: Vec<SlotCandidate<P>>,
}
/// A source adapter supplies only identity and its observed membership status.
pub(super) struct SlotIdentity<P> {
    pub id: String,
    pub name: String,
    pub club: Option<String>,
    pub position: P,
}
pub(super) fn evaluate_slot_candidate<P>(
    identity: SlotIdentity<P>,
    membership_status: &'static str,
    position_text: impl Fn(&P) -> &str,
    slot: &Slot,
    incumbent: Option<&Assignment>,
    attribute: impl Fn(&str) -> Option<u8>,
) -> SlotCandidate<P> {
    let mut status = membership_status;
    if status == "eligible"
        && !declared_positions(position_text(&identity.position)).contains(slot.position.as_str())
    {
        status = "position-ineligible";
    }
    let scored = if status == "eligible" {
        score_baseline(&slot.role_id, attribute)
    } else {
        None
    };
    if scored.as_ref().is_some_and(|s| s.score.is_none()) {
        status = "insufficient-attributes";
    }
    let role_fit = scored.as_ref().and_then(|s| s.score);
    let coverage = scored.as_ref().map(|s| s.coverage);
    let difference_from_incumbent = role_fit
        .zip(incumbent)
        .map(|(score, prior)| i16::from(score) - i16::from(prior.role_score));
    let (evidence, missing) = scored.map(|s| s.into_inputs()).unwrap_or_default();
    SlotCandidate {
        candidate_id: identity.id,
        name: identity.name,
        club: identity.club,
        position: identity.position,
        status,
        role_fit,
        coverage,
        difference_from_incumbent,
        evidence,
        missing,
    }
}
pub(super) fn rank_slot_candidates<P>(rows: &mut [SlotCandidate<P>]) {
    // Stable native ordering independent of machine locale.
    rows.sort_by(|a, b| {
        b.role_fit
            .cmp(&a.role_fit)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.candidate_id.cmp(&b.candidate_id))
    });
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum ScoutResult {
    Shortlist {
        rows: Vec<Summary>,
    },
    Roles {
        rows: Vec<RoleRow>,
        reference: Option<RoleRow>,
    },
    Contribution(Contribution),
    Club {
        scenario: Option<ClubScenario>,
        #[serde(rename = "slotNeed")]
        slot_need: Box<SlotNeed>,
    },
}
#[derive(Debug, Serialize)]
pub struct SessionScout {
    id: String,
    mode: ReadMode,
    request: ScoutRequest,
    data: ScoutResult,
}

impl SessionScout {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn request(&self) -> &ScoutRequest {
        &self.request
    }
    pub fn data(&self) -> &ScoutResult {
        &self.data
    }
}

fn plan(formation: Formation, exclude: Option<&str>) -> Plan {
    Plan {
        formation,
        locked_slots: Default::default(),
        excluded_player_ids: exclude.into_iter().map(str::to_owned).collect(),
    }
}
impl ActiveSelection {
    fn scout_uid(&self, id: &str) -> Result<i32, SessionError> {
        if id.len() > 24 {
            return Err(SessionError::InvalidQuery);
        }
        id.split_once(':')
            .and_then(|(_, uid)| uid.parse::<i32>().ok())
            .filter(|uid| self.player_id(*uid) == id && self.football(*uid).is_some())
            .ok_or(SessionError::InvalidQuery)
    }
    pub(super) fn scout_ids(&self, ids: &[String]) -> Result<Vec<i32>, SessionError> {
        if ids.len() > MAX_SHORTLIST || ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
            return Err(SessionError::InvalidQuery);
        }
        ids.iter().map(|id| self.scout_uid(id)).collect()
    }
    fn scout_player(&self, football: &WorkingFootball<'_>) -> Player {
        let uid = football.source.identity.uid;
        let id = self.player_id(uid);
        Player {
            name: football
                .source
                .identity
                .name
                .as_deref()
                .filter(|name| !name.is_empty())
                .unwrap_or(&id)
                .to_owned(),
            position: football.position_summary(),
            club: football.source.club_name.map(str::to_owned),
            club_uid: football.source.identity.club_uid,
            age: self.index.public_player_age(uid),
            id,
        }
    }
    fn scout_role(&self, uid: i32, role: &str) -> Result<RoleRow, SessionError> {
        let football = self.football(uid).ok_or(SessionError::InvalidQuery)?;
        Ok(RoleRow {
            player: self.scout_player(&football),
            result: score_baseline(role, |key| football.attribute(key))
                .ok_or(SessionError::InvalidQuery)?,
        })
    }
    fn require_club(&self, uid: i32) -> Result<(), SessionError> {
        self.index
            .club_detail(uid)
            .map(|_| ())
            .ok_or(SessionError::InvalidQuery)
    }
    fn scout_contribution(
        &self,
        player_id: &str,
        club_uid: Option<i32>,
        formation: Formation,
    ) -> Result<ScoutResult, SessionError> {
        let uid = self.scout_uid(player_id)?;
        if let Some(club) = club_uid {
            self.require_club(club)?;
        }
        let player = self.football(uid).ok_or(SessionError::InvalidQuery)?;
        let solutions = if club_uid.is_none() || player.source.identity.club_uid == club_uid {
            let (_, _, mut results) = self.evaluate_plans(
                club_uid,
                &[plan(formation, None), plan(formation, Some(player_id))],
                &[],
            )?;
            Some((results.remove(0), results.remove(0)))
        } else {
            None
        };
        Ok(ScoutResult::Contribution(contribution(
            formation, player_id, solutions,
        )))
    }
    fn scout_club(
        &self,
        ids: &[String],
        club_uid: i32,
        formation: Formation,
        slot_id: &str,
        candidate_id: Option<&str>,
    ) -> Result<ScoutResult, SessionError> {
        self.require_club(club_uid)?;
        let uids = self.scout_ids(ids)?;
        let slot = slots(formation)
            .iter()
            .find(|s| s.id == slot_id)
            .ok_or(SessionError::InvalidQuery)?;
        let trial_uid = candidate_id
            .map(|id| {
                if !ids.iter().any(|v| v == id) {
                    return Err(SessionError::InvalidQuery);
                }
                self.scout_uid(id)
            })
            .transpose()?;
        let trial_status = trial_uid.map(|uid| {
            let football = self.football(uid).expect("validated player");
            match football.source.identity.club_uid {
                None => "candidate-club-unknown",
                Some(club) if club == club_uid => "already-in-club",
                Some(_) => "trial",
            }
        });
        let outside = trial_uid.filter(|_| trial_status == Some("trial"));
        let baseline_plan = plan(formation, None);
        let (count, _, mut results) = if let Some(uid) = outside {
            self.evaluate_plans(
                Some(club_uid),
                &[baseline_plan.clone(), baseline_plan],
                &[None, Some(uid)],
            )?
        } else {
            self.evaluate_plans(Some(club_uid), &[baseline_plan], &[])?
        };
        let baseline = results.remove(0);
        let scenario = candidate_id.map(|id| {
            let status = if count == 0 {
                "club-not-found"
            } else {
                trial_status.expect("validated trial")
            };
            let trial = if count > 0 && status == "trial" {
                Some((baseline.clone(), results.remove(0)))
            } else {
                None
            };
            club_scenario(count, id, status, trial)
        });
        let incumbent = baseline
            .lineup
            .iter()
            .find(|a| a.slot.id == slot.id)
            .cloned();
        let mut candidates = Vec::with_capacity(uids.len());
        for uid in uids {
            let football = self.football(uid).expect("validated player");
            let player = self.scout_player(&football);
            let membership = if count == 0 {
                "club-not-found"
            } else if player.club_uid.is_none() {
                "candidate-club-unknown"
            } else if player.club_uid == Some(club_uid) {
                "already-in-club"
            } else {
                "eligible"
            };
            candidates.push(evaluate_slot_candidate(
                SlotIdentity {
                    id: player.id,
                    name: player.name,
                    club: player.club,
                    position: player.position,
                },
                membership,
                String::as_str,
                slot,
                incumbent.as_ref(),
                |key| football.attribute(key),
            ));
        }
        rank_slot_candidates(&mut candidates);
        let eligible_trial = outside.filter(|_| {
            candidates.iter().any(|row| {
                Some(row.candidate_id.as_str()) == candidate_id && row.status == "eligible"
            })
        });
        let (internal_depth, candidate_depth_trial) = if let Some(prior) = &incumbent {
            let excluded = plan(formation, Some(&prior.player_id));
            let (_, _, mut depth) = if let Some(uid) = eligible_trial {
                self.evaluate_plans(
                    Some(club_uid),
                    &[excluded.clone(), excluded],
                    &[None, Some(uid)],
                )?
            } else {
                self.evaluate_plans(Some(club_uid), &[excluded], &[])?
            };
            let without = depth.remove(0);
            let with = depth.pop().map(|solution| {
                candidate_depth(
                    &without,
                    solution,
                    candidate_id.expect("validated trial").to_owned(),
                )
            });
            (Some(slot_depth(&baseline, without, slot_id)), with)
        } else {
            (None, None)
        };
        Ok(ScoutResult::Club {
            scenario,
            slot_need: Box::new(SlotNeed {
                slot,
                club_player_count: count,
                baseline: (count > 0).then_some(baseline),
                incumbent,
                internal_depth,
                candidate_depth_trial,
                candidates,
            }),
        })
    }
}
impl SelectionSession {
    pub fn scout_player_id(&self, id: &str, uid: i32) -> Result<String, SessionError> {
        let active = self.active(id)?;
        active.football(uid).ok_or(SessionError::InvalidQuery)?;
        Ok(active.player_id(uid))
    }
    pub fn scout(&self, id: &str, request: ScoutRequest) -> Result<SessionScout, SessionError> {
        let active = self.active(id)?;
        let data = match &request {
            ScoutRequest::Shortlist { ids } => {
                let rows = active
                    .scout_ids(ids)?
                    .into_iter()
                    .map(|uid| {
                        let football = active.football(uid).expect("validated player");
                        let best_role = analyze_roles("FM2013", |key| football.attribute(key))
                            .into_iter()
                            .find_map(|r| {
                                r.score.map(|score| BestRole {
                                    id: r.id,
                                    score,
                                    coverage: r.coverage,
                                })
                            });
                        Summary {
                            player: active.scout_player(&football),
                            best_role,
                        }
                    })
                    .collect();
                ScoutResult::Shortlist { rows }
            }
            ScoutRequest::Roles {
                ids,
                role_id,
                reference_id,
            } => {
                score_baseline(role_id, |_| None).ok_or(SessionError::InvalidQuery)?;
                let mut rows = active
                    .scout_ids(ids)?
                    .into_iter()
                    .map(|uid| active.scout_role(uid, role_id))
                    .collect::<Result<Vec<_>, _>>()?;
                rows.sort_by(|a, b| {
                    b.result
                        .score
                        .cmp(&a.result.score)
                        .then_with(|| b.result.coverage.total_cmp(&a.result.coverage))
                });
                let reference = reference_id
                    .as_ref()
                    .map(|id| active.scout_role(active.scout_uid(id)?, role_id))
                    .transpose()?;
                ScoutResult::Roles { rows, reference }
            }
            ScoutRequest::Contribution {
                player_id,
                club_uid,
                formation,
            } => active.scout_contribution(player_id, *club_uid, *formation)?,
            ScoutRequest::Club {
                ids,
                club_uid,
                formation,
                slot_id,
                candidate_id,
            } => active.scout_club(ids, *club_uid, *formation, slot_id, candidate_id.as_deref())?,
        };
        Ok(SessionScout {
            id: id.to_owned(),
            mode: active.selection.context.mode,
            request,
            data,
        })
    }
}
