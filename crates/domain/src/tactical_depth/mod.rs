//! Interactive Squad Tactical Depth Analysis Engine.
//!
//! Pure, edition-agnostic domain module supporting BOTH FM2013 and FM2026 live squads:
//! - 8 canonical football formations (`formations.rs`)
//! - Auto best-fit tactic detection & exact Hungarian unique-XI solver (`solver.rs`)
//! - First-Team vs Youth Academy depth separation, paired-slot aware thresholds,
//!   Starter / Co-Starter / Rotation / Backup / Surplus tier classification,
//!   and explicit criteria checks + actionable transfer/loan verdicts.

pub mod formations;
mod solver;

pub use formations::{FormationSlotSpec, PitchRow, TacticalFormation, ideal_headcount_range};
pub use solver::rank_formations_for_squad;

use solver::{assign_unique_starters, slot_ability_score};
use std::collections::{BTreeMap, BTreeSet};

/// Edition-agnostic player snapshot fed into the Tactical Depth Engine.
#[derive(Clone, Debug)]
pub struct SquadPlayerInput {
    pub uid: u32,
    pub name: String,
    pub age: Option<u8>,
    pub ca: Option<i16>,
    pub pa: Option<i16>,
    pub condition_pct: Option<u8>,
    pub market_value_gbp: Option<i32>,
    pub best_role: String,
    /// Native FM position familiarity ratings (`1..=20`) keyed by canonical code (`"GK"`, `"DC"`, ...).
    pub familiarity: BTreeMap<String, u8>,
}

impl SquadPlayerInput {
    /// Familiarity rating (`0..=20`) for a target position code.
    #[must_use]
    pub fn fam(&self, pos_code: &str) -> u8 {
        self.familiarity.get(pos_code).copied().unwrap_or(0)
    }

    /// Best natural position code recorded for this player.
    #[must_use]
    pub fn natural_position(&self) -> Option<&str> {
        self.familiarity
            .iter()
            .max_by_key(|&(_, &v)| v)
            .filter(|&(_, &v)| v >= 10)
            .map(|(k, _)| k.as_str())
    }
}

/// Depth role assigned to each candidate player inside a tactical slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SquadRoleTier {
    /// First-choice XI starter assigned to THIS specific slot.
    Starter,
    /// First-choice XI starter assigned to a sibling slot of the SAME position code (e.g. partner CB).
    CoStarter,
    /// Dedicated first-team rotation option competing behind the starter(s).
    Rotation,
    /// First-team backup or developing youth prospect (`U21`).
    BackupYouth,
    /// Excess senior option beyond the healthy tactical depth ceiling (Sell / Loan candidate).
    Surplus,
    /// Versatile player starting in or dedicated to another slot who can cover in an emergency.
    VersatileCover,
}

/// Overall tactical health verdict for a pitch slot / position group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepthStatus {
    /// Missing a viable starter or fewer first-team players than minimum tactical requirement.
    Shortage,
    /// Enough first-team bodies, but starter quality, familiarity, rotation drop-off, or succession fails criteria.
    QualityGap,
    /// Meets both headcount and quality/rotation standards.
    Optimal,
    /// Too many first-team players competing for the same tactical slot(s) — bloated wages / morale risk.
    Surplus,
}

/// Transparent pass/warn/fail line item inside a slot's criteria checklist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CriterionGrade {
    Pass,
    Warn,
    Fail,
}

/// Single explainable criterion evaluated for a tactical slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepthCriterion {
    pub grade: CriterionGrade,
    pub label_en: String,
    pub label_vi: String,
    pub detail_en: String,
    pub detail_vi: String,
}

/// One ranked candidate player listed under a tactical slot.
#[derive(Clone, Debug)]
pub struct RankedSlotCandidate {
    pub uid: u32,
    pub name: String,
    pub age: Option<u8>,
    pub ca: Option<i16>,
    pub pa: Option<i16>,
    pub familiarity: u8,
    pub condition_pct: Option<u8>,
    pub market_value_gbp: Option<i32>,
    pub best_role: String,
    pub tier: SquadRoleTier,
    pub is_pinned_starter: bool,
    pub is_youth_prospect: bool,
    /// If this player starts in another slot, its short label (e.g. `"ST"` or `"DC"`).
    pub starter_slot_label: Option<&'static str>,
    /// Effective slot ability score used to rank candidates transparently.
    pub effective_score: i32,
}

/// Full depth assessment for one of the 11 tactical pitch slots.
#[derive(Clone, Debug)]
pub struct SlotDepthReport {
    pub spec: FormationSlotSpec,
    pub status: DepthStatus,
    pub starter: Option<RankedSlotCandidate>,
    pub rotation: Option<RankedSlotCandidate>,
    pub candidates: Vec<RankedSlotCandidate>,
    pub first_team_count: usize,
    pub youth_count: usize,
    pub versatile_cover_count: usize,
    pub ideal_min: usize,
    pub ideal_max: usize,
    pub recommended_min_ca: Option<i16>,
    pub criteria: Vec<DepthCriterion>,
    pub summary_en: String,
    pub summary_vi: String,
    pub action_en: String,
    pub action_vi: String,
    pub surplus_uids: Vec<u32>,
}

/// Formation fit entry returned by `rank_formations_for_squad`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormationFitScore {
    pub formation: TacticalFormation,
    pub total_score: i32,
    pub natural_starters: u8,
    pub avg_xi_ca: Option<i16>,
}

/// Full squad tactical depth analysis output for a club.
#[derive(Clone, Debug)]
pub struct TacticalDepthReport {
    pub formation: TacticalFormation,
    pub auto_detected_formation: TacticalFormation,
    pub is_auto_detected: bool,
    pub formation_rankings: Vec<FormationFitScore>,
    pub xi_avg_ca: Option<i16>,
    pub xi_median_ca: Option<i16>,
    pub xi_natural_count: usize,
    pub shortage_slots: usize,
    pub quality_gap_slots: usize,
    pub optimal_slots: usize,
    pub surplus_slots: usize,
    pub total_squad_size: usize,
    pub slots: Vec<SlotDepthReport>,
}

/// Options controlling interactive tactical depth evaluation.
#[derive(Clone, Copy, Debug)]
pub struct DepthAnalysisOptions {
    /// Minimum familiarity (`10` = Competent+, `15` = Accomplished+) to list a player in a slot.
    pub min_familiarity: u8,
    /// When `true` (combined club view), low-CA U20 players are separated into `youth_count`
    /// rather than triggering false Surplus alarms; set `false` when inspecting an isolated
    /// First Team, U23/U21, or U18 squad tab.
    pub separate_u20_academy: bool,
}

impl Default for DepthAnalysisOptions {
    fn default() -> Self {
        Self {
            min_familiarity: 10,
            separate_u20_academy: true,
        }
    }
}

fn is_youth_academy_only(player: &SquadPlayerInput, xi_median_ca: Option<i16>) -> bool {
    let young = player.age.is_some_and(|a| a <= 20);
    if !young {
        return false;
    }
    match (player.ca, xi_median_ca) {
        (Some(ca), Some(med)) => ca < med - 22,
        _ => player.age.is_some_and(|a| a <= 19),
    }
}

/// Analyze a club's tactical depth for either an explicitly selected formation or its
/// auto-inferred best-fit formation, respecting any pinned starter overrides.
#[must_use]
pub fn analyze_tactical_depth(
    players: &[SquadPlayerInput],
    selected_formation: Option<TacticalFormation>,
    pinned_starters: &BTreeMap<String, u32>,
    options: DepthAnalysisOptions,
) -> TacticalDepthReport {
    let formation_rankings = rank_formations_for_squad(players);
    let auto_detected_formation = formation_rankings
        .first()
        .map_or(TacticalFormation::FourThreeThree, |f| f.formation);
    let formation = selected_formation.unwrap_or(auto_detected_formation);
    let is_auto_detected = selected_formation.is_none();

    let slots_spec = formation.slots();
    let assigned = assign_unique_starters(formation, players, pinned_starters);

    let mut starter_of_player: BTreeMap<usize, (usize, FormationSlotSpec)> = BTreeMap::new();
    let mut xi_cas: Vec<i16> = Vec::with_capacity(11);
    let mut xi_natural_count = 0usize;

    for (s_idx, p_opt) in assigned.iter().enumerate() {
        if let Some(p_idx) = *p_opt {
            starter_of_player.insert(p_idx, (s_idx, slots_spec[s_idx]));
            let p = &players[p_idx];
            if p.fam(slots_spec[s_idx].position_code) >= 15 {
                xi_natural_count += 1;
            }
            if let Some(ca) = p.ca {
                xi_cas.push(ca);
            }
        }
    }

    xi_cas.sort_unstable();
    let xi_avg_ca = (!xi_cas.is_empty())
        .then(|| (xi_cas.iter().map(|&c| i32::from(c)).sum::<i32>() / xi_cas.len() as i32) as i16);
    let xi_median_ca = (!xi_cas.is_empty()).then(|| xi_cas[xi_cas.len() / 2]);

    let formation_pos_codes: BTreeSet<&'static str> =
        slots_spec.iter().map(|s| s.position_code).collect();
    let mut primary_group_for_player: BTreeMap<usize, &'static str> = BTreeMap::new();
    for (p_idx, p) in players.iter().enumerate() {
        if let Some((_, sp)) = starter_of_player.get(&p_idx) {
            primary_group_for_player.insert(p_idx, sp.position_code);
            continue;
        }
        let best_in_formation = formation_pos_codes
            .iter()
            .copied()
            .map(|code| (code, p.fam(code)))
            .filter(|&(_, fam)| fam >= options.min_familiarity)
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(b.0)))
            .map(|(code, _)| code);
        if let Some(code) = best_in_formation {
            primary_group_for_player.insert(p_idx, code);
        }
    }

    let mut slot_reports = Vec::with_capacity(slots_spec.len());
    let mut shortage_slots = 0usize;
    let mut quality_gap_slots = 0usize;
    let mut optimal_slots = 0usize;
    let mut surplus_slots = 0usize;

    for (s_idx, &spec) in slots_spec.iter().enumerate() {
        let report = build_slot_report(
            s_idx,
            spec,
            players,
            assigned[s_idx],
            &starter_of_player,
            &primary_group_for_player,
            pinned_starters,
            xi_median_ca,
            options,
        );
        match report.status {
            DepthStatus::Shortage => shortage_slots += 1,
            DepthStatus::QualityGap => quality_gap_slots += 1,
            DepthStatus::Optimal => optimal_slots += 1,
            DepthStatus::Surplus => surplus_slots += 1,
        }
        slot_reports.push(report);
    }

    TacticalDepthReport {
        formation,
        auto_detected_formation,
        is_auto_detected,
        formation_rankings,
        xi_avg_ca,
        xi_median_ca,
        xi_natural_count,
        shortage_slots,
        quality_gap_slots,
        optimal_slots,
        surplus_slots,
        total_squad_size: players.len(),
        slots: slot_reports,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_slot_report(
    slot_idx: usize,
    spec: FormationSlotSpec,
    players: &[SquadPlayerInput],
    assigned_starter: Option<usize>,
    starter_of_player: &BTreeMap<usize, (usize, FormationSlotSpec)>,
    primary_group_for_player: &BTreeMap<usize, &'static str>,
    pinned_starters: &BTreeMap<String, u32>,
    xi_median_ca: Option<i16>,
    options: DepthAnalysisOptions,
) -> SlotDepthReport {
    let min_fam = options.min_familiarity;
    let pos = spec.position_code;
    let (ideal_min, ideal_max) = ideal_headcount_range(pos, spec.shared_group_size);
    let pinned_uid = pinned_starters.get(spec.slot_id).copied();

    let mut raw_indices: Vec<usize> = Vec::new();
    for (p_idx, p) in players.iter().enumerate() {
        let is_assigned = assigned_starter == Some(p_idx);
        let is_co_starter =
            starter_of_player
                .get(&p_idx)
                .is_some_and(|&(other_idx, other_spec)| {
                    other_idx != slot_idx && other_spec.position_code == pos
                });
        if is_assigned || is_co_starter || p.fam(pos) >= min_fam {
            raw_indices.push(p_idx);
        }
    }

    let bucket = |p_idx: usize| -> u8 {
        if assigned_starter == Some(p_idx) {
            return 0;
        }
        if let Some(&(other_idx, other_spec)) = starter_of_player.get(&p_idx) {
            return if other_idx != slot_idx && other_spec.position_code == pos {
                1
            } else {
                4
            };
        }
        if primary_group_for_player.get(&p_idx).copied() == Some(pos) {
            2
        } else {
            3
        }
    };

    raw_indices.sort_by(|&a, &b| {
        bucket(a)
            .cmp(&bucket(b))
            .then_with(|| {
                slot_ability_score(&players[b], pos).cmp(&slot_ability_score(&players[a], pos))
            })
            .then_with(|| players[b].ca.cmp(&players[a].ca))
            .then_with(|| players[a].name.cmp(&players[b].name))
    });

    let mut first_team_count = 0usize;
    let mut youth_count = 0usize;
    let mut versatile_cover_count = 0usize;
    let mut candidates = Vec::with_capacity(raw_indices.len());
    let mut surplus_uids = Vec::new();
    let max_rotations = usize::from(spec.shared_group_size).max(1);
    let mut rotation_assigned = 0usize;

    for p_idx in raw_indices {
        let p = &players[p_idx];
        let fam = p.fam(pos);
        let eff = slot_ability_score(p, pos);
        let is_youth = options.separate_u20_academy && is_youth_academy_only(p, xi_median_ca);
        let is_pinned = pinned_uid == Some(p.uid);
        let starter_meta = starter_of_player.get(&p_idx).copied();

        let (tier, starter_slot_label) = if assigned_starter == Some(p_idx) {
            if fam >= 10 {
                first_team_count += 1;
            }
            (SquadRoleTier::Starter, Some(spec.short_label))
        } else if let Some((_, other_spec)) = starter_meta {
            if other_spec.position_code == pos {
                if fam >= 10 {
                    first_team_count += 1;
                }
                (SquadRoleTier::CoStarter, Some(other_spec.short_label))
            } else {
                versatile_cover_count += 1;
                (SquadRoleTier::VersatileCover, Some(other_spec.short_label))
            }
        } else if primary_group_for_player.get(&p_idx).copied() == Some(pos) {
            if is_youth {
                youth_count += 1;
                (SquadRoleTier::BackupYouth, None)
            } else {
                first_team_count += 1;
                if first_team_count > ideal_max {
                    surplus_uids.push(p.uid);
                    (SquadRoleTier::Surplus, None)
                } else if rotation_assigned < max_rotations {
                    rotation_assigned += 1;
                    (SquadRoleTier::Rotation, None)
                } else {
                    (SquadRoleTier::BackupYouth, None)
                }
            }
        } else {
            versatile_cover_count += 1;
            (SquadRoleTier::VersatileCover, None)
        };

        candidates.push(RankedSlotCandidate {
            uid: p.uid,
            name: p.name.clone(),
            age: p.age,
            ca: p.ca,
            pa: p.pa,
            familiarity: fam,
            condition_pct: p.condition_pct,
            market_value_gbp: p.market_value_gbp,
            best_role: p.best_role.clone(),
            tier,
            is_pinned_starter: is_pinned,
            is_youth_prospect: is_youth,
            starter_slot_label,
            effective_score: eff,
        });
    }

    let starter = candidates
        .iter()
        .find(|c| c.tier == SquadRoleTier::Starter)
        .cloned();
    let rotation = candidates
        .iter()
        .find(|c| c.tier == SquadRoleTier::Rotation)
        .or_else(|| {
            candidates
                .iter()
                .find(|c| c.tier == SquadRoleTier::BackupYouth)
        })
        .or_else(|| {
            candidates
                .iter()
                .find(|c| c.tier == SquadRoleTier::VersatileCover)
        })
        .cloned();

    let (status, criteria) = evaluate_slot_criteria(
        spec,
        first_team_count,
        ideal_min,
        ideal_max,
        starter.as_ref(),
        rotation.as_ref(),
        &candidates,
        xi_median_ca,
    );

    let recommended_min_ca = xi_median_ca.map(|med| (med - 8).max(60));
    let (summary_en, summary_vi, action_en, action_vi) =
        build_slot_verdict_copy(status, pos, first_team_count, ideal_min, ideal_max);

    SlotDepthReport {
        spec,
        status,
        starter,
        rotation,
        candidates,
        first_team_count,
        youth_count,
        versatile_cover_count,
        ideal_min,
        ideal_max,
        recommended_min_ca,
        criteria,
        summary_en,
        summary_vi,
        action_en,
        action_vi,
        surplus_uids,
    }
}

#[allow(clippy::too_many_arguments)]
fn evaluate_slot_criteria(
    spec: FormationSlotSpec,
    first_team_count: usize,
    ideal_min: usize,
    ideal_max: usize,
    starter: Option<&RankedSlotCandidate>,
    rotation: Option<&RankedSlotCandidate>,
    candidates: &[RankedSlotCandidate],
    xi_median_ca: Option<i16>,
) -> (DepthStatus, Vec<DepthCriterion>) {
    let pos = spec.position_code;
    let mut criteria = Vec::with_capacity(4);
    let mut has_shortage = false;
    let mut has_surplus = false;
    let mut has_quality_gap = false;

    if first_team_count < ideal_min {
        has_shortage = true;
        criteria.push(DepthCriterion {
            grade: CriterionGrade::Fail,
            label_en: "Squad Depth".into(),
            label_vi: "Quân số đội 1".into(),
            detail_en: format!(
                "{first_team_count} first-team (target {ideal_min}–{ideal_max} for {}×{pos})",
                spec.shared_group_size
            ),
            detail_vi: format!(
                "{first_team_count} người đội 1 (cần {ideal_min}–{ideal_max} cho {}×{pos})",
                spec.shared_group_size
            ),
        });
    } else if first_team_count > ideal_max {
        has_surplus = true;
        let excess = first_team_count - ideal_max;
        criteria.push(DepthCriterion {
            grade: CriterionGrade::Warn,
            label_en: "Squad Depth".into(),
            label_vi: "Quân số đội 1".into(),
            detail_en: format!(
                "{first_team_count} first-team (+{excess} over target {ideal_min}–{ideal_max})"
            ),
            detail_vi: format!(
                "{first_team_count} người đội 1 (dư +{excess} so với mức {ideal_min}–{ideal_max})"
            ),
        });
    } else {
        criteria.push(DepthCriterion {
            grade: CriterionGrade::Pass,
            label_en: "Squad Depth".into(),
            label_vi: "Quân số đội 1".into(),
            detail_en: format!(
                "{first_team_count} first-team (meets {ideal_min}–{ideal_max} target)"
            ),
            detail_vi: format!(
                "{first_team_count} người đội 1 (đạt chuẩn {ideal_min}–{ideal_max})"
            ),
        });
    }

    match starter {
        None => {
            has_shortage = true;
            criteria.push(DepthCriterion {
                grade: CriterionGrade::Fail,
                label_en: "Starter Quality".into(),
                label_vi: "Chất lượng đá chính".into(),
                detail_en: "No player available to start here".into(),
                detail_vi: "Không có cầu thủ nào đá vị trí này".into(),
            });
        }
        Some(st) if st.familiarity < 10 => {
            has_shortage = true;
            criteria.push(DepthCriterion {
                grade: CriterionGrade::Fail,
                label_en: "Starter Quality".into(),
                label_vi: "Chất lượng đá chính".into(),
                detail_en: format!("{} is out of position (Fam {}/20)", st.name, st.familiarity),
                detail_vi: format!("{} đá trái sở trường (Quen {}/20)", st.name, st.familiarity),
            });
        }
        Some(st) => {
            let low_ca = matches!((st.ca, xi_median_ca), (Some(ca), Some(med)) if ca < med - 10);
            if low_ca || st.familiarity < 15 {
                has_quality_gap = true;
                let ca_note = match (st.ca, xi_median_ca) {
                    (Some(ca), Some(med)) => format!("CA {ca} vs XI med {med}"),
                    _ => format!("Fam {}/20", st.familiarity),
                };
                criteria.push(DepthCriterion {
                    grade: CriterionGrade::Warn,
                    label_en: "Starter Quality".into(),
                    label_vi: "Chất lượng đá chính".into(),
                    detail_en: format!("Below XI standard ({ca_note}, Fam {}/20)", st.familiarity),
                    detail_vi: format!(
                        "Thấp hơn mặt bằng XI ({ca_note}, Quen {}/20)",
                        st.familiarity
                    ),
                });
            } else {
                let ca_note = st.ca.map_or_else(
                    || format!("Fam {}/20", st.familiarity),
                    |c| format!("CA {c}"),
                );
                criteria.push(DepthCriterion {
                    grade: CriterionGrade::Pass,
                    label_en: "Starter Quality".into(),
                    label_vi: "Chất lượng đá chính".into(),
                    detail_en: format!("{} ({ca_note}, Fam {}/20)", st.name, st.familiarity),
                    detail_vi: format!("{} ({ca_note}, Quen {}/20)", st.name, st.familiarity),
                });
            }
        }
    }

    match (starter, rotation) {
        (Some(st), Some(rot)) if rot.tier == SquadRoleTier::Rotation => {
            let drop = match (st.ca, rot.ca) {
                (Some(s_ca), Some(r_ca)) => s_ca - r_ca,
                _ => 0,
            };
            if drop > 22 {
                has_quality_gap = true;
                criteria.push(DepthCriterion {
                    grade: CriterionGrade::Warn,
                    label_en: "Rotation Drop-off".into(),
                    label_vi: "Chênh lệch xoay tua".into(),
                    detail_en: format!("{} is -{drop} CA behind starter", rot.name),
                    detail_vi: format!("{} kém đá chính -{drop} CA", rot.name),
                });
            } else {
                let rot_ca = rot.ca.map_or_else(|| "—".into(), |c| c.to_string());
                criteria.push(DepthCriterion {
                    grade: CriterionGrade::Pass,
                    label_en: "Rotation Cover".into(),
                    label_vi: "Phương án xoay tua".into(),
                    detail_en: format!("{} (CA {rot_ca}, Δ{:+})", rot.name, -drop),
                    detail_vi: format!("{} (CA {rot_ca}, chênh {:+})", rot.name, -drop),
                });
            }
        }
        (_, Some(cover)) => {
            if !has_shortage {
                has_quality_gap = true;
            }
            criteria.push(DepthCriterion {
                grade: CriterionGrade::Warn,
                label_en: "Rotation Cover".into(),
                label_vi: "Phương án xoay tua".into(),
                detail_en: format!("Only backup/versatile cover ({})", cover.name),
                detail_vi: format!("Chỉ có dự bị trẻ/kiêm nhiệm ({})", cover.name),
            });
        }
        _ => {
            has_shortage = true;
            criteria.push(DepthCriterion {
                grade: CriterionGrade::Fail,
                label_en: "Rotation Cover".into(),
                label_vi: "Phương án xoay tua".into(),
                detail_en: "Zero rotation or backup cover".into(),
                detail_vi: "Không có người xoay tua hay dự bị".into(),
            });
        }
    }

    if let Some(st) = starter
        && st.age.is_some_and(|a| a >= 31)
    {
        let has_heir = candidates.iter().any(|c| {
            c.uid != st.uid
                && c.age.is_some_and(|a| a <= 24)
                && match (c.pa, st.ca) {
                    (Some(pa), Some(s_ca)) => pa >= s_ca - 5,
                    _ => true,
                }
        });
        if !has_heir {
            if st.age.is_some_and(|a| a >= 33) {
                has_quality_gap = true;
            }
            criteria.push(DepthCriterion {
                grade: CriterionGrade::Warn,
                label_en: "Succession Plan".into(),
                label_vi: "Kế thừa độ tuổi".into(),
                detail_en: format!(
                    "Starter is {}yo with no U24 high-PA successor",
                    st.age.unwrap_or(31)
                ),
                detail_vi: format!(
                    "Đá chính đã {} tuổi, chưa có U24 kế thừa đủ PA",
                    st.age.unwrap_or(31)
                ),
            });
        }
    }

    let status = if has_shortage {
        DepthStatus::Shortage
    } else if has_surplus {
        DepthStatus::Surplus
    } else if has_quality_gap {
        DepthStatus::QualityGap
    } else {
        DepthStatus::Optimal
    };
    (status, criteria)
}

fn build_slot_verdict_copy(
    status: DepthStatus,
    pos: &str,
    first_team_count: usize,
    ideal_min: usize,
    ideal_max: usize,
) -> (String, String, String, String) {
    match status {
        DepthStatus::Shortage => {
            let need = ideal_min.saturating_sub(first_team_count).max(1);
            (
                format!(
                    "Thin position ({first_team_count}/{ideal_min}–{ideal_max} senior {pos}). Risk of fatigue or out-of-position fill."
                ),
                format!(
                    "Vị trí đang bị thưa ({first_team_count}/{ideal_min}–{ideal_max} {pos} đội 1). Rủi ro quá tải hoặc phải vá trái sở trường."
                ),
                format!("Sign or promote {need} natural {pos} player(s)."),
                format!("Nên chiêu mộ hoặc đôn lên {need} cầu thủ {pos} thuần."),
            )
        }
        DepthStatus::Surplus => {
            let excess = first_team_count.saturating_sub(ideal_max);
            (
                format!(
                    "Overstocked ({first_team_count} senior {pos} vs {ideal_min}–{ideal_max} target). Playing-time friction & wage bloat."
                ),
                format!(
                    "Vị trí đang bị thừa người ({first_team_count} {pos} đội 1, chuẩn {ideal_min}–{ideal_max}). Dễ bất mãn thời gian ra sân và phình quỹ lương."
                ),
                format!("Sell or loan {excess} lower-ranked senior {pos} player(s)."),
                format!("Đề xuất bán hoặc cho mượn {excess} cầu thủ {pos} xếp dưới."),
            )
        }
        DepthStatus::QualityGap => (
            format!(
                "Headcount OK ({first_team_count} senior {pos}), but starter quality, familiarity, or rotation gap falls below XI standard."
            ),
            format!(
                "Đủ số lượng ({first_team_count} {pos} đội 1), nhưng chất lượng đá chính, độ quen vị trí hoặc khoảng cách xoay tua chưa đạt chuẩn XI."
            ),
            format!("Target a higher-CA natural {pos} upgrade or U23 heir."),
            format!("Nên tìm {pos} chất lượng cao hơn mặt bằng XI hoặc U23 kế thừa."),
        ),
        DepthStatus::Optimal => (
            format!(
                "Balanced tactical depth ({first_team_count} senior {pos}, target {ideal_min}–{ideal_max}). Starter & rotation meet criteria."
            ),
            format!(
                "Đạt đầy đủ tiêu chí ({first_team_count} {pos} đội 1, chuẩn {ideal_min}–{ideal_max}). Đá chính và xoay tua đều đảm bảo chất lượng."
            ),
            "No urgent transfer required — monitor fitness & contracts.".into(),
            "Chưa cần bổ sung gấp — duy trì thể lực và kiểm tra hạn hợp đồng.".into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(
        uid: u32,
        name: &str,
        age: u8,
        ca: i16,
        pa: i16,
        fams: &[(&str, u8)],
    ) -> SquadPlayerInput {
        SquadPlayerInput {
            uid,
            name: name.into(),
            age: Some(age),
            ca: Some(ca),
            pa: Some(pa),
            condition_pct: Some(100),
            market_value_gbp: Some(5_000_000),
            best_role: "Role".into(),
            familiarity: fams.iter().map(|&(k, v)| (k.to_owned(), v)).collect(),
        }
    }

    fn balanced_433_squad() -> Vec<SquadPlayerInput> {
        vec![
            player(1, "GK1", 27, 150, 155, &[("GK", 20)]),
            player(2, "GK2", 25, 138, 145, &[("GK", 20)]),
            player(3, "DL1", 25, 148, 155, &[("DL", 20)]),
            player(4, "DL2", 23, 136, 148, &[("DL", 18)]),
            player(5, "DC1", 26, 154, 160, &[("DC", 20)]),
            player(6, "DC2", 24, 150, 160, &[("DC", 20)]),
            player(7, "DC3", 23, 142, 155, &[("DC", 19)]),
            player(8, "DC4", 22, 138, 150, &[("DC", 18)]),
            player(9, "DR1", 26, 149, 155, &[("DR", 20)]),
            player(10, "DR2", 23, 137, 145, &[("DR", 18)]),
            player(11, "DM1", 27, 152, 156, &[("DM", 20), ("MC", 15)]),
            player(12, "DM2", 24, 140, 150, &[("DM", 19)]),
            player(13, "MC1", 25, 153, 160, &[("MC", 20)]),
            player(14, "MC2", 26, 150, 156, &[("MC", 20)]),
            player(15, "MC3", 22, 141, 158, &[("MC", 18)]),
            player(16, "MC4", 23, 139, 152, &[("MC", 18)]),
            player(17, "AML1", 24, 155, 165, &[("AML", 20)]),
            player(18, "AML2", 22, 142, 155, &[("AML", 18)]),
            player(19, "AMR1", 25, 154, 162, &[("AMR", 20)]),
            player(20, "AMR2", 23, 141, 155, &[("AMR", 18)]),
            player(21, "ST1", 26, 156, 162, &[("ST", 20)]),
            player(22, "ST2", 23, 144, 158, &[("ST", 19)]),
        ]
    }

    #[test]
    fn balanced_433_is_auto_detected_and_all_slots_meet_criteria() {
        let squad = balanced_433_squad();
        let report = analyze_tactical_depth(
            &squad,
            None,
            &BTreeMap::new(),
            DepthAnalysisOptions::default(),
        );

        assert_eq!(
            report.auto_detected_formation,
            TacticalFormation::FourThreeThree
        );
        assert!(report.is_auto_detected);
        assert_eq!(report.xi_natural_count, 11);
        assert_eq!(report.optimal_slots, 11);
        assert_eq!(report.shortage_slots, 0);
        assert_eq!(report.surplus_slots, 0);

        let starter_uids: BTreeSet<u32> = report
            .slots
            .iter()
            .filter_map(|s| s.starter.as_ref().map(|p| p.uid))
            .collect();
        assert_eq!(starter_uids.len(), 11);
    }

    #[test]
    fn detects_shortage_surplus_and_ignores_u18_academy_bloat() {
        let mut squad = balanced_433_squad();
        squad.retain(|p| p.uid != 4);
        squad.push(player(101, "U18 DC A", 17, 55, 130, &[("DC", 20)]));
        squad.push(player(102, "U18 DC B", 18, 60, 125, &[("DC", 20)]));
        squad.push(player(103, "U18 DC C", 17, 52, 120, &[("DC", 20)]));
        squad.push(player(104, "ST3 Senior", 28, 138, 140, &[("ST", 20)]));
        squad.push(player(105, "ST4 Senior", 29, 132, 135, &[("ST", 19)]));

        let report = analyze_tactical_depth(
            &squad,
            Some(TacticalFormation::FourThreeThree),
            &BTreeMap::new(),
            DepthAnalysisOptions::default(),
        );

        let dl = report
            .slots
            .iter()
            .find(|s| s.spec.slot_id == "DL")
            .expect("DL");
        assert_eq!(dl.status, DepthStatus::Shortage);
        assert_eq!(dl.first_team_count, 1);

        let dc = report
            .slots
            .iter()
            .find(|s| s.spec.slot_id == "DC_L")
            .expect("DC_L");
        assert_eq!(dc.status, DepthStatus::Optimal);
        assert_eq!(dc.first_team_count, 4);
        assert_eq!(dc.youth_count, 3);

        let st = report
            .slots
            .iter()
            .find(|s| s.spec.slot_id == "ST")
            .expect("ST");
        assert_eq!(st.status, DepthStatus::Surplus);
        assert_eq!(st.first_team_count, 4);
        assert_eq!(st.surplus_uids, vec![105]);
    }

    #[test]
    fn exact_matching_avoids_greedy_suboptimal_versatile_trap() {
        let mut squad = balanced_433_squad();
        for p in &mut squad {
            if p.uid == 21 {
                p.ca = Some(120);
            } else if p.uid == 22 {
                p.ca = Some(150);
            } else if p.uid == 19 {
                p.ca = Some(175);
                p.familiarity.insert("ST".into(), 20);
            } else if p.uid == 20 {
                p.ca = Some(122);
            }
        }
        let report = analyze_tactical_depth(
            &squad,
            Some(TacticalFormation::FourThreeThree),
            &BTreeMap::new(),
            DepthAnalysisOptions::default(),
        );
        let amr = report
            .slots
            .iter()
            .find(|s| s.spec.slot_id == "AMR")
            .expect("AMR");
        let st = report
            .slots
            .iter()
            .find(|s| s.spec.slot_id == "ST")
            .expect("ST");
        assert_eq!(amr.starter.as_ref().map(|p| p.uid), Some(19));
        assert_eq!(st.starter.as_ref().map(|p| p.uid), Some(22));
    }

    #[test]
    fn pinned_starter_override_rebalances_xi_cleanly() {
        let squad = balanced_433_squad();
        let mut pins = BTreeMap::new();
        pins.insert("ST".to_owned(), 22);
        let report = analyze_tactical_depth(
            &squad,
            Some(TacticalFormation::FourThreeThree),
            &pins,
            DepthAnalysisOptions::default(),
        );
        let st = report
            .slots
            .iter()
            .find(|s| s.spec.slot_id == "ST")
            .expect("ST");
        assert_eq!(st.starter.as_ref().map(|p| p.uid), Some(22));
        assert!(st.starter.as_ref().is_some_and(|p| p.is_pinned_starter));
        assert_eq!(st.rotation.as_ref().map(|p| p.uid), Some(21));
    }

    #[test]
    fn detects_quality_gap_when_headcount_ok_but_starter_weak_or_big_dropoff() {
        let mut squad = balanced_433_squad();
        for p in &mut squad {
            if p.uid == 3 {
                p.ca = Some(125);
            } else if p.uid == 4 {
                p.ca = Some(120);
            }
        }
        let report = analyze_tactical_depth(
            &squad,
            Some(TacticalFormation::FourThreeThree),
            &BTreeMap::new(),
            DepthAnalysisOptions::default(),
        );
        let dl = report
            .slots
            .iter()
            .find(|s| s.spec.slot_id == "DL")
            .expect("DL");
        assert_eq!(dl.status, DepthStatus::QualityGap);
    }
}
