//! Interactive Squad Tactical Depth Analysis Engine.
//!
//! Pure, edition-agnostic domain module supporting BOTH FM2013 and FM2026 live squads:
//! - 8 canonical football formations (`formations.rs`)
//! - Auto best-fit tactic detection & exact Hungarian unique-XI solver (`solver.rs`)
//! - Multi-position aware depth classification:
//!   - Dedicated First-Team Starters & Rotation (`primary_home == pos`)
//!   - Shared Bench Rotation (`fam >= 15`, NOT starting elsewhere, e.g. Amad covering AML from bench)
//!   - Versatile XI Shift Cover (already starting elsewhere, e.g. Cunha at ST with AML 17/20)
//!   - Youth U20 Academy separation (only on combined `All Squads` view)
//!   - Transparent 4-state verdict (`Shortage`, `QualityGap`, `Optimal`, `Surplus`).

pub mod formations;
mod solver;
#[cfg(test)]
mod tests;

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

    /// Up to 3 other accomplished/natural (`>= 15`) positions excluding `exclude_pos`.
    #[must_use]
    pub fn other_strong_positions(&self, exclude_pos: &str) -> Vec<(String, u8)> {
        let mut out: Vec<(String, u8)> = self
            .familiarity
            .iter()
            .filter(|(k, v)| k.as_str() != exclude_pos && k.as_str() != "SW" && **v >= 15)
            .map(|(k, &v)| (k.clone(), v))
            .collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out.truncate(3);
        out
    }
}

/// Depth role assigned to each candidate player inside a tactical slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SquadRoleTier {
    /// First-choice XI starter assigned to THIS specific slot.
    Starter,
    /// First-choice XI starter assigned to a sibling slot of the SAME position code (e.g. partner CB).
    CoStarter,
    /// Dedicated first-team rotation option whose primary home is this position.
    Rotation,
    /// Bench player (NOT starting anywhere in XI) with `Fam >= 15` who shares cover across 2+ positions.
    SharedRotation,
    /// First-team backup or developing youth prospect (`U20`).
    BackupYouth,
    /// Excess senior option beyond the healthy tactical depth ceiling (Sell / Loan candidate).
    Surplus,
    /// Versatile player starting in a DIFFERENT tactical slot (or low-familiarity `<15` bench emergency).
    VersatileCover,
}

/// Overall tactical health verdict for a pitch slot / position group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepthStatus {
    /// Missing a viable starter or insufficient combined first-team + bench rotation cover.
    Shortage,
    /// Covered on paper, but thin dedicated count (relying on shared bench), weak starter, big drop-off, or aging risk.
    QualityGap,
    /// Meets both dedicated headcount and quality/rotation standards.
    Optimal,
    /// Too many dedicated first-team players competing for the same tactical slot(s) — bloated wages / morale risk.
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
    /// If this player starts in another slot, its short label (e.g. `"ST"` for Cunha when viewing `AML`).
    pub starter_slot_label: Option<&'static str>,
    /// If this player is a `SharedRotation` bench player, their primary formation position (e.g. `"AMR"` for Amad).
    pub shared_bench_home: Option<&'static str>,
    /// Other strong (`>= 15`) positions this player covers (e.g. `[("ST", 20)]`).
    pub secondary_positions: Vec<(String, u8)>,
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
    /// Dedicated first-team players whose primary home is this position group.
    pub first_team_count: usize,
    /// Non-starting bench players with `Fam >= 15` who can rotate here (sharing cover with another slot).
    pub shared_rotation_count: usize,
    /// Starters assigned elsewhere who can shift into this slot if needed (e.g. Cunha ST -> AML).
    pub xi_shift_cover_count: usize,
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
    /// When `true` (combined club view), low-CA U20 players are separated into `youth_count`;
    /// set `false` when inspecting an isolated First Team, U23/U21, or U18 squad tab.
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

    // Order: 0 Starter -> 1 CoStarter -> 2 Dedicated Bench -> 3 Shared Bench (Fam >= 15) -> 4 Bench Emergency (<15) -> 5 Starter Elsewhere
    let bucket = |p_idx: usize| -> u8 {
        if assigned_starter == Some(p_idx) {
            return 0;
        }
        if let Some(&(other_idx, other_spec)) = starter_of_player.get(&p_idx) {
            return if other_idx != slot_idx && other_spec.position_code == pos {
                1
            } else {
                5
            };
        }
        if primary_group_for_player.get(&p_idx).copied() == Some(pos) {
            2
        } else if players[p_idx].fam(pos) >= 15 {
            3
        } else {
            4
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
    let mut shared_rotation_count = 0usize;
    let mut xi_shift_cover_count = 0usize;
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
        let primary_home = primary_group_for_player.get(&p_idx).copied();

        let (tier, starter_slot_label, shared_bench_home) = if assigned_starter == Some(p_idx) {
            if fam >= 10 {
                first_team_count += 1;
            }
            (SquadRoleTier::Starter, Some(spec.short_label), None)
        } else if let Some((_, other_spec)) = starter_meta {
            if other_spec.position_code == pos {
                if fam >= 10 {
                    first_team_count += 1;
                }
                (SquadRoleTier::CoStarter, Some(other_spec.short_label), None)
            } else {
                xi_shift_cover_count += 1;
                versatile_cover_count += 1;
                (
                    SquadRoleTier::VersatileCover,
                    Some(other_spec.short_label),
                    None,
                )
            }
        } else if primary_home == Some(pos) {
            if is_youth {
                youth_count += 1;
                (SquadRoleTier::BackupYouth, None, None)
            } else {
                first_team_count += 1;
                if first_team_count > ideal_max {
                    surplus_uids.push(p.uid);
                    (SquadRoleTier::Surplus, None, None)
                } else if rotation_assigned < max_rotations {
                    rotation_assigned += 1;
                    (SquadRoleTier::Rotation, None, None)
                } else {
                    (SquadRoleTier::BackupYouth, None, None)
                }
            }
        } else if !is_youth && fam >= 15 {
            // Accomplished/Natural bench player (NOT starting elsewhere!) who shares backup duty here
            shared_rotation_count += 1;
            versatile_cover_count += 1;
            (SquadRoleTier::SharedRotation, None, primary_home)
        } else {
            versatile_cover_count += 1;
            (SquadRoleTier::VersatileCover, None, primary_home)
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
            shared_bench_home,
            secondary_positions: p.other_strong_positions(pos),
            effective_score: eff,
        });
    }

    let starter = candidates
        .iter()
        .find(|c| c.tier == SquadRoleTier::Starter)
        .cloned();
    let rotation = candidates
        .iter()
        .find(|c| {
            matches!(
                c.tier,
                SquadRoleTier::Rotation | SquadRoleTier::SharedRotation
            )
        })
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
        shared_rotation_count,
        ideal_min,
        ideal_max,
        starter.as_ref(),
        rotation.as_ref(),
        &candidates,
        xi_median_ca,
    );

    let recommended_min_ca = xi_median_ca.map(|med| (med - 8).max(60));
    let (summary_en, summary_vi, action_en, action_vi) = build_slot_verdict_copy(
        status,
        pos,
        first_team_count,
        shared_rotation_count,
        ideal_min,
        ideal_max,
    );

    SlotDepthReport {
        spec,
        status,
        starter,
        rotation,
        candidates,
        first_team_count,
        shared_rotation_count,
        xi_shift_cover_count,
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
    shared_rotation_count: usize,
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
        if first_team_count + shared_rotation_count >= ideal_min {
            // Covered by accomplished bench player(s) sharing rotation with another slot!
            has_quality_gap = true;
            criteria.push(DepthCriterion {
                grade: CriterionGrade::Warn,
                label_en: "Squad Depth".into(),
                label_vi: "Quân số vị trí".into(),
                detail_en: format!(
                    "{first_team_count} dedicated + {shared_rotation_count} shared bench (target {ideal_min}–{ideal_max})"
                ),
                detail_vi: format!(
                    "{first_team_count} chuyên trách + {shared_rotation_count} dự bị đa năng (chuẩn {ideal_min}–{ideal_max})"
                ),
            });
        } else {
            has_shortage = true;
            criteria.push(DepthCriterion {
                grade: CriterionGrade::Fail,
                label_en: "Squad Depth".into(),
                label_vi: "Quân số vị trí".into(),
                detail_en: format!(
                    "{first_team_count} dedicated (target {ideal_min}–{ideal_max} for {}×{pos})",
                    spec.shared_group_size
                ),
                detail_vi: format!(
                    "{first_team_count} chuyên trách (cần {ideal_min}–{ideal_max} cho {}×{pos})",
                    spec.shared_group_size
                ),
            });
        }
    } else if first_team_count > ideal_max {
        has_surplus = true;
        let excess = first_team_count - ideal_max;
        criteria.push(DepthCriterion {
            grade: CriterionGrade::Warn,
            label_en: "Squad Depth".into(),
            label_vi: "Quân số vị trí".into(),
            detail_en: format!(
                "{first_team_count} dedicated (+{excess} over {ideal_min}–{ideal_max})"
            ),
            detail_vi: format!(
                "{first_team_count} chuyên trách (dư +{excess} so với {ideal_min}–{ideal_max})"
            ),
        });
    } else {
        criteria.push(DepthCriterion {
            grade: CriterionGrade::Pass,
            label_en: "Squad Depth".into(),
            label_vi: "Quân số vị trí".into(),
            detail_en: format!("{first_team_count} dedicated (meets {ideal_min}–{ideal_max})"),
            detail_vi: format!(
                "{first_team_count} chuyên trách (đạt chuẩn {ideal_min}–{ideal_max})"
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
                detail_en: format!("{} out of position (Fam {}/20)", st.name, st.familiarity),
                detail_vi: format!("{} đá trái sở trường (Quen {}/20)", st.name, st.familiarity),
            });
        }
        Some(st) => {
            let low_ca = matches!((st.ca, xi_median_ca), (Some(ca), Some(med)) if ca < med - 10);
            if low_ca || st.familiarity < 15 {
                has_quality_gap = true;
                let ca_note = match (st.ca, xi_median_ca) {
                    (Some(ca), Some(med)) => format!("CA {ca} vs XI {med}"),
                    _ => format!("Fam {}/20", st.familiarity),
                };
                criteria.push(DepthCriterion {
                    grade: CriterionGrade::Warn,
                    label_en: "Starter Quality".into(),
                    label_vi: "Chất lượng đá chính".into(),
                    detail_en: format!("Below XI standard ({ca_note}, Fam {}/20)", st.familiarity),
                    detail_vi: format!("Dưới chuẩn XI ({ca_note}, Quen {}/20)", st.familiarity),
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
        (Some(st), Some(rot))
            if matches!(
                rot.tier,
                SquadRoleTier::Rotation | SquadRoleTier::SharedRotation
            ) =>
        {
            let drop = match (st.ca, rot.ca) {
                (Some(s_ca), Some(r_ca)) => s_ca - r_ca,
                _ => 0,
            };
            let shared_note_en = rot
                .shared_bench_home
                .map_or(String::new(), |h| format!(" · shared w/{h}"));
            let shared_note_vi = rot
                .shared_bench_home
                .map_or(String::new(), |h| format!(" · chung {h}"));
            if drop > 22 {
                has_quality_gap = true;
                criteria.push(DepthCriterion {
                    grade: CriterionGrade::Warn,
                    label_en: "Rotation Drop-off".into(),
                    label_vi: "Chênh lệch xoay tua".into(),
                    detail_en: format!("{} (-{drop} CA{shared_note_en})", rot.name),
                    detail_vi: format!("{} (kém -{drop} CA{shared_note_vi})", rot.name),
                });
            } else {
                let rot_ca = rot.ca.map_or_else(|| "—".into(), |c| c.to_string());
                let grade = if rot.tier == SquadRoleTier::SharedRotation {
                    CriterionGrade::Warn
                } else {
                    CriterionGrade::Pass
                };
                criteria.push(DepthCriterion {
                    grade,
                    label_en: "Rotation Cover".into(),
                    label_vi: "Phương án xoay tua".into(),
                    detail_en: format!("{} (CA {rot_ca}, Δ{:+}{shared_note_en})", rot.name, -drop),
                    detail_vi: format!("{} (CA {rot_ca}, {:+}{shared_note_vi})", rot.name, -drop),
                });
            }
        }
        (_, Some(cover)) => {
            if !has_shortage {
                has_quality_gap = true;
            }
            let note = cover
                .starter_slot_label
                .map_or(String::new(), |s| format!(" · XI {s}"));
            criteria.push(DepthCriterion {
                grade: CriterionGrade::Warn,
                label_en: "Rotation Cover".into(),
                label_vi: "Phương án xoay tua".into(),
                detail_en: format!("Only XI-shift/emergency ({}{note})", cover.name),
                detail_vi: format!("Chỉ có đá chính vị trí khác ({}{note})", cover.name),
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
                detail_en: format!("Starter {}yo, no U24 high-PA heir", st.age.unwrap_or(31)),
                detail_vi: format!("Đá chính {}t, chưa có U24 kế thừa", st.age.unwrap_or(31)),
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
    shared_rotation_count: usize,
    ideal_min: usize,
    ideal_max: usize,
) -> (String, String, String, String) {
    match status {
        DepthStatus::Shortage => {
            let need = ideal_min.saturating_sub(first_team_count).max(1);
            (
                format!(
                    "Thin {pos} ({first_team_count}/{ideal_min}–{ideal_max} dedicated, no bench backup)."
                ),
                format!(
                    "Thiếu {pos} ({first_team_count}/{ideal_min}–{ideal_max} chuyên trách, chưa có dự bị thuần)."
                ),
                format!("Sign or promote {need} natural {pos}."),
                format!("Chiêu mộ hoặc đôn lên {need} cầu thủ {pos} thuần."),
            )
        }
        DepthStatus::Surplus => {
            let excess = first_team_count.saturating_sub(ideal_max);
            (
                format!(
                    "Overstocked {pos} ({first_team_count} vs {ideal_min}–{ideal_max} target)."
                ),
                format!("Thừa {pos} ({first_team_count} người, chuẩn {ideal_min}–{ideal_max})."),
                format!("Sell or loan {excess} lower-ranked {pos}."),
                format!("Nên bán hoặc cho mượn {excess} cầu thủ {pos} xếp dưới."),
            )
        }
        DepthStatus::QualityGap if first_team_count < ideal_min && shared_rotation_count > 0 => (
            format!(
                "Covered via {shared_rotation_count} shared bench cover, only {first_team_count} dedicated {pos}."
            ),
            format!(
                "Đang dùng chung {shared_rotation_count} dự bị đa năng (chỉ có {first_team_count} {pos} chuyên trách)."
            ),
            format!("Optional: add 1 specialist {pos} for congested fixtures."),
            format!("Có thể bổ sung thêm 1 {pos} thuần nếu đá lịch dày."),
        ),
        DepthStatus::QualityGap => (
            format!(
                "Quantity OK ({first_team_count}), but starter quality or rotation gap trails XI."
            ),
            format!(
                "Đủ số lượng ({first_team_count}), nhưng chất lượng đá chính/xoay tua chưa đạt chuẩn XI."
            ),
            format!("Scout a higher-CA natural {pos} upgrade or U23 heir."),
            format!("Nên tìm {pos} CA cao hơn mặt bằng XI hoặc U23 kế thừa."),
        ),
        DepthStatus::Optimal => (
            format!("Balanced {pos} ({first_team_count}, target {ideal_min}–{ideal_max})."),
            format!(
                "Đạt đầy đủ tiêu chí {pos} ({first_team_count}, chuẩn {ideal_min}–{ideal_max})."
            ),
            "No urgent transfer needed.".into(),
            "Chưa cần bổ sung gấp — duy trì thể lực & hợp đồng.".into(),
        ),
    }
}
