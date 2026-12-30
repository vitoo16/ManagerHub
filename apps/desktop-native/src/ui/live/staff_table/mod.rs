//! Instant in-memory Staff Search & Dynamic Filter Table (with CA/PA, 26 live attributes,
//! Contract/Wage filtering, and Bulk Live Staff Ops).

pub(in crate::ui::live) mod filters;
mod render;
mod render_filters;

use super::*;
use crate::ui::live::browse::staff_best_specialty;
use crate::ui::live::scout_table::filters::ContractHorizon;
use crate::ui::live::staff::{staff_role_rank, staff_role_short};
use chrono::Datelike;
use filters::{STAFF_ATTR_CATALOG, StaffSort};
use managerhub_domain::search_text::fold_search_text;
use managerhub_fm_live::{CandidateKind, StaffBoardRole, StaffJobCategory, StaffKind};
use std::collections::BTreeSet;

pub(in crate::ui::live) use filters::{StaffTableState, StaffViewMode};

pub(super) struct StaffRow {
    pub uid: u32,
    pub name: String,
    pub role_label: String,
    pub role_cat: StaffJobCategory,
    pub role_rank: u8,
    pub club_name: Option<String>,
    pub club_uid: Option<u32>,
    pub is_human: bool,
    pub is_dual: bool,
    pub board_role: StaffBoardRole,
    pub age: Option<u32>,
    pub ca: Option<i16>,
    pub pa: Option<i16>,
    pub spec_en: &'static str,
    pub spec_vi: &'static str,
    pub spec_score: u8,
    pub weekly_wage: Option<i32>,
    pub expiry: Option<NaiveDate>,
}

/// Evaluates all observed FM2013 Staff (Human Managers + Standalone Staff + Dual PlayerStaff)
/// directly from `RosterObservation` against the active Dynamic Staff Filters.
pub(super) fn collect_filtered_staff(
    observation: &Observation,
    state: &StaffTableState,
    app: &AppView,
    cx: &gpui_kit::gpui::App,
) -> (Vec<StaffRow>, usize) {
    let roster = observation.roster();
    let active_world = roster.active_world();
    let game_date = observation.candidate_game_date();
    let vi = app.language == Language::Vietnamese;
    let raw_query = state.inputs.query.read(cx).value().trim().to_owned();
    let smart_staff =
        crate::ui::live::scout_table::smart_query::parse_staff_smart_query(&raw_query);
    let text_query = &smart_staff.text_raw;
    let query_uid = text_query
        .strip_prefix("uid:")
        .or_else(|| text_query.strip_prefix("UID:"))
        .unwrap_or(text_query)
        .trim()
        .parse::<u32>()
        .ok();
    let folded_query = fold_search_text(text_query);

    let min_age = state.parsed_min_age(app, cx);
    let max_age = state.parsed_max_age(cx);
    let min_ca = state.parsed_min_ca(cx);
    let max_ca = state.parsed_max_ca(cx);
    let min_pa = state.parsed_min_pa(cx);
    let max_pa = state.parsed_max_pa(cx);
    let max_wage = state.parsed_max_wage(cx);

    let mut seen = BTreeSet::new();
    let mut total_observed = 0usize;
    let mut matched = Vec::new();

    let mut consider = |uid: u32, is_human: bool| {
        if !seen.insert(uid) {
            return;
        }
        let Some(facet) = roster.staff(uid) else {
            return;
        };
        total_observed += 1;

        if !is_human && !state.world_filter.matches(facet.world(), active_world) {
            return;
        }
        if !state.include_board && facet.is_board_executive() {
            return;
        }
        if state.dual_only && facet.kind() != StaffKind::PlayerStaff {
            return;
        }
        let (mut role_label, role_cat) = staff_role_short(facet, vi);
        match facet.board_role() {
            StaffBoardRole::Chairman => {
                role_label = if vi { "Chủ tịch" } else { "Chairman" }.to_owned();
            }
            StaffBoardRole::Director => {
                role_label = if vi { "HĐQT" } else { "Director" }.to_owned();
            }
            StaffBoardRole::FootballStaff => {}
        }
        let role_rank = staff_role_rank(facet);
        if !state.job_category.matches(role_cat) {
            return;
        }
        let club_name = facet.club().map(|c| c.club().name().to_owned());
        let club_uid = facet.club().map(|c| c.club().uid());
        if !folded_query.is_empty() {
            let name_hit = fold_search_text(facet.name()).contains(&folded_query);
            let club_hit = club_name
                .as_deref()
                .is_some_and(|c| fold_search_text(c).contains(&folded_query));
            let role_hit = fold_search_text(&role_label).contains(&folded_query);
            let uid_hit = query_uid == Some(uid);
            if !name_hit && !club_hit && !role_hit && !uid_hit {
                return;
            }
        }

        let sa = facet.ability_and_ratings();
        let pers = facet.personality();
        let age = facet
            .birth_date()
            .filter(|d| !contract_date_is_unset(*d))
            .and_then(|_| facet.calendar_age(game_date));

        if let Some(lo) = min_age
            && age.is_none_or(|a| a < u32::from(lo))
        {
            return;
        }
        if let Some(hi) = max_age
            && age.is_none_or(|a| a > u32::from(hi))
        {
            return;
        }
        let ca = sa.map(|a| a.current_ability);
        let pa = sa.map(|a| a.potential_ability);
        if let Some(lo) = min_ca
            && ca.is_none_or(|v| v < lo)
        {
            return;
        }
        if let Some(hi) = max_ca
            && ca.is_none_or(|v| v > hi)
        {
            return;
        }
        if let Some(lo) = min_pa
            && pa.is_none_or(|v| v < lo)
        {
            return;
        }
        if let Some(hi) = max_pa
            && pa.is_none_or(|v| v > hi)
        {
            return;
        }

        let (spec_en, spec_vi, spec_score) =
            sa.as_ref()
                .map(staff_best_specialty)
                .unwrap_or(("Staff", "Nhân sự", 0));
        if !state.specialty.matches_best(spec_en) {
            return;
        }
        if let Some(min_s) = state.min_spec_score
            && spec_score < min_s
        {
            return;
        }

        let first_contract = facet.contracts().and_then(|c| {
            let ContractObservation::Observed(rows) = c else {
                return None;
            };
            rows.first()
        });
        let weekly_wage = first_contract.and_then(|c| c.weekly_wage_gbp());
        let expiry = first_contract
            .and_then(|c| c.expiry_date())
            .filter(|d| !contract_date_is_unset(*d));
        let is_free_agent = club_uid.is_none();

        if let Some(hi_w) = max_wage
            && weekly_wage.is_some_and(|w| w > hi_w)
        {
            return;
        }
        let horizon_months = match state.contract_horizon {
            ContractHorizon::Any => None,
            ContractHorizon::FreeAgent => {
                if !is_free_agent {
                    return;
                }
                None
            }
            ContractHorizon::Expiring6m => Some(6),
            ContractHorizon::Expiring12m => Some(12),
            ContractHorizon::Expiring24m => Some(24),
        };
        if let Some(m) = horizon_months {
            let months_left = expiry.map(|d| {
                (d.year() - game_date.year()) * 12 + (d.month() as i32 - game_date.month() as i32)
            });
            if !is_free_agent && !months_left.is_some_and(|ml| ml <= m) {
                return;
            }
        }

        // Custom Attribute Rules across 26 Staff attributes
        for rule in &state.attr_rules {
            let Some(def) = STAFF_ATTR_CATALOG.get(rule.attr_idx) else {
                continue;
            };
            let Some(actual) = (def.extract)(sa.as_ref(), pers.as_ref()) else {
                return;
            };
            if rule.at_least {
                if actual < rule.value {
                    return;
                }
            } else if actual > rule.value {
                return;
            }
        }

        // Smart Query shorthand clauses (`ca>=150 att>=16 jpa>=16 free exp<=12m`)
        use crate::ui::live::scout_table::smart_query::StaffQueryClause;
        for cl in &smart_staff.clauses {
            match *cl {
                StaffQueryClause::Ca(op, v) => {
                    if ca.is_none_or(|a| !op.matches_i32(i32::from(a), i32::from(v))) {
                        return;
                    }
                }
                StaffQueryClause::Pa(op, v) => {
                    if pa.is_none_or(|a| !op.matches_i32(i32::from(a), i32::from(v))) {
                        return;
                    }
                }
                StaffQueryClause::Age(op, v) => {
                    if age.is_none_or(|a| !op.matches_i32(a as i32, v as i32)) {
                        return;
                    }
                }
                StaffQueryClause::WageGbp(op, v) => {
                    if weekly_wage.is_none_or(|a| !op.matches_i32(a, v)) {
                        return;
                    }
                }
                StaffQueryClause::ContractMonths(op, m) => {
                    let actual = if is_free_agent {
                        Some(0)
                    } else {
                        expiry.map(|d| {
                            (d.year() - game_date.year()) * 12
                                + (d.month() as i32 - game_date.month() as i32)
                        })
                    };
                    if actual.is_none_or(|a| !op.matches_i32(a, m)) {
                        return;
                    }
                }
                StaffQueryClause::FreeAgent => {
                    if !is_free_agent {
                        return;
                    }
                }
                StaffQueryClause::Attr(idx, op, v) => {
                    let Some(def) = STAFF_ATTR_CATALOG.get(idx) else {
                        continue;
                    };
                    let Some(actual) = (def.extract)(sa.as_ref(), pers.as_ref()) else {
                        return;
                    };
                    if !op.matches_i32(i32::from(actual), i32::from(v)) {
                        return;
                    }
                }
            }
        }

        matched.push(StaffRow {
            uid,
            name: facet.name().to_owned(),
            role_label,
            role_cat,
            role_rank,
            club_name,
            club_uid,
            is_human,
            is_dual: facet.kind() == StaffKind::PlayerStaff,
            board_role: facet.board_role(),
            age,
            ca,
            pa,
            spec_en,
            spec_vi,
            spec_score,
            weekly_wage,
            expiry,
        });
    };

    for h in roster.human_managers() {
        consider(h.uid(), true);
    }
    for s in roster.standalone_staff() {
        consider(s.uid(), false);
    }
    for p in roster.players() {
        if p.kind() == CandidateKind::PlayerStaff {
            consider(p.uid(), false);
        }
    }

    match state.sort {
        StaffSort::CaDesc => matched.sort_by(|a, b| {
            b.ca.unwrap_or(-1)
                .cmp(&a.ca.unwrap_or(-1))
                .then_with(|| b.pa.unwrap_or(-1).cmp(&a.pa.unwrap_or(-1)))
                .then_with(|| a.name.cmp(&b.name))
        }),
        StaffSort::PaDesc => matched.sort_by(|a, b| {
            b.pa.unwrap_or(-1)
                .cmp(&a.pa.unwrap_or(-1))
                .then_with(|| b.ca.unwrap_or(-1).cmp(&a.ca.unwrap_or(-1)))
                .then_with(|| a.name.cmp(&b.name))
        }),
        StaffSort::RoleAsc => matched.sort_by(|a, b| {
            a.role_rank
                .cmp(&b.role_rank)
                .then_with(|| b.ca.unwrap_or(-1).cmp(&a.ca.unwrap_or(-1)))
                .then_with(|| a.name.cmp(&b.name))
        }),
        StaffSort::SpecDesc => matched.sort_by(|a, b| {
            b.spec_score
                .cmp(&a.spec_score)
                .then_with(|| b.ca.unwrap_or(-1).cmp(&a.ca.unwrap_or(-1)))
                .then_with(|| a.name.cmp(&b.name))
        }),
        StaffSort::AgeAsc => matched.sort_by(|a, b| {
            a.age
                .unwrap_or(u32::MAX)
                .cmp(&b.age.unwrap_or(u32::MAX))
                .then_with(|| b.ca.unwrap_or(-1).cmp(&a.ca.unwrap_or(-1)))
        }),
        StaffSort::WageAsc => matched.sort_by(|a, b| {
            a.weekly_wage
                .unwrap_or(i32::MAX)
                .cmp(&b.weekly_wage.unwrap_or(i32::MAX))
                .then_with(|| b.ca.unwrap_or(-1).cmp(&a.ca.unwrap_or(-1)))
        }),
        StaffSort::NameAsc => matched.sort_by(|a, b| a.name.cmp(&b.name)),
    }

    (matched, total_observed)
}
