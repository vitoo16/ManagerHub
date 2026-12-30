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
use managerhub_fm_live::{CandidatePlayer, ContractObservation, ObservedClub, RosterObservation};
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
    pub(super) staff_weak_count: usize,
}

pub(super) struct TargetFilter<'a> {
    pub(super) slot_pos: &'a str,
    pub(super) starter_fit: Option<u8>,
    pub(super) starter_ca: Option<i16>,
    pub(super) exclude_club_uid: Option<u32>,
    pub(super) max_value_gbp: Option<i32>,
    pub(super) u23_only: bool,
    pub(super) expiring_only: bool,
    pub(super) active_world: managerhub_fm_live::FootballWorld,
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

/// Rank upgrade candidates for a formation slot from the shared Scout index.
pub(super) fn rank_slot_upgrade_targets<'a>(
    rows: &'a [ScoutRow],
    filter: &TargetFilter<'_>,
) -> Vec<RankedUpgradeTarget<'a>> {
    let mask = slot_position_mask(filter.slot_pos);
    let mut ranked: Vec<RankedUpgradeTarget<'a>> = rows
        .iter()
        .filter(|r| r.world.available_in(filter.active_world))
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
    is_fm13: bool,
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
    let staff_weak_count =
        super::staff_advisor::audit_club_three_tier_staff(roster, club_uid, is_fm13)
            .total_weak_depts();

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
        staff_weak_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::live::scout_table::FootFilter;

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
            meta_score: None,
            meta_tier: None,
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
            world: managerhub_fm_live::FootballWorld::Men,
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
                active_world: managerhub_fm_live::FootballWorld::Men,
                limit: 10,
            },
        );
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].row.uid, 3);
        assert_eq!(res[0].fit_delta, Some(10));
        assert_eq!(res[0].ca_delta, Some(20));
    }
}
