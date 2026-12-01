use super::club_strategy::{ContinuityReport, YouthReport};
use super::{ActiveSelection, DraftEntity, EntityKind, ReadMode, SelectionSession, SessionError};
use managerhub_domain::{
    calendar::calendar_day,
    club_planning::{
        Assumptions, Decision, FinanceInputs, FinancialResult, HORIZONS, evaluate_transfer,
        nonnegative,
    },
    club_strategy::ContinuityCriteria,
    drafts::{DraftKey, DraftValue},
    squad::{Formation, Plan, Solution, compare},
};
use managerhub_fm_save::{Finance, FinanceType, PublicContract};
use serde::{Deserialize, Serialize};

const PAGE_SIZE: usize = 15;
const SEARCH_LIMIT: usize = 24;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ClubPlanningRequest {
    Runway {
        offset: usize,
        weeks: u16,
    },
    Search {
        decision: Decision,
        query: String,
    },
    Youth {
        formation: Formation,
        max_age: u16,
        offset: usize,
    },
    Continuity {
        plan: Plan,
        criteria: ContinuityCriteria,
    },
    Transfer {
        uid: i32,
        formation: Formation,
        assumptions: Assumptions,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContractRow {
    uid: i32,
    name: String,
    age: Option<u16>,
    position: String,
    wage: Option<i64>,
    expiry: Option<String>,
    days_remaining: Option<i32>,
    loaned_in: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Runway {
    finance: Finance,
    total: usize,
    rows: Vec<ContractRow>,
    known_wage: i64,
    missing_wage: usize,
    missing_expiry: usize,
    total_player_wage: Option<i64>,
    expiring_within_year: usize,
    expired: usize,
    flat_wage_cost: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferCandidate {
    uid: i32,
    display_name: String,
    club_uid: Option<i32>,
    club_name: Option<String>,
    wage: Option<i64>,
    is_loaned_in: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferLineup {
    before: Solution,
    after: Solution,
    roster_before: usize,
    roster_after: usize,
    fit_delta: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct TransferResult {
    financial: FinancialResult,
    lineup: TransferLineup,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum PlanningData {
    Runway(Runway),
    Search(Vec<TransferCandidate>),
    Transfer(Box<TransferResult>),
    Youth(YouthReport),
    Continuity(Option<Box<ContinuityReport>>),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionClubPlanning {
    id: String,
    mode: ReadMode,
    club_uid: i32,
    request: ClubPlanningRequest,
    data: PlanningData,
}

impl ActiveSelection {
    fn planning_draft(&self, kind: DraftEntity, uid: i32, field: &str) -> Option<&DraftValue> {
        if self.selection.context.mode != ReadMode::Editor || !self.selection.draft_pending {
            return None;
        }
        self.drafts.get(DraftKey::resolve(kind, uid, field)?)
    }

    fn planning_number(
        &self,
        kind: DraftEntity,
        uid: i32,
        field: &str,
        original: Option<i32>,
    ) -> Option<i32> {
        match self.planning_draft(kind, uid, field) {
            Some(DraftValue::Number(value)) => Some(*value),
            _ => original,
        }
    }

    pub(super) fn planning_contract(&self, uid: i32) -> Option<PublicContract> {
        let mut contract = self.index.public_player_contract(uid)?;
        contract.wage =
            self.planning_number(DraftEntity::Player, uid, "weeklyWageGbp", contract.wage);
        if let Some(DraftValue::Date(value)) =
            self.planning_draft(DraftEntity::Player, uid, "contractExpiresAt")
        {
            contract.expiry = Some(value.clone());
        }
        Some(contract)
    }

    fn planning_finance(&self, uid: i32) -> Option<Finance> {
        let mut finance = self.index.club_finance(uid)?;
        let value = |field, original| self.planning_number(DraftEntity::Club, uid, field, original);
        finance.balance_gbp = value("balanceGbp", finance.balance_gbp);
        finance.transfer_budget_gbp = value("transferBudgetGbp", finance.transfer_budget_gbp);
        finance.transfer_budget_season_gbp = value(
            "transferBudgetSeasonGbp",
            finance.transfer_budget_season_gbp,
        );
        finance.weekly_wage_budget_gbp =
            value("weeklyWageBudgetGbp", finance.weekly_wage_budget_gbp);
        Some(finance)
    }

    fn contract_runway(
        &self,
        club: i32,
        offset: usize,
        weeks: u16,
    ) -> Result<Runway, SessionError> {
        if !HORIZONS.contains(&weeks) || !offset.is_multiple_of(PAGE_SIZE) {
            return Err(SessionError::InvalidQuery);
        }
        let finance = self
            .planning_finance(club)
            .ok_or(SessionError::InvalidQuery)?;
        let today = self.index.game_date().and_then(calendar_day);
        let remaining = |contract: &PublicContract| {
            contract
                .expiry
                .as_deref()
                .and_then(calendar_day)
                .zip(today)
                .map(|(end, start)| end - start)
        };
        // Scan this club only. Retain compact sort keys, never full player/profile DTOs.
        let mut order = Vec::new();
        let (
            mut known_wage,
            mut missing_wage,
            mut missing_expiry,
            mut expiring_within_year,
            mut expired,
        ) = (0, 0, 0, 0, 0);
        for uid in self
            .index
            .edit_candidates(EntityKind::Player, String::new(), Some(club), None)
        {
            let contract = self
                .planning_contract(uid)
                .ok_or(SessionError::InvalidQuery)?;
            match nonnegative(contract.wage) {
                Some(wage) => known_wage += wage,
                None => missing_wage += 1,
            }
            let days = remaining(&contract);
            match days {
                None => missing_expiry += 1,
                Some(n) if n < 0 => expired += 1,
                Some(0..=365) => expiring_within_year += 1,
                _ => {}
            }
            order.push((days.unwrap_or(i32::MAX), uid));
        }
        let total = order.len();
        if offset >= total && (offset != 0 || total != 0) {
            return Err(SessionError::InvalidQuery);
        }
        order.sort_unstable();
        let rows = order
            .into_iter()
            .skip(offset)
            .take(PAGE_SIZE)
            .map(|(_, uid)| {
                let contract = self
                    .planning_contract(uid)
                    .ok_or(SessionError::InvalidQuery)?;
                let football = self.football(uid).ok_or(SessionError::InvalidQuery)?;
                Ok(ContractRow {
                    uid,
                    name: football.source.identity.name.clone().unwrap_or_default(),
                    age: self.index.public_player_age(uid),
                    position: football.position_summary(),
                    wage: nonnegative(contract.wage),
                    days_remaining: remaining(&contract),
                    expiry: contract.expiry,
                    loaned_in: contract.loaned,
                })
            })
            .collect::<Result<Vec<_>, SessionError>>()?;
        Ok(Runway {
            finance,
            total,
            rows,
            known_wage,
            missing_wage,
            missing_expiry,
            total_player_wage: (missing_wage == 0 && total > 0).then_some(known_wage),
            expiring_within_year,
            expired,
            flat_wage_cost: finance
                .weekly_wage_bill_gbp
                .map(|bill| i64::from(bill) * i64::from(weeks)),
        })
    }

    fn transfer_candidates(
        &self,
        club: i32,
        decision: Decision,
        query: &str,
    ) -> Result<Vec<TransferCandidate>, SessionError> {
        if query.chars().count() > 128 || query.len() > 512 {
            return Err(SessionError::InvalidQuery);
        }
        let needle = query.trim().to_lowercase();
        if needle.chars().count() < 2 {
            return Err(SessionError::InvalidQuery);
        }
        let scope = (decision != Decision::Buy).then_some(club);
        let mut records = Vec::new();
        for uid in self
            .index
            .edit_candidates(EntityKind::Player, String::new(), scope, None)
        {
            let football = self
                .index
                .public_football(uid)
                .ok_or(SessionError::InvalidQuery)?;
            let identity = football.identity;
            let loaned = self
                .index
                .public_player_loaned(uid)
                .ok_or(SessionError::InvalidQuery)?;
            let name = identity.name.as_deref().unwrap_or("");
            if !decision.eligible(identity.club_uid == Some(club), loaned)
                || (!name.to_lowercase().contains(&needle) && uid.to_string() != needle)
            {
                continue;
            }
            let contract = self
                .planning_contract(uid)
                .ok_or(SessionError::InvalidQuery)?;
            records.push(TransferCandidate {
                uid,
                display_name: name.to_owned(),
                club_uid: identity.club_uid,
                club_name: identity
                    .club_uid
                    .and_then(|uid| self.index.club_full_name(uid))
                    .map(str::to_owned),
                wage: nonnegative(contract.wage),
                is_loaned_in: loaned,
            });
            if records.len() == SEARCH_LIMIT {
                break;
            }
        }
        Ok(records)
    }

    fn transfer_result(
        &self,
        club: i32,
        uid: i32,
        formation: Formation,
        assumptions: Assumptions,
    ) -> Result<TransferResult, SessionError> {
        let player = self
            .index
            .public_football(uid)
            .ok_or(SessionError::InvalidQuery)?;
        let contract = self
            .planning_contract(uid)
            .ok_or(SessionError::InvalidQuery)?;
        let finance = self
            .planning_finance(club)
            .ok_or(SessionError::InvalidQuery)?;
        let full = matches!(finance.finance_type, FinanceType::Full);
        let inputs = FinanceInputs {
            balance: (!matches!(finance.finance_type, FinanceType::None))
                .then_some(finance.balance_gbp)
                .flatten(),
            transfer_budget: full.then_some(finance.transfer_budget_gbp).flatten(),
            wage_bill: full.then_some(finance.weekly_wage_bill_gbp).flatten(),
            wage_budget: full.then_some(finance.weekly_wage_budget_gbp).flatten(),
        };
        let financial = evaluate_transfer(
            inputs,
            contract.wage,
            player.identity.club_uid == Some(club),
            contract.loaned,
            assumptions,
        )
        .ok_or(SessionError::InvalidQuery)?;
        let base = Plan {
            formation,
            locked_slots: Default::default(),
            excluded_player_ids: Vec::new(),
        };
        let decision = assumptions.decision;
        let unchanged = matches!(decision, Decision::Keep | Decision::Renew);
        let (total, _, mut solutions) = if unchanged {
            self.evaluate_plans(Some(club), &[base], &[None])?
        } else {
            let mut next = base.clone();
            if matches!(decision, Decision::Sell | Decision::Loan) {
                next.excluded_player_ids.push(self.player_id(uid));
            }
            self.evaluate_plans(
                Some(club),
                &[base, next],
                &[None, (decision == Decision::Buy).then_some(uid)],
            )?
        };
        let before = solutions.remove(0);
        let after = if unchanged {
            before.clone()
        } else {
            solutions.remove(0)
        };
        let roster_after = match decision {
            Decision::Buy => total + 1,
            Decision::Sell | Decision::Loan => total - 1,
            _ => total,
        };
        let fit_delta = compare(&before, &after).role_fit_delta;
        Ok(TransferResult {
            financial,
            lineup: TransferLineup {
                before,
                after,
                roster_before: total,
                roster_after,
                fit_delta,
            },
        })
    }
}

impl SelectionSession {
    pub fn club_planning(
        &self,
        id: &str,
        request: ClubPlanningRequest,
    ) -> Result<SessionClubPlanning, SessionError> {
        let active = self.active(id)?;
        let club = active
            .selection
            .context
            .managed_club
            .as_ref()
            .ok_or(SessionError::InvalidQuery)?
            .uid;
        let data = match &request {
            ClubPlanningRequest::Runway { offset, weeks } => {
                PlanningData::Runway(active.contract_runway(club, *offset, *weeks)?)
            }
            ClubPlanningRequest::Search { decision, query } => {
                PlanningData::Search(active.transfer_candidates(club, *decision, query)?)
            }
            ClubPlanningRequest::Youth {
                formation,
                max_age,
                offset,
            } => PlanningData::Youth(active.youth_pipeline(club, *formation, *max_age, *offset)?),
            ClubPlanningRequest::Continuity { plan, criteria } => {
                PlanningData::Continuity(active.continuity(club, plan, *criteria)?.map(Box::new))
            }
            ClubPlanningRequest::Transfer {
                uid,
                formation,
                assumptions,
            } => PlanningData::Transfer(Box::new(active.transfer_result(
                club,
                *uid,
                *formation,
                *assumptions,
            )?)),
        };
        Ok(SessionClubPlanning {
            id: id.to_owned(),
            mode: active.selection.context.mode,
            club_uid: club,
            request,
            data,
        })
    }
}
