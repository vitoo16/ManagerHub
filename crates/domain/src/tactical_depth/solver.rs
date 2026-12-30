//! Exact Hungarian maximum-weight XI assignment and formation-fit ranker.

use super::formations::TacticalFormation;
use super::{FormationFitScore, SquadPlayerInput};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn familiarity_adjustment(fam: u8) -> i32 {
    if fam >= 18 {
        12
    } else if fam >= 15 {
        4
    } else if fam >= 10 {
        -8
    } else {
        -500
    }
}

pub(super) fn slot_ability_score(player: &SquadPlayerInput, pos_code: &str) -> i32 {
    let fam = player.fam(pos_code);
    let base_ca = i32::from(player.ca.unwrap_or(100));
    let pa_tiebreak = i32::from(player.pa.unwrap_or(0)) / 40;
    base_ca + familiarity_adjustment(fam) + pa_tiebreak
}

/// Exact Hungarian (Kuhn-Munkres) maximum-weight assignment for `n_slots` (<= 11)
/// matched uniquely to `n_players`. Returns `assigned[slot_idx] = Some(player_idx)`.
fn solve_exact_max_assignment(weights: &[Vec<i32>]) -> Vec<Option<usize>> {
    let n_rows = weights.len();
    if n_rows == 0 {
        return Vec::new();
    }
    let n_cols = weights[0].len();
    if n_cols == 0 {
        return vec![None; n_rows];
    }

    let dim = n_rows.max(n_cols);
    let max_w = weights
        .iter()
        .flat_map(|r| r.iter())
        .copied()
        .max()
        .unwrap_or(0);
    let dummy_cost = max_w.saturating_add(10_000);

    let cost = |r: usize, c: usize| -> i64 {
        if r < n_rows && c < n_cols {
            i64::from(max_w) - i64::from(weights[r][c])
        } else {
            i64::from(dummy_cost)
        }
    };

    let mut u = vec![0i64; dim + 1];
    let mut v = vec![0i64; dim + 1];
    let mut p = vec![0usize; dim + 1];
    let mut way = vec![0usize; dim + 1];

    for i in 1..=n_rows {
        p[0] = i;
        let mut j0 = 0usize;
        let mut minv = vec![i64::MAX / 4; dim + 1];
        let mut used = vec![false; dim + 1];
        loop {
            used[j0] = true;
            let i0 = p[j0];
            let mut delta = i64::MAX / 4;
            let mut j1 = 0usize;
            for j in 1..=dim {
                if !used[j] {
                    let cur = cost(i0 - 1, j - 1) - u[i0] - v[j];
                    if cur < minv[j] {
                        minv[j] = cur;
                        way[j] = j0;
                    }
                    if minv[j] < delta {
                        delta = minv[j];
                        j1 = j;
                    }
                }
            }
            for j in 0..=dim {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    minv[j] -= delta;
                }
            }
            j0 = j1;
            if p[j0] == 0 {
                break;
            }
        }
        loop {
            let j1 = way[j0];
            p[j0] = p[j1];
            j0 = j1;
            if j0 == 0 {
                break;
            }
        }
    }

    let mut assigned = vec![None; n_rows];
    for (j, &row) in p.iter().enumerate().skip(1) {
        if row >= 1 && row <= n_rows && j <= n_cols {
            assigned[row - 1] = Some(j - 1);
        }
    }
    assigned
}

/// Assign unique 11 starters for `formation`, honoring any user-pinned `(slot_id -> player_uid)`.
pub(super) fn assign_unique_starters(
    formation: TacticalFormation,
    players: &[SquadPlayerInput],
    pinned_starters: &BTreeMap<String, u32>,
) -> Vec<Option<usize>> {
    let slots = formation.slots();
    let mut assigned = vec![None; slots.len()];
    let mut used_players: BTreeSet<usize> = BTreeSet::new();

    for (slot_idx, spec) in slots.iter().enumerate() {
        if let Some(&pin_uid) = pinned_starters.get(spec.slot_id)
            && let Some(p_idx) = players.iter().position(|p| p.uid == pin_uid)
            && used_players.insert(p_idx)
        {
            assigned[slot_idx] = Some(p_idx);
        }
    }

    let open_slots: Vec<usize> = (0..slots.len())
        .filter(|&idx| assigned[idx].is_none())
        .collect();
    if open_slots.is_empty() {
        return assigned;
    }

    let mut candidate_indices: Vec<usize> = (0..players.len())
        .filter(|idx| !used_players.contains(idx))
        .collect();
    if candidate_indices.len() > 40 {
        let mut keep: BTreeSet<usize> = BTreeSet::new();
        for &s_idx in &open_slots {
            let pos = slots[s_idx].position_code;
            let mut ranked = candidate_indices.clone();
            ranked
                .sort_by_key(|&p_idx| std::cmp::Reverse(slot_ability_score(&players[p_idx], pos)));
            for &p_idx in ranked.iter().take(6) {
                keep.insert(p_idx);
            }
        }
        candidate_indices = keep.into_iter().collect();
    }

    if candidate_indices.is_empty() {
        return assigned;
    }

    let weights: Vec<Vec<i32>> = open_slots
        .iter()
        .map(|&s_idx| {
            let pos = slots[s_idx].position_code;
            candidate_indices
                .iter()
                .map(|&p_idx| slot_ability_score(&players[p_idx], pos))
                .collect()
        })
        .collect();

    let solved = solve_exact_max_assignment(&weights);
    for (local_row, mapped_col) in solved.into_iter().enumerate() {
        if let Some(col_idx) = mapped_col {
            assigned[open_slots[local_row]] = Some(candidate_indices[col_idx]);
        }
    }
    assigned
}

/// Evaluate all 8 canonical formations against the club's squad and return them ranked best-first.
#[must_use]
pub fn rank_formations_for_squad(players: &[SquadPlayerInput]) -> Vec<FormationFitScore> {
    let empty_pins = BTreeMap::new();
    let mut out: Vec<FormationFitScore> = TacticalFormation::ALL
        .iter()
        .map(|&formation| {
            let slots = formation.slots();
            let assigned = assign_unique_starters(formation, players, &empty_pins);
            let mut total_score = 0i32;
            let mut natural_starters = 0u8;
            let mut ca_sum = 0i32;
            let mut ca_count = 0i32;

            for (s_idx, p_opt) in assigned.into_iter().enumerate() {
                if let Some(p_idx) = p_opt {
                    let p = &players[p_idx];
                    let pos = slots[s_idx].position_code;
                    if p.fam(pos) >= 15 {
                        natural_starters = natural_starters.saturating_add(1);
                    }
                    total_score += slot_ability_score(p, pos);
                    if let Some(ca) = p.ca {
                        ca_sum += i32::from(ca);
                        ca_count += 1;
                    }
                } else {
                    total_score -= 600;
                }
            }

            let avg_xi_ca = (ca_count > 0).then_some((ca_sum / ca_count) as i16);
            FormationFitScore {
                formation,
                total_score,
                natural_starters,
                avg_xi_ca,
            }
        })
        .collect();

    out.sort_by(|a, b| {
        b.total_score
            .cmp(&a.total_score)
            .then_with(|| b.natural_starters.cmp(&a.natural_starters))
    });
    out
}
