//! Staff role attribute preset definitions for Editor Preview drafts.

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::ui) enum StaffPresetRole {
    #[default]
    Physio,
    Scout,
    FitnessCoach,
    GkCoach,
    Coach,
    AssistantManager,
    Manager,
    DirectorOfFootball,
}

impl StaffPresetRole {
    pub(super) const ALL: [Self; 8] = [
        Self::Physio,
        Self::Scout,
        Self::FitnessCoach,
        Self::GkCoach,
        Self::Coach,
        Self::AssistantManager,
        Self::Manager,
        Self::DirectorOfFootball,
    ];

    pub(super) fn label(self, vi: bool) -> &'static str {
        match self {
            Self::Physio => {
                if vi {
                    "Vật lý trị liệu (Physio)"
                } else {
                    "Physio"
                }
            }
            Self::Scout => {
                if vi {
                    "Tuyển trạch viên (Scout)"
                } else {
                    "Scout"
                }
            }
            Self::FitnessCoach => {
                if vi {
                    "HLV Thể lực"
                } else {
                    "Fitness Coach"
                }
            }
            Self::GkCoach => {
                if vi {
                    "HLV Thủ môn"
                } else {
                    "Goalkeeping Coach"
                }
            }
            Self::Coach => {
                if vi {
                    "HLV Chuyên môn (Coach)"
                } else {
                    "Coach"
                }
            }
            Self::AssistantManager => {
                if vi {
                    "Trợ lý HLV"
                } else {
                    "Assistant Manager"
                }
            }
            Self::Manager => {
                if vi {
                    "HLV Trưởng (Manager)"
                } else {
                    "Manager"
                }
            }
            Self::DirectorOfFootball => {
                if vi {
                    "Giám đốc bóng đá (DoF)"
                } else {
                    "Director of Football"
                }
            }
        }
    }

    /// Role-safe attributes boosted to 20/20 (plus CA/PA=200). All other staff attributes remain untouched.
    pub(super) fn boosted_attributes(
        self,
    ) -> &'static [(&'static str, &'static str, &'static str)] {
        match self {
            Self::Physio => &[("staff:physiotherapy", "Physiotherapy", "Vật lý trị liệu")],
            Self::Scout => &[
                (
                    "staff:judging_ability",
                    "Judging Player Ability",
                    "Đánh giá năng lực",
                ),
                (
                    "staff:judging_potential",
                    "Judging Player Potential",
                    "Đánh giá tiềm năng",
                ),
                ("staff:adaptability", "Adaptability", "Thích nghi"),
                ("staff:determination", "Determination", "Quyết tâm"),
            ],
            Self::FitnessCoach => &[
                ("staff:fitness", "Fitness", "Thể lực"),
                ("staff:determination", "Determination", "Quyết tâm"),
                ("staff:discipline", "Level of Discipline", "Kỷ luật"),
                ("staff:motivating", "Motivating", "Động viên"),
            ],
            Self::GkCoach => &[
                ("staff:goalkeepers", "Goalkeepers", "Thủ môn"),
                ("staff:determination", "Determination", "Quyết tâm"),
                ("staff:discipline", "Level of Discipline", "Kỷ luật"),
                ("staff:motivating", "Motivating", "Động viên"),
            ],
            Self::Coach => &[
                ("staff:attacking", "Attacking", "Tấn công"),
                ("staff:defending", "Defending", "Phòng ngự"),
                ("staff:tactical", "Tactical", "Chiến thuật"),
                ("staff:technical", "Technical", "Kỹ thuật"),
                ("staff:mental", "Mental", "Tinh thần"),
                ("staff:youngsters", "Working with Youngsters", "Đào tạo trẻ"),
                ("staff:determination", "Determination", "Quyết tâm"),
                ("staff:discipline", "Level of Discipline", "Kỷ luật"),
                ("staff:motivating", "Motivating", "Động viên"),
            ],
            Self::AssistantManager | Self::Manager => &[
                ("staff:attacking", "Attacking", "Tấn công"),
                ("staff:defending", "Defending", "Phòng ngự"),
                ("staff:tactical", "Tactical", "Chiến thuật"),
                ("staff:technical", "Technical", "Kỹ thuật"),
                ("staff:mental", "Mental", "Tinh thần"),
                ("staff:youngsters", "Working with Youngsters", "Đào tạo trẻ"),
                (
                    "staff:people_management",
                    "People Management",
                    "Quản lý nhân sự",
                ),
                (
                    "staff:tactical_knowledge",
                    "Tactical Knowledge",
                    "Kiến thức chiến thuật",
                ),
                (
                    "staff:judging_ability",
                    "Judging Player Ability",
                    "Đánh giá năng lực",
                ),
                (
                    "staff:judging_potential",
                    "Judging Player Potential",
                    "Đánh giá tiềm năng",
                ),
                ("staff:determination", "Determination", "Quyết tâm"),
                ("staff:discipline", "Level of Discipline", "Kỷ luật"),
                ("staff:motivating", "Motivating", "Động viên"),
            ],
            Self::DirectorOfFootball => &[
                (
                    "staff:judging_ability",
                    "Judging Player Ability",
                    "Đánh giá năng lực",
                ),
                (
                    "staff:judging_potential",
                    "Judging Player Potential",
                    "Đánh giá tiềm năng",
                ),
                (
                    "staff:people_management",
                    "People Management",
                    "Quản lý nhân sự",
                ),
                ("staff:determination", "Determination", "Quyết tâm"),
                ("staff:adaptability", "Adaptability", "Thích nghi"),
            ],
        }
    }

    pub(super) fn preserved_summary(self, vi: bool) -> &'static str {
        match self {
            Self::Physio => {
                if vi {
                    "Giữ nguyên trạng: Quản lý nhân sự, Huấn luyện, Chiến thuật, Tuyển trạch"
                } else {
                    "Preserved untouched: People Management, Coaching, Tactical, Scouting"
                }
            }
            Self::Scout => {
                if vi {
                    "Giữ nguyên trạng: Huấn luyện, Quản lý nhân sự, Vật lý trị liệu"
                } else {
                    "Preserved untouched: Coaching, People Management, Physiotherapy"
                }
            }
            Self::FitnessCoach => {
                if vi {
                    "Giữ nguyên trạng: Quản lý nhân sự, Chiến thuật, Thủ môn, Vật lý trị liệu"
                } else {
                    "Preserved untouched: People Management, Tactical, Goalkeepers, Physiotherapy"
                }
            }
            Self::GkCoach => {
                if vi {
                    "Giữ nguyên trạng: Quản lý nhân sự, Thể lực, Tấn công/Phòng ngự, Vật lý trị liệu"
                } else {
                    "Preserved untouched: People Management, Fitness, Outfield Coaching, Physiotherapy"
                }
            }
            Self::Coach => {
                if vi {
                    "Giữ nguyên trạng: Quản lý nhân sự, Vật lý trị liệu, Tuyển trạch"
                } else {
                    "Preserved untouched: People Management, Physiotherapy, Scouting"
                }
            }
            Self::AssistantManager | Self::Manager => {
                if vi {
                    "Giữ nguyên trạng: Vật lý trị liệu, Thủ môn, Thể lực chuyên biệt"
                } else {
                    "Preserved untouched: Physiotherapy, Specialist GK/Fitness"
                }
            }
            Self::DirectorOfFootball => {
                if vi {
                    "Giữ nguyên trạng: Huấn luyện sân cỏ, Vật lý trị liệu"
                } else {
                    "Preserved untouched: Pitch Coaching, Physiotherapy"
                }
            }
        }
    }
}

/// Verified, live-writable quick presets for FM2013 players (all target fields map 1-to-1 to
/// `managerhub_fm_live::writer::LiveField` and flow through `Ctrl+S` → Confirm Apply → Undo).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PlayerQuickPreset {
    ModelProfessional,
    TwoFooted,
}

impl PlayerQuickPreset {
    /// Computes `(field_key, original_value, proposed_value)` pairs for the target player.
    /// Skips fields already at target or unavailable in the current observation.
    pub(super) fn build_edits(
        self,
        roster: &managerhub_fm_live::RosterObservation,
        player: &managerhub_fm_live::CandidatePlayer,
    ) -> Vec<(String, i32, i32)> {
        let mut edits = Vec::new();
        let Some(editor) = player.editor_values() else {
            return edits;
        };
        let mut push_if_changed = |key: &str, original: i32, target: i32| {
            if original != target {
                edits.push((key.to_owned(), original, target));
            }
        };
        match self {
            Self::ModelProfessional => {
                if let Some(p) = editor.personality() {
                    push_if_changed("professionalism", i32::from(p.professionalism), 20);
                    push_if_changed("pressure", i32::from(p.pressure), 20);
                    push_if_changed("ambition", i32::from(p.ambition), 18);
                    push_if_changed("loyalty", i32::from(p.loyalty), 18);
                    push_if_changed("sportsmanship", i32::from(p.sportsmanship), 18);
                    push_if_changed("temperament", i32::from(p.temperament), 18);
                    push_if_changed("controversy", i32::from(p.controversy), 1);
                }
                if let Some(h) = editor.hidden() {
                    push_if_changed("consistency", i32::from(h.consistency), 20);
                    push_if_changed("important_matches", i32::from(h.important_matches), 20);
                    push_if_changed("injury_proneness", i32::from(h.injury_proneness), 1);
                    push_if_changed("dirtiness", i32::from(h.dirtiness), 1);
                }
            }
            Self::TwoFooted => {
                if let Some(ratings) = roster.ratings_for(player) {
                    for (def, value) in ratings {
                        if matches!(def.key(), "leftFoot" | "rightFoot") {
                            push_if_changed(def.key(), i32::from(value), 20);
                        }
                    }
                }
            }
        }
        edits
    }

    /// Smart FM2013 Peak CA = PA preset: raises both `CA` to `PA` AND realistic position-weighted
    /// playing attributes (via FM2013's exact 630-weight RCA model) so the player's `RCA` matches
    /// their peak `PA` naturally without corrupting their archetype or touching GK/outfield mismatches.
    pub(super) fn build_peak_growth_edits(
        roster: &managerhub_fm_live::RosterObservation,
        player: &managerhub_fm_live::CandidatePlayer,
        edition: &str,
        build: &str,
    ) -> (
        Vec<(String, i32, i32)>,
        Option<managerhub_domain::peak_growth::PeakAttributePlan>,
    ) {
        let Some(editor) = player.editor_values() else {
            return (Vec::new(), None);
        };
        let Some(ability) = editor.ability() else {
            return (Vec::new(), None);
        };
        let ca = i32::from(ability.current_ability);
        let pa = i32::from(ability.potential_ability);
        if !(1..=200).contains(&ca) || !(1..=200).contains(&pa) || ca >= pa {
            return (Vec::new(), None);
        }

        let mut edits = vec![("CA".to_owned(), ca, pa)];
        let plan = super::analysis::build_rca_input(roster, player).and_then(|input| {
            managerhub_domain::peak_growth::plan_realistic_peak_attributes_for_edition(
                &input, edition, build,
            )
        });
        if let Some(ref peak_plan) = plan {
            for (model_key, old_val, new_val) in &peak_plan.attribute_deltas {
                let native = crate::live_review::native_key(model_key);
                edits.push((native.to_owned(), i32::from(*old_val), i32::from(*new_val)));
            }
        }
        (edits, plan)
    }
}
