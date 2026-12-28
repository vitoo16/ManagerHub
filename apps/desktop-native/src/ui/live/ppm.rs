//! FM2013 Player Preferred Moves (PPM — 64-bit bitmask at `person + 276`).
//!
//! All 51 official FM2013 Preferred Moves (bits `0..=47` and `50..=52`) are organized
//! into 5 football categories with EN/VI labels. Toggling any trait mutates only its
//! single bit via `ppm_low` (`0..=31`) or `ppm_high` (`32..=63`), preserving all
//! other/unlisted bits (such as bit 49) bit-for-bit untouched.

use super::*;
use managerhub_fm_live::PlayerVitals;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum PpmFilter {
    #[default]
    All,
    ActiveOnly,
    Movement,
    Passing,
    Shooting,
    Dribbling,
    Defending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PpmCategory {
    Movement,
    Passing,
    Shooting,
    Dribbling,
    Defending,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct PpmDef {
    pub bit: u8,
    pub category: PpmCategory,
    pub en: &'static str,
    pub vi: &'static str,
}

/// Official FM2013 Preferred Moves bit definitions (zero-indexed bits in `u64` at `person + 276`).
pub(super) const PPM_CATALOG: &[PpmDef] = &[
    // Movement & Positioning (13)
    PpmDef {
        bit: 0,
        category: PpmCategory::Movement,
        en: "Runs with ball down left",
        vi: "Đi bóng dọc biên trái",
    },
    PpmDef {
        bit: 1,
        category: PpmCategory::Movement,
        en: "Runs with ball down right",
        vi: "Đi bóng dọc biên phải",
    },
    PpmDef {
        bit: 2,
        category: PpmCategory::Movement,
        en: "Runs with ball through centre",
        vi: "Đi bóng thẳng trung lộ",
    },
    PpmDef {
        bit: 3,
        category: PpmCategory::Movement,
        en: "Gets into opposition area",
        vi: "Xâm nhập vòng cấm đối phương",
    },
    PpmDef {
        bit: 4,
        category: PpmCategory::Movement,
        en: "Moves into channels",
        vi: "Di chuyển vào khoảng trống biên",
    },
    PpmDef {
        bit: 5,
        category: PpmCategory::Movement,
        en: "Gets forward whenever possible",
        vi: "Dâng cao tấn công bất cứ khi nào có thể",
    },
    PpmDef {
        bit: 13,
        category: PpmCategory::Movement,
        en: "Likes to try to beat offside trap",
        vi: "Thích phá bẫy việt vị",
    },
    PpmDef {
        bit: 19,
        category: PpmCategory::Movement,
        en: "Comes deep to get ball",
        vi: "Lùi sâu nhận bóng",
    },
    PpmDef {
        bit: 31,
        category: PpmCategory::Movement,
        en: "Arrives late in opponent's area",
        vi: "Băng vào vòng cấm tuyến hai",
    },
    PpmDef {
        bit: 33,
        category: PpmCategory::Movement,
        en: "Stays back at all times",
        vi: "Luôn giữ vị trí phòng ngự",
    },
    PpmDef {
        bit: 39,
        category: PpmCategory::Movement,
        en: "Cuts inside",
        vi: "Bó vào trung lộ",
    },
    PpmDef {
        bit: 40,
        category: PpmCategory::Movement,
        en: "Hugs line",
        vi: "Bám sát đường biên",
    },
    PpmDef {
        bit: 44,
        category: PpmCategory::Movement,
        en: "Likes ball played into feet",
        vi: "Thích nhận bóng vào chân",
    },
    // Passing & Playmaking (10)
    PpmDef {
        bit: 6,
        category: PpmCategory::Passing,
        en: "Plays short simple passes",
        vi: "Chuyền ngắn đơn giản",
    },
    PpmDef {
        bit: 7,
        category: PpmCategory::Passing,
        en: "Tries killer balls often",
        vi: "Thường xuyên chọc khe quyết định",
    },
    PpmDef {
        bit: 20,
        category: PpmCategory::Passing,
        en: "Plays one-twos",
        vi: "Phối hợp bật tường một-hai",
    },
    PpmDef {
        bit: 22,
        category: PpmCategory::Passing,
        en: "Dictates tempo",
        vi: "Điều tiết nhịp độ trận đấu",
    },
    PpmDef {
        bit: 24,
        category: PpmCategory::Passing,
        en: "Looks for pass rather than shot",
        vi: "Ưu tiên chuyền hơn dứt điểm",
    },
    PpmDef {
        bit: 25,
        category: PpmCategory::Passing,
        en: "Plays no through balls",
        vi: "Không thực hiện đường chọc khe",
    },
    PpmDef {
        bit: 26,
        category: PpmCategory::Passing,
        en: "Stops play",
        vi: "Giữ bóng làm chậm nhịp",
    },
    PpmDef {
        bit: 32,
        category: PpmCategory::Passing,
        en: "Tries to play way out of trouble",
        vi: "Thoát pressing bằng kỹ thuật",
    },
    PpmDef {
        bit: 43,
        category: PpmCategory::Passing,
        en: "Tries long range passes",
        vi: "Thích chuyền dài vượt tuyến",
    },
    PpmDef {
        bit: 47,
        category: PpmCategory::Passing,
        en: "Switches ball to other flank",
        vi: "Chuyển cánh mở bóng sang biên đối diện",
    },
    // Shooting & Finishing (11)
    PpmDef {
        bit: 8,
        category: PpmCategory::Shooting,
        en: "Shoots from distance",
        vi: "Sút xa ngoài vòng cấm",
    },
    PpmDef {
        bit: 9,
        category: PpmCategory::Shooting,
        en: "Shoots with power",
        vi: "Dứt điểm uy lực",
    },
    PpmDef {
        bit: 10,
        category: PpmCategory::Shooting,
        en: "Places shots",
        vi: "Đặt lòng chuẩn xác",
    },
    PpmDef {
        bit: 11,
        category: PpmCategory::Shooting,
        en: "Curls ball",
        vi: "Cứa lòng xoáy",
    },
    PpmDef {
        bit: 12,
        category: PpmCategory::Shooting,
        en: "Likes to round keeper",
        vi: "Thích lừa qua thủ môn",
    },
    PpmDef {
        bit: 18,
        category: PpmCategory::Shooting,
        en: "Plays with back to goal",
        vi: "Làm tường quay lưng về khung thành",
    },
    PpmDef {
        bit: 21,
        category: PpmCategory::Shooting,
        en: "Likes to lob keeper",
        vi: "Thích lốp bóng qua đầu thủ môn",
    },
    PpmDef {
        bit: 23,
        category: PpmCategory::Shooting,
        en: "Attempts overhead kicks",
        vi: "Thực hiện móc bóng xe đạp chổng ngược",
    },
    PpmDef {
        bit: 42,
        category: PpmCategory::Shooting,
        en: "Tries first time shots",
        vi: "Dứt điểm một chạm",
    },
    PpmDef {
        bit: 36,
        category: PpmCategory::Shooting,
        en: "Tries long range free kicks",
        vi: "Sút phạt trực tiếp từ cự ly xa",
    },
    PpmDef {
        bit: 45,
        category: PpmCategory::Shooting,
        en: "Hits free kicks with power",
        vi: "Sút phạt căng uy lực",
    },
    // Dribbling & Footwork (9)
    PpmDef {
        bit: 14,
        category: PpmCategory::Dribbling,
        en: "Uses outside of foot",
        vi: "Dùng má ngoài bàn chân",
    },
    PpmDef {
        bit: 27,
        category: PpmCategory::Dribbling,
        en: "Knocks ball past opponent",
        vi: "Đẩy bóng vượt qua đối thủ bằng tốc độ",
    },
    PpmDef {
        bit: 28,
        category: PpmCategory::Dribbling,
        en: "Moves ball to right foot before dribble",
        vi: "Đổi sang chân phải trước khi rê bóng",
    },
    PpmDef {
        bit: 29,
        category: PpmCategory::Dribbling,
        en: "Moves ball to left foot before dribble",
        vi: "Đổi sang chân trái trước khi rê bóng",
    },
    PpmDef {
        bit: 30,
        category: PpmCategory::Dribbling,
        en: "Dwells on ball",
        vi: "Giữ bóng lâu trong chân",
    },
    PpmDef {
        bit: 34,
        category: PpmCategory::Dribbling,
        en: "Avoids using weaker foot",
        vi: "Tránh dùng chân không thuận",
    },
    PpmDef {
        bit: 35,
        category: PpmCategory::Dribbling,
        en: "Tries tricks",
        vi: "Ưa dùng kỹ thuật qua người",
    },
    PpmDef {
        bit: 46,
        category: PpmCategory::Dribbling,
        en: "Likes to beat man repeatedly",
        vi: "Thích rê qua đối thủ nhiều lần",
    },
    PpmDef {
        bit: 51,
        category: PpmCategory::Dribbling,
        en: "Runs with ball often",
        vi: "Thường xuyên đi bóng",
    },
    PpmDef {
        bit: 52,
        category: PpmCategory::Dribbling,
        en: "Runs with ball rarely",
        vi: "Hiếm khi đi bóng",
    },
    // Defending & Mentality (7)
    PpmDef {
        bit: 15,
        category: PpmCategory::Defending,
        en: "Marks opponent tightly",
        vi: "Kèm người chặt",
    },
    PpmDef {
        bit: 16,
        category: PpmCategory::Defending,
        en: "Winds up opponents",
        vi: "Khiêu khích đối thủ",
    },
    PpmDef {
        bit: 17,
        category: PpmCategory::Defending,
        en: "Argues with officials",
        vi: "Tranh cãi với trọng tài",
    },
    PpmDef {
        bit: 37,
        category: PpmCategory::Defending,
        en: "Dives into tackles",
        vi: "Xoạc bóng quyết liệt",
    },
    PpmDef {
        bit: 38,
        category: PpmCategory::Defending,
        en: "Does not dive into tackles",
        vi: "Không xoạc bóng liều lĩnh",
    },
    PpmDef {
        bit: 41,
        category: PpmCategory::Defending,
        en: "Gets crowd going",
        vi: "Khuấy động khán giả",
    },
    PpmDef {
        bit: 50,
        category: PpmCategory::Defending,
        en: "Possesses long flat throw",
        vi: "Ném biên xa cực mạnh",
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

/// Pure helper: count active traits among the 51 cataloged FM2013 Preferred Moves.
pub(super) fn active_ppm_count(mask: u64) -> usize {
    PPM_CATALOG
        .iter()
        .filter(|def| (mask >> def.bit) & 1 != 0)
        .count()
}

impl AppView {
    fn stage_ppm_mask(&mut self, uid: u32, base_mask: u64, next_mask: u64) {
        let base_lo = (base_mask as u32) as i32;
        let base_hi = ((base_mask >> 32) as u32) as i32;
        let next_lo = (next_mask as u32) as i32;
        let next_hi = ((next_mask >> 32) as u32) as i32;

        let mut edits = Vec::new();
        let cur_lo = self.live.draft_value(uid, "ppm_low", base_lo);
        let cur_hi = self.live.draft_value(uid, "ppm_high", base_hi);
        if next_lo != cur_lo {
            edits.push(("ppm_low".to_owned(), base_lo, next_lo));
        }
        if next_hi != cur_hi {
            edits.push(("ppm_high".to_owned(), base_hi, next_hi));
        }
        if !edits.is_empty() {
            self.live.apply_player_quick_preset(uid, &edits);
        }
    }

    /// Interactive FM2013 Player Traits (Preferred Moves) checklist card for `LiveTab::Attributes`.
    pub(super) fn live_player_ppm_card(
        &self,
        uid: u32,
        base_mask: u64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let base_lo = (base_mask as u32) as i32;
        let base_hi = ((base_mask >> 32) as u32) as i32;
        let cur_lo = self.live.draft_value(uid, "ppm_low", base_lo);
        let cur_hi = self.live.draft_value(uid, "ppm_high", base_hi);
        let current_mask = PlayerVitals::combine_preferred_moves(cur_lo, cur_hi);
        let active_count = active_ppm_count(current_mask);
        let filter = self.live.ppm_filter;

        let filter_tabs: [(PpmFilter, &str, &str); 7] = [
            (PpmFilter::All, "All (51)", "Tất cả (51)"),
            (PpmFilter::ActiveOnly, "Active", "Đang có"),
            (PpmFilter::Movement, "Movement", "Di chuyển"),
            (PpmFilter::Passing, "Passing", "Chuyền bóng"),
            (PpmFilter::Shooting, "Shooting", "Dứt điểm"),
            (PpmFilter::Dribbling, "Dribbling", "Rê bóng"),
            (PpmFilter::Defending, "Defending", "Phòng ngự"),
        ];

        let visible: Vec<&PpmDef> = PPM_CATALOG
            .iter()
            .filter(|def| match filter {
                PpmFilter::All => true,
                PpmFilter::ActiveOnly => (current_mask >> def.bit) & 1 != 0,
                PpmFilter::Movement => def.category == PpmCategory::Movement,
                PpmFilter::Passing => def.category == PpmCategory::Passing,
                PpmFilter::Shooting => def.category == PpmCategory::Shooting,
                PpmFilter::Dribbling => def.category == PpmCategory::Dribbling,
                PpmFilter::Defending => def.category == PpmCategory::Defending,
            })
            .collect();

        let emerald: Hsla = rgb(0x10B981).into();
        let amber: Hsla = rgb(0xF59E0B).into();

        div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(self.t(
                                        "PLAYER TRAITS · PREFERRED MOVES (PPM)",
                                        "THÓI QUEN THI ĐẤU · PREFERRED MOVES (PPM)",
                                    )),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py(px(1.))
                                    .rounded(px(999.))
                                    .bg(emerald.opacity(0.16))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(emerald)
                                    .child(format!(
                                        "{active_count} {}",
                                        self.t("active", "đang bật")
                                    )),
                            ),
                    )
                    .child(
                        Button::new("ppm-clear-all")
                            .xsmall()
                            .ghost()
                            .disabled(active_count == 0)
                            .label(self.t("Clear Traits", "Bỏ tất cả"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let cleared = clear_known_ppm_bits(current_mask);
                                this.stage_ppm_mask(uid, base_mask, cleared);
                                cx.notify();
                            })),
                    ),
            )
            .child(div().flex().flex_wrap().gap_1().children(
                filter_tabs.into_iter().enumerate().map(|(i, (f, en, vi))| {
                    let selected = filter == f;
                    let btn = Button::new(("ppm-filter", i))
                        .xsmall()
                        .label(self.t(en, vi))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.ppm_filter = f;
                            cx.notify();
                        }));
                    if selected { btn.primary() } else { btn.ghost() }
                }),
            ))
            .child(if visible.is_empty() {
                div()
                    .py_2()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No active player traits yet. Switch to All to assign traits.",
                        "Cầu thủ chưa có thói quen thi đấu nào. Chọn Tất cả để gán thêm.",
                    ))
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(visible.into_iter().map(|def| {
                        let bit = def.bit;
                        let is_on = (current_mask >> bit) & 1 != 0;
                        let was_on = (base_mask >> bit) & 1 != 0;
                        let dirty = is_on != was_on;
                        let bg = if is_on {
                            emerald.opacity(if self.dark { 0.24 } else { 0.16 })
                        } else {
                            cx.theme().muted.opacity(0.45)
                        };
                        let border = if dirty {
                            amber
                        } else if is_on {
                            emerald.opacity(0.65)
                        } else {
                            cx.theme().border.opacity(0.75)
                        };
                        let fg = if is_on {
                            if self.dark {
                                rgb(0x6EE7B7).into()
                            } else {
                                rgb(0x047857).into()
                            }
                        } else {
                            cx.theme().muted_foreground
                        };
                        div()
                            .id(SharedString::from(format!("ppm-bit-{uid}-{bit}")))
                            .px_2()
                            .py(px(4.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .bg(bg)
                            .border_1()
                            .border_color(border)
                            .hover(|s| s.bg(cx.theme().accent.opacity(0.75)))
                            .text_xs()
                            .font_weight(if is_on || dirty {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(fg)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let next = toggle_ppm_bit(current_mask, bit);
                                this.stage_ppm_mask(uid, base_mask, next);
                                cx.notify();
                            }))
                            .child(format!(
                                "{} {}",
                                if is_on { "✓" } else { "+" },
                                self.t(def.en, def.vi)
                            ))
                    }))
                    .into_any_element()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{PPM_CATALOG, active_ppm_count, clear_known_ppm_bits, toggle_ppm_bit};
    use std::collections::BTreeSet;

    #[test]
    fn ppm_catalog_has_51_unique_fm2013_bits() {
        assert_eq!(PPM_CATALOG.len(), 51);
        let bits: BTreeSet<u8> = PPM_CATALOG.iter().map(|d| d.bit).collect();
        assert_eq!(bits.len(), 51);
        for &bit in &bits {
            assert!(
                bit <= 47 || (50..=52).contains(&bit),
                "unexpected bit {bit}"
            );
        }
    }

    #[test]
    fn ppm_toggle_and_clear_preserve_unlisted_bits() {
        // Bit 49 observed in live FM2013 (Timmy Simons) must never be clobbered.
        let unlisted = 1u64 << 49;
        let base = unlisted | (1u64 << 15) | (1u64 << 37);
        assert_eq!(active_ppm_count(base), 2);
        let toggled = toggle_ppm_bit(base, 10);
        assert_eq!(active_ppm_count(toggled), 3);
        assert_eq!((toggled >> 49) & 1, 1);
        let cleared = clear_known_ppm_bits(toggled);
        assert_eq!(active_ppm_count(cleared), 0);
        assert_eq!(cleared, unlisted);
    }
}
