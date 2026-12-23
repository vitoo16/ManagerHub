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
