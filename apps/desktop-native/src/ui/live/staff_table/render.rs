//! Dynamic Staff Filter Table Top Bar, Bulk Live Staff Operations Strip & Sortable Table.

use super::super::*;
use super::collect_filtered_staff;
use super::filters::{
    STAFF_PAGE_SIZE, StaffAttrRule, StaffSort, StaffSpecialtyFilter, staff_attr_index,
};
use crate::ui::live::scout_table::filters::ContractHorizon;
use crate::ui::live::squad_ops::StaffBulkOp;
use crate::ui::live::staff::staff_job_badge;

const COL_NAME_MIN: f32 = 148.0;
const COL_ROLE: f32 = 136.0;
const COL_CLUB: f32 = 120.0;
const COL_SPEC: f32 = 128.0;
const COL_AGE: f32 = 36.0;
const COL_CA: f32 = 44.0;
const COL_PA: f32 = 44.0;
const COL_WAGE: f32 = 72.0;
const COL_EXPIRY: f32 = 84.0;
const COL_ACT: f32 = 60.0;

impl AppView {
    pub(in crate::ui::live) fn live_staff_table_view(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let is_editor = roster.mode() == ObservationMode::EditorPreview;
        let st = &self.live.staff_table;
        let active_filters = st.active_filter_count(cx);

        let (matched, total_observed) = collect_filtered_staff(observation, st, self, cx);
        let total = matched.len();
        let max_page = total.saturating_sub(1) / STAFF_PAGE_SIZE;
        let page = st.page.min(max_page);
        let start = page * STAFF_PAGE_SIZE;
        let end = (start + STAFF_PAGE_SIZE).min(total);
        let slice = if start < total {
            &matched[start..end]
        } else {
            &[]
        };
        let page_uids: Vec<u32> = slice.iter().map(|r| r.uid).collect();
        let filtered_top_uids: Vec<u32> = matched
            .iter()
            .take(super::super::mass_live::MAX_MASS_EDIT_PLAYERS)
            .map(|r| r.uid)
            .collect();
        if is_editor {
            self.live.set_active_list_target(
                list_selection::ActiveListKind::ScoutStaff,
                filtered_top_uids.clone(),
            );
        }
        let selected_count = st.selected.len();
        let all_page_selected =
            !page_uids.is_empty() && page_uids.iter().all(|u| st.selected.contains(u));
        let all_top_selected = !filtered_top_uids.is_empty()
            && filtered_top_uids.iter().all(|u| st.selected.contains(u));

        // Top navigation & quick presets bar
        let top_bar = div()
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
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Staff Search", "Tìm kiếm Nhân sự")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "{total} / {total_observed} {}",
                                self.t("staff", "nhân sự")
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("staff-preset-coaches")
                            .xsmall()
                            .ghost()
                            .label(self.t("5★ Coaches", "HLV 5★"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.staff_table.clear_state_only();
                                this.live.staff_table.inputs.clear_all(window, cx);
                                this.live.staff_table.specialty = StaffSpecialtyFilter::Coaching;
                                this.live.staff_table.min_spec_score = Some(16);
                                this.live.staff_table.sort = StaffSort::SpecDesc;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("staff-preset-scouts")
                            .xsmall()
                            .ghost()
                            .label(self.t("Elite Scouts", "Tuyển trạch giỏi"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.staff_table.clear_state_only();
                                this.live.staff_table.inputs.clear_all(window, cx);
                                if let Some(jpa) = staff_attr_index("judging_ability") {
                                    this.live.staff_table.attr_rules.push(StaffAttrRule {
                                        attr_idx: jpa,
                                        at_least: true,
                                        value: 16,
                                    });
                                }
                                if let Some(jpp) = staff_attr_index("judging_potential") {
                                    this.live.staff_table.attr_rules.push(StaffAttrRule {
                                        attr_idx: jpp,
                                        at_least: true,
                                        value: 16,
                                    });
                                }
                                this.live.staff_table.sort = StaffSort::SpecDesc;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("staff-preset-physios")
                            .xsmall()
                            .ghost()
                            .label(self.t("Top Physios", "Y tế hàng đầu"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.staff_table.clear_state_only();
                                this.live.staff_table.inputs.clear_all(window, cx);
                                if let Some(phy) = staff_attr_index("physiotherapy") {
                                    this.live.staff_table.attr_rules.push(StaffAttrRule {
                                        attr_idx: phy,
                                        at_least: true,
                                        value: 17,
                                    });
                                }
                                this.live.staff_table.sort = StaffSort::SpecDesc;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("staff-preset-youth")
                            .xsmall()
                            .ghost()
                            .label(self.t("Youth Dev", "Đào tạo trẻ"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.staff_table.clear_state_only();
                                this.live.staff_table.inputs.clear_all(window, cx);
                                if let Some(yng) = staff_attr_index("working_with_youngsters") {
                                    this.live.staff_table.attr_rules.push(StaffAttrRule {
                                        attr_idx: yng,
                                        at_least: true,
                                        value: 16,
                                    });
                                }
                                this.live.staff_table.sort = StaffSort::CaDesc;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("staff-preset-free")
                            .xsmall()
                            .ghost()
                            .label(self.t("Free Agents", "Tự do"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.staff_table.clear_state_only();
                                this.live.staff_table.inputs.clear_all(window, cx);
                                this.live.staff_table.contract_horizon = ContractHorizon::FreeAgent;
                                this.live.staff_table.sort = StaffSort::CaDesc;
                                cx.notify();
                            })),
                    )
                    .child({
                        let expanded = st.filters_expanded;
                        let btn = Button::new("staff-toggle-filters")
                            .xsmall()
                            .icon(IconName::Settings2)
                            .label(if active_filters > 0 {
                                format!(
                                    "{} ({active_filters}) {}",
                                    self.t("Filters", "Bộ lọc"),
                                    if expanded { "▴" } else { "▾" }
                                )
                            } else {
                                format!(
                                    "{} {}",
                                    self.t("Filters", "Bộ lọc"),
                                    if expanded { "▴" } else { "▾" }
                                )
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.staff_table.filters_expanded =
                                    !this.live.staff_table.filters_expanded;
                                cx.notify();
                            }));
                        if active_filters > 0 || expanded {
                            btn.primary()
                        } else {
                            btn.outline()
                        }
                    })
                    .when(active_filters > 0, |bar| {
                        bar.child(
                            Button::new("staff-reset-all")
                                .xsmall()
                                .outline()
                                .label(self.t("Reset", "Đặt lại"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.live.staff_table.clear_state_only();
                                    this.live.staff_table.inputs.clear_all(window, cx);
                                    cx.notify();
                                })),
                        )
                    }),
            );

        let filter_panel = self.render_staff_filter_panel(cx);

        // Unified Selection Bar (synced with Scout Players table)
        let selection_bar = is_editor.then(|| {
            let page_toggle = page_uids.clone();
            let top_toggle = filtered_top_uids.clone();
            div()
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
                            Button::new("staff-select-all")
                                .xsmall()
                                .outline()
                                .disabled(filtered_top_uids.is_empty())
                                .label(if all_top_selected {
                                    self.t("Unselect All", "Bỏ chọn hết").to_owned()
                                } else {
                                    format!(
                                        "{} ({})",
                                        self.t("Select All", "Chọn tất cả"),
                                        filtered_top_uids.len()
                                    )
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    list_selection::toggle_uid_selection(
                                        &mut this.live.staff_table.selected,
                                        &top_toggle,
                                    );
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("staff-select-page")
                                .xsmall()
                                .outline()
                                .disabled(page_uids.is_empty())
                                .label(if all_page_selected {
                                    self.t("Unselect Page", "Bỏ chọn trang")
                                } else {
                                    self.t("Select Page", "Chọn trang này")
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if all_page_selected {
                                        for u in &page_toggle {
                                            this.live.staff_table.selected.remove(u);
                                        }
                                    } else {
                                        for &u in &page_toggle {
                                            if this.live.staff_table.selected.len()
                                                < super::super::mass_live::MAX_MASS_EDIT_PLAYERS
                                            {
                                                this.live.staff_table.selected.insert(u);
                                            }
                                        }
                                    }
                                    cx.notify();
                                })),
                        )
                        .when(selected_count > 0, |row| {
                            row.child(
                                Button::new("staff-clear-sel")
                                    .xsmall()
                                    .ghost()
                                    .label(format!(
                                        "{} ({selected_count})",
                                        self.t("Clear", "Bỏ chọn")
                                    ))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.staff_table.selected.clear();
                                        cx.notify();
                                    })),
                            )
                        }),
                )
        });

        // Bulk Live Staff Ops Strip when >= 1 staff selected
        let mut bulk_strip = div();
        if is_editor && selected_count > 0 {
            let sel: Vec<u32> = st.selected.iter().copied().collect();
            let peak_u = sel.clone();
            let pro_u = sel.clone();
            let renew_u = sel;
            bulk_strip = div()
                .px_3()
                .py_2()
                .rounded(px(8.))
                .bg(cx
                    .theme()
                    .primary
                    .opacity(if self.dark { 0.14 } else { 0.09 }))
                .border_1()
                .border_color(cx.theme().primary.opacity(0.45))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().primary)
                        .child(format!(
                            "{selected_count} {}",
                            self.t("staff selected", "nhân sự đang chọn")
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("staff-tbl-bulk-peak")
                                .xsmall()
                                .primary()
                                .disabled(self.busy)
                                .label(self.t("Peak CA = PA", "Đạt đỉnh CA = PA"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.apply_bulk_staff_live_op(
                                        peak_u.clone(),
                                        StaffBulkOp::PeakCaToPa,
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            Button::new("staff-tbl-bulk-pro")
                                .xsmall()
                                .outline()
                                .disabled(self.busy)
                                .label(self.t("Model Pro", "Chuyên nghiệp mẫu mực"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.apply_bulk_staff_live_op(
                                        pro_u.clone(),
                                        StaffBulkOp::ModelProfessional,
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            Button::new("staff-tbl-bulk-renew")
                                .xsmall()
                                .outline()
                                .disabled(self.busy)
                                .label(self.t("Renew +3y", "Gia hạn +3 năm"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.apply_bulk_staff_live_op(
                                        renew_u.clone(),
                                        StaffBulkOp::Renew3Y,
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            Button::new("staff-tbl-bulk-clear")
                                .xsmall()
                                .ghost()
                                .label(self.t("Clear", "Bỏ chọn"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.staff_table.selected.clear();
                                    cx.notify();
                                })),
                        ),
                );
        }

        // Sortable Staff Table
        let sort_mode = st.sort;
        let sort_hdr =
            |id: &'static str, label: &'static str, target: StaffSort, cx: &mut Context<Self>| {
                let active = sort_mode == target;
                div()
                    .id(id)
                    .cursor_pointer()
                    .text_color(if active {
                        cx.theme().primary
                    } else {
                        cx.theme().muted_foreground
                    })
                    .font_weight(if active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::SEMIBOLD
                    })
                    .hover(|s| s.text_color(cx.theme().primary))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.staff_table.sort = target;
                        this.live.staff_table.page = 0;
                        cx.notify();
                    }))
                    .child(label)
            };

        let table_header = div()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .when(is_editor, |r| {
                let top_hdr = filtered_top_uids.clone();
                r.child(self.list_header_select_all_box(
                    "staff-hdr-select-all",
                    all_top_selected,
                    !filtered_top_uids.is_empty(),
                    move |this, _, _, cx| {
                        list_selection::toggle_uid_selection(
                            &mut this.live.staff_table.selected,
                            &top_hdr,
                        );
                        cx.notify();
                    },
                    cx,
                ))
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(COL_NAME_MIN))
                    .truncate()
                    .child(sort_hdr(
                        "st-sort-name",
                        self.t("Staff Name", "Tên Nhân sự"),
                        StaffSort::NameAsc,
                        cx,
                    )),
            )
            .child(
                div()
                    .w(px(COL_ROLE))
                    .flex_none()
                    .min_w_0()
                    .truncate()
                    .child(sort_hdr(
                        "st-sort-role",
                        if sort_mode == StaffSort::RoleAsc {
                            self.t("Role ↑", "Vai trò ↑")
                        } else {
                            self.t("Role", "Vai trò")
                        },
                        StaffSort::RoleAsc,
                        cx,
                    )),
            )
            .child(
                div()
                    .w(px(COL_CLUB))
                    .flex_none()
                    .min_w_0()
                    .truncate()
                    .child(self.t("Club", "CLB")),
            )
            .child(
                div()
                    .w(px(COL_SPEC))
                    .flex_none()
                    .min_w_0()
                    .truncate()
                    .child(sort_hdr(
                        "st-sort-spec",
                        if sort_mode == StaffSort::SpecDesc {
                            self.t("Specialty ↓", "Chuyên môn ↓")
                        } else {
                            self.t("Specialty", "Chuyên môn")
                        },
                        StaffSort::SpecDesc,
                        cx,
                    )),
            )
            .child(
                div()
                    .w(px(COL_AGE))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child(sort_hdr(
                        "st-sort-age",
                        if sort_mode == StaffSort::AgeAsc {
                            self.t("Age ↑", "Tuổi ↑")
                        } else {
                            self.t("Age", "Tuổi")
                        },
                        StaffSort::AgeAsc,
                        cx,
                    )),
            )
            .child(
                div()
                    .w(px(COL_CA))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child(sort_hdr(
                        "st-sort-ca",
                        if sort_mode == StaffSort::CaDesc {
                            "CA ↓"
                        } else {
                            "CA"
                        },
                        StaffSort::CaDesc,
                        cx,
                    )),
            )
            .child(
                div()
                    .w(px(COL_PA))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child(sort_hdr(
                        "st-sort-pa",
                        if sort_mode == StaffSort::PaDesc {
                            "PA ↓"
                        } else {
                            "PA"
                        },
                        StaffSort::PaDesc,
                        cx,
                    )),
            )
            .child(
                div()
                    .w(px(COL_WAGE))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child(sort_hdr(
                        "st-sort-wage",
                        if sort_mode == StaffSort::WageAsc {
                            self.t("Wage ↑", "Lương ↑")
                        } else {
                            self.t("Wage", "Lương")
                        },
                        StaffSort::WageAsc,
                        cx,
                    )),
            )
            .child(
                div()
                    .w(px(COL_EXPIRY))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child(self.t("Expiry", "Hết hạn")),
            )
            .child(
                div()
                    .w(px(COL_ACT))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child(self.t("Edit", "Chỉnh")),
            );

        let mut rows_col = div()
            .id("staff-filter-rows")
            .track_scroll(&st.scroll_handle)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col();

        for (idx, row) in slice.iter().enumerate() {
            let s_uid = row.uid;
            let checked = st.selected.contains(&s_uid);
            let row_bg = if checked {
                cx.theme()
                    .primary
                    .opacity(if self.dark { 0.12 } else { 0.08 })
            } else if idx % 2 == 1 {
                cx.theme().muted.opacity(0.35)
            } else {
                Hsla::transparent_black()
            };
            let spec_color: Hsla = if row.spec_score >= 16 {
                cx.theme().primary
            } else if row.spec_score >= 13 {
                rgb(0x38bdf8).into()
            } else {
                cx.theme().muted_foreground
            };
            let wage_txt = row
                .weekly_wage
                .map(|w| {
                    if w >= 1_000 {
                        format!("£{:.1}K", f64::from(w) / 1_000.0)
                    } else {
                        format!("£{w}")
                    }
                })
                .unwrap_or_else(|| "—".to_owned());
            let club_label = row.club_name.clone().unwrap_or_else(|| {
                if row.board_role.is_board_executive() {
                    self.t("Board", "Ban lãnh đạo").to_owned()
                } else {
                    self.t("Free Agent", "Tự do").to_owned()
                }
            });
            let c_uid_opt = row.club_uid;

            rows_col = rows_col.child(
                div()
                    .id(("staff-flt-row", s_uid as usize))
                    .px_3()
                    .py_2()
                    .rounded(px(4.))
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
                    .hover(|s| s.bg(cx.theme().accent))
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.open_entity_context_menu(
                                super::super::context_menu::ContextMenuTarget::Staff(s_uid),
                                ev,
                                cx,
                            );
                        }),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.open_staff(s_uid);
                        this.live.staff_tab = StaffTab::Coaching;
                        cx.notify();
                    }))
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .when(is_editor, |r| {
                        r.child(
                            div().w(px(24.)).flex_none().child(
                                Button::new(("staff-flt-chk", s_uid as usize))
                                    .xsmall()
                                    .ghost()
                                    .label(if checked { "☑" } else { "☐" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.live.staff_table.selected.remove(&s_uid) {
                                            this.live.staff_table.selected.insert(s_uid);
                                        }
                                        cx.stop_propagation();
                                        cx.notify();
                                    })),
                            ),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(COL_NAME_MIN))
                            .flex()
                            .items_center()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(row.name.clone()),
                            )
                            .child(self.copy_name_button(
                                ("staff-copy-nm", s_uid as usize),
                                row.name.clone(),
                                cx,
                            ))
                            .when(row.is_human, |r| {
                                r.child(
                                    div()
                                        .px_1()
                                        .rounded_sm()
                                        .bg(cx.theme().primary.opacity(0.16))
                                        .text_color(cx.theme().primary)
                                        .child(self.t("You", "Bạn")),
                                )
                            })
                            .when(row.is_dual, |r| {
                                r.child(
                                    div()
                                        .px_1()
                                        .rounded_sm()
                                        .bg(cx.theme().muted)
                                        .text_color(cx.theme().muted_foreground)
                                        .child("P/S"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w(px(COL_ROLE))
                            .flex_none()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .child(staff_job_badge(
                                row.role_label.clone(),
                                row.role_cat,
                                self.dark,
                            )),
                    )
                    .child(
                        div()
                            .w(px(COL_CLUB))
                            .flex_none()
                            .min_w_0()
                            .truncate()
                            .text_color(if c_uid_opt.is_some() {
                                cx.theme().muted_foreground
                            } else {
                                cx.theme().primary
                            })
                            .child(club_label),
                    )
                    .child(
                        div()
                            .w(px(COL_SPEC))
                            .flex_none()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(spec_color)
                            .child(if row.spec_score > 0 {
                                format!(
                                    "{} · {}/20",
                                    self.t(row.spec_en, row.spec_vi),
                                    row.spec_score
                                )
                            } else {
                                "—".to_owned()
                            }),
                    )
                    .child(
                        div()
                            .w(px(COL_AGE))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(row.age.map(|a| a.to_string()).unwrap_or_else(|| "—".into())),
                    )
                    .child(
                        div()
                            .w(px(COL_CA))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(row.ca.map(|v| v.to_string()).unwrap_or_else(|| "—".into())),
                    )
                    .child(
                        div()
                            .w(px(COL_PA))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().primary)
                            .child(row.pa.map(|v| v.to_string()).unwrap_or_else(|| "—".into())),
                    )
                    .child(
                        div()
                            .w(px(COL_WAGE))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(wage_txt),
                    )
                    .child(
                        div()
                            .w(px(COL_EXPIRY))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(
                                row.expiry
                                    .map(|d| d.to_string())
                                    .unwrap_or_else(|| "—".to_owned()),
                            ),
                    )
                    .child(
                        div().w(px(COL_ACT)).flex_none().flex().justify_end().child(
                            Button::new(("staff-flt-edit", s_uid as usize))
                                .xsmall()
                                .outline()
                                .label(self.t("Edit", "Chỉnh"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_staff(s_uid);
                                    this.live.staff_tab = StaffTab::Coaching;
                                    cx.notify();
                                })),
                        ),
                    ),
            );
        }

        let footer = div()
            .pt_1()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{}–{end} / {total}",
                        if total == 0 { 0 } else { start + 1 }
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(
                        Button::new("staff-flt-prev")
                            .xsmall()
                            .outline()
                            .disabled(page == 0)
                            .label(self.t("Prev", "Trước"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.staff_table.page = page.saturating_sub(1);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("staff-flt-next")
                            .xsmall()
                            .outline()
                            .disabled(end >= total)
                            .label(self.t("Next", "Sau"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.staff_table.page = page + 1;
                                cx.notify();
                            })),
                    ),
            );

        let table_card = div()
            .flex_1()
            .min_h_0()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_1()
            .child(table_header)
            .child(rows_col)
            .child(footer);

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(top_bar)
            .child(filter_panel)
            .when_some(selection_bar, |col, bar| col.child(bar))
            .child(bulk_strip)
            .child(table_card)
    }
}
