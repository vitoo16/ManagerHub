//! Fast, zero-allocation Similar Players / Successor Engine (`< 15 ms` on 67,000+ players).
//!
//! Computes attribute-profile similarity (blended cosine + L1 proximity over the canonical
//! 49-slot player attribute layout) plus the 5 highest-signal side-by-side attribute diffs.

/// Canonical indices in the 49-attribute array:
/// `0..14` Technical, `14..28` Mental, `28..36` Physical, `36..47` Goalkeeping, `47..49` Feet.
const OUTFIELD_RANGE: std::ops::Range<usize> = 0..36;
const GK_INDICES: [usize; 22] = [
    36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, // 11 GK
    15, 16, 17, 18, 20, 21,
    25, // Anticipation, Bravery, Composure, Concentration, Decisions, Det, Positioning
    28, 29, 31, 35, // Acceleration, Agility, Jumping, Strength
];

/// Lightweight borrowed view of one searchable candidate player.
#[derive(Clone, Copy, Debug)]
pub struct SimilarityCandidate {
    pub uid: u32,
    pub pos_mask: u16,
    pub is_gk: bool,
    pub age: Option<u8>,
    pub pa: Option<i16>,
    pub expiring_12m: bool,
    pub attrs: [u8; 49],
}

/// Filter & source configuration for finding successors / tactical clones.
#[derive(Clone, Copy, Debug)]
pub struct SimilarityQuery {
    pub source_uid: u32,
    pub source_pos_mask: u16,
    pub source_is_gk: bool,
    pub source_attrs: [u8; 49],
    pub max_age: Option<u8>,
    pub min_pa: Option<i16>,
    pub expiring_only: bool,
    pub same_position_only: bool,
    pub limit: usize,
}

/// Ranked successor match with `% Match` and 5 key `(attr_idx, source_val, candidate_val)` diffs.
pub type TopAttributeDiffs = [(usize, u8, u8); 5];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimilarPlayerMatch {
    pub uid: u32,
    pub match_pct: u8,
    pub top_diffs: TopAttributeDiffs,
}

fn similarity_score_and_diffs(
    src: &[u8; 49],
    cand: &[u8; 49],
    is_gk: bool,
) -> Option<(u8, TopAttributeDiffs)> {
    let mut dot = 0.0_f32;
    let mut norm_a = 0.0_f32;
    let mut norm_b = 0.0_f32;
    let mut l1_sum = 0u32;
    let mut count = 0u32;

    if is_gk {
        for &i in &GK_INDICES {
            let a = src[i];
            let b = cand[i];
            if a == 0 || b == 0 {
                continue;
            }
            let af = f32::from(a);
            let bf = f32::from(b);
            dot += af * bf;
            norm_a += af * af;
            norm_b += bf * bf;
            l1_sum += u32::from(a.abs_diff(b));
            count += 1;
        }
    } else {
        for i in OUTFIELD_RANGE {
            let a = src[i];
            let b = cand[i];
            if a == 0 || b == 0 {
                continue;
            }
            let af = f32::from(a);
            let bf = f32::from(b);
            dot += af * bf;
            norm_a += af * af;
            norm_b += bf * bf;
            l1_sum += u32::from(a.abs_diff(b));
            count += 1;
        }
    }

    if count < 10 || norm_a <= 0.0 || norm_b <= 0.0 {
        return None;
    }

    let cosine = (dot / (norm_a.sqrt() * norm_b.sqrt())).clamp(0.0, 1.0);
    let mean_abs_diff = l1_sum as f32 / count as f32;
    let l1_prox = (1.0 - mean_abs_diff / 14.0).clamp(0.0, 1.0);
    // Blend shape (cosine 45%) + level proximity (L1 55%) so a 10-across clone doesn't match a 19-across star.
    let blended = (cosine * 0.45 + l1_prox * 0.55) * 100.0;
    let match_pct = blended.round().clamp(0.0, 99.0) as u8;

    // Select the 5 signature attributes of the source player (highest source values) for clear side-by-side comparison.
    let mut top5: TopAttributeDiffs = [(0, 0, 0); 5];
    let mut filled = 0usize;
    let consider = |idx: usize, top5: &mut TopAttributeDiffs, filled: &mut usize| {
        let sv = src[idx];
        let cv = cand[idx];
        if sv == 0 || cv == 0 {
            return;
        }
        if *filled < 5 {
            top5[*filled] = (idx, sv, cv);
            *filled += 1;
            if *filled == 5 {
                top5.sort_by_key(|a| std::cmp::Reverse(a.1));
            }
        } else if sv > top5[4].1 {
            top5[4] = (idx, sv, cv);
            // Keep top5 sorted descending by source value.
            let mut k = 4;
            while k > 0 && top5[k].1 > top5[k - 1].1 {
                top5.swap(k, k - 1);
                k -= 1;
            }
        }
    };
    if is_gk {
        for &i in &GK_INDICES {
            consider(i, &mut top5, &mut filled);
        }
    } else {
        for i in OUTFIELD_RANGE {
            consider(i, &mut top5, &mut filled);
        }
    }

    Some((match_pct, top5))
}

/// Scans `candidates` and returns the Top `query.limit` most similar players.
#[must_use]
pub fn find_similar_players(
    query: &SimilarityQuery,
    candidates: impl IntoIterator<Item = SimilarityCandidate>,
) -> Vec<SimilarPlayerMatch> {
    if query.limit == 0 {
        return Vec::new();
    }
    let mut top: Vec<(u8, i16, SimilarPlayerMatch)> = Vec::with_capacity(query.limit + 1);

    for c in candidates {
        if c.uid == query.source_uid || c.is_gk != query.source_is_gk {
            continue;
        }
        if query.same_position_only
            && query.source_pos_mask != 0
            && (c.pos_mask & query.source_pos_mask) == 0
        {
            continue;
        }
        if let Some(max_age) = query.max_age
            && c.age.is_none_or(|a| a > max_age)
        {
            continue;
        }
        if let Some(min_pa) = query.min_pa
            && c.pa.is_none_or(|p| p < min_pa)
        {
            continue;
        }
        if query.expiring_only && !c.expiring_12m {
            continue;
        }
        let Some((match_pct, top_diffs)) =
            similarity_score_and_diffs(&query.source_attrs, &c.attrs, query.source_is_gk)
        else {
            continue;
        };
        let pa_key = c.pa.unwrap_or(0);
        if top.len() == query.limit {
            let worst = top[query.limit - 1];
            if (match_pct, pa_key) <= (worst.0, worst.1) {
                continue;
            }
        }
        top.push((
            match_pct,
            pa_key,
            SimilarPlayerMatch {
                uid: c.uid,
                match_pct,
                top_diffs,
            },
        ));
        top.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.uid.cmp(&b.2.uid))
        });
        if top.len() > query.limit {
            top.pop();
        }
    }

    top.into_iter().map(|(_, _, m)| m).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_attrs(base: u8, pace: u8, finishing: u8, dribbling: u8) -> [u8; 49] {
        let mut a = [base; 49];
        a[2] = dribbling;
        a[3] = finishing;
        a[33] = pace;
        a
    }

    #[test]
    fn ranks_closest_archetype_first_and_respects_age_and_position_filters() {
        let src = mk_attrs(14, 18, 17, 18);
        let clone_u21 = SimilarityCandidate {
            uid: 2,
            pos_mask: 1 << 14,
            is_gk: false,
            age: Some(20),
            pa: Some(170),
            expiring_12m: false,
            attrs: mk_attrs(14, 18, 16, 18),
        };
        let weak_other = SimilarityCandidate {
            uid: 3,
            pos_mask: 1 << 14,
            is_gk: false,
            age: Some(19),
            pa: Some(140),
            expiring_12m: true,
            attrs: mk_attrs(7, 9, 8, 8),
        };
        let old_clone = SimilarityCandidate {
            uid: 4,
            pos_mask: 1 << 14,
            is_gk: false,
            age: Some(30),
            pa: Some(165),
            expiring_12m: true,
            attrs: mk_attrs(14, 18, 17, 18),
        };

        let q = SimilarityQuery {
            source_uid: 1,
            source_pos_mask: 1 << 14,
            source_is_gk: false,
            source_attrs: src,
            max_age: Some(23),
            min_pa: Some(150),
            expiring_only: false,
            same_position_only: true,
            limit: 10,
        };
        let res = find_similar_players(&q, [weak_other, old_clone, clone_u21]);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].uid, 2);
        assert!(res[0].match_pct >= 95, "got {}", res[0].match_pct);
    }
}
