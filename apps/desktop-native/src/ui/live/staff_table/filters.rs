//! Dynamic Custom Staff Filter Builder primitives (26 live Staff attributes:
//! 18 NON_PLAYING_DATA coaching/mental/scouting/medical + 8 Personality, plus
//! Age, CA, PA, Weekly Wage, Contract Horizon, and Specialty filters).

use crate::ui::AppView;
use crate::ui::live::scout_table::filters::{
    ContractHorizon, WorldFilter, parse_opt_i16, parse_opt_i32, parse_opt_u8,
};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext,
    gpui::{Context, Entity, Window},
};
use managerhub_fm_live::{PersonalityAttributes, StaffAbilityAndRatings, StaffJobCategory};
use std::collections::BTreeSet;

pub(super) const STAFF_PAGE_SIZE: usize = 35;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::ui::live) enum StaffViewMode {
    #[default]
    Profile,
    FilterTable,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::ui::live) enum StaffSpecialtyFilter {
    #[default]
    Any,
    Coaching,
    Goalkeepers,
    Fitness,
    Scouting,
    Physio,
    Youth,
}

impl StaffSpecialtyFilter {
    pub(super) const ALL: [Self; 7] = [
        Self::Any,
        Self::Coaching,
        Self::Goalkeepers,
        Self::Fitness,
        Self::Scouting,
        Self::Physio,
        Self::Youth,
    ];

    pub(super) fn label(self, vi: bool) -> &'static str {
        match self {
            Self::Any => {
                if vi {
                    "Tất cả"
                } else {
                    "All"
                }
            }
            Self::Coaching => {
                if vi {
                    "Huấn luyện"
                } else {
                    "Coaching"
                }
            }
            Self::Goalkeepers => {
                if vi {
                    "Thủ môn"
                } else {
                    "GK"
                }
            }
            Self::Fitness => {
                if vi {
                    "Thể lực"
                } else {
                    "Fitness"
                }
            }
            Self::Scouting => {
                if vi {
                    "Tuyển trạch"
                } else {
                    "Scouting"
                }
            }
            Self::Physio => {
                if vi {
                    "Y tế"
                } else {
                    "Physio"
                }
            }
            Self::Youth => {
                if vi {
                    "Đào tạo trẻ"
                } else {
                    "Youth"
                }
            }
        }
    }

    pub(super) fn matches_best(self, best_en: &str) -> bool {
        match self {
            Self::Any => true,
            Self::Coaching => {
                matches!(best_en, "Attacking" | "Defending" | "Tactics" | "Technical")
            }
            Self::Goalkeepers => best_en == "Goalkeepers",
            Self::Fitness => best_en == "Fitness",
            Self::Scouting => best_en == "Scouting",
            Self::Physio => best_en == "Physio",
            Self::Youth => best_en == "Youth",
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::ui::live) enum StaffJobCategoryFilter {
    #[default]
    Any,
    Management,
    Coaching,
    Scouting,
    Medical,
    Board,
}

impl StaffJobCategoryFilter {
    pub(super) const ALL: [Self; 6] = [
        Self::Any,
        Self::Management,
        Self::Coaching,
        Self::Scouting,
        Self::Medical,
        Self::Board,
    ];

    pub(super) fn label(self, vi: bool) -> &'static str {
        match self {
            Self::Any => {
                if vi {
                    "Tất cả"
                } else {
                    "All"
                }
            }
            Self::Management => {
                if vi {
                    "HLV Trưởng/Trợ lý"
                } else {
                    "Management"
                }
            }
            Self::Coaching => {
                if vi {
                    "Huấn luyện"
                } else {
                    "Coaching"
                }
            }
            Self::Scouting => {
                if vi {
                    "Tuyển trạch"
                } else {
                    "Scouting"
                }
            }
            Self::Medical => {
                if vi {
                    "Y tế"
                } else {
                    "Medical"
                }
            }
            Self::Board => {
                if vi {
                    "Ban lãnh đạo"
                } else {
                    "Board/DoF"
                }
            }
        }
    }

    pub(super) fn matches(self, cat: StaffJobCategory) -> bool {
        match self {
            Self::Any => true,
            Self::Management => cat == StaffJobCategory::Management,
            Self::Coaching => cat == StaffJobCategory::Coaching,
            Self::Scouting => cat == StaffJobCategory::Scouting,
            Self::Medical => cat == StaffJobCategory::Medical,
            Self::Board => cat == StaffJobCategory::Board,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::ui::live) enum StaffSort {
    #[default]
    CaDesc,
    PaDesc,
    RoleAsc,
    SpecDesc,
    AgeAsc,
    WageAsc,
    NameAsc,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::ui::live) struct StaffAttrRule {
    pub attr_idx: usize,
    pub at_least: bool,
    pub value: u8,
}

pub(in crate::ui::live) struct StaffAttrDef {
    pub key: &'static str,
    pub en: &'static str,
    pub vi: &'static str,
    pub group: u8, // 0 = Coaching, 1 = Mental/Scouting/Medical, 2 = Personality
    pub extract: fn(Option<&StaffAbilityAndRatings>, Option<&PersonalityAttributes>) -> Option<u8>,
}

pub(in crate::ui::live) const STAFF_ATTR_CATALOG: &[StaffAttrDef] = &[
    // Coaching (10)
    StaffAttrDef {
        key: "attacking",
        en: "Attacking",
        vi: "Tấn công",
        group: 0,
        extract: |s, _| s.map(|r| r.attacking),
    },
    StaffAttrDef {
        key: "defending",
        en: "Defending",
        vi: "Phòng ngự",
        group: 0,
        extract: |s, _| s.map(|r| r.defending),
    },
    StaffAttrDef {
        key: "fitness",
        en: "Fitness",
        vi: "Thể lực",
        group: 0,
        extract: |s, _| s.map(|r| r.fitness),
    },
    StaffAttrDef {
        key: "goalkeepers",
        en: "Goalkeepers",
        vi: "Thủ môn",
        group: 0,
        extract: |s, _| s.map(|r| r.goalkeepers),
    },
    StaffAttrDef {
        key: "mental",
        en: "Mental",
        vi: "Tinh thần",
        group: 0,
        extract: |s, _| s.map(|r| r.mental),
    },
    StaffAttrDef {
        key: "tactical",
        en: "Tactical",
        vi: "Chiến thuật",
        group: 0,
        extract: |s, _| s.map(|r| r.tactical),
    },
    StaffAttrDef {
        key: "technical",
        en: "Technical",
        vi: "Kỹ thuật",
        group: 0,
        extract: |s, _| s.map(|r| r.technical),
    },
    StaffAttrDef {
        key: "man_management",
        en: "Man Management",
        vi: "Quản lý nhân sự",
        group: 0,
        extract: |s, _| s.map(|r| r.man_management),
    },
    StaffAttrDef {
        key: "working_with_youngsters",
        en: "Working w/ Youngsters",
        vi: "Đào tạo trẻ",
        group: 0,
        extract: |s, _| s.map(|r| r.working_with_youngsters),
    },
    StaffAttrDef {
        key: "player_coaching",
        en: "Player Coaching",
        vi: "HL Cầu thủ",
        group: 0,
        extract: |s, _| s.map(|r| r.player_coaching),
    },
    // Mental / Scouting / Medical (8)
    StaffAttrDef {
        key: "adaptability",
        en: "Adaptability",
        vi: "Thích nghi",
        group: 1,
        extract: |s, _| s.map(|r| r.adaptability),
    },
    StaffAttrDef {
        key: "determination",
        en: "Determination",
        vi: "Quyết tâm",
        group: 1,
        extract: |s, _| s.map(|r| r.determination),
    },
    StaffAttrDef {
        key: "level_of_discipline",
        en: "Discipline",
        vi: "Kỷ luật",
        group: 1,
        extract: |s, _| s.map(|r| r.level_of_discipline),
    },
    StaffAttrDef {
        key: "motivating",
        en: "Motivating",
        vi: "Động viên",
        group: 1,
        extract: |s, _| s.map(|r| r.motivating),
    },
    StaffAttrDef {
        key: "tactical_knowledge",
        en: "Tactical Knowledge",
        vi: "Kiến thức chiến thuật",
        group: 1,
        extract: |s, _| s.map(|r| r.tactical_knowledge),
    },
    StaffAttrDef {
        key: "judging_ability",
        en: "Judging Ability (JPA)",
        vi: "Đánh giá năng lực (JPA)",
        group: 1,
        extract: |s, _| s.map(|r| r.judging_player_ability),
    },
    StaffAttrDef {
        key: "judging_potential",
        en: "Judging Potential (JPP)",
        vi: "Đánh giá tiềm năng (JPP)",
        group: 1,
        extract: |s, _| s.map(|r| r.judging_player_potential),
    },
    StaffAttrDef {
        key: "physiotherapy",
        en: "Physiotherapy",
        vi: "Vật lý trị liệu",
        group: 1,
        extract: |s, _| s.map(|r| r.physiotherapy),
    },
    // Personality (8)
    StaffAttrDef {
        key: "p_professionalism",
        en: "Professionalism",
        vi: "Chuyên nghiệp",
        group: 2,
        extract: |_, p| p.map(|r| r.professionalism),
    },
    StaffAttrDef {
        key: "p_pressure",
        en: "Pressure",
        vi: "Chịu áp lực",
        group: 2,
        extract: |_, p| p.map(|r| r.pressure),
    },
    StaffAttrDef {
        key: "p_ambition",
        en: "Ambition",
        vi: "Tham vọng",
        group: 2,
        extract: |_, p| p.map(|r| r.ambition),
    },
    StaffAttrDef {
        key: "p_loyalty",
        en: "Loyalty",
        vi: "Trung thành",
        group: 2,
        extract: |_, p| p.map(|r| r.loyalty),
    },
    StaffAttrDef {
        key: "p_sportsmanship",
        en: "Sportsmanship",
        vi: "Thể thao",
        group: 2,
        extract: |_, p| p.map(|r| r.sportsmanship),
    },
    StaffAttrDef {
        key: "p_temperament",
        en: "Temperament",
        vi: "Kiềm chế",
        group: 2,
        extract: |_, p| p.map(|r| r.temperament),
    },
    StaffAttrDef {
        key: "p_adaptability",
        en: "Pers. Adaptability",
        vi: "Thích nghi (TC)",
        group: 2,
        extract: |_, p| p.map(|r| r.adaptability),
    },
    StaffAttrDef {
        key: "p_controversy",
        en: "Controversy",
        vi: "Gây tranh cãi",
        group: 2,
        extract: |_, p| p.map(|r| r.controversy),
    },
];

pub(in crate::ui::live) fn staff_attr_index(key: &str) -> Option<usize> {
    STAFF_ATTR_CATALOG.iter().position(|d| d.key == key)
}

pub(in crate::ui::live) struct StaffFilterInputs {
    pub query: Entity<InputState>,
    pub min_age: Entity<InputState>,
    pub max_age: Entity<InputState>,
    pub min_ca: Entity<InputState>,
    pub max_ca: Entity<InputState>,
    pub min_pa: Entity<InputState>,
    pub max_pa: Entity<InputState>,
    pub max_wage: Entity<InputState>,
    pub attr_val: Entity<InputState>,
}

impl StaffFilterInputs {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let mk = |placeholder: &'static str, window: &mut Window, cx: &mut Context<AppView>| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.live.staff_table.page = 0;
                    cx.notify();
                }
            })
            .detach();
            input
        };
        Self {
            query: mk("Filter staff name, club, or UID…", window, cx),
            min_age: mk("Min", window, cx),
            max_age: mk("Max", window, cx),
            min_ca: mk("Min", window, cx),
            max_ca: mk("Max", window, cx),
            min_pa: mk("Min", window, cx),
            max_pa: mk("Max", window, cx),
            max_wage: mk("e.g. 5k", window, cx),
            attr_val: mk("15", window, cx),
        }
    }

    pub(in crate::ui::live) fn clear_all(&self, window: &mut Window, cx: &mut Context<AppView>) {
        for input in [
            &self.query,
            &self.min_age,
            &self.max_age,
            &self.min_ca,
            &self.max_ca,
            &self.min_pa,
            &self.max_pa,
            &self.max_wage,
            &self.attr_val,
        ] {
            input.update(cx, |s, cx| s.set_value(String::new(), window, cx));
        }
    }
}

pub(in crate::ui::live) struct StaffTableState {
    pub inputs: StaffFilterInputs,
    pub job_category: StaffJobCategoryFilter,
    pub specialty: StaffSpecialtyFilter,
    pub contract_horizon: ContractHorizon,
    pub world_filter: WorldFilter,
    pub include_board: bool,
    pub dual_only: bool,
    pub min_spec_score: Option<u8>,
    pub attr_rules: Vec<StaffAttrRule>,
    pub pending_attr_idx: usize,
    pub pending_attr_at_least: bool,
    pub filters_expanded: bool,
    pub attr_picker_open: bool,
    pub sort: StaffSort,
    pub page: usize,
    pub selected: BTreeSet<u32>,
    pub scroll_handle: gpui_kit::gpui::ScrollHandle,
}

impl StaffTableState {
    pub(in crate::ui::live) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        Self {
            inputs: StaffFilterInputs::new(window, cx),
            job_category: StaffJobCategoryFilter::Any,
            specialty: StaffSpecialtyFilter::Any,
            contract_horizon: ContractHorizon::Any,
            world_filter: WorldFilter::ActiveWorld,
            include_board: false,
            dual_only: false,
            min_spec_score: None,
            attr_rules: Vec::new(),
            pending_attr_idx: 0,
            pending_attr_at_least: true,
            filters_expanded: true,
            attr_picker_open: false,
            sort: StaffSort::CaDesc,
            page: 0,
            selected: BTreeSet::new(),
            scroll_handle: gpui_kit::gpui::ScrollHandle::new(),
        }
    }

    pub(in crate::ui::live) fn clear_selection(&mut self) {
        self.selected.clear();
    }

    pub(in crate::ui::live) fn clear_state_only(&mut self) {
        self.job_category = StaffJobCategoryFilter::Any;
        self.specialty = StaffSpecialtyFilter::Any;
        self.contract_horizon = ContractHorizon::Any;
        self.world_filter = WorldFilter::ActiveWorld;
        self.include_board = false;
        self.dual_only = false;
        self.min_spec_score = None;
        self.attr_rules.clear();
        self.page = 0;
    }

    pub(super) fn parsed_min_age(&self, cx: &AppView, app_cx: &gpui_kit::gpui::App) -> Option<u8> {
        let _ = cx;
        parse_opt_u8(self.inputs.min_age.read(app_cx).value().as_ref(), 99)
    }

    pub(super) fn parsed_max_age(&self, app_cx: &gpui_kit::gpui::App) -> Option<u8> {
        parse_opt_u8(self.inputs.max_age.read(app_cx).value().as_ref(), 99)
    }

    pub(super) fn parsed_min_ca(&self, app_cx: &gpui_kit::gpui::App) -> Option<i16> {
        parse_opt_i16(self.inputs.min_ca.read(app_cx).value().as_ref(), 200)
    }

    pub(super) fn parsed_max_ca(&self, app_cx: &gpui_kit::gpui::App) -> Option<i16> {
        parse_opt_i16(self.inputs.max_ca.read(app_cx).value().as_ref(), 200)
    }

    pub(super) fn parsed_min_pa(&self, app_cx: &gpui_kit::gpui::App) -> Option<i16> {
        parse_opt_i16(self.inputs.min_pa.read(app_cx).value().as_ref(), 200)
    }

    pub(super) fn parsed_max_pa(&self, app_cx: &gpui_kit::gpui::App) -> Option<i16> {
        parse_opt_i16(self.inputs.max_pa.read(app_cx).value().as_ref(), 200)
    }

    pub(super) fn parsed_max_wage(&self, app_cx: &gpui_kit::gpui::App) -> Option<i32> {
        parse_opt_i32(self.inputs.max_wage.read(app_cx).value().as_ref()).map(|v| v.min(5_000_000))
    }

    pub(in crate::ui::live) fn active_filter_count(&self, app_cx: &gpui_kit::gpui::App) -> usize {
        let mut n = 0;
        if !self.inputs.query.read(app_cx).value().trim().is_empty() {
            n += 1;
        }
        if parse_opt_u8(self.inputs.min_age.read(app_cx).value().as_ref(), 99).is_some()
            || self.parsed_max_age(app_cx).is_some()
        {
            n += 1;
        }
        if self.parsed_min_ca(app_cx).is_some() || self.parsed_max_ca(app_cx).is_some() {
            n += 1;
        }
        if self.parsed_min_pa(app_cx).is_some() || self.parsed_max_pa(app_cx).is_some() {
            n += 1;
        }
        if self.parsed_max_wage(app_cx).is_some() {
            n += 1;
        }
        if self.job_category != StaffJobCategoryFilter::Any {
            n += 1;
        }
        if self.specialty != StaffSpecialtyFilter::Any {
            n += 1;
        }
        if self.contract_horizon != ContractHorizon::Any {
            n += 1;
        }
        if self.dual_only {
            n += 1;
        }
        if self.min_spec_score.is_some() {
            n += 1;
        }
        n + self.attr_rules.len()
    }
}

#[cfg(test)]
mod tests {
    use super::{STAFF_ATTR_CATALOG, StaffAttrRule, StaffSpecialtyFilter, staff_attr_index};
    use managerhub_fm_live::StaffAbilityAndRatings;
    use std::collections::BTreeSet;

    #[test]
    fn staff_attr_catalog_has_26_unique_keys() {
        assert_eq!(STAFF_ATTR_CATALOG.len(), 26);
        let keys: BTreeSet<&str> = STAFF_ATTR_CATALOG.iter().map(|d| d.key).collect();
        assert_eq!(keys.len(), 26);
        assert!(staff_attr_index("judging_ability").is_some());
        assert!(staff_attr_index("physiotherapy").is_some());
        assert!(staff_attr_index("p_professionalism").is_some());
    }

    #[test]
    fn staff_attr_rule_and_specialty_matching() {
        let sa = StaffAbilityAndRatings {
            current_ability: 150,
            potential_ability: 170,
            home_reputation: 6000,
            current_reputation: 6000,
            world_reputation: 5000,
            attacking: 12,
            defending: 11,
            fitness: 10,
            goalkeepers: 5,
            man_management: 14,
            mental: 13,
            player_coaching: 13,
            tactical: 12,
            technical: 12,
            working_with_youngsters: 15,
            adaptability: 14,
            determination: 16,
            judging_player_ability: 18,
            judging_player_potential: 19,
            level_of_discipline: 13,
            motivating: 14,
            physiotherapy: 4,
            tactical_knowledge: 15,
        };
        let jpp_idx = staff_attr_index("judging_potential").unwrap();
        let rule = StaffAttrRule {
            attr_idx: jpp_idx,
            at_least: true,
            value: 17,
        };
        let val = (STAFF_ATTR_CATALOG[rule.attr_idx].extract)(Some(&sa), None).unwrap();
        assert_eq!(val, 19);
        assert!(val >= rule.value);
        assert!(StaffSpecialtyFilter::Scouting.matches_best("Scouting"));
        assert!(!StaffSpecialtyFilter::Physio.matches_best("Scouting"));
    }
}
