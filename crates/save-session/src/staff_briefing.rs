//! Aggregate existing tactical, youth, coverage and contract rules in one managed-club scan.
use super::{ActiveSelection, SessionError};
use managerhub_domain::{
    calendar::calendar_day,
    club_planning::{ContractTotals, days_remaining},
    club_strategy::best_youth_role,
    squad::Plan,
    tactical::{Scenario, caution_count},
};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffBriefing {
    pub club_name: String,
    pub cautions: Option<usize>,
    pub no_scored_candidate: usize,
    pub one_scored_candidate: usize,
    pub prospects: usize,
    pub prospects_with_fit: usize,
    pub unknown_age: usize,
    pub contracts: ContractTotals,
}

impl ActiveSelection {
    pub(super) fn staff_briefing(
        &self,
        club: i32,
        plan: &Plan,
        scenario: &Scenario,
    ) -> Result<StaffBriefing, SessionError> {
        if scenario.formation != plan.formation || !scenario.valid() {
            return Err(SessionError::InvalidQuery);
        }
        self.validate_club_plan(club, plan)?;
        let mut report = StaffBriefing {
            club_name: self.index.club_full_name(club).unwrap_or_default().into(),
            cautions: None,
            no_scored_candidate: 0,
            one_scored_candidate: 0,
            prospects: 0,
            prospects_with_fit: 0,
            unknown_age: 0,
            contracts: ContractTotals::default(),
        };
        let today = self.index.game_date().and_then(calendar_day);
        let (_, _, mut solutions) = self.evaluate_plans_observed(
            Some(club),
            std::slice::from_ref(plan),
            &[],
            false,
            |uid, football, positions| {
                match self.index.public_player_age(uid) {
                    None => report.unknown_age += 1,
                    Some(age) if age <= 21 => {
                        report.prospects += 1;
                        if best_youth_role(plan.formation, positions, |key| football.attribute(key))
                            .is_some()
                        {
                            report.prospects_with_fit += 1;
                        }
                    }
                    _ => {}
                }
                let contract = self
                    .planning_contract(uid)
                    .ok_or(SessionError::InvalidQuery)?;
                report.contracts.observe(
                    contract.wage,
                    days_remaining(contract.expiry.as_deref(), today),
                );
                Ok(())
            },
        )?;
        let solution = solutions.pop().ok_or(SessionError::InvalidQuery)?;
        report.cautions = caution_count(scenario, solution.complete);
        for coverage in &solution.diagnostics {
            match coverage.scored_candidates() {
                0 => report.no_scored_candidate += 1,
                1 => report.one_scored_candidate += 1,
                _ => {}
            }
        }
        Ok(report)
    }
}
