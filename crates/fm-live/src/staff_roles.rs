//! Verified FM2013 (`13.3.3f359652`) Staff Contract Job Types (`contract + 12`)
//! and 10 Staff Role proficiency ratings (`*(person + 316) + 0..=9`, `0..=20`).

#[cfg(any(windows, test))]
use crate::players::{pointer, word};

/// Verified FM2013 (`13.3.3f359652`) contract job role byte (`contract + 12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StaffJobType {
    Free,
    Player,
    Coach,
    Chairman,
    Director,
    ManagingDirector,
    DirectorOfFootball,
    Physio,
    Scout,
    Manager,
    AssistantManager,
    GeneralManager,
    FitnessCoach,
    GoalkeepingCoach,
    U21Manager,
    ChiefScout,
    YouthCoach,
    HeadPhysio,
    U19Manager,
    FirstTeamCoach,
    HeadOfYouthDevelopment,
    CaretakerManager,
    Unknown(u8),
}

/// High-level department grouping for Staff job badges and filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StaffJobCategory {
    Management,
    Coaching,
    Scouting,
    Medical,
    Board,
    Other,
}

impl StaffJobType {
    /// Decode FM2013 `contract + 12` job role byte (verified against live FM2013 `13.3.3f359652`).
    pub const fn from_raw(raw: u8) -> Self {
        match raw {
            0 => Self::Free,
            1 => Self::Player,
            2 => Self::Coach,
            4 => Self::Chairman,
            6 => Self::Director,
            8 => Self::ManagingDirector,
            10 => Self::DirectorOfFootball,
            12 => Self::Physio,
            14 => Self::Scout,
            16 => Self::Manager,
            20 => Self::AssistantManager,
            24 => Self::GeneralManager,
            26 => Self::FitnessCoach,
            34 => Self::GoalkeepingCoach,
            40 => Self::U21Manager,
            44 => Self::ChiefScout,
            48 => Self::YouthCoach,
            50 => Self::HeadPhysio,
            52 => Self::U19Manager,
            54 => Self::FirstTeamCoach,
            64 => Self::HeadOfYouthDevelopment,
            144 => Self::CaretakerManager,
            other => Self::Unknown(other),
        }
    }

    pub const fn category(self) -> StaffJobCategory {
        match self {
            Self::Manager
            | Self::AssistantManager
            | Self::CaretakerManager
            | Self::U21Manager
            | Self::U19Manager => StaffJobCategory::Management,
            Self::FirstTeamCoach
            | Self::Coach
            | Self::GoalkeepingCoach
            | Self::FitnessCoach
            | Self::HeadOfYouthDevelopment
            | Self::YouthCoach => StaffJobCategory::Coaching,
            Self::ChiefScout | Self::Scout => StaffJobCategory::Scouting,
            Self::HeadPhysio | Self::Physio => StaffJobCategory::Medical,
            Self::Chairman
            | Self::Director
            | Self::ManagingDirector
            | Self::DirectorOfFootball
            | Self::GeneralManager => StaffJobCategory::Board,
            Self::Free | Self::Player | Self::Unknown(_) => StaffJobCategory::Other,
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::Free => "Free Agent",
            Self::Player => "Player",
            Self::Coach => "Coach",
            Self::Chairman => "Chairman",
            Self::Director => "Director",
            Self::ManagingDirector => "Managing Director",
            Self::DirectorOfFootball => "Director of Football",
            Self::Physio => "Physio",
            Self::Scout => "Scout",
            Self::Manager => "Manager",
            Self::AssistantManager => "Assistant Manager",
            Self::GeneralManager => "General Manager",
            Self::FitnessCoach => "Fitness Coach",
            Self::GoalkeepingCoach => "Goalkeeping Coach",
            Self::U21Manager => "U21 Manager",
            Self::ChiefScout => "Chief Scout",
            Self::YouthCoach => "Youth Coach",
            Self::HeadPhysio => "Head Physio",
            Self::U19Manager => "U19 Manager",
            Self::FirstTeamCoach => "First Team Coach",
            Self::HeadOfYouthDevelopment => "Head of Youth Dev",
            Self::CaretakerManager => "Caretaker Manager",
            Self::Unknown(_) => "Staff",
        }
    }

    pub const fn label_vi(self) -> &'static str {
        match self {
            Self::Free => "Tự do",
            Self::Player => "Cầu thủ",
            Self::Coach => "Huấn luyện viên",
            Self::Chairman => "Chủ tịch",
            Self::Director => "Giám đốc",
            Self::ManagingDirector => "Giám đốc điều hành",
            Self::DirectorOfFootball => "Giám đốc bóng đá",
            Self::Physio => "Bác sĩ vật lý trị liệu",
            Self::Scout => "Tuyển trạch viên",
            Self::Manager => "HLV Trưởng",
            Self::AssistantManager => "Trợ lý HLV",
            Self::GeneralManager => "Tổng giám đốc",
            Self::FitnessCoach => "HLV Thể lực",
            Self::GoalkeepingCoach => "HLV Thủ môn",
            Self::U21Manager => "HLV U21",
            Self::ChiefScout => "Tuyển trạch trưởng",
            Self::YouthCoach => "HLV Đội trẻ",
            Self::HeadPhysio => "Bác sĩ trưởng",
            Self::U19Manager => "HLV U19",
            Self::FirstTeamCoach => "HLV Đội một",
            Self::HeadOfYouthDevelopment => "Trưởng đào tạo trẻ",
            Self::CaretakerManager => "HLV Tạm quyền",
            Self::Unknown(_) => "Nhân sự",
        }
    }

    /// Compact label for dense tables and sidebar meta lines.
    pub const fn short_en(self) -> &'static str {
        match self {
            Self::AssistantManager => "Asst. Manager",
            Self::GoalkeepingCoach => "GK Coach",
            Self::FirstTeamCoach => "1st Team Coach",
            Self::HeadOfYouthDevelopment => "Head of Youth",
            Self::DirectorOfFootball => "Dir. of Football",
            Self::ManagingDirector => "Managing Dir.",
            Self::CaretakerManager => "Caretaker Mgr",
            other => other.label_en(),
        }
    }

    pub const fn short_vi(self) -> &'static str {
        match self {
            Self::Physio => "Bác sĩ",
            Self::DirectorOfFootball => "GĐ Bóng đá",
            Self::ManagingDirector => "GĐ Điều hành",
            Self::HeadOfYouthDevelopment => "Trưởng ĐT trẻ",
            Self::ChiefScout => "Tuyển trạch trưởng",
            Self::Scout => "Tuyển trạch",
            other => other.label_vi(),
        }
    }

    /// Football club hierarchy sort key (lower = higher leadership priority).
    pub const fn hierarchy_rank(self) -> u8 {
        match self {
            Self::Manager => 1,
            Self::CaretakerManager => 2,
            Self::AssistantManager => 3,
            Self::FirstTeamCoach => 4,
            Self::Coach => 5,
            Self::GoalkeepingCoach => 6,
            Self::FitnessCoach => 7,
            Self::HeadOfYouthDevelopment => 8,
            Self::U21Manager => 9,
            Self::U19Manager => 10,
            Self::YouthCoach => 11,
            Self::ChiefScout => 12,
            Self::Scout => 13,
            Self::HeadPhysio => 14,
            Self::Physio => 15,
            Self::DirectorOfFootball => 16,
            Self::Chairman => 17,
            Self::ManagingDirector => 18,
            Self::GeneralManager => 19,
            Self::Director => 20,
            Self::Player => 21,
            Self::Free => 22,
            Self::Unknown(_) => 23,
        }
    }
}

/// Live Staff role proficiency ratings (`0..=20`) decoded via `*(person + 316)`.
/// FM2013 packs 10-byte `RolesAttributes` records contiguously, so valid pointers
/// may be 2-byte aligned rather than 4-byte aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaffRoles {
    pub manager: u8,
    pub assistant_manager: u8,
    pub coach: u8,
    pub physio: u8,
    pub scout: u8,
    pub goalkeeping_coach: u8,
    pub fitness_coach: u8,
    pub chairman: u8,
    pub director_of_football: u8,
    pub head_of_youth_development: u8,
}

impl StaffRoles {
    /// Returns the single highest-rated Staff role (`(en, vi, rating)`), preferring active
    /// football roles over FM2013's default `chairman = 10` baseline.
    pub fn primary_role(self) -> (&'static str, &'static str, u8) {
        let football_roles: [(&'static str, &'static str, u8); 9] = [
            ("Manager", "HLV Trưởng", self.manager),
            ("Assistant Manager", "Trợ lý HLV", self.assistant_manager),
            ("Coach", "Huấn luyện viên", self.coach),
            ("Goalkeeping Coach", "HLV Thủ môn", self.goalkeeping_coach),
            ("Fitness Coach", "HLV Thể lực", self.fitness_coach),
            (
                "Head of Youth Dev",
                "Trưởng đào tạo trẻ",
                self.head_of_youth_development,
            ),
            ("Scout", "Tuyển trạch viên", self.scout),
            ("Physio", "Bác sĩ vật lý trị liệu", self.physio),
            (
                "Director of Football",
                "Giám đốc bóng đá",
                self.director_of_football,
            ),
        ];
        let mut best_fb = football_roles[0];
        for candidate in football_roles.into_iter().skip(1) {
            if candidate.2 > best_fb.2 {
                best_fb = candidate;
            }
        }
        if self.chairman > best_fb.2 && self.chairman >= 15 {
            ("Chairman", "Chủ tịch", self.chairman)
        } else {
            best_fb
        }
    }
}

/// Decode 10 FM2013 Staff Role proficiency ratings (`0..=20`) via `*(person + 316)`.
#[cfg(any(windows, test))]
pub(crate) fn decode_staff_roles(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
) -> Option<StaffRoles> {
    let person = pointer(person)?;
    let slot = person.checked_add(316)?;
    let raw_ptr = word(read, slot)?;
    if !(0x10000..=0xffff_f000).contains(&raw_ptr) {
        return None;
    }
    let mut r1 = [0u8; 10];
    let mut r2 = [0u8; 10];
    if !read(raw_ptr, &mut r1)
        || !read(raw_ptr, &mut r2)
        || r1 != r2
        || word(read, slot)? != raw_ptr
        || !r1.iter().all(|&v| v <= 20)
    {
        return None;
    }
    Some(StaffRoles {
        manager: r1[0],
        assistant_manager: r1[1],
        coach: r1[2],
        physio: r1[3],
        scout: r1[4],
        goalkeeping_coach: r1[5],
        fitness_coach: r1[6],
        chairman: r1[7],
        director_of_football: r1[8],
        head_of_youth_development: r1[9],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staff_job_type_and_roles_decode_verified_fm2013_mappings() {
        assert_eq!(StaffJobType::from_raw(16), StaffJobType::Manager);
        assert_eq!(StaffJobType::from_raw(20), StaffJobType::AssistantManager);
        assert_eq!(StaffJobType::from_raw(34), StaffJobType::GoalkeepingCoach);
        assert_eq!(StaffJobType::from_raw(50), StaffJobType::HeadPhysio);
        assert_eq!(StaffJobType::from_raw(44), StaffJobType::ChiefScout);
        assert_eq!(
            StaffJobType::from_raw(64),
            StaffJobType::HeadOfYouthDevelopment
        );
        assert_eq!(StaffJobType::from_raw(10), StaffJobType::DirectorOfFootball);
        assert_eq!(StaffJobType::from_raw(99), StaffJobType::Unknown(99));
        assert!(
            StaffJobType::Manager.hierarchy_rank()
                < StaffJobType::AssistantManager.hierarchy_rank()
        );
        assert_eq!(
            StaffJobType::Manager.category(),
            StaffJobCategory::Management
        );
        assert_eq!(
            StaffJobType::HeadPhysio.category(),
            StaffJobCategory::Medical
        );
        assert_eq!(
            StaffJobType::ChiefScout.category(),
            StaffJobCategory::Scouting
        );
        assert_eq!(StaffJobType::Director.category(), StaffJobCategory::Board);

        let mut mem = std::collections::BTreeMap::<u32, u8>::new();
        let person = 0x2000_0000u32;
        // 2-byte aligned pointer (FM2013 packs 10-byte RolesAttributes contiguously).
        let roles_ptr = 0x2100_000Au32;
        for (i, b) in roles_ptr.to_le_bytes().into_iter().enumerate() {
            mem.insert(person + 316 + i as u32, b);
        }
        let sample = [10u8, 13, 18, 1, 1, 1, 1, 10, 1, 20];
        for (i, b) in sample.into_iter().enumerate() {
            mem.insert(roles_ptr + i as u32, b);
        }
        let mut read = |addr: u32, buf: &mut [u8]| {
            for (i, slot) in buf.iter_mut().enumerate() {
                let Some(&byte) = mem.get(&(addr + i as u32)) else {
                    return false;
                };
                *slot = byte;
            }
            true
        };
        let roles =
            decode_staff_roles(&mut read, person).expect("2-byte aligned roles must decode");
        assert_eq!(roles.head_of_youth_development, 20);
        assert_eq!(roles.coach, 18);
        assert_eq!(roles.primary_role().0, "Head of Youth Dev");

        // Tied 20/20 ratings must prefer higher football leadership role (Manager over Asst/Coach).
        let tied = StaffRoles {
            manager: 20,
            assistant_manager: 20,
            coach: 20,
            physio: 1,
            scout: 1,
            goalkeeping_coach: 1,
            fitness_coach: 1,
            chairman: 10,
            director_of_football: 1,
            head_of_youth_development: 1,
        };
        assert_eq!(tied.primary_role().0, "Manager");
    }
}
