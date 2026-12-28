//! Official FM2013 Preferred Moves (PPM — 51 cataloged bits in `u64` at `person + 276`),
//! grouped into 6 football disciplines with Positive / Tactical Style / Negative polarity,
//! opposing-trait conflict pairs, and pure bitmask + diacritic-insensitive search helpers.

use managerhub_domain::search_text::contains_folded;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui::live) enum PpmFilter {
    #[default]
    All,
    ActiveOnly,
    Positive,
    Style,
    Negative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::ui::live) enum PpmPolarity {
    Positive,
    Style,
    Negative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::live) enum PpmCategory {
    Finishing,
    Technical,
    Movement,
    Passing,
    Dribbling,
    Defending,
}

impl PpmCategory {
    pub(super) const ALL: [Self; 6] = [
        Self::Finishing,
        Self::Technical,
        Self::Movement,
        Self::Passing,
        Self::Dribbling,
        Self::Defending,
    ];

    pub(super) fn title(self, vi: bool) -> &'static str {
        match self {
            Self::Finishing => {
                if vi {
                    "Dứt điểm & Kỹ thuật sút"
                } else {
                    "Finishing & Shooting"
                }
            }
            Self::Technical => {
                if vi {
                    "Bóng chết & Kỹ thuật chân"
                } else {
                    "Technical & Set-Pieces"
                }
            }
            Self::Movement => {
                if vi {
                    "Di chuyển & Chọn vị trí"
                } else {
                    "Movement & Positioning"
                }
            }
            Self::Passing => {
                if vi {
                    "Chuyền bóng & Điều tiết"
                } else {
                    "Passing & Playmaking"
                }
            }
            Self::Dribbling => {
                if vi {
                    "Rê dắt & Cầm bóng"
                } else {
                    "Dribbling & Ball Carrying"
                }
            }
            Self::Defending => {
                if vi {
                    "Phòng ngự & Kỷ luật"
                } else {
                    "Defending & Discipline"
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(in crate::ui::live) struct PpmDef {
    pub bit: u8,
    pub category: PpmCategory,
    pub polarity: PpmPolarity,
    pub en: &'static str,
    pub vi: &'static str,
}

/// Mutually opposing trait pairs that conflict tactically if enabled together.
pub(super) const PPM_CONFLICT_PAIRS: &[(u8, u8)] = &[
    (37, 38), // Dives into tackles <-> Does not dive into tackles
    (51, 52), // Runs with ball often <-> Runs with ball rarely
    (39, 40), // Cuts inside <-> Hugs line
    (5, 33),  // Gets forward whenever possible <-> Stays back at all times
    (7, 25),  // Tries killer balls often <-> Plays no through balls
    (28, 29), // Moves ball to right foot <-> Moves ball to left foot before dribble
    (9, 10),  // Shoots with power <-> Places shots
];

/// All 51 official FM2013 Preferred Moves (zero-indexed bits in `u64` at `person + 276`).
pub(in crate::ui::live) const PPM_CATALOG: &[PpmDef] = &[
    // 1. Finishing & Shooting (9)
    PpmDef {
        bit: 10,
        category: PpmCategory::Finishing,
        polarity: PpmPolarity::Positive,
        en: "Places shots",
        vi: "Đặt lòng chuẩn xác",
    },
    PpmDef {
        bit: 11,
        category: PpmCategory::Finishing,
        polarity: PpmPolarity::Positive,
        en: "Curls ball",
        vi: "Cứa lòng xoáy",
    },
    PpmDef {
        bit: 12,
        category: PpmCategory::Finishing,
        polarity: PpmPolarity::Positive,
        en: "Likes to round keeper",
        vi: "Lừa qua thủ môn",
    },
    PpmDef {
        bit: 21,
        category: PpmCategory::Finishing,
        polarity: PpmPolarity::Positive,
        en: "Likes to lob keeper",
        vi: "Lốp bóng qua đầu thủ môn",
    },
    PpmDef {
        bit: 42,
        category: PpmCategory::Finishing,
        polarity: PpmPolarity::Positive,
        en: "Tries first time shots",
        vi: "Dứt điểm một chạm",
    },
    PpmDef {
        bit: 9,
        category: PpmCategory::Finishing,
        polarity: PpmPolarity::Style,
        en: "Shoots with power",
        vi: "Sút căng uy lực",
    },
    PpmDef {
        bit: 8,
        category: PpmCategory::Finishing,
        polarity: PpmPolarity::Style,
        en: "Shoots from distance",
        vi: "Sút xa ngoài vòng cấm",
    },
    PpmDef {
        bit: 18,
        category: PpmCategory::Finishing,
        polarity: PpmPolarity::Style,
        en: "Plays with back to goal",
        vi: "Làm tường quay lưng khung thành",
    },
    PpmDef {
        bit: 23,
        category: PpmCategory::Finishing,
        polarity: PpmPolarity::Style,
        en: "Attempts overhead kicks",
        vi: "Móc bóng xe đạp chổng ngược",
    },
    // 2. Technical & Set-Pieces (6)
    PpmDef {
        bit: 14,
        category: PpmCategory::Technical,
        polarity: PpmPolarity::Positive,
        en: "Uses outside of foot",
        vi: "Dùng má ngoài bàn chân",
    },
    PpmDef {
        bit: 50,
        category: PpmCategory::Technical,
        polarity: PpmPolarity::Positive,
        en: "Possesses long flat throw",
        vi: "Ném biên xa cực mạnh",
    },
    PpmDef {
        bit: 36,
        category: PpmCategory::Technical,
        polarity: PpmPolarity::Style,
        en: "Tries long range free kicks",
        vi: "Sút phạt trực tiếp tầm xa",
    },
    PpmDef {
        bit: 45,
        category: PpmCategory::Technical,
        polarity: PpmPolarity::Style,
        en: "Hits free kicks with power",
        vi: "Sút phạt căng uy lực",
    },
    PpmDef {
        bit: 28,
        category: PpmCategory::Technical,
        polarity: PpmPolarity::Negative,
        en: "Moves ball to right foot before dribble",
        vi: "Đổi sang chân phải trước khi rê",
    },
    PpmDef {
        bit: 29,
        category: PpmCategory::Technical,
        polarity: PpmPolarity::Negative,
        en: "Moves ball to left foot before dribble",
        vi: "Đổi sang chân trái trước khi rê",
    },
    // 3. Movement & Positioning (13)
    PpmDef {
        bit: 4,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Positive,
        en: "Moves into channels",
        vi: "Di chuyển vào khoảng trống biên",
    },
    PpmDef {
        bit: 13,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Positive,
        en: "Likes to try to beat offside trap",
        vi: "Phá bẫy việt vị",
    },
    PpmDef {
        bit: 31,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Positive,
        en: "Arrives late in opponent's area",
        vi: "Băng vào vòng cấm tuyến hai",
    },
    PpmDef {
        bit: 3,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Style,
        en: "Gets into opposition area",
        vi: "Xâm nhập vòng cấm đối phương",
    },
    PpmDef {
        bit: 5,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Style,
        en: "Gets forward whenever possible",
        vi: "Dâng cao tấn công khi có thể",
    },
    PpmDef {
        bit: 19,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Style,
        en: "Comes deep to get ball",
        vi: "Lùi sâu nhận bóng",
    },
    PpmDef {
        bit: 33,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Style,
        en: "Stays back at all times",
        vi: "Luôn giữ vị trí phòng ngự",
    },
    PpmDef {
        bit: 39,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Style,
        en: "Cuts inside",
        vi: "Bó vào trung lộ",
    },
    PpmDef {
        bit: 40,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Style,
        en: "Hugs line",
        vi: "Bám sát đường biên",
    },
    PpmDef {
        bit: 44,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Style,
        en: "Likes ball played into feet",
        vi: "Thích nhận bóng vào chân",
    },
    PpmDef {
        bit: 0,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Style,
        en: "Runs with ball down left",
        vi: "Đi bóng dọc biên trái",
    },
    PpmDef {
        bit: 1,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Style,
        en: "Runs with ball down right",
        vi: "Đi bóng dọc biên phải",
    },
    PpmDef {
        bit: 2,
        category: PpmCategory::Movement,
        polarity: PpmPolarity::Style,
        en: "Runs with ball through centre",
        vi: "Đi bóng thẳng trung lộ",
    },
    // 4. Passing & Playmaking (10)
    PpmDef {
        bit: 7,
        category: PpmCategory::Passing,
        polarity: PpmPolarity::Positive,
        en: "Tries killer balls often",
        vi: "Chọc khe quyết định thường xuyên",
    },
    PpmDef {
        bit: 20,
        category: PpmCategory::Passing,
        polarity: PpmPolarity::Positive,
        en: "Plays one-twos",
        vi: "Phối hợp bật tường một-hai",
    },
    PpmDef {
        bit: 22,
        category: PpmCategory::Passing,
        polarity: PpmPolarity::Positive,
        en: "Dictates tempo",
        vi: "Điều tiết nhịp độ trận đấu",
    },
    PpmDef {
        bit: 32,
        category: PpmCategory::Passing,
        polarity: PpmPolarity::Positive,
        en: "Tries to play way out of trouble",
        vi: "Thoát pressing bằng kỹ thuật",
    },
    PpmDef {
        bit: 47,
        category: PpmCategory::Passing,
        polarity: PpmPolarity::Positive,
        en: "Switches ball to other flank",
        vi: "Chuyển cánh mở bóng sang biên đối diện",
    },
    PpmDef {
        bit: 6,
        category: PpmCategory::Passing,
        polarity: PpmPolarity::Style,
        en: "Plays short simple passes",
        vi: "Chuyền ngắn đơn giản",
    },
    PpmDef {
        bit: 43,
        category: PpmCategory::Passing,
        polarity: PpmPolarity::Style,
        en: "Tries long range passes",
        vi: "Chuyền dài vượt tuyến",
    },
    PpmDef {
        bit: 24,
        category: PpmCategory::Passing,
        polarity: PpmPolarity::Negative,
        en: "Looks for pass rather than shot",
        vi: "Ưu tiên chuyền hơn dứt điểm",
    },
    PpmDef {
        bit: 25,
        category: PpmCategory::Passing,
        polarity: PpmPolarity::Negative,
        en: "Plays no through balls",
        vi: "Không thực hiện đường chọc khe",
    },
    PpmDef {
        bit: 26,
        category: PpmCategory::Passing,
        polarity: PpmPolarity::Negative,
        en: "Stops play",
        vi: "Dừng bóng làm chậm nhịp",
    },
    // 5. Dribbling & Ball Carrying (6)
    PpmDef {
        bit: 27,
        category: PpmCategory::Dribbling,
        polarity: PpmPolarity::Positive,
        en: "Knocks ball past opponent",
        vi: "Đẩy bóng vượt qua đối thủ bằng tốc độ",
    },
    PpmDef {
        bit: 35,
        category: PpmCategory::Dribbling,
        polarity: PpmPolarity::Style,
        en: "Tries tricks",
        vi: "Ưa dùng kỹ thuật qua người",
    },
    PpmDef {
        bit: 46,
        category: PpmCategory::Dribbling,
        polarity: PpmPolarity::Style,
        en: "Likes to beat man repeatedly",
        vi: "Rê qua đối thủ nhiều lần",
    },
    PpmDef {
        bit: 51,
        category: PpmCategory::Dribbling,
        polarity: PpmPolarity::Style,
        en: "Runs with ball often",
        vi: "Thường xuyên đi bóng",
    },
    PpmDef {
        bit: 52,
        category: PpmCategory::Dribbling,
        polarity: PpmPolarity::Negative,
        en: "Runs with ball rarely",
        vi: "Hiếm khi đi bóng",
    },
    PpmDef {
        bit: 30,
        category: PpmCategory::Dribbling,
        polarity: PpmPolarity::Negative,
        en: "Dwells on ball",
        vi: "Giữ bóng lâu trong chân (rườm rà)",
    },
    // 6. Defending & Discipline (7)
    PpmDef {
        bit: 38,
        category: PpmCategory::Defending,
        polarity: PpmPolarity::Positive,
        en: "Does not dive into tackles",
        vi: "Không xoạc bóng liều lĩnh",
    },
    PpmDef {
        bit: 41,
        category: PpmCategory::Defending,
        polarity: PpmPolarity::Positive,
        en: "Gets crowd going",
        vi: "Khuấy động khán giả",
    },
    PpmDef {
        bit: 15,
        category: PpmCategory::Defending,
        polarity: PpmPolarity::Style,
        en: "Marks opponent tightly",
        vi: "Kèm người chặt",
    },
    PpmDef {
        bit: 34,
        category: PpmCategory::Defending,
        polarity: PpmPolarity::Negative,
        en: "Avoids using weaker foot",
        vi: "Tránh dùng chân không thuận",
    },
    PpmDef {
        bit: 37,
        category: PpmCategory::Defending,
        polarity: PpmPolarity::Negative,
        en: "Dives into tackles",
        vi: "Xoạc bóng quyết liệt (dễ dính thẻ)",
    },
    PpmDef {
        bit: 16,
        category: PpmCategory::Defending,
        polarity: PpmPolarity::Negative,
        en: "Winds up opponents",
        vi: "Khiêu khích đối thủ",
    },
    PpmDef {
        bit: 17,
        category: PpmCategory::Defending,
        polarity: PpmPolarity::Negative,
        en: "Argues with officials",
        vi: "Tranh cãi với trọng tài",
    },
];

/// Pure helper: toggle one PPM bit in a 64-bit mask without touching any other bits.
pub(super) const fn toggle_ppm_bit(mask: u64, bit: u8) -> u64 {
    if bit >= 64 {
        mask
    } else {
        mask ^ (1u64 << bit)
    }
}

/// Pure helper: clear only the 51 cataloged PPM bits while preserving unlisted bits (e.g. bit 49).
pub(super) fn clear_known_ppm_bits(mask: u64) -> u64 {
    let mut known = 0u64;
    for def in PPM_CATALOG {
        known |= 1u64 << def.bit;
    }
    mask & !known
}

/// Pure helper: find any active mutually conflicting trait pairs in `mask`.
pub(super) fn active_ppm_conflicts(mask: u64) -> Vec<(&'static PpmDef, &'static PpmDef)> {
    PPM_CONFLICT_PAIRS
        .iter()
        .filter(|&&(a, b)| ((mask >> a) & 1 != 0) && ((mask >> b) & 1 != 0))
        .filter_map(|&(a, b)| {
            let da = PPM_CATALOG.iter().find(|d| d.bit == a)?;
            let db = PPM_CATALOG.iter().find(|d| d.bit == b)?;
            Some((da, db))
        })
        .collect()
}

/// Pure helper: diacritic-insensitive match against EN/VI trait title and category title.
pub(in crate::ui::live) fn ppm_matches_query(def: &PpmDef, needle_folded: &str) -> bool {
    if needle_folded.is_empty() {
        return true;
    }
    contains_folded(def.en, needle_folded)
        || contains_folded(def.vi, needle_folded)
        || contains_folded(def.category.title(false), needle_folded)
        || contains_folded(def.category.title(true), needle_folded)
}
