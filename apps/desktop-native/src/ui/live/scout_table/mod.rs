//! Live Scout Table 2.0 ("Genie Scout + FMRTE 2-in-1"):
//! - Bounded background index across all observed FM2013 players (`index.rs`)
//! - Best Role Fit (`/100`), Bargain Score (`0..=100`), Pro Mentality & Foot filters (`mod.rs`)
//! - Starred Shortlist (`★`), Multi-Select Mass Edit, and Formula-Safe CSV Export (`render.rs`).

pub(in crate::ui::live) mod columns;
pub(in crate::ui::live) mod filters;
mod index;
mod persistence;
mod render;
mod render_filters;
mod row;
pub(in crate::ui::live) mod smart_query;

pub(in crate::ui::live) use index::best_role_for_position;

use super::*;
use filters::{
    AttributeRule, ContractHorizon, DynamicFilterInputs, FilterSubPicker, PosMatchMode,
    WorldFilter, parse_opt_i16, parse_opt_i32, parse_opt_u8,
};
use gpui_kit::component::input::InputEvent;
use std::collections::BTreeSet;

pub(super) const SCOUT_PAGE_SIZE: usize = 40;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::ui::live) enum PlayerViewMode {
    #[default]
    Profile,
    ScoutTable,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::ui::live) enum FootFilter {
    #[default]
    Any,
    Right,
    Left,
    Both,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::ui::live) enum ScoutSort {
    #[default]
    PaDesc,
    PaAsc,
    CaDesc,
    CaAsc,
    FitDesc,
    FitAsc,
    MetaDesc,
    MetaAsc,
    BargainDesc,
    BargainAsc,
    PosAsc,
    PosDesc,
    AgeAsc,
    AgeDesc,
    ValueDesc,
    ValueAsc,
    GoalsDesc,
    GoalsAsc,
    AvgDesc,
    AvgAsc,
    NameAsc,
    NameDesc,
}

impl ScoutSort {
    pub(super) const fn is_desc(self) -> bool {
        matches!(
            self,
            Self::PaDesc
                | Self::CaDesc
                | Self::FitDesc
                | Self::MetaDesc
                | Self::BargainDesc
                | Self::PosDesc
                | Self::AgeDesc
                | Self::ValueDesc
                | Self::GoalsDesc
                | Self::AvgDesc
                | Self::NameDesc
        )
    }

    pub(super) const fn opposite(self) -> Self {
        match self {
            Self::PaDesc => Self::PaAsc,
            Self::PaAsc => Self::PaDesc,
            Self::CaDesc => Self::CaAsc,
            Self::CaAsc => Self::CaDesc,
            Self::FitDesc => Self::FitAsc,
            Self::FitAsc => Self::FitDesc,
            Self::MetaDesc => Self::MetaAsc,
            Self::MetaAsc => Self::MetaDesc,
            Self::BargainDesc => Self::BargainAsc,
            Self::BargainAsc => Self::BargainDesc,
            Self::PosAsc => Self::PosDesc,
            Self::PosDesc => Self::PosAsc,
            Self::AgeAsc => Self::AgeDesc,
            Self::AgeDesc => Self::AgeAsc,
            Self::ValueDesc => Self::ValueAsc,
            Self::ValueAsc => Self::ValueDesc,
            Self::GoalsDesc => Self::GoalsAsc,
            Self::GoalsAsc => Self::GoalsDesc,
            Self::AvgDesc => Self::AvgAsc,
            Self::AvgAsc => Self::AvgDesc,
            Self::NameAsc => Self::NameDesc,
            Self::NameDesc => Self::NameAsc,
        }
    }

    pub(super) const fn same_column(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::PaDesc | Self::PaAsc, Self::PaDesc | Self::PaAsc)
                | (Self::CaDesc | Self::CaAsc, Self::CaDesc | Self::CaAsc)
                | (Self::FitDesc | Self::FitAsc, Self::FitDesc | Self::FitAsc)
                | (
                    Self::MetaDesc | Self::MetaAsc,
                    Self::MetaDesc | Self::MetaAsc
                )
                | (
                    Self::BargainDesc | Self::BargainAsc,
                    Self::BargainDesc | Self::BargainAsc
                )
                | (Self::PosAsc | Self::PosDesc, Self::PosAsc | Self::PosDesc)
                | (Self::AgeAsc | Self::AgeDesc, Self::AgeAsc | Self::AgeDesc)
                | (
                    Self::ValueDesc | Self::ValueAsc,
                    Self::ValueDesc | Self::ValueAsc
                )
                | (
                    Self::GoalsDesc | Self::GoalsAsc,
                    Self::GoalsDesc | Self::GoalsAsc
                )
                | (Self::AvgDesc | Self::AvgAsc, Self::AvgDesc | Self::AvgAsc)
                | (
                    Self::NameAsc | Self::NameDesc,
                    Self::NameAsc | Self::NameDesc
                )
        )
    }

    pub(super) const fn toggled(self, default_for_col: Self) -> Self {
        if self.same_column(default_for_col) {
            self.opposite()
        } else {
            default_for_col
        }
    }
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
    pub(in crate::ui::live) best_pos_rank: u8,
    pub(in crate::ui::live) pos_mask: u16,
    pub(in crate::ui::live) pos_natural_mask: u16,
    pub(in crate::ui::live) best_role_label: String,
    pub(in crate::ui::live) best_role_duty: String,
    pub(in crate::ui::live) best_fit: Option<u8>,
    pub(in crate::ui::live) meta_score: Option<u8>,
    pub(in crate::ui::live) meta_tier: Option<managerhub_domain::meta_score::MetaTier>,
    pub(in crate::ui::live) bargain_score: u8,
    pub(in crate::ui::live) pro_mentality: bool,
    pub(in crate::ui::live) foot: FootFilter,
    pub(in crate::ui::live) age: Option<u8>,
    pub(in crate::ui::live) ca: Option<i16>,
    pub(in crate::ui::live) pa: Option<i16>,
    pub(in crate::ui::live) value_gbp: Option<i32>,
    pub(in crate::ui::live) weekly_wage_gbp: Option<i32>,
    pub(in crate::ui::live) cond_pct: Option<u8>,
    pub(in crate::ui::live) goals: u16,
    pub(in crate::ui::live) assists: u16,
    pub(in crate::ui::live) avg_x100: Option<u16>,
    pub(in crate::ui::live) expiring_within_12m: bool,
    pub(in crate::ui::live) contract_months_left: Option<i32>,
    pub(in crate::ui::live) is_free_agent: bool,
    pub(in crate::ui::live) squad_status: Option<u8>,
    pub(in crate::ui::live) world: managerhub_fm_live::FootballWorld,
    pub(in crate::ui::live) attrs: [u8; 49],
    pub(in crate::ui::live) ppm_mask: u64,
}

pub(in crate::ui::live) struct ScoutTableState {
    pub(in crate::ui::live) filter_input: Entity<InputState>,
    inputs: DynamicFilterInputs,
    _input_subs: Vec<Subscription>,
    filters_expanded: bool,
    sub_picker: FilterSubPicker,
    pub(in crate::ui::live) pos_filter: ScoutPosFilter,
    selected_pos_mask: u16,
    pos_mode: PosMatchMode,
    pub(in crate::ui::live) foot_filter: FootFilter,
    min_age: Option<u8>,
    pub(in crate::ui::live) max_age: Option<u8>,
    pub(in crate::ui::live) min_pa: Option<i16>,
    max_pa: Option<i16>,
    pub(in crate::ui::live) min_ca: Option<i16>,
    max_ca: Option<i16>,
    pub(in crate::ui::live) min_fit: Option<u8>,
    min_value_gbp: Option<i32>,
    pub(in crate::ui::live) max_value_gbp: Option<i32>,
    max_wage_gbp: Option<i32>,
    pub(in crate::ui::live) min_goals: Option<u16>,
    pub(in crate::ui::live) exclude_club_uid: Option<u32>,
    pub(in crate::ui::live) expiring_only: bool,
    contract_horizon: ContractHorizon,
    squad_status_filter: Option<u8>,
    attr_rules: Vec<AttributeRule>,
    required_ppm_mask: u64,
    excluded_ppm_mask: u64,
    pub(in crate::ui::live) pro_only: bool,
    pub(in crate::ui::live) shortlist_only: bool,
    pub(in crate::ui::live) world_filter: WorldFilter,
    pub(in crate::ui::live) active_world: managerhub_fm_live::FootballWorld,
    pub(in crate::ui::live) has_womens_world: bool,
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
    saved_filters: Vec<persistence::SavedScoutFilter>,
    pub(in crate::ui::live) save_filter_input: Entity<InputState>,
    pub(in crate::ui::live) mass_panel_open: bool,
    pub(in crate::ui::live) col_picker_open: bool,
    pub(in crate::ui::live) squad_col_picker_open: bool,
    pub(in crate::ui::live) similar_panel_uid: Option<u32>,
    pub(in crate::ui::live) similar_max_age: Option<u8>,
    pub(in crate::ui::live) similar_min_pa: Option<i16>,
    pub(in crate::ui::live) similar_expiring_only: bool,
    pub(super) scroll_handle: gpui_kit::gpui::ScrollHandle,
}

impl ScoutTableState {
    pub(in crate::ui::live) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let inputs = DynamicFilterInputs::new(window, cx);
        let mut subs = Vec::new();
        macro_rules! bind_input {
            ($entity:expr, $apply:expr) => {
                subs.push(cx.subscribe(
                    &$entity,
                    move |this: &mut AppView, entity, ev: &InputEvent, cx| {
                        if matches!(ev, InputEvent::Change | InputEvent::PressEnter { .. }) {
                            let raw = entity.read(cx).value().to_string();
                            ($apply)(&mut this.live.scout_table, &raw);
                            this.live.scout_table.offset = 0;
                            cx.notify();
                        }
                    },
                ));
            };
        }
        bind_input!(inputs.min_age, |st: &mut ScoutTableState, raw: &str| {
            st.min_age = parse_opt_u8(raw, 60);
        });
        bind_input!(inputs.max_age, |st: &mut ScoutTableState, raw: &str| {
            st.max_age = parse_opt_u8(raw, 60);
        });
        bind_input!(inputs.min_ca, |st: &mut ScoutTableState, raw: &str| {
            st.min_ca = parse_opt_i16(raw, 200);
        });
        bind_input!(inputs.max_ca, |st: &mut ScoutTableState, raw: &str| {
            st.max_ca = parse_opt_i16(raw, 200);
        });
        bind_input!(inputs.min_pa, |st: &mut ScoutTableState, raw: &str| {
            st.min_pa = parse_opt_i16(raw, 200);
        });
        bind_input!(inputs.max_pa, |st: &mut ScoutTableState, raw: &str| {
            st.max_pa = parse_opt_i16(raw, 200);
        });
        bind_input!(inputs.min_val, |st: &mut ScoutTableState, raw: &str| {
            st.min_value_gbp = parse_opt_i32(raw);
        });
        bind_input!(inputs.max_val, |st: &mut ScoutTableState, raw: &str| {
            st.max_value_gbp = parse_opt_i32(raw);
        });
        bind_input!(inputs.max_wage, |st: &mut ScoutTableState, raw: &str| {
            st.max_wage_gbp = parse_opt_i32(raw);
        });
        bind_input!(inputs.min_fit, |st: &mut ScoutTableState, raw: &str| {
            st.min_fit = parse_opt_u8(raw, 100);
        });
        let library = persistence::load_scout_library();
        let shortlist_uids: BTreeSet<u32> = library.shortlist_uids.into_iter().collect();
        let save_filter_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter name…"));
        Self {
            filter_input: cx.new(|cx| InputState::new(window, cx)),
            inputs,
            _input_subs: subs,
            filters_expanded: true,
            sub_picker: FilterSubPicker::None,
            pos_filter: ScoutPosFilter::All,
            selected_pos_mask: 0,
            pos_mode: PosMatchMode::Accomplished,
            foot_filter: FootFilter::Any,
            min_age: None,
            max_age: None,
            min_pa: None,
            max_pa: None,
            min_ca: None,
            max_ca: None,
            min_fit: None,
            min_value_gbp: None,
            max_value_gbp: None,
            max_wage_gbp: None,
            min_goals: None,
            exclude_club_uid: None,
            expiring_only: false,
            contract_horizon: ContractHorizon::Any,
            squad_status_filter: None,
            attr_rules: Vec::new(),
            required_ppm_mask: 0,
            excluded_ppm_mask: 0,
            pro_only: false,
            shortlist_only: false,
            world_filter: WorldFilter::ActiveWorld,
            active_world: managerhub_fm_live::FootballWorld::Men,
            has_womens_world: false,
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
            shortlist_uids,
            saved_filters: library.saved_filters,
            save_filter_input,
            mass_panel_open: false,
            col_picker_open: false,
            squad_col_picker_open: false,
            similar_panel_uid: None,
            similar_max_age: Some(25),
            similar_min_pa: None,
            similar_expiring_only: false,
            scroll_handle: gpui_kit::gpui::ScrollHandle::new(),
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
        let added = if !self.shortlist_uids.remove(&uid) {
            self.shortlist_uids.insert(uid);
            true
        } else {
            false
        };
        let _ = persistence::save_scout_library(&self.shortlist_uids, &self.saved_filters);
        added
    }

    pub(in crate::ui::live) fn is_shortlisted(&self, uid: u32) -> bool {
        self.shortlist_uids.contains(&uid)
    }

    pub(in crate::ui::live) fn clear_filters(&mut self) {
        self.pos_filter = ScoutPosFilter::All;
        self.selected_pos_mask = 0;
        self.pos_mode = PosMatchMode::Accomplished;
        self.foot_filter = FootFilter::Any;
        self.min_age = None;
        self.max_age = None;
        self.min_pa = None;
        self.max_pa = None;
        self.min_ca = None;
        self.max_ca = None;
        self.min_fit = None;
        self.min_value_gbp = None;
        self.max_value_gbp = None;
        self.max_wage_gbp = None;
        self.min_goals = None;
        self.exclude_club_uid = None;
        self.expiring_only = false;
        self.contract_horizon = ContractHorizon::Any;
        self.squad_status_filter = None;
        self.attr_rules.clear();
        self.required_ppm_mask = 0;
        self.excluded_ppm_mask = 0;
        self.pro_only = false;
        self.shortlist_only = false;
        self.world_filter = WorldFilter::ActiveWorld;
        self.offset = 0;
    }

    pub(in crate::ui::live) fn set_exact_position_code(&mut self, code: &str) {
        self.pos_filter = ScoutPosFilter::from_native_code(code);
        self.selected_pos_mask = filters::ALL_15_POSITIONS
            .iter()
            .find(|&&(c, _)| c == code)
            .map_or(0, |&(_, bit)| bit);
        self.pos_mode = PosMatchMode::Accomplished;
        self.offset = 0;
    }

    pub(in crate::ui::live) fn sync_inputs_from_fields(
        &self,
        window: &mut Window,
        cx: &mut Context<AppView>,
    ) {
        self.inputs.clear_all(window, cx);
        if let Some(v) = self.min_age {
            self.inputs
                .min_age
                .update(cx, |s, cx| s.set_value(v.to_string(), window, cx));
        }
        if let Some(v) = self.max_age {
            self.inputs
                .max_age
                .update(cx, |s, cx| s.set_value(v.to_string(), window, cx));
        }
        if let Some(v) = self.min_ca {
            self.inputs
                .min_ca
                .update(cx, |s, cx| s.set_value(v.to_string(), window, cx));
        }
        if let Some(v) = self.max_ca {
            self.inputs
                .max_ca
                .update(cx, |s, cx| s.set_value(v.to_string(), window, cx));
        }
        if let Some(v) = self.min_pa {
            self.inputs
                .min_pa
                .update(cx, |s, cx| s.set_value(v.to_string(), window, cx));
        }
        if let Some(v) = self.max_pa {
            self.inputs
                .max_pa
                .update(cx, |s, cx| s.set_value(v.to_string(), window, cx));
        }
        if let Some(v) = self.min_value_gbp {
            self.inputs
                .min_val
                .update(cx, |s, cx| s.set_value(v.to_string(), window, cx));
        }
        if let Some(v) = self.max_value_gbp {
            self.inputs
                .max_val
                .update(cx, |s, cx| s.set_value(v.to_string(), window, cx));
        }
        if let Some(v) = self.max_wage_gbp {
            self.inputs
                .max_wage
                .update(cx, |s, cx| s.set_value(v.to_string(), window, cx));
        }
        if let Some(v) = self.min_fit {
            self.inputs
                .min_fit
                .update(cx, |s, cx| s.set_value(v.to_string(), window, cx));
        }
    }

    pub(in crate::ui::live) fn active_filter_count(&self) -> usize {
        usize::from(self.pos_filter != ScoutPosFilter::All || self.selected_pos_mask != 0)
            + usize::from(self.foot_filter != FootFilter::Any)
            + usize::from(self.min_age.is_some() || self.max_age.is_some())
            + usize::from(self.min_pa.is_some() || self.max_pa.is_some())
            + usize::from(self.min_ca.is_some() || self.max_ca.is_some())
            + usize::from(self.min_fit.is_some())
            + usize::from(self.min_value_gbp.is_some() || self.max_value_gbp.is_some())
            + usize::from(self.max_wage_gbp.is_some())
            + usize::from(self.min_goals.is_some())
            + usize::from(self.exclude_club_uid.is_some())
            + usize::from(self.expiring_only || self.contract_horizon != ContractHorizon::Any)
            + usize::from(self.squad_status_filter.is_some())
            + self.attr_rules.len()
            + (self.required_ppm_mask.count_ones() + self.excluded_ppm_mask.count_ones()) as usize
            + usize::from(self.pro_only)
            + usize::from(self.shortlist_only)
    }

    pub(super) fn matches(&self, row: &ScoutRow, parsed: &smart_query::ParsedPlayerQuery) -> bool {
        if !parsed.matches(row) {
            return false;
        }
        if self.selected_pos_mask != 0 {
            let mask = match self.pos_mode {
                PosMatchMode::Accomplished => row.pos_mask,
                PosMatchMode::Natural => row.pos_natural_mask,
            };
            if mask & self.selected_pos_mask == 0 {
                return false;
            }
        } else if !self.pos_filter.matches(row.pos_mask) {
            return false;
        }
        if self.foot_filter != FootFilter::Any && row.foot != self.foot_filter {
            return false;
        }
        if let Some(min_age) = self.min_age
            && row.age.is_none_or(|a| a < min_age)
        {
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
        if let Some(max_pa) = self.max_pa
            && row.pa.is_none_or(|p| p > max_pa)
        {
            return false;
        }
        if let Some(min_ca) = self.min_ca
            && row.ca.is_none_or(|c| c < min_ca)
        {
            return false;
        }
        if let Some(max_ca) = self.max_ca
            && row.ca.is_none_or(|c| c > max_ca)
        {
            return false;
        }
        if let Some(min_fit) = self.min_fit
            && row.best_fit.is_none_or(|f| f < min_fit)
        {
            return false;
        }
        if let Some(min_val) = self.min_value_gbp
            && row.value_gbp.is_none_or(|v| v < min_val)
        {
            return false;
        }
        if let Some(max_val) = self.max_value_gbp
            && row.value_gbp.is_none_or(|v| v > max_val)
        {
            return false;
        }
        if let Some(max_w) = self.max_wage_gbp
            && row.weekly_wage_gbp.is_some_and(|w| w > max_w)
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
        if let Some(req_ss) = self.squad_status_filter
            && row.squad_status != Some(req_ss)
        {
            return false;
        }
        if self.required_ppm_mask != 0
            && (row.ppm_mask & self.required_ppm_mask) != self.required_ppm_mask
        {
            return false;
        }
        if self.excluded_ppm_mask != 0 && (row.ppm_mask & self.excluded_ppm_mask) != 0 {
            return false;
        }
        for rule in &self.attr_rules {
            let val = row.attrs[rule.attr_idx];
            if val < rule.min || val > rule.max {
                return false;
            }
        }
        if !self.world_filter.matches(row.world, self.active_world) {
            return false;
        }
        match self.contract_horizon {
            ContractHorizon::FreeAgent => {
                if !row.is_free_agent {
                    return false;
                }
            }
            ContractHorizon::Expiring6m => {
                if !row.is_free_agent && !row.contract_months_left.is_some_and(|m| m <= 6) {
                    return false;
                }
            }
            ContractHorizon::Expiring12m => {
                if !row.expiring_within_12m {
                    return false;
                }
            }
            ContractHorizon::Expiring24m => {
                if !row.is_free_agent && !row.contract_months_left.is_some_and(|m| m <= 24) {
                    return false;
                }
            }
            ContractHorizon::Any => {
                if self.expiring_only && !row.expiring_within_12m {
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn filtered_indices(&self, raw_query: &str) -> Vec<usize> {
        let parsed = smart_query::parse_player_smart_query(raw_query);
        let mut indices: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| self.matches(row, &parsed).then_some(i))
            .collect();
        let rows = &self.rows;
        let cmp_opt = |x: Option<i64>, y: Option<i64>, desc: bool| match (x, y) {
            (Some(a), Some(b)) => {
                if desc {
                    b.cmp(&a)
                } else {
                    a.cmp(&b)
                }
            }
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        };
        let desc = self.sort.is_desc();
        match self.sort {
            ScoutSort::PaDesc | ScoutSort::PaAsc => indices.sort_by(|&a, &b| {
                cmp_opt(rows[a].pa.map(i64::from), rows[b].pa.map(i64::from), desc)
                    .then_with(|| rows[b].ca.cmp(&rows[a].ca))
            }),
            ScoutSort::CaDesc | ScoutSort::CaAsc => indices.sort_by(|&a, &b| {
                cmp_opt(rows[a].ca.map(i64::from), rows[b].ca.map(i64::from), desc)
                    .then_with(|| rows[b].pa.cmp(&rows[a].pa))
            }),
            ScoutSort::FitDesc | ScoutSort::FitAsc => indices.sort_by(|&a, &b| {
                cmp_opt(
                    rows[a].best_fit.map(i64::from),
                    rows[b].best_fit.map(i64::from),
                    desc,
                )
                .then_with(|| rows[b].pa.cmp(&rows[a].pa))
            }),
            ScoutSort::MetaDesc | ScoutSort::MetaAsc => indices.sort_by(|&a, &b| {
                cmp_opt(
                    rows[a].meta_score.map(i64::from),
                    rows[b].meta_score.map(i64::from),
                    desc,
                )
                .then_with(|| rows[b].pa.cmp(&rows[a].pa))
            }),
            ScoutSort::BargainDesc | ScoutSort::BargainAsc => indices.sort_by(|&a, &b| {
                let ord = rows[a].bargain_score.cmp(&rows[b].bargain_score);
                (if desc { ord.reverse() } else { ord }).then_with(|| rows[b].pa.cmp(&rows[a].pa))
            }),
            ScoutSort::PosAsc | ScoutSort::PosDesc => indices.sort_by(|&a, &b| {
                let ord = rows[a].best_pos_rank.cmp(&rows[b].best_pos_rank);
                (if desc { ord.reverse() } else { ord })
                    .then_with(|| rows[b].best_fit.cmp(&rows[a].best_fit))
                    .then_with(|| rows[b].ca.cmp(&rows[a].ca))
            }),
            ScoutSort::AgeAsc | ScoutSort::AgeDesc => indices.sort_by(|&a, &b| {
                cmp_opt(rows[a].age.map(i64::from), rows[b].age.map(i64::from), desc)
                    .then_with(|| rows[b].pa.cmp(&rows[a].pa))
            }),
            ScoutSort::ValueDesc | ScoutSort::ValueAsc => indices.sort_by(|&a, &b| {
                cmp_opt(
                    rows[a].value_gbp.map(i64::from),
                    rows[b].value_gbp.map(i64::from),
                    desc,
                )
                .then_with(|| rows[b].ca.cmp(&rows[a].ca))
            }),
            ScoutSort::GoalsDesc | ScoutSort::GoalsAsc => indices.sort_by(|&a, &b| {
                let ord = rows[a]
                    .goals
                    .cmp(&rows[b].goals)
                    .then_with(|| rows[a].assists.cmp(&rows[b].assists));
                if desc { ord.reverse() } else { ord }
            }),
            ScoutSort::AvgDesc | ScoutSort::AvgAsc => indices.sort_by(|&a, &b| {
                cmp_opt(
                    rows[a].avg_x100.map(i64::from),
                    rows[b].avg_x100.map(i64::from),
                    desc,
                )
                .then_with(|| rows[b].goals.cmp(&rows[a].goals))
            }),
            ScoutSort::NameAsc | ScoutSort::NameDesc => indices.sort_by(|&a, &b| {
                let ord = rows[a].name_lower.cmp(&rows[b].name_lower);
                if desc { ord.reverse() } else { ord }
            }),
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
#[cfg(test)]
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
