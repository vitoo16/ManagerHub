//! Read-only planning models. Inputs are observed finance and explicit assumptions,
//! not a prediction of the game engine, board decisions or negotiated contracts.
use serde::{Deserialize, Serialize};

pub const HORIZONS: [u16; 5] = [13, 26, 52, 104, 156];

/// Strict Gregorian calendar day, using the same accepted years as the browser model.
pub fn calendar_day(iso: &str) -> Option<i32> {
    if iso.len() != 10
        || !iso.is_ascii()
        || &iso[4..5] != "-"
        || &iso[7..8] != "-"
        || !iso
            .bytes()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return None;
    }
    let year: i32 = iso[..4].parse().ok()?;
    let month: usize = iso[5..7].parse().ok()?;
    let day: i32 = iso[8..].parse().ok()?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let months = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1001..=2999).contains(&year)
        || !(1..=12).contains(&month)
        || !(1..=months[month - 1]).contains(&day)
    {
        return None;
    }
    let prior = year - 1;
    Some(
        prior * 365 + prior / 4 - prior / 100
            + prior / 400
            + months[..month - 1].iter().sum::<i32>()
            + day,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Buy,
    Sell,
    Renew,
    Loan,
    Keep,
}

impl Decision {
    pub fn eligible(self, belongs: bool, loaned: bool) -> bool {
        match self {
            Self::Buy => !belongs && !loaned,
            Self::Keep => belongs,
            _ => belongs && !loaned,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Assumptions {
    pub decision: Decision,
    pub fee_gbp: Option<i32>,
    pub weekly_club_wage_gbp: Option<i32>,
    pub weeks: u16,
}

impl Assumptions {
    pub fn valid(self) -> bool {
        HORIZONS.contains(&self.weeks)
            && (self.decision == Decision::Keep
                || self
                    .fee_gbp
                    .is_none_or(|n| (0..=1_500_000_000).contains(&n)))
            && (matches!(self.decision, Decision::Keep | Decision::Sell)
                || self
                    .weekly_club_wage_gbp
                    .is_none_or(|n| (0..=10_000_000).contains(&n)))
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct FinanceInputs {
    pub balance: Option<i32>,
    pub transfer_budget: Option<i32>,
    pub wage_bill: Option<i32>,
    pub wage_budget: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Within,
    Exceeds,
    Insufficient,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinancialResult {
    pub decision: Decision,
    pub weeks: u16,
    pub fee: Option<i64>,
    pub cash_movement: Option<i64>,
    pub wage_before: Option<i64>,
    pub wage_after: Option<i64>,
    pub wage_delta: Option<i64>,
    pub projected_wage_bill: Option<i64>,
    pub remaining_wage_budget: Option<i64>,
    pub remaining_transfer_budget: Option<i64>,
    pub immediate_cash: Option<i64>,
    pub incremental_cash: Option<i64>,
    pub status: Status,
}

pub fn nonnegative(value: Option<i32>) -> Option<i64> {
    value.filter(|&n| n >= 0).map(i64::from)
}

/// Evaluate one transaction relative to keeping the roster; all amounts are GBP.
pub fn evaluate_transfer(
    finance: FinanceInputs,
    wage: Option<i32>,
    belongs: bool,
    loaned: bool,
    a: Assumptions,
) -> Option<FinancialResult> {
    if !a.valid() || !a.decision.eligible(belongs, loaned) {
        return None;
    }
    let decision = a.decision;
    let fee = if decision == Decision::Keep {
        Some(0)
    } else {
        nonnegative(a.fee_gbp)
    };
    let wage_before = if decision == Decision::Buy {
        Some(0)
    } else {
        nonnegative(wage)
    };
    let wage_after = match decision {
        Decision::Keep => wage_before,
        Decision::Sell => Some(0),
        _ => nonnegative(a.weekly_club_wage_gbp),
    };
    if wage_after.is_some_and(|n| n > 10_000_000) {
        return None;
    }
    let cash_movement = fee.map(|n| {
        if matches!(decision, Decision::Buy | Decision::Renew) {
            -n
        } else {
            n
        }
    });
    let wage_delta = if decision == Decision::Keep {
        Some(0)
    } else {
        wage_after
            .zip(wage_before)
            .map(|(after, before)| after - before)
    };
    let projected_wage_bill = nonnegative(finance.wage_bill)
        .zip(wage_delta)
        .map(|(bill, delta)| bill + delta)
        .filter(|&n| n >= 0);
    let remaining_wage_budget = nonnegative(finance.wage_budget)
        .zip(projected_wage_bill)
        .map(|(budget, bill)| budget - bill);
    let remaining_transfer_budget = match decision {
        Decision::Buy => nonnegative(finance.transfer_budget)
            .zip(fee)
            .map(|(budget, fee)| budget - fee),
        Decision::Keep => nonnegative(finance.transfer_budget),
        _ => None,
    };
    let immediate_cash = finance
        .balance
        .map(i64::from)
        .zip(cash_movement)
        .map(|(balance, cash)| balance + cash);
    let incremental_cash = cash_movement
        .zip(wage_delta)
        .map(|(cash, delta)| cash - delta * i64::from(a.weeks));
    let margins = [
        immediate_cash,
        remaining_wage_budget,
        if decision == Decision::Buy {
            remaining_transfer_budget
        } else {
            Some(0)
        },
    ];
    let status = if margins.iter().flatten().any(|&n| n < 0) {
        Status::Exceeds
    } else if margins.iter().any(Option::is_none) {
        Status::Insufficient
    } else {
        Status::Within
    };
    Some(FinancialResult {
        decision,
        weeks: a.weeks,
        fee,
        cash_movement,
        wage_before,
        wage_after,
        wage_delta,
        projected_wage_bill,
        remaining_wage_budget,
        remaining_transfer_budget,
        immediate_cash,
        incremental_cash,
        status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_calendar_and_leap_days() {
        assert_eq!(
            calendar_day("2012-03-01").unwrap() - calendar_day("2012-02-28").unwrap(),
            2
        );
        assert_eq!(
            calendar_day("2013-03-01").unwrap() - calendar_day("2013-02-28").unwrap(),
            1
        );
        assert!(calendar_day("2000-02-29").is_some());
        for invalid in [
            "1900-02-29",
            "2013-02-29",
            "2013-13-01",
            "2013-00-01",
            "2013-01-00",
            "2013-01-+1",
            "1000-01-01",
            "3000-01-01",
            "2013-1-01",
            "",
        ] {
            assert_eq!(calendar_day(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn transfer_unknowns_and_loan_eligibility() {
        let inputs = FinanceInputs {
            balance: Some(10_000),
            transfer_budget: Some(5_000),
            wage_bill: Some(2_000),
            wage_budget: Some(2_500),
        };
        let buy = Assumptions {
            decision: Decision::Buy,
            fee_gbp: Some(6_000),
            weekly_club_wage_gbp: Some(100),
            weeks: 13,
        };
        let r = evaluate_transfer(inputs, None, false, false, buy).unwrap();
        assert_eq!(r.status, Status::Exceeds);
        assert_eq!(r.incremental_cash, Some(-7_300));
        assert_eq!(r.remaining_transfer_budget, Some(-1000));
        assert!(evaluate_transfer(inputs, None, false, true, buy).is_none());
        let keep = Assumptions {
            decision: Decision::Keep,
            ..buy
        };
        let r = evaluate_transfer(FinanceInputs::default(), None, true, true, keep).unwrap();
        assert_eq!(r.status, Status::Insufficient);
        assert_eq!(r.incremental_cash, Some(0));
        let sell = Assumptions {
            decision: Decision::Sell,
            ..buy
        };
        assert!(evaluate_transfer(inputs, Some(50), true, true, sell).is_none());
        assert_eq!(
            evaluate_transfer(inputs, Some(3_000), true, false, sell)
                .unwrap()
                .projected_wage_bill,
            None
        );
    }
}
