//! Collapsible Dynamic Staff Filter Panel (Search, Age/CA/PA/Max Wage, Specialty,
//! Contract Horizon, Player/Staff toggle, 26-Attribute Rule Builder & removable chips).

use super::super::*;
use super::filters::{
    STAFF_ATTR_CATALOG, StaffAttrRule, StaffJobCategoryFilter, StaffSpecialtyFilter,
};
use crate::ui::live::scout_table::filters::{ContractHorizon, WorldFilter, parse_opt_u8};

impl AppView {
    pub(super) fn render_staff_filter_panel(&self, cx: &mut Context<Self>) -> Div {
        let st = &self.live.staff_table;
        if !st.filters_expanded {
            return div();
        }
        let vi = self.language == Language::Vietnamese;
        let num_box = |label: &'static str,
                       min_in: &Entity<InputState>,
                       max_in: &Entity<InputState>,
                       cx: &App| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .child(div().w(px(58.)).child(Input::new(min_in).xsmall()))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("–"),
                )
                .child(div().w(px(58.)).child(Input::new(max_in).xsmall()))
        };

        let pending_def = STAFF_ATTR_CATALOG
            .get(st.pending_attr_idx)
            .unwrap_or(&STAFF_ATTR_CATALOG[0]);
        let pending_label = if vi { pending_def.vi } else { pending_def.en };
        let attr_at_least = st.pending_attr_at_least;
        let pending_idx = st.pending_attr_idx;

        let mut card = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2()
            // Row 1: Search + Age + CA + PA + Max Wage
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(210.))
                            .child(Input::new(&st.inputs.query).xsmall()),
                    )
                    .child(num_box(
                        self.t("Age", "Tuổi"),
                        &st.inputs.min_age,
                        &st.inputs.max_age,
                        cx,
                    ))
                    .child(num_box("CA", &st.inputs.min_ca, &st.inputs.max_ca, cx))
                    .child(num_box("PA", &st.inputs.min_pa, &st.inputs.max_pa, cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Max Wage £", "Lương tối đa £")),
                            )
                            .child(
                                div()
                                    .w(px(76.))
                                    .child(Input::new(&st.inputs.max_wage).xsmall()),
                            ),
                    ),
            )
            // Row 2: Job Role + Specialty + Contract Horizon + Dual Only
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Job Role:", "Vai trò:")),
                            )
                            .children(StaffJobCategoryFilter::ALL.into_iter().enumerate().map(
                                |(i, cat)| {
                                    let active = st.job_category == cat;
                                    let btn = Button::new(("staff-job-flt", i))
                                        .xsmall()
                                        .label(cat.label(vi))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.staff_table.job_category = cat;
                                            this.live.staff_table.page = 0;
                                            cx.notify();
                                        }));
                                    if active { btn.primary() } else { btn.ghost() }
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Specialty:", "Chuyên môn:")),
                            )
                            .children(StaffSpecialtyFilter::ALL.into_iter().enumerate().map(
                                |(i, sp)| {
                                    let active = st.specialty == sp;
                                    let btn = Button::new(("staff-spec-flt", i))
                                        .xsmall()
                                        .label(sp.label(vi))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.staff_table.specialty = sp;
                                            this.live.staff_table.page = 0;
                                            cx.notify();
                                        }));
                                    if active { btn.primary() } else { btn.ghost() }
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Contract:", "Hợp đồng:")),
                            )
                            .children(
                                [
                                    (ContractHorizon::Any, "Any", "Bất kỳ"),
                                    (ContractHorizon::FreeAgent, "Free", "Tự do"),
                                    (ContractHorizon::Expiring6m, "≤6m", "≤6 tháng"),
                                    (ContractHorizon::Expiring12m, "≤12m", "≤12 tháng"),
                                    (ContractHorizon::Expiring24m, "≤24m", "≤24 tháng"),
                                ]
                                .into_iter()
                                .enumerate()
                                .map(|(i, (hz, en, vn))| {
                                    let active = st.contract_horizon == hz;
                                    let btn = Button::new(("staff-ct-flt", i))
                                        .xsmall()
                                        .label(self.t(en, vn))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.staff_table.contract_horizon = hz;
                                            this.live.staff_table.page = 0;
                                            cx.notify();
                                        }));
                                    if active { btn.primary() } else { btn.ghost() }
                                }),
                            )
                            .child({
                                let active = st.dual_only;
                                let btn = Button::new("staff-dual-flt")
                                    .xsmall()
                                    .label(self.t("Player/Staff", "Cầu thủ kiêm HL"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.staff_table.dual_only =
                                            !this.live.staff_table.dual_only;
                                        this.live.staff_table.page = 0;
                                        cx.notify();
                                    }));
                                if active { btn.primary() } else { btn.outline() }
                            })
                            .child({
                                let active = st.include_board;
                                let btn = Button::new("staff-board-flt")
                                    .xsmall()
                                    .label(self.t("Board / Execs", "Ban lãnh đạo"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.staff_table.include_board =
                                            !this.live.staff_table.include_board;
                                        this.live.staff_table.page = 0;
                                        cx.notify();
                                    }));
                                if active { btn.primary() } else { btn.outline() }
                            })
                            .when(
                                matches!(
                                    &self.live_admission,
                                    Some(Admission::Observed(o)) if o.roster().has_womens_world()
                                ),
                                |row| {
                                    let active_w = match &self.live_admission {
                                        Some(Admission::Observed(o)) => o.roster().active_world(),
                                        _ => managerhub_fm_live::FootballWorld::Men,
                                    };
                                    let wf = st.world_filter;
                                    row.child(div().w(px(6.))).children(
                                        [
                                            (
                                                WorldFilter::Men,
                                                self.t("Men", "Nam"),
                                                wf.resolved_is_men(active_w),
                                            ),
                                            (
                                                WorldFilter::Women,
                                                self.t("Women", "Nữ"),
                                                wf.resolved_is_women(active_w),
                                            ),
                                            (
                                                WorldFilter::All,
                                                self.t("Both", "Cả hai"),
                                                wf == WorldFilter::All,
                                            ),
                                        ]
                                        .into_iter()
                                        .enumerate()
                                        .map(
                                            |(i, (target, lbl, on))| {
                                                let btn = Button::new(("staff-world-f", i))
                                                    .xsmall()
                                                    .label(lbl)
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.live.staff_table.world_filter =
                                                                target;
                                                            this.live.staff_table.page = 0;
                                                            cx.notify();
                                                        },
                                                    ));
                                                if on { btn.primary() } else { btn.ghost() }
                                            },
                                        ),
                                    )
                                },
                            ),
                    ),
            )
            // Row 3: Unlimited Custom Staff Attribute Rule Builder (26 attributes)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t("Attribute Rule (26):", "Điều kiện Chỉ số (26):")),
                    )
                    .child(
                        Button::new("staff-attr-pick-toggle")
                            .xsmall()
                            .outline()
                            .label(format!("{pending_label} ▾"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.staff_table.attr_picker_open =
                                    !this.live.staff_table.attr_picker_open;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("staff-attr-op-toggle")
                            .xsmall()
                            .outline()
                            .label(if attr_at_least { "≥" } else { "≤" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.staff_table.pending_attr_at_least =
                                    !this.live.staff_table.pending_attr_at_least;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .w(px(54.))
                            .child(Input::new(&st.inputs.attr_val).xsmall()),
                    )
                    .child(
                        Button::new("staff-attr-add")
                            .xsmall()
                            .primary()
                            .label(self.t("+ Add Rule", "+ Thêm"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let val = parse_opt_u8(
                                    this.live
                                        .staff_table
                                        .inputs
                                        .attr_val
                                        .read(cx)
                                        .value()
                                        .as_ref(),
                                    20,
                                )
                                .unwrap_or(15)
                                .clamp(1, 20);
                                let at_least = this.live.staff_table.pending_attr_at_least;
                                this.live.staff_table.attr_rules.retain(|r| {
                                    !(r.attr_idx == pending_idx && r.at_least == at_least)
                                });
                                this.live.staff_table.attr_rules.push(StaffAttrRule {
                                    attr_idx: pending_idx,
                                    at_least,
                                    value: val,
                                });
                                this.live.staff_table.attr_picker_open = false;
                                this.live.staff_table.page = 0;
                                cx.notify();
                            })),
                    ),
            );

        // Expandable 26-attribute picker grouped into Coaching / Scouting & Medical / Personality
        if st.attr_picker_open {
            let mut picker = div()
                .p_2()
                .rounded(px(6.))
                .bg(cx.theme().background)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap_2();
            for (grp, title_en, title_vi) in [
                (0u8, "COACHING (10)", "HUẤN LUYỆN (10)"),
                (
                    1u8,
                    "MENTAL, SCOUTING & MEDICAL (8)",
                    "TINH THẦN, TUYỂN TRẠCH & Y TẾ (8)",
                ),
                (2u8, "PERSONALITY (8)", "TÍNH CÁCH (8)"),
            ] {
                picker = picker.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(self.t(title_en, title_vi)),
                        )
                        .child(
                            div().flex().flex_wrap().gap_1().children(
                                STAFF_ATTR_CATALOG
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, d)| d.group == grp)
                                    .map(|(idx, def)| {
                                        let active = st.pending_attr_idx == idx;
                                        let btn = Button::new(("staff-attr-choice", idx))
                                            .xsmall()
                                            .label(if vi { def.vi } else { def.en })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.live.staff_table.pending_attr_idx = idx;
                                                this.live.staff_table.attr_picker_open = false;
                                                cx.notify();
                                            }));
                                        if active { btn.primary() } else { btn.ghost() }
                                    }),
                            ),
                        ),
                );
            }
            card = card.child(picker);
        }

        // Active Attribute Rule Chips (removable 1-click)
        if !st.attr_rules.is_empty() {
            card = card.child(div().flex().flex_wrap().gap_1().children(
                st.attr_rules.iter().enumerate().map(|(i, rule)| {
                    let def = &STAFF_ATTR_CATALOG[rule.attr_idx];
                    let name = if vi { def.vi } else { def.en };
                    let op = if rule.at_least { "≥" } else { "≤" };
                    Button::new(("staff-rule-chip", i))
                        .xsmall()
                        .primary()
                        .label(format!("{name} {op} {} ×", rule.value))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if i < this.live.staff_table.attr_rules.len() {
                                this.live.staff_table.attr_rules.remove(i);
                                this.live.staff_table.page = 0;
                                cx.notify();
                            }
                        }))
                }),
            ));
        }

        card
    }
}
