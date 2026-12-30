//! Collapsible Dynamic Player Filter Builder UI:
//! - Custom Min–Max inputs for Age, CA, PA, Value (£ / 5m / 500k), Weekly Wage, Fit
//! - Multi-select 15 FM2013 position chips + Natural (≥18) vs Accomplished (≥15) toggle
//! - Contract Horizon (Free / ≤6m / ≤12m / ≤24m) & Squad Status filter
//! - Unlimited custom Attribute rules (`Attribute ≥ Min`, e.g. Finishing ≥ 15 & Pace ≥ 16)
//! - Player Traits (PPM) Include (`+`) and Exclude (`!`) picker across all 51 FM2013 traits
//! - Removable Active Filter Chips bar so collapsed mode keeps 85% vertical space for results

use super::super::ppm::{PPM_CATALOG, ppm_matches_query};
use super::super::*;
use super::filters::{
    ALL_15_POSITIONS, ATTR_FILTER_CATALOG, AttributeRule, ContractHorizon, FilterSubPicker,
    PosMatchMode, parse_opt_u8, squad_status_label,
};
use super::{FootFilter, ScoutPosFilter};

impl AppView {
    pub(super) fn render_dynamic_filter_panel(&self, cx: &mut Context<Self>) -> Div {
        let st = &self.live.scout_table;
        let vi = self.language == Language::Vietnamese;
        let active_count = st.active_filter_count();

        // Compact Top Strip: Name/Club/Smart Query Search + Expand/Collapse Filters + Foot/Pro toggles
        let raw_q = st.filter_input.read(cx).value().trim().to_owned();
        let smart_q = super::smart_query::parse_player_smart_query(&raw_q);
        let smart_chips = smart_q.preview_chips(vi);
        let top_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(290.))
                            .child(Input::new(&st.filter_input).small()),
                    )
                    .child({
                        let expanded = st.filters_expanded;
                        let lbl = if active_count > 0 {
                            format!(
                                "{} ({active_count}) {}",
                                self.t("Custom Filters", "Bộ lọc tùy chỉnh"),
                                if expanded { "▲" } else { "▼" }
                            )
                        } else {
                            format!(
                                "{} {}",
                                self.t("Custom Filters", "Bộ lọc tùy chỉnh"),
                                if expanded { "▲" } else { "▼" }
                            )
                        };
                        let btn = Button::new("scout-toggle-filter-builder")
                            .xsmall()
                            .icon(IconName::Settings2)
                            .label(lbl)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.filters_expanded =
                                    !this.live.scout_table.filters_expanded;
                                cx.notify();
                            }));
                        if expanded || active_count > 0 {
                            btn.primary()
                        } else {
                            btn.outline()
                        }
                    })
                    .child({
                        let active = st.pro_only;
                        let btn = Button::new("scout-pro-only")
                            .xsmall()
                            .label(self.t("Pro Mind", "Chuyên nghiệp"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.pro_only = !this.live.scout_table.pro_only;
                                this.live.scout_table.offset = 0;
                                cx.notify();
                            }));
                        if active { btn.primary() } else { btn.ghost() }
                    })
                    .child({
                        let active = st.foot_filter == FootFilter::Both;
                        let btn = Button::new("scout-foot-both")
                            .xsmall()
                            .label(self.t("2-Footed", "2 chân"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.foot_filter =
                                    if this.live.scout_table.foot_filter == FootFilter::Both {
                                        FootFilter::Any
                                    } else {
                                        FootFilter::Both
                                    };
                                this.live.scout_table.offset = 0;
                                cx.notify();
                            }));
                        if active { btn.primary() } else { btn.ghost() }
                    }),
            );

        // Removable Active Filter Chips (always visible even when filter builder is collapsed!)
        let mut chips: Vec<AnyElement> = Vec::new();
        type RemoveChipFn = Box<dyn Fn(&mut AppView, &mut Window, &mut Context<AppView>)>;
        let make_chip = |id: (&'static str, usize),
                         text: String,
                         danger: bool,
                         on_remove: RemoveChipFn,
                         cx: &mut Context<Self>|
         -> AnyElement {
            let color: Hsla = if danger {
                rgb(0xef4444).into()
            } else {
                cx.theme().primary
            };
            div()
                .id(id)
                .px_2()
                .py(px(2.))
                .rounded_sm()
                .bg(color.opacity(0.15))
                .border_1()
                .border_color(color.opacity(0.4))
                .text_xs()
                .text_color(color)
                .cursor_pointer()
                .hover(move |s| s.bg(color.opacity(0.24)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_remove(this, window, cx);
                    this.live.scout_table.offset = 0;
                    cx.notify();
                }))
                .child(format!("{text} ×"))
                .into_any_element()
        };

        for (i, chip_txt) in smart_chips.into_iter().enumerate() {
            let sky: Hsla = rgb(0x38bdf8).into();
            chips.push(
                div()
                    .id(("smart-q-chip", i))
                    .px_2()
                    .py(px(2.))
                    .rounded_sm()
                    .bg(sky.opacity(if self.dark { 0.18 } else { 0.12 }))
                    .border_1()
                    .border_color(sky.opacity(0.45))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(sky)
                    .child(format!("⚡ {chip_txt}"))
                    .into_any_element(),
            );
        }

        if st.selected_pos_mask != 0 {
            let names: Vec<&str> = ALL_15_POSITIONS
                .iter()
                .filter(|(_, bit)| st.selected_pos_mask & bit != 0)
                .map(|(code, _)| *code)
                .collect();
            let mode_tag = if st.pos_mode == PosMatchMode::Natural {
                self.t(" (Nat≥18)", " (Tự nhiên≥18)")
            } else {
                ""
            };
            chips.push(make_chip(
                ("chip-pos", 0),
                format!("{}: {}{mode_tag}", self.t("Pos", "VT"), names.join("/")),
                false,
                Box::new(|this, _, _| {
                    this.live.scout_table.selected_pos_mask = 0;
                    this.live.scout_table.pos_filter = ScoutPosFilter::All;
                }),
                cx,
            ));
        } else if st.pos_filter != ScoutPosFilter::All {
            chips.push(make_chip(
                ("chip-pos-grp", 0),
                format!("{}: {:?}", self.t("Pos", "VT"), st.pos_filter),
                false,
                Box::new(|this, _, _| {
                    this.live.scout_table.pos_filter = ScoutPosFilter::All;
                }),
                cx,
            ));
        }

        if st.min_age.is_some() || st.max_age.is_some() {
            chips.push(make_chip(
                ("chip-age", 0),
                format!(
                    "{}: {}–{}",
                    self.t("Age", "Tuổi"),
                    st.min_age.map_or_else(|| "…".into(), |v| v.to_string()),
                    st.max_age.map_or_else(|| "…".into(), |v| v.to_string())
                ),
                false,
                Box::new(|this, w, cx| {
                    this.live.scout_table.min_age = None;
                    this.live.scout_table.max_age = None;
                    this.live
                        .scout_table
                        .inputs
                        .min_age
                        .update(cx, |s, cx| s.set_value("", w, cx));
                    this.live
                        .scout_table
                        .inputs
                        .max_age
                        .update(cx, |s, cx| s.set_value("", w, cx));
                }),
                cx,
            ));
        }
        if st.min_ca.is_some() || st.max_ca.is_some() {
            chips.push(make_chip(
                ("chip-ca", 0),
                format!(
                    "CA: {}–{}",
                    st.min_ca.map_or_else(|| "…".into(), |v| v.to_string()),
                    st.max_ca.map_or_else(|| "…".into(), |v| v.to_string())
                ),
                false,
                Box::new(|this, w, cx| {
                    this.live.scout_table.min_ca = None;
                    this.live.scout_table.max_ca = None;
                    this.live
                        .scout_table
                        .inputs
                        .min_ca
                        .update(cx, |s, cx| s.set_value("", w, cx));
                    this.live
                        .scout_table
                        .inputs
                        .max_ca
                        .update(cx, |s, cx| s.set_value("", w, cx));
                }),
                cx,
            ));
        }
        if st.min_pa.is_some() || st.max_pa.is_some() {
            chips.push(make_chip(
                ("chip-pa", 0),
                format!(
                    "PA: {}–{}",
                    st.min_pa.map_or_else(|| "…".into(), |v| v.to_string()),
                    st.max_pa.map_or_else(|| "…".into(), |v| v.to_string())
                ),
                false,
                Box::new(|this, w, cx| {
                    this.live.scout_table.min_pa = None;
                    this.live.scout_table.max_pa = None;
                    this.live
                        .scout_table
                        .inputs
                        .min_pa
                        .update(cx, |s, cx| s.set_value("", w, cx));
                    this.live
                        .scout_table
                        .inputs
                        .max_pa
                        .update(cx, |s, cx| s.set_value("", w, cx));
                }),
                cx,
            ));
        }
        if st.min_value_gbp.is_some() || st.max_value_gbp.is_some() {
            chips.push(make_chip(
                ("chip-val", 0),
                format!(
                    "{}: {}–{}",
                    self.t("Value", "Giá"),
                    st.min_value_gbp
                        .map_or_else(|| "0".into(), |v| format!("£{v}")),
                    st.max_value_gbp
                        .map_or_else(|| "∞".into(), |v| format!("£{v}"))
                ),
                false,
                Box::new(|this, w, cx| {
                    this.live.scout_table.min_value_gbp = None;
                    this.live.scout_table.max_value_gbp = None;
                    this.live
                        .scout_table
                        .inputs
                        .min_val
                        .update(cx, |s, cx| s.set_value("", w, cx));
                    this.live
                        .scout_table
                        .inputs
                        .max_val
                        .update(cx, |s, cx| s.set_value("", w, cx));
                }),
                cx,
            ));
        }
        if let Some(w_max) = st.max_wage_gbp {
            chips.push(make_chip(
                ("chip-wage", 0),
                format!("{} ≤ £{w_max}/wk", self.t("Wage", "Lương")),
                false,
                Box::new(|this, w, cx| {
                    this.live.scout_table.max_wage_gbp = None;
                    this.live
                        .scout_table
                        .inputs
                        .max_wage
                        .update(cx, |s, cx| s.set_value("", w, cx));
                }),
                cx,
            ));
        }
        if let Some(fit_min) = st.min_fit {
            chips.push(make_chip(
                ("chip-fit", 0),
                format!("Fit ≥ {fit_min}"),
                false,
                Box::new(|this, w, cx| {
                    this.live.scout_table.min_fit = None;
                    this.live
                        .scout_table
                        .inputs
                        .min_fit
                        .update(cx, |s, cx| s.set_value("", w, cx));
                }),
                cx,
            ));
        }
        if st.contract_horizon != ContractHorizon::Any {
            let lbl = match st.contract_horizon {
                ContractHorizon::FreeAgent => self.t("Free Agent", "Tự do"),
                ContractHorizon::Expiring6m => self.t("Exp ≤ 6m", "Hết HĐ ≤ 6t"),
                ContractHorizon::Expiring12m => self.t("Exp ≤ 12m", "Hết HĐ ≤ 12t"),
                ContractHorizon::Expiring24m => self.t("Exp ≤ 24m", "Hết HĐ ≤ 24t"),
                ContractHorizon::Any => "",
            };
            chips.push(make_chip(
                ("chip-contract", 0),
                lbl.to_owned(),
                false,
                Box::new(|this, _, _| {
                    this.live.scout_table.contract_horizon = ContractHorizon::Any;
                    this.live.scout_table.expiring_only = false;
                }),
                cx,
            ));
        }
        if let Some(ss) = st.squad_status_filter {
            chips.push(make_chip(
                ("chip-status", 0),
                squad_status_label(ss, vi).to_owned(),
                false,
                Box::new(|this, _, _| {
                    this.live.scout_table.squad_status_filter = None;
                }),
                cx,
            ));
        }
        for (idx, rule) in st.attr_rules.iter().enumerate() {
            let def = &ATTR_FILTER_CATALOG[rule.attr_idx];
            let name = if vi { def.vi } else { def.en };
            chips.push(make_chip(
                ("chip-attr", idx),
                format!("{name} ≥ {}", rule.min),
                false,
                Box::new(move |this, _, _| {
                    if idx < this.live.scout_table.attr_rules.len() {
                        this.live.scout_table.attr_rules.remove(idx);
                    }
                }),
                cx,
            ));
        }
        for def in PPM_CATALOG {
            let bit_mask = 1u64 << def.bit;
            let name = if vi { def.vi } else { def.en };
            if st.required_ppm_mask & bit_mask != 0 {
                chips.push(make_chip(
                    ("chip-ppm-req", def.bit as usize),
                    format!("+ {name}"),
                    false,
                    Box::new(move |this, _, _| {
                        this.live.scout_table.required_ppm_mask &= !bit_mask;
                    }),
                    cx,
                ));
            }
            if st.excluded_ppm_mask & bit_mask != 0 {
                chips.push(make_chip(
                    ("chip-ppm-exc", def.bit as usize),
                    format!("! {name}"),
                    true,
                    Box::new(move |this, _, _| {
                        this.live.scout_table.excluded_ppm_mask &= !bit_mask;
                    }),
                    cx,
                ));
            }
        }

        let mut panel = div()
            .p_2()
            .rounded(px(8.))
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border.opacity(0.8))
            .flex()
            .flex_col()
            .gap_2()
            .child(top_row);

        if !chips.is_empty() {
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .children(chips),
            );
        }

        if !st.filters_expanded {
            return panel;
        }

        // Expanded Dynamic Filter Builder
        // Row A: Multi-select 15 Positions + Natural/Accomplished toggle
        let pos_row = div()
            .pt_1()
            .border_t_1()
            .border_color(cx.theme().border.opacity(0.6))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(
                div()
                    .w(px(64.))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("Positions", "Vị trí")),
            )
            .children(
                ALL_15_POSITIONS
                    .into_iter()
                    .enumerate()
                    .map(|(i, (code, bit))| {
                        let on = st.selected_pos_mask & bit != 0;
                        let btn = Button::new(("dyn-pos-bit", i))
                            .xsmall()
                            .label(code)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.scout_table.pos_filter = ScoutPosFilter::All;
                                this.live.scout_table.selected_pos_mask ^= bit;
                                this.live.scout_table.offset = 0;
                                cx.notify();
                            }));
                        if on { btn.primary() } else { btn.ghost() }
                    }),
            )
            .child({
                let nat = st.pos_mode == PosMatchMode::Natural;
                let btn = Button::new("dyn-pos-mode")
                    .xsmall()
                    .label(if nat {
                        self.t("Natural ≥18", "Tự nhiên ≥18")
                    } else {
                        self.t("Accomplished ≥15", "Thành thạo ≥15")
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.live.scout_table.pos_mode =
                            if this.live.scout_table.pos_mode == PosMatchMode::Natural {
                                PosMatchMode::Accomplished
                            } else {
                                PosMatchMode::Natural
                            };
                        this.live.scout_table.offset = 0;
                        cx.notify();
                    }));
                if nat { btn.primary() } else { btn.outline() }
            });

        // Row B: Custom Min–Max Numeric Range Inputs (Age, CA, PA, Value, Wage, Fit)
        let range_group = |label: &'static str,
                           min_inp: &Entity<InputState>,
                           max_inp: Option<&Entity<InputState>>,
                           w: f32,
                           cx: &App| {
            let mut g = div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .child(div().w(px(w)).child(Input::new(min_inp).xsmall()));
            if let Some(mx) = max_inp {
                g = g
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("–"),
                    )
                    .child(div().w(px(w)).child(Input::new(mx).xsmall()));
            }
            g
        };

        let ranges_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(range_group(
                self.t("Age", "Tuổi"),
                &st.inputs.min_age,
                Some(&st.inputs.max_age),
                48.0,
                cx,
            ))
            .child(range_group(
                "CA",
                &st.inputs.min_ca,
                Some(&st.inputs.max_ca),
                50.0,
                cx,
            ))
            .child(range_group(
                "PA",
                &st.inputs.min_pa,
                Some(&st.inputs.max_pa),
                50.0,
                cx,
            ))
            .child(range_group(
                self.t("Value £", "Giá £"),
                &st.inputs.min_val,
                Some(&st.inputs.max_val),
                66.0,
                cx,
            ))
            .child(range_group(
                self.t("Max Wage", "Lương ≤"),
                &st.inputs.max_wage,
                None,
                66.0,
                cx,
            ))
            .child(range_group(
                self.t("Fit ≥", "Fit ≥"),
                &st.inputs.min_fit,
                None,
                50.0,
                cx,
            ));

        // Row C: Contract Horizon + Squad Status + Sub-picker toggles (+ Attribute Rule / + Trait PPM)
        let contract_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .w(px(64.))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t("Contract", "Hợp đồng")),
                    )
                    .children(
                        [
                            (ContractHorizon::Any, self.t("Any", "Tất cả")),
                            (ContractHorizon::FreeAgent, self.t("Free Agent", "Tự do")),
                            (ContractHorizon::Expiring6m, self.t("≤ 6m", "≤ 6 tháng")),
                            (ContractHorizon::Expiring12m, self.t("≤ 12m", "≤ 12 tháng")),
                            (ContractHorizon::Expiring24m, self.t("≤ 24m", "≤ 24 tháng")),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (h, lbl))| {
                            let on = st.contract_horizon == h;
                            let btn = Button::new(("dyn-contract-h", i))
                                .xsmall()
                                .label(lbl)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.scout_table.contract_horizon = h;
                                    this.live.scout_table.expiring_only = false;
                                    this.live.scout_table.offset = 0;
                                    cx.notify();
                                }));
                            if on { btn.primary() } else { btn.ghost() }
                        }),
                    )
                    .child(div().w(px(8.)))
                    .when(st.has_womens_world, |row| {
                        let wf = st.world_filter;
                        let aw = st.active_world;
                        row.children(
                            [
                                (
                                    super::filters::WorldFilter::Men,
                                    self.t("Men", "Nam"),
                                    wf.resolved_is_men(aw),
                                ),
                                (
                                    super::filters::WorldFilter::Women,
                                    self.t("Women", "Nữ"),
                                    wf.resolved_is_women(aw),
                                ),
                                (
                                    super::filters::WorldFilter::All,
                                    self.t("Both", "Cả hai"),
                                    wf == super::filters::WorldFilter::All,
                                ),
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(i, (target, lbl, on))| {
                                let btn = Button::new(("dyn-world-f", i))
                                    .xsmall()
                                    .label(lbl)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.scout_table.world_filter = target;
                                        this.live.scout_table.offset = 0;
                                        cx.notify();
                                    }));
                                if on { btn.primary() } else { btn.ghost() }
                            }),
                        )
                        .child(div().w(px(8.)))
                    })
                    .children([1u8, 2, 3, 4, 5].into_iter().map(|ss| {
                        let on = st.squad_status_filter == Some(ss);
                        let short_lbl = match ss {
                            1 => self.t("Key", "Trụ cột"),
                            2 => self.t("1st Team", "Đội chính"),
                            3 => self.t("Rotation", "Xoay tua"),
                            4 => self.t("Backup", "Dự bị"),
                            _ => self.t("Prospect", "Triển vọng"),
                        };
                        let btn = Button::new(("dyn-squad-st", ss as usize))
                            .xsmall()
                            .label(short_lbl)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.scout_table.squad_status_filter =
                                    if on { None } else { Some(ss) };
                                this.live.scout_table.offset = 0;
                                cx.notify();
                            }));
                        if on { btn.primary() } else { btn.ghost() }
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child({
                        let open = st.sub_picker == FilterSubPicker::Attributes;
                        let btn = Button::new("dyn-open-attr-picker")
                            .xsmall()
                            .label(format!(
                                "+ {} ({})",
                                self.t("Attribute Rule", "Chỉ số"),
                                st.attr_rules.len()
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.scout_table.sub_picker = if open {
                                    FilterSubPicker::None
                                } else {
                                    FilterSubPicker::Attributes
                                };
                                cx.notify();
                            }));
                        if open || !st.attr_rules.is_empty() {
                            btn.primary()
                        } else {
                            btn.outline()
                        }
                    })
                    .child({
                        let open = st.sub_picker == FilterSubPicker::Traits;
                        let ppm_cnt = (st.required_ppm_mask.count_ones()
                            + st.excluded_ppm_mask.count_ones())
                            as usize;
                        let btn = Button::new("dyn-open-ppm-picker")
                            .xsmall()
                            .label(format!(
                                "+ {} ({ppm_cnt})",
                                self.t("Trait (PPM)", "Thói quen PPM")
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.scout_table.sub_picker = if open {
                                    FilterSubPicker::None
                                } else {
                                    FilterSubPicker::Traits
                                };
                                cx.notify();
                            }));
                        if open || ppm_cnt > 0 {
                            btn.primary()
                        } else {
                            btn.outline()
                        }
                    }),
            );

        panel = panel.child(pos_row).child(ranges_row).child(contract_row);

        // Sub-Picker 1: Custom Attribute Rule Builder (any of the 49 FM2013 attributes)
        if st.sub_picker == FilterSubPicker::Attributes {
            let attr_q = managerhub_domain::search_text::fold_search_text(
                st.inputs.attr_search.read(cx).value().trim(),
            );
            let min_val = parse_opt_u8(st.inputs.attr_min.read(cx).value().trim(), 20)
                .unwrap_or(15)
                .clamp(1, 20);
            let matching_attrs: Vec<(usize, &super::filters::AttrFilterDef)> = ATTR_FILTER_CATALOG
                .iter()
                .enumerate()
                .filter(|(_, d)| {
                    attr_q.is_empty()
                        || managerhub_domain::search_text::contains_folded(d.en, &attr_q)
                        || managerhub_domain::search_text::contains_folded(d.vi, &attr_q)
                        || d.key.to_ascii_lowercase().contains(&attr_q)
                })
                .take(18)
                .collect();

            panel = panel.child(
                div()
                    .p_2()
                    .rounded(px(6.))
                    .bg(cx.theme().muted.opacity(0.55))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(240.))
                                    .child(Input::new(&st.inputs.attr_search).xsmall()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Min (1–20):", "Tối thiểu (1–20):")),
                            )
                            .child(
                                div()
                                    .w(px(54.))
                                    .child(Input::new(&st.inputs.attr_min).xsmall()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t(
                                        "Click any attribute below to add rule:",
                                        "Bấm vào chỉ số bên dưới để thêm điều kiện:",
                                    )),
                            ),
                    )
                    .child(div().flex().flex_wrap().gap_1().children(
                        matching_attrs.into_iter().map(|(idx, def)| {
                            let label = if vi { def.vi } else { def.en };
                            let existing = st.attr_rules.iter().find(|r| r.attr_idx == idx);
                            let btn = Button::new(("dyn-add-attr", idx))
                                .xsmall()
                                .label(if let Some(r) = existing {
                                    format!("✓ {label} ≥{}", r.min)
                                } else {
                                    format!("+ {label} ≥{min_val}")
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let target_min = parse_opt_u8(
                                        this.live
                                            .scout_table
                                            .inputs
                                            .attr_min
                                            .read(cx)
                                            .value()
                                            .trim(),
                                        20,
                                    )
                                    .unwrap_or(15)
                                    .clamp(1, 20);
                                    if let Some(pos) = this
                                        .live
                                        .scout_table
                                        .attr_rules
                                        .iter()
                                        .position(|r| r.attr_idx == idx)
                                    {
                                        this.live.scout_table.attr_rules[pos].min = target_min;
                                    } else {
                                        this.live.scout_table.attr_rules.push(AttributeRule {
                                            attr_idx: idx,
                                            min: target_min,
                                            max: 20,
                                        });
                                    }
                                    this.live.scout_table.offset = 0;
                                    cx.notify();
                                }));
                            if existing.is_some() {
                                btn.primary()
                            } else {
                                btn.outline()
                            }
                        }),
                    )),
            );
        }

        // Sub-Picker 2: Player Traits (PPM) Include (+) / Exclude (!) Picker
        if st.sub_picker == FilterSubPicker::Traits {
            let ppm_q = managerhub_domain::search_text::fold_search_text(
                st.inputs.ppm_search.read(cx).value().trim(),
            );
            let matching_ppms: Vec<_> = PPM_CATALOG
                .iter()
                .filter(|d| ppm_matches_query(d, &ppm_q))
                .take(16)
                .collect();

            panel = panel.child(
                div()
                    .p_2()
                    .rounded(px(6.))
                    .bg(cx.theme().muted.opacity(0.55))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(260.))
                                    .child(Input::new(&st.inputs.ppm_search).xsmall()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t(
                                        "Click trait to cycle: Off → Must Have (+) → Exclude (!)",
                                        "Bấm thói quen để xoay: Tắt → Phải có (+) → Loại trừ (!)",
                                    )),
                            ),
                    )
                    .child(div().flex().flex_wrap().gap_1().children(
                        matching_ppms.into_iter().map(|def| {
                            let bit_mask = 1u64 << def.bit;
                            let req = st.required_ppm_mask & bit_mask != 0;
                            let exc = st.excluded_ppm_mask & bit_mask != 0;
                            let name = if vi { def.vi } else { def.en };
                            let label = if req {
                                format!("+ {name}")
                            } else if exc {
                                format!("! {name}")
                            } else {
                                name.to_owned()
                            };
                            let btn = Button::new(("dyn-ppm-pick", def.bit as usize))
                                .xsmall()
                                .label(label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let st = &mut this.live.scout_table;
                                    if st.required_ppm_mask & bit_mask != 0 {
                                        st.required_ppm_mask &= !bit_mask;
                                        st.excluded_ppm_mask |= bit_mask;
                                    } else if st.excluded_ppm_mask & bit_mask != 0 {
                                        st.excluded_ppm_mask &= !bit_mask;
                                    } else {
                                        st.required_ppm_mask |= bit_mask;
                                    }
                                    st.offset = 0;
                                    cx.notify();
                                }));
                            if req {
                                btn.primary()
                            } else if exc {
                                btn.danger()
                            } else {
                                btn.outline()
                            }
                        }),
                    )),
            );
        }

        panel
    }
}
