//! Dedicated FM2013 Player Traits (Preferred Moves / PPM) workspace tab (`LiveTab::Traits`).

mod catalog;
pub(super) use catalog::PpmFilter;

use super::*;
use catalog::{
    PPM_CATALOG, PpmCategory, PpmDef, PpmPolarity, active_ppm_conflicts, clear_known_ppm_bits,
    ppm_matches_query, toggle_ppm_bit,
};
use managerhub_domain::search_text::fold_search_text;
use managerhub_fm_live::PlayerVitals;

fn polarity_colors(polarity: PpmPolarity, dark: bool) -> (Hsla, Hsla) {
    match polarity {
        PpmPolarity::Positive => {
            let accent: Hsla = rgb(0x10B981).into();
            let fg: Hsla = if dark {
                rgb(0x6EE7B7).into()
            } else {
                rgb(0x047857).into()
            };
            (accent, fg)
        }
        PpmPolarity::Style => {
            let accent: Hsla = rgb(0x0EA5E9).into();
            let fg: Hsla = if dark {
                rgb(0x7DD3FC).into()
            } else {
                rgb(0x0369A1).into()
            };
            (accent, fg)
        }
        PpmPolarity::Negative => {
            let accent: Hsla = rgb(0xF43F5E).into();
            let fg: Hsla = if dark {
                rgb(0xFDA4AF).into()
            } else {
                rgb(0xBE123C).into()
            };
            (accent, fg)
        }
    }
}

fn polarity_tag(polarity: PpmPolarity, vi: bool) -> &'static str {
    match polarity {
        PpmPolarity::Positive => {
            if vi {
                "Tích cực"
            } else {
                "Positive"
            }
        }
        PpmPolarity::Style => {
            if vi {
                "Lối chơi"
            } else {
                "Style"
            }
        }
        PpmPolarity::Negative => {
            if vi {
                "Rủi ro"
            } else {
                "Risk"
            }
        }
    }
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

    /// Dedicated `LiveTab::Traits` workspace for FM2013 Preferred Moves (PPM).
    pub(super) fn live_player_traits_tab(
        &self,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(vitals) = player.editor_values().and_then(|v| v.vitals()) else {
            return div()
                .p_4()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(self.t(
                    "Player traits (Preferred Moves) are available in Editor mode.",
                    "Thói quen thi đấu (PPM) hiển thị trong chế độ Editor.",
                ))
                .into_any_element();
        };

        let uid = player.uid();
        let vi = self.language == Language::Vietnamese;
        let base_mask = vitals.preferred_moves;
        let base_lo = (base_mask as u32) as i32;
        let base_hi = ((base_mask >> 32) as u32) as i32;
        let cur_lo = self.live.draft_value(uid, "ppm_low", base_lo);
        let cur_hi = self.live.draft_value(uid, "ppm_high", base_hi);
        let current_mask = PlayerVitals::combine_preferred_moves(cur_lo, cur_hi);

        let raw_query = self.live.ppm_search.read(cx).value();
        let needle = fold_search_text(raw_query.trim());
        let filter = self.live.ppm_filter;

        let active_defs: Vec<&PpmDef> = PPM_CATALOG
            .iter()
            .filter(|def| (current_mask >> def.bit) & 1 != 0)
            .collect();
        let active_pos = active_defs
            .iter()
            .filter(|d| d.polarity == PpmPolarity::Positive)
            .count();
        let active_style = active_defs
            .iter()
            .filter(|d| d.polarity == PpmPolarity::Style)
            .count();
        let active_neg = active_defs
            .iter()
            .filter(|d| d.polarity == PpmPolarity::Negative)
            .count();
        let conflicts = active_ppm_conflicts(current_mask);

        let emerald: Hsla = rgb(0x10B981).into();
        let sky: Hsla = rgb(0x0EA5E9).into();
        let rose: Hsla = rgb(0xF43F5E).into();
        let amber: Hsla = rgb(0xF59E0B).into();

        let filter_pills: [(PpmFilter, &str, &str); 5] = [
            (PpmFilter::All, "All (51)", "Tất cả (51)"),
            (PpmFilter::ActiveOnly, "Active", "Đang bật"),
            (PpmFilter::Positive, "+ Positive", "+ Tích cực"),
            (PpmFilter::Style, "~ Tactical Style", "~ Lối chơi"),
            (
                PpmFilter::Negative,
                "! Negative / Risk",
                "! Tiêu cực / Rủi ro",
            ),
        ];

        let toolbar = div()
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
                            .flex_1()
                            .min_w(px(220.))
                            .child(
                                Icon::new(IconName::Search)
                                    .size(px(14.))
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.live.ppm_search).small()),
                            )
                            .when(!raw_query.trim().is_empty(), |row| {
                                row.child(
                                    Button::new("ppm-search-clear")
                                        .xsmall()
                                        .ghost()
                                        .icon(IconName::Close)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.live.ppm_search.update(cx, |s, cx| {
                                                s.set_value("", window, cx);
                                            });
                                            cx.notify();
                                        })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded(px(999.))
                                    .bg(emerald.opacity(0.14))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(emerald)
                                    .child(format!("+{active_pos}")),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded(px(999.))
                                    .bg(sky.opacity(0.14))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(sky)
                                    .child(format!("~{active_style}")),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded(px(999.))
                                    .bg(rose.opacity(0.14))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rose)
                                    .child(format!("!{active_neg}")),
                            )
                            .child(
                                Button::new("ppm-clear-all")
                                    .xsmall()
                                    .outline()
                                    .disabled(active_defs.is_empty())
                                    .label(self.t("Clear All", "Xóa tất cả"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let cleared = clear_known_ppm_bits(current_mask);
                                        this.stage_ppm_mask(uid, base_mask, cleared);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div().flex().flex_wrap().gap_1().children(
                            filter_pills
                                .into_iter()
                                .enumerate()
                                .map(|(i, (f, en, vi_l))| {
                                    let selected = filter == f;
                                    let btn = Button::new(("ppm-polarity-filter", i))
                                        .xsmall()
                                        .label(self.t(en, vi_l))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.ppm_filter = f;
                                            cx.notify();
                                        }));
                                    if selected { btn.primary() } else { btn.ghost() }
                                }),
                        ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                            "Green = Positive · Blue = Tactical Style · Red = Negative / Risk",
                            "Xanh lá = Tích cực · Xanh dương = Lối chơi · Đỏ = Tiêu cực / Rủi ro",
                        )),
                    ),
            );

        let active_strip = div()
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
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().foreground)
                            .child(format!(
                                "{} ({} / 51)",
                                self.t("ACTIVE PLAYER TRAITS", "THÓI QUEN ĐANG CÓ"),
                                active_defs.len()
                            )),
                    )
                    .when(!active_defs.is_empty(), |row| {
                        row.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("Click any active trait to remove", "Bấm để gỡ bỏ")),
                        )
                    }),
            )
            .child(if active_defs.is_empty() {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No preferred moves assigned yet. Pick traits from the discipline groups below.",
                        "Cầu thủ chưa có thói quen nào. Hãy chọn từ các nhóm kỹ năng bên dưới.",
                    ))
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(active_defs.iter().map(|def| {
                        let bit = def.bit;
                        let (accent, fg) = polarity_colors(def.polarity, self.dark);
                        let dirty = (base_mask >> bit) & 1 == 0;
                        div()
                            .id(SharedString::from(format!("ppm-active-{uid}-{bit}")))
                            .px_2()
                            .py(px(4.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .bg(accent.opacity(if self.dark { 0.24 } else { 0.14 }))
                            .border_1()
                            .border_color(if dirty { amber } else { accent.opacity(0.6) })
                            .hover(|s| s.opacity(0.8))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(fg)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let next = toggle_ppm_bit(current_mask, bit);
                                this.stage_ppm_mask(uid, base_mask, next);
                                cx.notify();
                            }))
                            .child(format!("✓ {}  ×", self.t(def.en, def.vi)))
                    }))
                    .into_any_element()
            })
            .when(!conflicts.is_empty(), |box_el| {
                let summary = conflicts
                    .iter()
                    .map(|(a, b)| format!("{} ↔ {}", self.t(a.en, a.vi), self.t(b.en, b.vi)))
                    .collect::<Vec<_>>()
                    .join(" · ");
                box_el.child(
                    div()
                        .px_2()
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(amber.opacity(if self.dark { 0.18 } else { 0.12 }))
                        .border_1()
                        .border_color(amber.opacity(0.65))
                        .text_xs()
                        .text_color(if self.dark {
                            rgb(0xFCD34D)
                        } else {
                            rgb(0xB45309)
                        })
                        .child(format!(
                            "{}: {summary}",
                            self.t("Opposing traits active", "Có thói quen đối lập đang bật")
                        )),
                )
            });

        let mut group_cards = Vec::new();
        for category in PpmCategory::ALL {
            let mut items: Vec<&PpmDef> = PPM_CATALOG
                .iter()
                .filter(|def| def.category == category)
                .filter(|def| ppm_matches_query(def, &needle))
                .filter(|def| match filter {
                    PpmFilter::All => true,
                    PpmFilter::ActiveOnly => (current_mask >> def.bit) & 1 != 0,
                    PpmFilter::Positive => def.polarity == PpmPolarity::Positive,
                    PpmFilter::Style => def.polarity == PpmPolarity::Style,
                    PpmFilter::Negative => def.polarity == PpmPolarity::Negative,
                })
                .collect();
            if items.is_empty() {
                continue;
            }
            items.sort_by_key(|d| (d.polarity, d.en));
            let cat_active = items
                .iter()
                .filter(|d| (current_mask >> d.bit) & 1 != 0)
                .count();

            let card = div()
                .flex_1()
                .min_w(px(300.))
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
                        .pb_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(category.title(vi)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!("{cat_active}/{}", items.len())),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .children(items.into_iter().map(|def| {
                            let bit = def.bit;
                            let is_on = (current_mask >> bit) & 1 != 0;
                            let was_on = (base_mask >> bit) & 1 != 0;
                            let dirty = is_on != was_on;
                            let (accent, fg) = polarity_colors(def.polarity, self.dark);

                            let row_bg = if is_on {
                                accent.opacity(if self.dark { 0.22 } else { 0.12 })
                            } else {
                                cx.theme().muted.opacity(0.35)
                            };
                            let row_border = if dirty {
                                amber
                            } else if is_on {
                                accent.opacity(0.65)
                            } else {
                                cx.theme().border.opacity(0.6)
                            };

                            div()
                                .id(SharedString::from(format!("ppm-bit-{uid}-{bit}")))
                                .px_2()
                                .py(px(6.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .bg(row_bg)
                                .border_1()
                                .border_color(row_border)
                                .hover(|s| s.bg(cx.theme().accent.opacity(0.65)))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let next = toggle_ppm_bit(current_mask, bit);
                                    this.stage_ppm_mask(uid, base_mask, next);
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .min_w_0()
                                        .flex_1()
                                        .child(
                                            div()
                                                .w(px(16.))
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(if is_on {
                                                    fg
                                                } else {
                                                    cx.theme().muted_foreground
                                                })
                                                .child(if is_on { "✓" } else { "+" }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(if is_on || dirty {
                                                    FontWeight::SEMIBOLD
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(if is_on {
                                                    fg
                                                } else {
                                                    cx.theme().foreground
                                                })
                                                .truncate()
                                                .child(self.t(def.en, def.vi)),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .px(px(6.))
                                        .py(px(1.))
                                        .rounded(px(999.))
                                        .bg(accent.opacity(if self.dark { 0.22 } else { 0.14 }))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(fg)
                                        .child(polarity_tag(def.polarity, vi)),
                                )
                        })),
                );

            group_cards.push(card);
        }

        let mut rows = div().flex().flex_col().gap_3();
        if group_cards.is_empty() {
            rows = rows.child(
                div()
                    .p_4()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No traits match the current search and polarity filter.",
                        "Không tìm thấy thói quen nào khớp bộ lọc hiện tại.",
                    )),
            );
        } else {
            let mut iter = group_cards.into_iter();
            while let Some(left) = iter.next() {
                let mut pair = div().flex().flex_wrap().items_start().gap_3().child(left);
                if let Some(right) = iter.next() {
                    pair = pair.child(right);
                }
                rows = rows.child(pair);
            }
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(toolbar)
            .child(active_strip)
            .child(rows)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::catalog::{
        PPM_CATALOG, PpmCategory, PpmPolarity, active_ppm_conflicts, clear_known_ppm_bits,
        ppm_matches_query, toggle_ppm_bit,
    };
    use managerhub_domain::search_text::fold_search_text;
    use std::collections::BTreeSet;

    #[test]
    fn ppm_catalog_has_51_unique_fm2013_bits_across_6_disciplines_and_3_polarities() {
        assert_eq!(PPM_CATALOG.len(), 51);
        let bits: BTreeSet<u8> = PPM_CATALOG.iter().map(|d| d.bit).collect();
        assert_eq!(bits.len(), 51);
        for &bit in &bits {
            assert!(
                bit <= 47 || (50..=52).contains(&bit),
                "unexpected bit {bit}"
            );
        }
        for cat in PpmCategory::ALL {
            assert!(
                PPM_CATALOG.iter().any(|d| d.category == cat),
                "empty category {cat:?}"
            );
        }
        assert!(
            PPM_CATALOG
                .iter()
                .any(|d| d.polarity == PpmPolarity::Positive)
        );
        assert!(PPM_CATALOG.iter().any(|d| d.polarity == PpmPolarity::Style));
        assert!(
            PPM_CATALOG
                .iter()
                .any(|d| d.polarity == PpmPolarity::Negative)
        );
    }

    #[test]
    fn ppm_toggle_conflict_and_search_work_accurately() {
        let unlisted = 1u64 << 49;
        let base = unlisted | (1u64 << 37) | (1u64 << 38);
        assert_eq!(active_ppm_conflicts(base).len(), 1);

        let toggled = toggle_ppm_bit(base, 11);
        assert_eq!((toggled >> 49) & 1, 1);
        assert_eq!((toggled >> 11) & 1, 1);

        let curls = PPM_CATALOG.iter().find(|d| d.bit == 11).unwrap();
        assert!(ppm_matches_query(curls, &fold_search_text("cua long")));
        assert!(ppm_matches_query(curls, &fold_search_text("curl")));
        assert_eq!(curls.polarity, PpmPolarity::Positive);

        let dwells = PPM_CATALOG.iter().find(|d| d.bit == 30).unwrap();
        assert_eq!(dwells.polarity, PpmPolarity::Negative);

        let cleared = clear_known_ppm_bits(toggled);
        assert_eq!(cleared, unlisted);
    }
}
