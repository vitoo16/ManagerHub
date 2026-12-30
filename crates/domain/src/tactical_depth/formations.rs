//! Static tactical formation definitions (`4-3-3`, `4-2-3-1`, `4-4-2`, `3-5-2`,
//! `3-4-2-1`, `4-1-4-1`, `5-3-2`, `4-3-1-2`) and paired-slot ideal depth ranges.

/// Visual horizontal band on the vertical football pitch (Attack top -> Goalkeeper bottom).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchRow {
    Attack,
    AttackingMid,
    Midfield,
    DefensiveMid,
    Defense,
    Goalkeeper,
}

impl PitchRow {
    /// All pitch rows ordered from opponent goal (top) to own goal (bottom).
    pub const ALL: [Self; 6] = [
        Self::Attack,
        Self::AttackingMid,
        Self::Midfield,
        Self::DefensiveMid,
        Self::Defense,
        Self::Goalkeeper,
    ];
}

/// Canonical football formations selectable in the Interactive Squad Tactical Map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TacticalFormation {
    #[default]
    FourThreeThree,
    FourTwoThreeOne,
    FourFourTwo,
    ThreeFiveTwo,
    ThreeFourTwoOne,
    FourOneFourOne,
    FiveThreeTwo,
    FourThreeOneTwo,
}

impl TacticalFormation {
    /// All 8 supported formations in display order.
    pub const ALL: [Self; 8] = [
        Self::FourThreeThree,
        Self::FourTwoThreeOne,
        Self::FourFourTwo,
        Self::ThreeFiveTwo,
        Self::ThreeFourTwoOne,
        Self::FourOneFourOne,
        Self::FiveThreeTwo,
        Self::FourThreeOneTwo,
    ];

    /// Short formation code shown on selector pills.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::FourThreeThree => "4-3-3",
            Self::FourTwoThreeOne => "4-2-3-1",
            Self::FourFourTwo => "4-4-2",
            Self::ThreeFiveTwo => "3-5-2",
            Self::ThreeFourTwoOne => "3-4-2-1",
            Self::FourOneFourOne => "4-1-4-1",
            Self::FiveThreeTwo => "5-3-2",
            Self::FourThreeOneTwo => "4-3-1-2",
        }
    }

    /// Descriptive bilingual formation name.
    #[must_use]
    pub const fn subtitle(self) -> (&'static str, &'static str) {
        match self {
            Self::FourThreeThree => ("4-3-3 DM Wide", "4-3-3 Tiền vệ trụ"),
            Self::FourTwoThreeOne => ("4-2-3-1 Double Pivot", "4-2-3-1 Hai trụ & số 10"),
            Self::FourFourTwo => ("4-4-2 Classic Flat", "4-4-2 Cổ điển hai tiền đạo"),
            Self::ThreeFiveTwo => ("3-5-2 Wing-Backs", "3-5-2 Ba trung vệ & Wing-Back"),
            Self::ThreeFourTwoOne => ("3-4-2-1 Box Midfield", "3-4-2-1 Hai số 10 bó trong"),
            Self::FourOneFourOne => ("4-1-4-1 Compact Block", "4-1-4-1 Khối phòng ngự chặt"),
            Self::FiveThreeTwo => ("5-3-2 Counter Block", "5-3-2 Phòng ngự phản công"),
            Self::FourThreeOneTwo => ("4-3-1-2 Narrow Diamond", "4-3-1-2 Trung lộ hẹp"),
        }
    }

    /// Exact 11 tactical slots for this formation.
    #[must_use]
    pub const fn slots(self) -> &'static [FormationSlotSpec] {
        match self {
            Self::FourThreeThree => &SLOTS_433,
            Self::FourTwoThreeOne => &SLOTS_4231,
            Self::FourFourTwo => &SLOTS_442,
            Self::ThreeFiveTwo => &SLOTS_352,
            Self::ThreeFourTwoOne => &SLOTS_3421,
            Self::FourOneFourOne => &SLOTS_4141,
            Self::FiveThreeTwo => &SLOTS_532,
            Self::FourThreeOneTwo => &SLOTS_4312,
        }
    }
}

/// Static definition of one of the 11 starting slots in a formation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormationSlotSpec {
    pub slot_id: &'static str,
    pub position_code: &'static str,
    pub short_label: &'static str,
    pub display_en: &'static str,
    pub display_vi: &'static str,
    pub row: PitchRow,
    pub col_order: u8,
    /// Number of simultaneous starters sharing `position_code` in this formation (`1`, `2`, or `3`).
    pub shared_group_size: u8,
}

/// Ideal first-team headcount `(min, max)` for a position group of size `shared_group_size`.
#[must_use]
pub const fn ideal_headcount_range(position_code: &str, shared_group_size: u8) -> (usize, usize) {
    if matches!(position_code.as_bytes(), b"GK") {
        return (2, 3);
    }
    match shared_group_size {
        1 => (2, 3),
        2 => (4, 5),
        _ => (5, 7),
    }
}

use PitchRow::{
    Attack as Att, AttackingMid as Am, Defense as Def, DefensiveMid as Dm, Goalkeeper as Gk,
    Midfield as Mid,
};

const fn s(
    slot_id: &'static str,
    pos: &'static str,
    en: &'static str,
    vi: &'static str,
    row: PitchRow,
    col: u8,
    grp: u8,
) -> FormationSlotSpec {
    FormationSlotSpec {
        slot_id,
        position_code: pos,
        short_label: pos,
        display_en: en,
        display_vi: vi,
        row,
        col_order: col,
        shared_group_size: grp,
    }
}

const SLOTS_433: [FormationSlotSpec; 11] = [
    s("ST", "ST", "Striker", "Tiền đạo cắm", Att, 1, 1),
    s("AML", "AML", "Left Winger", "Cánh trái tấn công", Am, 0, 1),
    s("AMR", "AMR", "Right Winger", "Cánh phải tấn công", Am, 2, 1),
    s(
        "MC_L",
        "MC",
        "Left Central Mid",
        "Tiền vệ giữa trái",
        Mid,
        0,
        2,
    ),
    s(
        "MC_R",
        "MC",
        "Right Central Mid",
        "Tiền vệ giữa phải",
        Mid,
        2,
        2,
    ),
    s("DM", "DM", "Defensive Mid", "Tiền vệ phòng ngự", Dm, 1, 1),
    s("DL", "DL", "Left Back", "Hậu vệ trái", Def, 0, 1),
    s("DC_L", "DC", "Left Centre-Back", "Trung vệ trái", Def, 1, 2),
    s(
        "DC_R",
        "DC",
        "Right Centre-Back",
        "Trung vệ phải",
        Def,
        2,
        2,
    ),
    s("DR", "DR", "Right Back", "Hậu vệ phải", Def, 3, 1),
    s("GK", "GK", "Goalkeeper", "Thủ môn", Gk, 1, 1),
];

const SLOTS_4231: [FormationSlotSpec; 11] = [
    s("ST", "ST", "Striker", "Tiền đạo cắm", Att, 1, 1),
    s("AML", "AML", "Left Winger", "Cánh trái tấn công", Am, 0, 1),
    s("AMC", "AMC", "Attacking Mid", "Hộ công số 10", Am, 1, 1),
    s("AMR", "AMR", "Right Winger", "Cánh phải tấn công", Am, 2, 1),
    s("DM_L", "DM", "Left Pivot", "Tiền vệ trụ trái", Dm, 0, 2),
    s("DM_R", "DM", "Right Pivot", "Tiền vệ trụ phải", Dm, 2, 2),
    s("DL", "DL", "Left Back", "Hậu vệ trái", Def, 0, 1),
    s("DC_L", "DC", "Left Centre-Back", "Trung vệ trái", Def, 1, 2),
    s(
        "DC_R",
        "DC",
        "Right Centre-Back",
        "Trung vệ phải",
        Def,
        2,
        2,
    ),
    s("DR", "DR", "Right Back", "Hậu vệ phải", Def, 3, 1),
    s("GK", "GK", "Goalkeeper", "Thủ môn", Gk, 1, 1),
];

const SLOTS_442: [FormationSlotSpec; 11] = [
    s("ST_L", "ST", "Left Striker", "Tiền đạo trái", Att, 0, 2),
    s("ST_R", "ST", "Right Striker", "Tiền đạo phải", Att, 2, 2),
    s(
        "ML",
        "ML",
        "Left Midfielder",
        "Tiền vệ cánh trái",
        Mid,
        0,
        1,
    ),
    s(
        "MC_L",
        "MC",
        "Left Central Mid",
        "Tiền vệ giữa trái",
        Mid,
        1,
        2,
    ),
    s(
        "MC_R",
        "MC",
        "Right Central Mid",
        "Tiền vệ giữa phải",
        Mid,
        2,
        2,
    ),
    s(
        "MR",
        "MR",
        "Right Midfielder",
        "Tiền vệ cánh phải",
        Mid,
        3,
        1,
    ),
    s("DL", "DL", "Left Back", "Hậu vệ trái", Def, 0, 1),
    s("DC_L", "DC", "Left Centre-Back", "Trung vệ trái", Def, 1, 2),
    s(
        "DC_R",
        "DC",
        "Right Centre-Back",
        "Trung vệ phải",
        Def,
        2,
        2,
    ),
    s("DR", "DR", "Right Back", "Hậu vệ phải", Def, 3, 1),
    s("GK", "GK", "Goalkeeper", "Thủ môn", Gk, 1, 1),
];

const SLOTS_352: [FormationSlotSpec; 11] = [
    s("ST_L", "ST", "Left Striker", "Tiền đạo trái", Att, 0, 2),
    s("ST_R", "ST", "Right Striker", "Tiền đạo phải", Att, 2, 2),
    s(
        "MC_L",
        "MC",
        "Left Central Mid",
        "Tiền vệ giữa trái",
        Mid,
        0,
        2,
    ),
    s(
        "MC_R",
        "MC",
        "Right Central Mid",
        "Tiền vệ giữa phải",
        Mid,
        2,
        2,
    ),
    s("WBL", "WBL", "Left Wing-Back", "Chạy cánh trái", Dm, 0, 1),
    s("DM", "DM", "Defensive Mid", "Tiền vệ trụ", Dm, 1, 1),
    s("WBR", "WBR", "Right Wing-Back", "Chạy cánh phải", Dm, 2, 1),
    s("DC_L", "DC", "Left Centre-Back", "Trung vệ trái", Def, 0, 3),
    s("DC_C", "DC", "Central Defender", "Trung vệ giữa", Def, 1, 3),
    s(
        "DC_R",
        "DC",
        "Right Centre-Back",
        "Trung vệ phải",
        Def,
        2,
        3,
    ),
    s("GK", "GK", "Goalkeeper", "Thủ môn", Gk, 1, 1),
];

const SLOTS_3421: [FormationSlotSpec; 11] = [
    s("ST", "ST", "Striker", "Tiền đạo cắm", Att, 1, 1),
    s("AMC_L", "AMC", "Left Inside 10", "Hộ công trái", Am, 0, 2),
    s("AMC_R", "AMC", "Right Inside 10", "Hộ công phải", Am, 2, 2),
    s("WBL", "WBL", "Left Wing-Back", "Chạy cánh trái", Mid, 0, 1),
    s(
        "MC_L",
        "MC",
        "Left Central Mid",
        "Tiền vệ giữa trái",
        Mid,
        1,
        2,
    ),
    s(
        "MC_R",
        "MC",
        "Right Central Mid",
        "Tiền vệ giữa phải",
        Mid,
        2,
        2,
    ),
    s("WBR", "WBR", "Right Wing-Back", "Chạy cánh phải", Mid, 3, 1),
    s("DC_L", "DC", "Left Centre-Back", "Trung vệ trái", Def, 0, 3),
    s("DC_C", "DC", "Central Defender", "Trung vệ giữa", Def, 1, 3),
    s(
        "DC_R",
        "DC",
        "Right Centre-Back",
        "Trung vệ phải",
        Def,
        2,
        3,
    ),
    s("GK", "GK", "Goalkeeper", "Thủ môn", Gk, 1, 1),
];

const SLOTS_4141: [FormationSlotSpec; 11] = [
    s("ST", "ST", "Striker", "Tiền đạo cắm", Att, 1, 1),
    s(
        "ML",
        "ML",
        "Left Midfielder",
        "Tiền vệ cánh trái",
        Mid,
        0,
        1,
    ),
    s(
        "MC_L",
        "MC",
        "Left Central Mid",
        "Tiền vệ giữa trái",
        Mid,
        1,
        2,
    ),
    s(
        "MC_R",
        "MC",
        "Right Central Mid",
        "Tiền vệ giữa phải",
        Mid,
        2,
        2,
    ),
    s(
        "MR",
        "MR",
        "Right Midfielder",
        "Tiền vệ cánh phải",
        Mid,
        3,
        1,
    ),
    s("DM", "DM", "Anchor (DM)", "Tiền vệ mỏ neo", Dm, 1, 1),
    s("DL", "DL", "Left Back", "Hậu vệ trái", Def, 0, 1),
    s("DC_L", "DC", "Left Centre-Back", "Trung vệ trái", Def, 1, 2),
    s(
        "DC_R",
        "DC",
        "Right Centre-Back",
        "Trung vệ phải",
        Def,
        2,
        2,
    ),
    s("DR", "DR", "Right Back", "Hậu vệ phải", Def, 3, 1),
    s("GK", "GK", "Goalkeeper", "Thủ môn", Gk, 1, 1),
];

const SLOTS_532: [FormationSlotSpec; 11] = [
    s("ST_L", "ST", "Left Striker", "Tiền đạo trái", Att, 0, 2),
    s("ST_R", "ST", "Right Striker", "Tiền đạo phải", Att, 2, 2),
    s("MC_L", "MC", "Left Central Mid", "Tiền vệ trái", Mid, 0, 3),
    s("MC_C", "MC", "Central Mid", "Tiền vệ giữa", Mid, 1, 3),
    s("MC_R", "MC", "Right Central Mid", "Tiền vệ phải", Mid, 2, 3),
    s("WBL", "WBL", "Left Wing-Back", "Chạy cánh trái", Def, 0, 1),
    s("DC_L", "DC", "Left Centre-Back", "Trung vệ trái", Def, 1, 3),
    s("DC_C", "DC", "Central Defender", "Trung vệ giữa", Def, 2, 3),
    s(
        "DC_R",
        "DC",
        "Right Centre-Back",
        "Trung vệ phải",
        Def,
        3,
        3,
    ),
    s("WBR", "WBR", "Right Wing-Back", "Chạy cánh phải", Def, 4, 1),
    s("GK", "GK", "Goalkeeper", "Thủ môn", Gk, 1, 1),
];

const SLOTS_4312: [FormationSlotSpec; 11] = [
    s("ST_L", "ST", "Left Striker", "Tiền đạo trái", Att, 0, 2),
    s("ST_R", "ST", "Right Striker", "Tiền đạo phải", Att, 2, 2),
    s("AMC", "AMC", "Playmaker (AMC)", "Hộ công số 10", Am, 1, 1),
    s("MC_L", "MC", "Left Central Mid", "Tiền vệ trái", Mid, 0, 3),
    s("MC_C", "MC", "Central Mid", "Tiền vệ giữa", Mid, 1, 3),
    s("MC_R", "MC", "Right Central Mid", "Tiền vệ phải", Mid, 2, 3),
    s("DL", "DL", "Left Back", "Hậu vệ trái", Def, 0, 1),
    s("DC_L", "DC", "Left Centre-Back", "Trung vệ trái", Def, 1, 2),
    s(
        "DC_R",
        "DC",
        "Right Centre-Back",
        "Trung vệ phải",
        Def,
        2,
        2,
    ),
    s("DR", "DR", "Right Back", "Hậu vệ phải", Def, 3, 1),
    s("GK", "GK", "Goalkeeper", "Thủ môn", Gk, 1, 1),
];
