//! Pure domain-driven analysis engine for the live Assistant Manager hub.
//!
//! Computes Best XI + internal backup depth, squad upgrade priorities, matchday
//! fitness/injury risks, expiring contracts & aging starter succession, U21 academy
//! gems, set-piece specialists, and 9-department coaching/scouting/medical audits
//! strictly from verified live FM2013 data (zero invented numbers, zero `unsafe`).

use crate::ui::live::club_modules::{
    SetPieceRoutineSummary, native_pos_to_exact_squad_slot, set_pieces_for_xi,
};
use crate::ui::live::contract_date_is_unset;
use crate::ui::live::scout_table::ScoutRow;
use chrono::{Months, NaiveDate};
use managerhub_domain::squad::{self, Formation, Optimizer, Plan};
use managerhub_fm_live::{
    CandidateKind, CandidatePlayer, ContractObservation, ObservedClub, RosterObservation,
    StaffAbilityAndRatings,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum GapSeverity {
    Critical,
    Watch,
    Solid,
}

#[derive(Clone, Debug)]
pub(super) struct SlotPlayerSummary {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) age: Option<u32>,
    pub(super) ca: Option<i16>,
    pub(super) pa: Option<i16>,
    pub(super) fit: u8,
}

#[derive(Clone, Debug)]
pub(super) struct XiDepthSlot {
    pub(super) slot_idx: usize,
    pub(super) slot_label: String,
    pub(super) position: String,
    pub(super) starter: Option<SlotPlayerSummary>,
    pub(super) backup: Option<SlotPlayerSummary>,
    pub(super) severity: GapSeverity,
    pub(super) reason_en: &'static str,
    pub(super) reason_vi: &'static str,
}

#[derive(Clone, Debug)]
pub(super) struct MatchdayRiskPlayer {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) best_pos: String,
    pub(super) cond_pct: u8,
    pub(super) morale: u8,
    pub(super) injury_text: Option<String>,
    pub(super) ban_count: u8,
}

#[derive(Clone, Debug)]
pub(super) struct ExpiringContractAlert {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) ca: Option<i16>,
    pub(super) expiry: NaiveDate,
    pub(super) weekly_wage: Option<i32>,
}

#[derive(Clone, Debug)]
pub(super) struct InternalSuccessor {
    pub(super) name: String,
    pub(super) age: u32,
    pub(super) pa: Option<i16>,
}

#[derive(Clone, Debug)]
pub(super) struct AgingStarterAlert {
    pub(super) slot_idx: usize,
    pub(super) position: String,
    pub(super) starter_name: String,
    pub(super) starter_age: u32,
    pub(super) successor: Option<InternalSuccessor>,
}

#[derive(Clone, Debug)]
pub(super) struct AcademyGem {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) age: u32,
    pub(super) best_pos: String,
    pub(super) ca: i16,
    pub(super) pa: i16,
    pub(super) headroom: i16,
}

#[derive(Clone, Debug)]
pub(super) struct StaffDepartmentAudit {
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) id: &'static str,
    pub(super) label_en: &'static str,
    pub(super) label_vi: &'static str,
    pub(super) peak_rating: u8,
    pub(super) stars_x10: u8,
    pub(super) specialist_uid: Option<u32>,
    pub(super) specialist_name: Option<String>,
    pub(super) weak: bool,
}

#[derive(Clone, Debug)]
pub(super) struct ClubStaffRow {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) is_human: bool,
    pub(super) ca: Option<i16>,
    pub(super) pa: Option<i16>,
    pub(super) best_dept_en: &'static str,
    pub(super) best_dept_vi: &'static str,
    pub(super) best_score: u8,
}

#[derive(Clone)]
pub(super) struct ClubAssistantReport {
    pub(super) club_uid: u32,
    pub(super) club_name: String,
    pub(super) formation: Formation,
    pub(super) transfer_budget_gbp: Option<i32>,
    pub(super) wage_budget_gbp: Option<i32>,
    pub(super) wage_used_gbp: Option<i32>,
    pub(super) avg_xi_fit: u8,
    pub(super) avg_xi_ca: u16,
    pub(super) weak_slot_count: usize,
    pub(super) slots: Vec<XiDepthSlot>,
    pub(super) priority_upgrades: Vec<usize>,
    pub(super) injured: Vec<MatchdayRiskPlayer>,
    pub(super) fitness_risks: Vec<MatchdayRiskPlayer>,
    pub(super) expiring: Vec<ExpiringContractAlert>,
    pub(super) aging_starters: Vec<AgingStarterAlert>,
    pub(super) academy_gems: Vec<AcademyGem>,
    pub(super) set_pieces: Vec<SetPieceRoutineSummary>,
    pub(super) staff_departments: Vec<StaffDepartmentAudit>,
    pub(super) club_staff: Vec<ClubStaffRow>,
}

pub(super) struct TargetFilter<'a> {
    pub(super) slot_pos: &'a str,
    pub(super) starter_fit: Option<u8>,
    pub(super) starter_ca: Option<i16>,
    pub(super) exclude_club_uid: Option<u32>,
    pub(super) max_value_gbp: Option<i32>,
    pub(super) u23_only: bool,
    pub(super) expiring_only: bool,
    pub(super) limit: usize,
}

pub(super) struct RankedUpgradeTarget<'a> {
    pub(super) row: &'a ScoutRow,
    pub(super) fit_delta: Option<i16>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) ca_delta: Option<i16>,
}

struct PreliminarySlot {
    idx: usize,
    label: String,
    pos: String,
    starter: Option<SlotPlayerSummary>,
    backup: Option<SlotPlayerSummary>,
}

/// Bitmask mapping canonical squad formation slot codes to `ScoutRow::pos_mask` bits.
pub(super) fn slot_position_mask(slot_pos: &str) -> u16 {
    match slot_pos {
        "GK" => 1 << 0,
        "LB" => (1 << 2) | (1 << 5),
        "CB" => 1 << 3,
        "RB" => (1 << 4) | (1 << 6),
        "DM" => 1 << 7,
        "CM" => 1 << 9,
        "AM" => 1 << 12,
        "LW" => (1 << 11) | (1 << 8),
        "RW" => (1 << 13) | (1 << 10),
        "ST" => 1 << 14,
        _ => 0,
    }
}

pub(super) fn classify_slot_gap(
    starter: Option<&SlotPlayerSummary>,
    backup: Option<&SlotPlayerSummary>,
    avg_fit: u8,
) -> (GapSeverity, &'static str, &'static str) {
    let Some(st) = starter else {
        return (
            GapSeverity::Critical,
            "No natural starter",
            "Thiếu cầu thủ đá chính đúng vị trí",
        );
    };
    if backup.is_none() {
        return (
            GapSeverity::Critical,
            "No natural backup cover",
            "Không có phương án dự bị đúng vị trí",
        );
    }
    if st.fit.saturating_add(5) < avg_fit {
        return (
            GapSeverity::Critical,
            "Starter well below XI average",
            "Đá chính yếu hơn mặt bằng đội hình",
        );
    }
    if st.fit.saturating_add(2) < avg_fit {
        return (
            GapSeverity::Watch,
            "Upgrade opportunity",
            "Có thể nâng cấp chất lượng",
        );
    }
    if st.age.is_some_and(|a| a >= 31) {
        return (
            GapSeverity::Watch,
            "Aging starter (plan succession)",
            "Trụ cột lớn tuổi (cần kế cận)",
        );
    }
    (GapSeverity::Solid, "Well covered", "Ổn định & có dự bị")
}

/// Evaluates all 9 coaching/scouting/medical departments from live club staff ratings.
pub(super) fn audit_staff_departments(
    staff: &[(u32, String, bool, StaffAbilityAndRatings)],
) -> (Vec<StaffDepartmentAudit>, Vec<ClubStaffRow>) {
    type DeptSpec = (
        &'static str,
        &'static str,
        &'static str,
        fn(&StaffAbilityAndRatings) -> u8,
    );
    const DEPTS: [DeptSpec; 9] = [
        ("attacking", "Attacking", "Tấn công", |r| {
            ((u16::from(r.attacking) * 2 + u16::from(r.tactical)) / 3) as u8
        }),
        ("defending", "Defending", "Phòng ngự", |r| {
            ((u16::from(r.defending) * 2 + u16::from(r.tactical)) / 3) as u8
        }),
        ("tactics", "Tactics", "Chiến thuật", |r| {
            ((u16::from(r.tactical) + u16::from(r.tactical_knowledge)) / 2) as u8
        }),
        (
            "ball_control",
            "Technical / Ball Control",
            "Kỹ thuật & Kiểm soát",
            |r| ((u16::from(r.technical) * 2 + u16::from(r.mental)) / 3) as u8,
        ),
        (
            "fitness",
            "Strength & Aerobic",
            "Thể lực & Sức bền",
            |r| r.fitness,
        ),
        (
            "goalkeeping",
            "Goalkeeping",
            "Huấn luyện Thủ môn",
            |r| r.goalkeepers,
        ),
        ("youth", "Youth Development", "Đào tạo trẻ", |r| {
            ((u16::from(r.working_with_youngsters) * 2 + u16::from(r.player_coaching)) / 3) as u8
        }),
        (
            "scouting",
            "Scouting (JPA / JPP)",
            "Tuyển trạch (JPA / JPP)",
            |r| {
                ((u16::from(r.judging_player_ability) + u16::from(r.judging_player_potential)) / 2)
                    as u8
            },
        ),
        (
            "medical",
            "Medical / Physiotherapy",
            "Y tế & Hồi phục",
            |r| r.physiotherapy,
        ),
    ];

    let mut departments = Vec::with_capacity(DEPTS.len());
    for (id, label_en, label_vi, score_fn) in DEPTS {
        let mut best: Option<(u32, String, u8)> = None;
        for (uid, name, _, ratings) in staff {
            let s = score_fn(ratings).min(20);
            if best.as_ref().is_none_or(|b| s > b.2) {
                best = Some((*uid, name.clone(), s));
            }
        }
        let peak_rating = best.as_ref().map_or(0, |b| b.2);
        // Transparent linear mapping: 20 -> 5.0 stars (50), 12 -> 3.0 stars (30), 4 -> 1.0 star (10)
        let stars_x10 = ((u16::from(peak_rating) * 50) / 20).clamp(0, 50) as u8;
        departments.push(StaffDepartmentAudit {
            id,
            label_en,
            label_vi,
            peak_rating,
            stars_x10,
            specialist_uid: best.as_ref().map(|b| b.0),
            specialist_name: best.map(|b| b.1),
            weak: peak_rating < 13,
        });
    }

    let mut rows: Vec<ClubStaffRow> = staff
        .iter()
        .map(|(uid, name, is_human, r)| {
            let mut best_en = DEPTS[0].1;
            let mut best_vi = DEPTS[0].2;
            let mut best_score = 0u8;
            for (_, en, vi, score_fn) in DEPTS {
                let s = score_fn(r).min(20);
                if s > best_score {
                    best_score = s;
                    best_en = en;
                    best_vi = vi;
                }
            }
            ClubStaffRow {
                uid: *uid,
                name: name.clone(),
                is_human: *is_human,
                ca: (r.current_ability > 0).then_some(r.current_ability),
                pa: (r.potential_ability > 0).then_some(r.potential_ability),
                best_dept_en: best_en,
                best_dept_vi: best_vi,
                best_score,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.best_score
            .cmp(&a.best_score)
            .then_with(|| b.ca.cmp(&a.ca))
            .then_with(|| a.name.cmp(&b.name))
    });
    (departments, rows)
}

/// Rank upgrade candidates for a formation slot from the shared Scout index.
pub(super) fn rank_slot_upgrade_targets<'a>(
    rows: &'a [ScoutRow],
    filter: &TargetFilter<'_>,
) -> Vec<RankedUpgradeTarget<'a>> {
    let mask = slot_position_mask(filter.slot_pos);
    let mut ranked: Vec<RankedUpgradeTarget<'a>> = rows
        .iter()
        .filter(|r| mask == 0 || (r.pos_mask & mask) != 0)
        .filter(|r| {
            filter
                .exclude_club_uid
                .is_none_or(|ex| r.club_uid != Some(ex))
        })
        .filter(|r| {
            filter
                .max_value_gbp
                .is_none_or(|max_v| r.value_gbp.is_some_and(|v| v <= max_v))
        })
        .filter(|r| !filter.u23_only || r.age.is_some_and(|a| a <= 23))
        .filter(|r| !filter.expiring_only || r.expiring_within_12m)
        .filter(|r| r.best_fit.is_some() || r.ca.is_some())
        .map(|row| RankedUpgradeTarget {
            row,
            fit_delta: row
                .best_fit
                .zip(filter.starter_fit)
                .map(|(cand, cur)| i16::from(cand) - i16::from(cur)),
            ca_delta: row.ca.zip(filter.starter_ca).map(|(cand, cur)| cand - cur),
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.row
            .best_fit
            .cmp(&a.row.best_fit)
            .then_with(|| b.row.pa.cmp(&a.row.pa))
            .then_with(|| b.row.ca.cmp(&a.row.ca))
            .then_with(|| b.row.bargain_score.cmp(&a.row.bargain_score))
            .then_with(|| a.row.uid.cmp(&b.row.uid))
    });
    ranked.truncate(filter.limit);
    ranked
}

/// Build the complete live Assistant Manager report for `club_uid` from freshly projected squad rows.
pub(super) fn build_assistant_report(
    roster: &RosterObservation,
    club: &ObservedClub,
    squad_players: &[CandidatePlayer],
    formation: Formation,
    game_date: NaiveDate,
) -> ClubAssistantReport {
    let club_uid = club.club().uid();
    let club_name = club.club().name().to_owned();
    let finance = club.details().and_then(|d| d.finance);
    let cutoff_12m = game_date
        .checked_add_months(Months::new(12))
        .unwrap_or(game_date);

    let plan = Plan {
        formation,
        locked_slots: BTreeMap::new(),
        excluded_player_ids: Vec::new(),
    };
    let mut optimizer = Optimizer::new(&plan);
    let mut by_uid: BTreeMap<u32, &CandidatePlayer> = BTreeMap::new();
    let mut player_attrs: BTreeMap<u32, BTreeMap<&str, u8>> = BTreeMap::new();
    let mut player_positions: BTreeMap<u32, BTreeSet<&str>> = BTreeMap::new();

    for p in squad_players {
        by_uid.insert(p.uid(), p);
        let Some((ratings, familiarity)) = roster.ratings_for(p).zip(roster.familiarity_for(p))
        else {
            continue;
        };
        let attrs: BTreeMap<&str, u8> = ratings
            .filter(|(_, v)| (1..=20).contains(v))
            .map(|(d, v)| (d.key(), v))
            .collect();
        let positions: BTreeSet<&str> = familiarity
            .filter(|(_, v)| *v >= 15)
            .filter_map(|(d, _)| native_pos_to_exact_squad_slot(d.native_code()))
            .collect();
        optimizer.add(p.uid().to_string(), p.name(), &positions, |k| {
            attrs.get(k).copied()
        });
        player_attrs.insert(p.uid(), attrs);
        player_positions.insert(p.uid(), positions);
    }

    let solution = optimizer.finish();
    let starter_uids: BTreeSet<u32> = solution
        .lineup
        .iter()
        .filter_map(|a| a.player_id.parse::<u32>().ok())
        .collect();

    let summarize = |uid: u32, fit: u8| -> Option<SlotPlayerSummary> {
        let p = by_uid.get(&uid)?;
        let ev = p.editor_values();
        let ab = ev.and_then(|e| e.ability());
        Some(SlotPlayerSummary {
            uid,
            name: p.name().to_owned(),
            age: ev.and_then(|e| e.calendar_age(game_date)),
            ca: ab.map(|a| a.current_ability),
            pa: ab.map(|a| a.potential_ability),
            fit,
        })
    };

    let form_slots = squad::slots(formation);
    let mut starter_fits = Vec::new();
    let mut starter_cas = Vec::new();
    let mut preliminary: Vec<PreliminarySlot> = Vec::with_capacity(form_slots.len());

    for (idx, slot) in form_slots.iter().enumerate() {
        let assignment = solution.lineup.iter().find(|a| a.slot.id == slot.id);
        let starter = assignment.and_then(|a| {
            let uid = a.player_id.parse::<u32>().ok()?;
            starter_fits.push(u16::from(a.role_score));
            let summary = summarize(uid, a.role_score)?;
            if let Some(ca) = summary.ca.filter(|&c| c > 0) {
                starter_cas.push(u32::from(ca as u16));
            }
            Some(summary)
        });

        // Find best internal non-starter cover at this exact formation slot.
        let mut best_backup: Option<SlotPlayerSummary> = None;
        for (&uid, positions) in &player_positions {
            if starter_uids.contains(&uid) || !positions.contains(slot.position.as_str()) {
                continue;
            }
            let Some(attrs) = player_attrs.get(&uid) else {
                continue;
            };
            let Some(p) = by_uid.get(&uid) else {
                continue;
            };
            if let Some(cand) = squad::candidate(slot, uid.to_string(), p.name(), positions, |k| {
                attrs.get(k).copied()
            }) && best_backup.as_ref().is_none_or(|b| cand.score > b.fit)
            {
                best_backup = summarize(uid, cand.score);
            }
        }

        preliminary.push(PreliminarySlot {
            idx,
            label: slot.label().to_owned(),
            pos: slot.position.clone(),
            starter,
            backup: best_backup,
        });
    }

    let avg_xi_fit = if starter_fits.is_empty() {
        0
    } else {
        (starter_fits.iter().sum::<u16>() / starter_fits.len() as u16) as u8
    };
    let avg_xi_ca = if starter_cas.is_empty() {
        0
    } else {
        (starter_cas.iter().sum::<u32>() / starter_cas.len() as u32) as u16
    };

    let mut slots = Vec::with_capacity(preliminary.len());
    for p in preliminary {
        let (severity, reason_en, reason_vi) =
            classify_slot_gap(p.starter.as_ref(), p.backup.as_ref(), avg_xi_fit);
        slots.push(XiDepthSlot {
            slot_idx: p.idx,
            slot_label: p.label,
            position: p.pos,
            starter: p.starter,
            backup: p.backup,
            severity,
            reason_en,
            reason_vi,
        });
    }

    let weak_slot_count = slots
        .iter()
        .filter(|s| s.severity != GapSeverity::Solid)
        .count();

    let mut priority_upgrades: Vec<usize> = (0..slots.len()).collect();
    priority_upgrades.sort_by(|&a, &b| {
        slots[a]
            .severity
            .cmp(&slots[b].severity)
            .then_with(|| {
                let fa = slots[a].starter.as_ref().map_or(0, |s| s.fit);
                let fb = slots[b].starter.as_ref().map_or(0, |s| s.fit);
                fa.cmp(&fb)
            })
            .then_with(|| a.cmp(&b))
    });
    priority_upgrades.retain(|&i| slots[i].severity != GapSeverity::Solid);
    if priority_upgrades.is_empty() && !slots.is_empty() {
        // Even in a strong squad, highlight the 2 lowest-fit XI positions as upgrade targets.
        let mut by_fit: Vec<usize> = (0..slots.len()).collect();
        by_fit.sort_by_key(|&i| slots[i].starter.as_ref().map_or(0, |s| s.fit));
        priority_upgrades = by_fit.into_iter().take(2).collect();
    } else {
        priority_upgrades.truncate(4);
    }

    // Matchday risks, expiring contracts, U21 gems
    let mut injured = Vec::new();
    let mut fitness_risks = Vec::new();
    let mut expiring = Vec::new();
    let mut academy_gems = Vec::new();

    for p in squad_players {
        let ev = p.editor_values();
        let best_pos = roster
            .familiarity_for(p)
            .and_then(|iter| iter.max_by_key(|(_, v)| *v))
            .map(|(d, _)| d.native_code().to_owned())
            .unwrap_or_else(|| "—".to_owned());

        if let Some(d) = ev.and_then(|e| e.dynamic()) {
            let cond_pct = (d.condition_x100.clamp(0, 10_000) / 100) as u8;
            let active_inj = ev
                .map(|e| e.active_injuries())
                .into_iter()
                .flatten()
                .find(|inj| !inj.is_recovered());
            if let Some(inj) = active_inj {
                injured.push(MatchdayRiskPlayer {
                    uid: p.uid(),
                    name: p.name().to_owned(),
                    best_pos: best_pos.clone(),
                    cond_pct,
                    morale: d.morale,
                    injury_text: Some(format!(
                        "{} ({}–{}d)",
                        inj.name,
                        inj.minimum_days.max(0),
                        inj.extra_days.max(inj.minimum_days).max(0)
                    )),
                    ban_count: d.ban_count,
                });
            } else if d.injury_count > 0 {
                injured.push(MatchdayRiskPlayer {
                    uid: p.uid(),
                    name: p.name().to_owned(),
                    best_pos: best_pos.clone(),
                    cond_pct,
                    morale: d.morale,
                    injury_text: Some(format!("{} inj", d.injury_count)),
                    ban_count: d.ban_count,
                });
            } else if cond_pct < 85 || d.morale <= 8 || d.ban_count > 0 {
                fitness_risks.push(MatchdayRiskPlayer {
                    uid: p.uid(),
                    name: p.name().to_owned(),
                    best_pos: best_pos.clone(),
                    cond_pct,
                    morale: d.morale,
                    injury_text: None,
                    ban_count: d.ban_count,
                });
            }
        }

        let age = ev.and_then(|e| e.calendar_age(game_date));
        let ab = ev.and_then(|e| e.ability());
        if let Some(ContractObservation::Observed(rows)) = ev.map(|e| e.contracts())
            && let Some(c) = rows.first()
            && let Some(exp) = c
                .expiry_date()
                .filter(|d| !contract_date_is_unset(*d) && *d <= cutoff_12m)
        {
            expiring.push(ExpiringContractAlert {
                uid: p.uid(),
                name: p.name().to_owned(),
                ca: ab.map(|a| a.current_ability),
                expiry: exp,
                weekly_wage: c.weekly_wage_gbp(),
            });
        }

        if let (Some(a), Some(ability)) = (age, ab)
            && a <= 21
            && ability.potential_ability > 0
        {
            academy_gems.push(AcademyGem {
                uid: p.uid(),
                name: p.name().to_owned(),
                age: a,
                best_pos,
                ca: ability.current_ability,
                pa: ability.potential_ability,
                headroom: (ability.potential_ability - ability.current_ability).max(0),
            });
        }
    }

    fitness_risks.sort_by(|a, b| {
        a.cond_pct
            .cmp(&b.cond_pct)
            .then_with(|| a.morale.cmp(&b.morale))
    });
    expiring.sort_by(|a, b| b.ca.cmp(&a.ca).then_with(|| a.expiry.cmp(&b.expiry)));
    academy_gems.sort_by(|a, b| b.pa.cmp(&a.pa).then_with(|| b.headroom.cmp(&a.headroom)));
    academy_gems.truncate(6);

    // Pair aging starters (>= 31) with best internal U23 successor at same slot position.
    let mut aging_starters = Vec::new();
    for s in &slots {
        let Some(st) = &s.starter else {
            continue;
        };
        let Some(age) = st.age.filter(|&a| a >= 31) else {
            continue;
        };
        let successor = squad_players
            .iter()
            .filter(|p| p.uid() != st.uid)
            .filter(|p| {
                player_positions
                    .get(&p.uid())
                    .is_some_and(|set| set.contains(s.position.as_str()))
            })
            .filter_map(|p| {
                let ev = p.editor_values()?;
                let p_age = ev.calendar_age(game_date)?;
                if p_age > 23 {
                    return None;
                }
                let ab = ev.ability();
                Some((
                    ab.map(|x| x.potential_ability),
                    ab.map(|x| x.current_ability),
                    InternalSuccessor {
                        name: p.name().to_owned(),
                        age: p_age,
                        pa: ab.map(|x| x.potential_ability),
                    },
                ))
            })
            .max_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)))
            .map(|(_, _, succ)| succ);
        aging_starters.push(AgingStarterAlert {
            slot_idx: s.slot_idx,
            position: s.position.clone(),
            starter_name: st.name.clone(),
            starter_age: age,
            successor,
        });
    }

    let set_pieces = set_pieces_for_xi(roster, &solution, |uid| by_uid.get(&uid).copied());

    // Collect club staff (human managers + standalone staff + dual PlayerStaff at club_uid).
    let mut staff_seen = BTreeSet::new();
    let mut club_staff_inputs: Vec<(u32, String, bool, StaffAbilityAndRatings)> = Vec::new();
    for h in roster.human_managers() {
        if h.club().is_some_and(|c| c.club().uid() == club_uid)
            && let Some(r) = roster.staff(h.uid()).and_then(|f| f.ability_and_ratings())
            && staff_seen.insert(h.uid())
        {
            club_staff_inputs.push((h.uid(), h.name().to_owned(), true, r));
        }
    }
    for s in roster.standalone_staff() {
        if s.club().is_some_and(|c| c.club().uid() == club_uid)
            && let Some(r) = roster.staff(s.uid()).and_then(|f| f.ability_and_ratings())
            && staff_seen.insert(s.uid())
        {
            club_staff_inputs.push((s.uid(), s.name().to_owned(), false, r));
        }
    }
    for p in roster.players() {
        if p.kind() == CandidateKind::PlayerStaff
            && p.club().is_some_and(|c| c.club().uid() == club_uid)
            && let Some(facet) = roster.staff(p.uid())
            && let Some(r) = facet.ability_and_ratings()
            && staff_seen.insert(p.uid())
        {
            club_staff_inputs.push((p.uid(), p.name().to_owned(), false, r));
        }
    }
    let (staff_departments, club_staff) = audit_staff_departments(&club_staff_inputs);

    ClubAssistantReport {
        club_uid,
        club_name,
        formation,
        transfer_budget_gbp: finance.map(|f| f.remaining_transfer_budget_gbp),
        wage_budget_gbp: finance.map(|f| f.weekly_wage_budget_gbp),
        wage_used_gbp: finance.map(|f| f.weekly_wage_used_gbp),
        avg_xi_fit,
        avg_xi_ca,
        weak_slot_count,
        slots,
        priority_upgrades,
        injured,
        fitness_risks,
        expiring,
        aging_starters,
        academy_gems,
        set_pieces,
        staff_departments,
        club_staff,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::live::scout_table::FootFilter;

    fn sample_ratings(att: u8, def: u8, phy: u8, gk: u8) -> StaffAbilityAndRatings {
        StaffAbilityAndRatings {
            current_ability: 140,
            potential_ability: 155,
            home_reputation: 5000,
            current_reputation: 5000,
            world_reputation: 4000,
            attacking: att,
            defending: def,
            fitness: 15,
            goalkeepers: gk,
            man_management: 14,
            mental: 14,
            player_coaching: 14,
            tactical: 15,
            technical: 16,
            working_with_youngsters: 17,
            adaptability: 13,
            determination: 16,
            judging_player_ability: 15,
            judging_player_potential: 16,
            level_of_discipline: 15,
            motivating: 16,
            physiotherapy: phy,
            tactical_knowledge: 15,
        }
    }

    #[test]
    fn gap_severity_flags_missing_cover_and_below_average_fit() {
        let starter = SlotPlayerSummary {
            uid: 1,
            name: "Starter".into(),
            age: Some(25),
            ca: Some(120),
            pa: Some(130),
            fit: 68,
        };
        let backup = SlotPlayerSummary {
            uid: 2,
            name: "Backup".into(),
            age: Some(22),
            ca: Some(105),
            pa: Some(125),
            fit: 60,
        };
        assert_eq!(
            classify_slot_gap(Some(&starter), None, 68).0,
            GapSeverity::Critical
        );
        assert_eq!(
            classify_slot_gap(Some(&starter), Some(&backup), 75).0,
            GapSeverity::Critical
        );
        assert_eq!(
            classify_slot_gap(Some(&starter), Some(&backup), 68).0,
            GapSeverity::Solid
        );
        let aging = SlotPlayerSummary {
            age: Some(33),
            ..starter
        };
        assert_eq!(
            classify_slot_gap(Some(&aging), Some(&backup), 68).0,
            GapSeverity::Watch
        );
    }

    #[test]
    fn staff_department_audit_ranks_all_nine_departments_from_live_ratings() {
        let staff = vec![
            (
                10,
                "Attack Coach".into(),
                false,
                sample_ratings(19, 8, 5, 4),
            ),
            (11, "Head Physio".into(), false, sample_ratings(5, 6, 19, 3)),
        ];
        let (depts, rows) = audit_staff_departments(&staff);
        assert_eq!(depts.len(), 9);
        let att = depts.iter().find(|d| d.id == "attacking").unwrap();
        assert_eq!(att.specialist_uid, Some(10));
        assert!(!att.weak);
        let med = depts.iter().find(|d| d.id == "medical").unwrap();
        assert_eq!(med.specialist_uid, Some(11));
        assert_eq!(med.peak_rating, 19);
        let gk = depts.iter().find(|d| d.id == "goalkeeping").unwrap();
        assert!(gk.weak);
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn target_upgrade_ranking_filters_budget_age_and_club_and_computes_deltas() {
        let mk = |uid: u32, club_uid: u32, pos_mask: u16, age: u8, fit: u8, val: i32| ScoutRow {
            uid,
            name: format!("Player {uid}"),
            name_lower: format!("player {uid}"),
            club_uid: Some(club_uid),
            club: "Club".into(),
            club_lower: "club".into(),
            best_pos: "MC".into(),
            best_pos_rank: 9,
            pos_mask,
            pos_natural_mask: pos_mask,
            best_role_label: "Playmaker".into(),
            best_role_duty: "Playmaker (S)".into(),
            best_fit: Some(fit),
            bargain_score: 70,
            pro_mentality: true,
            foot: FootFilter::Right,
            age: Some(age),
            ca: Some(135),
            pa: Some(165),
            value_gbp: Some(val),
            weekly_wage_gbp: Some(15_000),
            cond_pct: Some(100),
            goals: 4,
            assists: 6,
            avg_x100: Some(720),
            expiring_within_12m: uid == 3,
            contract_months_left: if uid == 3 { Some(8) } else { Some(36) },
            is_free_agent: false,
            squad_status: Some(2),
            attrs: [14; 49],
            ppm_mask: 0,
        };
        let rows = vec![
            mk(1, 732, 1 << 9, 21, 78, 2_000_000), // own club -> excluded
            mk(2, 600, 1 << 9, 28, 80, 1_500_000), // too old for u23
            mk(3, 601, 1 << 9, 20, 74, 3_000_000), // passes all
            mk(4, 602, 1 << 9, 19, 76, 9_000_000), // over budget
        ];
        let res = rank_slot_upgrade_targets(
            &rows,
            &TargetFilter {
                slot_pos: "CM",
                starter_fit: Some(64),
                starter_ca: Some(115),
                exclude_club_uid: Some(732),
                max_value_gbp: Some(4_000_000),
                u23_only: true,
                expiring_only: false,
                limit: 10,
            },
        );
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].row.uid, 3);
        assert_eq!(res[0].fit_delta, Some(10));
        assert_eq!(res[0].ca_delta, Some(20));
    }
}
