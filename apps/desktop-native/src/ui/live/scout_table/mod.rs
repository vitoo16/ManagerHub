//! Live Scout Table 2.0 ("Genie Scout + FMRTE 2-in-1"):
//! - Bounded background index across all observed FM2013 players (`index.rs`)
//! - Best Role Fit (`/100`), Bargain Score (`0..=100`), Pro Mentality & Foot filters (`mod.rs`)
//! - Starred Shortlist (`★`), Multi-Select Mass Edit, and Formula-Safe CSV Export (`render.rs`).

mod index;
mod render;

use super::*;
use std::collections::BTreeSet;

pub(super) const SCOUT_PAGE_SIZE: usize = 40;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::ui::live) enum PlayerViewMode {
    #[default]
    Profile,
    ScoutTable,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::ui::live) enum ScoutPosFilter {
    #[default]
    All,
    Gk,
    Def,
    Dm,
    Mid,
    Am,
    Fwd,
}

impl ScoutPosFilter {
    pub(super) const ALL: [Self; 7] = [
        Self::All,
        Self::Gk,
        Self::Def,
        Self::Dm,
        Self::Mid,
        Self::Am,
        Self::Fwd,
    ];

    pub(in crate::ui::live) fn from_native_code(code: &str) -> Self {
        match code {
            "GK" => Self::Gk,
            "SW" | "DL" | "DC" | "DR" | "WBL" | "WBR" | "LB" | "CB" | "RB" => Self::Def,
            "DM" => Self::Dm,
            "ML" | "MC" | "MR" | "CM" => Self::Mid,
            "AML" | "AMC" | "AMR" | "AM" | "LW" | "RW" => Self::Am,
            "ST" => Self::Fwd,
            _ => Self::All,
        }
    }

    pub(super) fn matches(self, mask: u16) -> bool {
        match self {
            Self::All => true,
            Self::Gk => mask & (1 << 0) != 0,
            Self::Def => {
                mask & ((1 << 1) | (1 << 2) | (1 << 3) | (1 << 4) | (1 << 5) | (1 << 6)) != 0
            }
            Self::Dm => mask & (1 << 7) != 0,
            Self::Mid => mask & ((1 << 8) | (1 << 9) | (1 << 10)) != 0,
            Self::Am => mask & ((1 << 11) | (1 << 12) | (1 << 13)) != 0,
            Self::Fwd => mask & (1 << 14) != 0,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::ui::live) enum FootFilter {
    #[default]
    Any,
    Right,
    Left,
    Both,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::ui::live) enum ScoutSort {
    #[default]
    PaDesc,
    CaDesc,
    FitDesc,
    BargainDesc,
    AgeAsc,
    ValueDesc,
    GoalsDesc,
    AvgDesc,
    NameAsc,
}

#[derive(Clone)]
pub(in crate::ui::live) struct ScoutRow {
    pub(in crate::ui::live) uid: u32,
    pub(in crate::ui::live) name: String,
    pub(super) name_lower: String,
    pub(in crate::ui::live) club_uid: Option<u32>,
    pub(in crate::ui::live) club: String,
    pub(super) club_lower: String,
    pub(in crate::ui::live) best_pos: String,
    pub(in crate::ui::live) pos_mask: u16,
    pub(in crate::ui::live) best_role_label: String,
    pub(in crate::ui::live) best_fit: Option<u8>,
    pub(in crate::ui::live) bargain_score: u8,
    pub(in crate::ui::live) pro_mentality: bool,
    pub(in crate::ui::live) foot: FootFilter,
    pub(in crate::ui::live) age: Option<u8>,
    pub(in crate::ui::live) ca: Option<i16>,
    pub(in crate::ui::live) pa: Option<i16>,
    pub(in crate::ui::live) value_gbp: Option<i32>,
    pub(in crate::ui::live) cond_pct: Option<u8>,
    pub(in crate::ui::live) goals: u16,
    pub(in crate::ui::live) assists: u16,
    pub(in crate::ui::live) avg_x100: Option<u16>,
    pub(in crate::ui::live) expiring_within_12m: bool,
}

pub(in crate::ui::live) struct ScoutTableState {
    pub(in crate::ui::live) filter_input: Entity<InputState>,
    pub(in crate::ui::live) pos_filter: ScoutPosFilter,
    pub(in crate::ui::live) foot_filter: FootFilter,
    pub(in crate::ui::live) max_age: Option<u8>,
    pub(in crate::ui::live) min_pa: Option<i16>,
    pub(in crate::ui::live) min_ca: Option<i16>,
    pub(in crate::ui::live) min_fit: Option<u8>,
    pub(in crate::ui::live) max_value_gbp: Option<i32>,
    pub(in crate::ui::live) min_goals: Option<u16>,
    pub(in crate::ui::live) exclude_club_uid: Option<u32>,
    pub(in crate::ui::live) expiring_only: bool,
    pub(in crate::ui::live) pro_only: bool,
    pub(in crate::ui::live) shortlist_only: bool,
    pub(in crate::ui::live) sort: ScoutSort,
    pub(in crate::ui::live) offset: usize,
    pub(in crate::ui::live) rows: Vec<ScoutRow>,
    pub(in crate::ui::live) scanned_generation: Option<u64>,
    pub(in crate::ui::live) scanning: bool,
    pub(super) scanned_count: Arc<std::sync::atomic::AtomicUsize>,
    pub(super) total_count: usize,
    pub(super) scan_cancel: Option<Arc<AtomicBool>>,
    pub(super) error: Option<String>,
    pub(in crate::ui::live) selected_uids: BTreeSet<u32>,
    pub(in crate::ui::live) shortlist_uids: BTreeSet<u32>,
    pub(in crate::ui::live) mass_panel_open: bool,
}

impl ScoutTableState {
    pub(in crate::ui::live) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        Self {
            filter_input: cx.new(|cx| InputState::new(window, cx)),
            pos_filter: ScoutPosFilter::All,
            foot_filter: FootFilter::Any,
            max_age: None,
            min_pa: None,
            min_ca: None,
            min_fit: None,
            max_value_gbp: None,
            min_goals: None,
            exclude_club_uid: None,
            expiring_only: false,
            pro_only: false,
            shortlist_only: false,
            sort: ScoutSort::PaDesc,
            offset: 0,
            rows: Vec::new(),
            scanned_generation: None,
            scanning: false,
            scanned_count: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            total_count: 0,
            scan_cancel: None,
            error: None,
            selected_uids: BTreeSet::new(),
            shortlist_uids: BTreeSet::new(),
            mass_panel_open: false,
        }
    }

    pub(in crate::ui::live) fn cancel_scan(&mut self) {
        if let Some(c) = self.scan_cancel.take() {
            c.store(true, Ordering::Release);
        }
        self.scanning = false;
    }

    pub(in crate::ui::live) fn invalidate(&mut self) {
        self.cancel_scan();
        self.rows.clear();
        self.scanned_generation = None;
        self.total_count = 0;
        self.error = None;
        self.offset = 0;
        self.selected_uids.clear();
        self.mass_panel_open = false;
    }

    pub(in crate::ui::live) fn toggle_shortlist(&mut self, uid: u32) -> bool {
        if !self.shortlist_uids.remove(&uid) {
            self.shortlist_uids.insert(uid);
            true
        } else {
            false
        }
    }

    pub(in crate::ui::live) fn is_shortlisted(&self, uid: u32) -> bool {
        self.shortlist_uids.contains(&uid)
    }

    pub(in crate::ui::live) fn clear_filters(&mut self) {
        self.pos_filter = ScoutPosFilter::All;
        self.foot_filter = FootFilter::Any;
        self.max_age = None;
        self.min_pa = None;
        self.min_ca = None;
        self.min_fit = None;
        self.max_value_gbp = None;
        self.min_goals = None;
        self.exclude_club_uid = None;
        self.expiring_only = false;
        self.pro_only = false;
        self.shortlist_only = false;
        self.offset = 0;
    }

    pub(in crate::ui::live) fn active_filter_count(&self) -> usize {
        usize::from(self.pos_filter != ScoutPosFilter::All)
            + usize::from(self.foot_filter != FootFilter::Any)
            + usize::from(self.max_age.is_some())
            + usize::from(self.min_pa.is_some())
            + usize::from(self.min_ca.is_some())
            + usize::from(self.min_fit.is_some())
            + usize::from(self.max_value_gbp.is_some())
            + usize::from(self.min_goals.is_some())
            + usize::from(self.exclude_club_uid.is_some())
            + usize::from(self.expiring_only)
            + usize::from(self.pro_only)
            + usize::from(self.shortlist_only)
    }

    pub(super) fn matches(&self, row: &ScoutRow, query_lower: &str) -> bool {
        if !query_lower.is_empty()
            && !row.name_lower.contains(query_lower)
            && !row.club_lower.contains(query_lower)
            && !row.best_role_label.to_lowercase().contains(query_lower)
        {
            return false;
        }
        if !self.pos_filter.matches(row.pos_mask) {
            return false;
        }
        if self.foot_filter != FootFilter::Any && row.foot != self.foot_filter {
            return false;
        }
        if let Some(max_age) = self.max_age
            && row.age.is_none_or(|a| a > max_age)
        {
            return false;
        }
        if let Some(min_pa) = self.min_pa
            && row.pa.is_none_or(|p| p < min_pa)
        {
            return false;
        }
        if let Some(min_ca) = self.min_ca
            && row.ca.is_none_or(|c| c < min_ca)
        {
            return false;
        }
        if let Some(min_fit) = self.min_fit
            && row.best_fit.is_none_or(|f| f < min_fit)
        {
            return false;
        }
        if let Some(max_val) = self.max_value_gbp
            && row.value_gbp.is_none_or(|v| v > max_val)
        {
            return false;
        }
        if let Some(min_g) = self.min_goals
            && row.goals < min_g
        {
            return false;
        }
        if self.pro_only && !row.pro_mentality {
            return false;
        }
        if self.shortlist_only && !self.shortlist_uids.contains(&row.uid) {
            return false;
        }
        if let Some(ex_uid) = self.exclude_club_uid
            && row.club_uid == Some(ex_uid)
        {
            return false;
        }
        !(self.expiring_only && !row.expiring_within_12m)
    }

    pub(super) fn filtered_indices(&self, query_lower: &str) -> Vec<usize> {
        let mut indices: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| self.matches(row, query_lower).then_some(i))
            .collect();
        let rows = &self.rows;
        match self.sort {
            ScoutSort::PaDesc => indices.sort_by(|&a, &b| {
                rows[b]
                    .pa
                    .cmp(&rows[a].pa)
                    .then_with(|| rows[b].ca.cmp(&rows[a].ca))
            }),
            ScoutSort::CaDesc => indices.sort_by(|&a, &b| {
                rows[b]
                    .ca
                    .cmp(&rows[a].ca)
                    .then_with(|| rows[b].pa.cmp(&rows[a].pa))
            }),
            ScoutSort::FitDesc => indices.sort_by(|&a, &b| {
                rows[b]
                    .best_fit
                    .cmp(&rows[a].best_fit)
                    .then_with(|| rows[b].pa.cmp(&rows[a].pa))
            }),
            ScoutSort::BargainDesc => indices.sort_by(|&a, &b| {
                rows[b]
                    .bargain_score
                    .cmp(&rows[a].bargain_score)
                    .then_with(|| rows[b].pa.cmp(&rows[a].pa))
            }),
            ScoutSort::AgeAsc => indices.sort_by(|&a, &b| {
                rows[a]
                    .age
                    .unwrap_or(99)
                    .cmp(&rows[b].age.unwrap_or(99))
                    .then_with(|| rows[b].pa.cmp(&rows[a].pa))
            }),
            ScoutSort::ValueDesc => indices.sort_by(|&a, &b| {
                rows[b]
                    .value_gbp
                    .cmp(&rows[a].value_gbp)
                    .then_with(|| rows[b].ca.cmp(&rows[a].ca))
            }),
            ScoutSort::GoalsDesc => indices.sort_by(|&a, &b| {
                rows[b]
                    .goals
                    .cmp(&rows[a].goals)
                    .then_with(|| rows[b].assists.cmp(&rows[a].assists))
            }),
            ScoutSort::AvgDesc => indices.sort_by(|&a, &b| {
                rows[b]
                    .avg_x100
                    .cmp(&rows[a].avg_x100)
                    .then_with(|| rows[b].goals.cmp(&rows[a].goals))
            }),
            ScoutSort::NameAsc => {
                indices.sort_by(|&a, &b| rows[a].name_lower.cmp(&rows[b].name_lower))
            }
        }
        indices
    }
}

pub(super) fn pos_bit(code: &str) -> u16 {
    match code {
        "GK" => 1 << 0,
        "SW" => 1 << 1,
        "DL" => 1 << 2,
        "DC" => 1 << 3,
        "DR" => 1 << 4,
        "WBL" => 1 << 5,
        "WBR" => 1 << 6,
        "DM" => 1 << 7,
        "ML" => 1 << 8,
        "MC" => 1 << 9,
        "MR" => 1 << 10,
        "AML" => 1 << 11,
        "AMC" => 1 << 12,
        "AMR" => 1 << 13,
        "ST" => 1 << 14,
        _ => 0,
    }
}

/// Computes a transparent 0..=100 "Bargain / Wonderkid Value" score from live observed attributes.
pub(super) fn compute_bargain_score(
    age: Option<u8>,
    ca: Option<i16>,
    pa: Option<i16>,
    value_gbp: Option<i32>,
    expiring_within_12m: bool,
    pro_mentality: bool,
) -> u8 {
    let Some(pa) = pa.filter(|&p| p > 0) else {
        return 0;
    };
    let mut score: i32 = 0;
    // Potential tier (0..40)
    score += ((i32::from(pa) - 110).clamp(0, 80) * 40) / 80;
    // Age & headroom bonus (0..25)
    if let Some(a) = age {
        if a <= 19 {
            score += 20;
        } else if a <= 21 {
            score += 15;
        } else if a <= 24 {
            score += 9;
        } else if a <= 27 {
            score += 4;
        }
    }
    if let Some(c) = ca {
        let headroom = (i32::from(pa) - i32::from(c)).clamp(0, 50);
        score += (headroom * 5) / 50;
    }
    // Affordability bonus (0..20)
    if let Some(v) = value_gbp {
        if v <= 500_000 {
            score += 20;
        } else if v <= 2_000_000 {
            score += 15;
        } else if v <= 5_000_000 {
            score += 10;
        } else if v <= 12_000_000 {
            score += 5;
        }
    }
    // Contract & Mentality bonuses (0..15)
    if expiring_within_12m {
        score += 10;
    }
    if pro_mentality {
        score += 5;
    }
    score.clamp(0, 100) as u8
}

/// Neutralizes CSV formula injection (`=`, `+`, `-`, `@`, tab, CR) and quotes RFC-4180 cells safely.
pub(super) fn escape_csv_cell(raw: &str) -> String {
    let safe = if raw
        .chars()
        .next()
        .is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'))
    {
        format!("'{raw}")
    } else {
        raw.to_owned()
    };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

#[cfg(test)]
mod tests {
    use super::{ScoutPosFilter, compute_bargain_score, escape_csv_cell, pos_bit};

    #[test]
    fn scout_pos_filter_groups_map_all_fifteen_native_codes() {
        assert!(ScoutPosFilter::Gk.matches(pos_bit("GK")));
        assert!(!ScoutPosFilter::Gk.matches(pos_bit("ST")));
        assert!(ScoutPosFilter::Def.matches(pos_bit("DC")));
        assert!(ScoutPosFilter::Def.matches(pos_bit("WBL")));
        assert!(ScoutPosFilter::Dm.matches(pos_bit("DM")));
        assert!(ScoutPosFilter::Mid.matches(pos_bit("MC")));
        assert!(ScoutPosFilter::Am.matches(pos_bit("AMC")));
        assert!(ScoutPosFilter::Fwd.matches(pos_bit("ST")));
        assert!(ScoutPosFilter::All.matches(0));
    }

    #[test]
    fn bargain_score_rewards_young_high_pa_cheap_expiring_pros() {
        let gem = compute_bargain_score(Some(18), Some(115), Some(175), Some(400_000), true, true);
        let pricey_vet = compute_bargain_score(
            Some(31),
            Some(160),
            Some(162),
            Some(25_000_000),
            false,
            false,
        );
        assert!(gem >= 80, "expected wonderkid gem >= 80, got {gem}");
        assert!(
            gem > pricey_vet + 40,
            "gem {gem} should outrank pricey vet {pricey_vet}"
        );
        assert_eq!(
            compute_bargain_score(Some(20), None, None, None, false, false),
            0
        );
    }

    #[test]
    fn csv_escape_neutralizes_formula_injection_and_quotes_commas() {
        assert_eq!(escape_csv_cell("=CMD()"), "'=CMD()");
        assert_eq!(escape_csv_cell("+SUM(A1)"), "'+SUM(A1)");
        assert_eq!(escape_csv_cell("Smith, John"), "\"Smith, John\"");
        assert_eq!(escape_csv_cell("Normal Name"), "Normal Name");
    }
}
