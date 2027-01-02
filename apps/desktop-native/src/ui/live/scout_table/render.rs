//! GPUI rendering for Live Scout Table 2.0 (Presets, Multi-Criteria Filters, Best Role Fit,
//! Bargain Score, Starred Shortlist ★, CSV Export, and Mass Edit multi-select).

use super::super::*;
use super::columns::SCOUT_TOGGLE_COLS;
use super::filters::ContractHorizon;
use super::row::ScoutColVisibility;
use super::{SCOUT_PAGE_SIZE, ScoutSort};

impl AppView {
    pub(in crate::ui::live) fn live_scout_table_view(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let st = &self.live.scout_table;
        let query = st.filter_input.read(cx).value().trim().to_owned();
        let filtered = st.filtered_indices(&query);
        let total_matches = filtered.len();
        let offset = st
            .offset
            .min(total_matches.saturating_sub(1) / SCOUT_PAGE_SIZE * SCOUT_PAGE_SIZE);
        let end = (offset + SCOUT_PAGE_SIZE).min(total_matches);
        let is_editor = observation.roster().mode() == ObservationMode::EditorPreview;
        let shortlist_count = st.shortlist_uids.len();

        // 1. Preset Strip (Wonderkids, Meta Monsters, Hidden Bargains, Elite, Expiring, Shortlist ★, Export CSV)
        let export_indices = filtered.clone();
        let preset_bar = div()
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
                        Button::new("scout-preset-wonderkids")
                            .xsmall()
                            .icon(IconName::Star)
                            .outline()
                            .label(self.t("Wonderkids (U21 · PA≥155)", "Thần đồng (U21 · PA≥155)"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.max_age = Some(21);
                                this.live.scout_table.min_pa = Some(155);
                                this.live.scout_table.sort = ScoutSort::PaDesc;
                                this.live.scout_table.sync_inputs_from_fields(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("scout-preset-meta")
                            .xsmall()
                            .outline()
                            .label(self.t("Meta Monsters", "Quái vật Meta"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.sort = ScoutSort::MetaDesc;
                                this.live.scout_table.sync_inputs_from_fields(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("scout-preset-speed-st")
                            .xsmall()
                            .outline()
                            .label(self.t("Speed Striker", "Tiền đạo tốc độ"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.sort = ScoutSort::MetaDesc;
                                this.live.scout_table.inputs.clear_all(window, cx);
                                this.live.scout_table.filter_input.update(cx, |inp, cx| {
                                    inp.set_value("ST pace>=16 acc>=16 fin>=14", window, cx);
                                });
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("scout-preset-aerial-cb")
                            .xsmall()
                            .outline()
                            .label(self.t("Aerial CB", "Trung vệ không chiến"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.sort = ScoutSort::CaDesc;
                                this.live.scout_table.inputs.clear_all(window, cx);
                                this.live.scout_table.filter_input.update(cx, |inp, cx| {
                                    inp.set_value("DC jump>=15 head>=15 mark>=14", window, cx);
                                });
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("scout-preset-bargains")
                            .xsmall()
                            .outline()
                            .label(self.t("Hidden Bargains", "Món hời ẩn"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.max_age = Some(24);
                                this.live.scout_table.min_pa = Some(145);
                                this.live.scout_table.max_value_gbp = Some(5_000_000);
                                this.live.scout_table.sort = ScoutSort::BargainDesc;
                                this.live.scout_table.sync_inputs_from_fields(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("scout-preset-elite")
                            .xsmall()
                            .outline()
                            .label(self.t("World Class (CA≥160)", "Đẳng cấp (CA≥160)"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.min_ca = Some(160);
                                this.live.scout_table.sort = ScoutSort::FitDesc;
                                this.live.scout_table.sync_inputs_from_fields(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("scout-preset-expiring")
                            .xsmall()
                            .outline()
                            .label(self.t("Expiring / Free", "Sắp hết HĐ / Tự do"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.contract_horizon =
                                    ContractHorizon::Expiring12m;
                                this.live.scout_table.sort = ScoutSort::PaDesc;
                                this.live.scout_table.sync_inputs_from_fields(window, cx);
                                cx.notify();
                            })),
                    )
                    .child({
                        let active = st.shortlist_only;
                        let btn = Button::new("scout-preset-shortlist")
                            .xsmall()
                            .label(format!(
                                "★ {} ({shortlist_count})",
                                self.t("Shortlist", "Mục tiêu")
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.shortlist_only =
                                    !this.live.scout_table.shortlist_only;
                                this.live.scout_table.offset = 0;
                                cx.notify();
                            }));
                        if active { btn.primary() } else { btn.outline() }
                    })
                    .child(
                        Button::new("scout-preset-reset")
                            .xsmall()
                            .ghost()
                            .label(self.t("Reset", "Đặt lại"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.inputs.clear_all(window, cx);
                                this.live.scout_table.filter_input.update(cx, |input, cx| {
                                    input.set_value("", window, cx);
                                });
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(if st.scanning {
                                format!(
                                    "{} {}/{}…",
                                    self.t("Indexing", "Đang quét"),
                                    st.scanned_count.load(Ordering::Relaxed),
                                    st.total_count
                                )
                            } else {
                                format!(
                                    "{total_matches} / {} {}",
                                    st.rows.len(),
                                    self.t("players", "cầu thủ")
                                )
                            }),
                    )
                    .child({
                        let (vis, tot) = self.visible_col_counts(SCOUT_TOGGLE_COLS);
                        let open = st.col_picker_open;
                        let btn = Button::new("scout-toggle-cols")
                            .xsmall()
                            .label(format!("{} ({vis}/{tot})", self.t("Columns", "Cột")))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.col_picker_open =
                                    !this.live.scout_table.col_picker_open;
                                cx.notify();
                            }));
                        if open { btn.primary() } else { btn.outline() }
                    })
                    .when(!filtered.is_empty(), |bar| {
                        let sel_count = st.selected_uids.len();
                        let selected_uids: Vec<u32> = st.selected_uids.iter().copied().collect();
                        let filtered_uids: Vec<u32> = export_indices
                            .iter()
                            .filter_map(|&idx| st.rows.get(idx).map(|r| r.uid))
                            .collect();
                        let export_label = if sel_count > 0 {
                            format!("{} ({sel_count})", self.t("Export CSV", "Xuất CSV"))
                        } else {
                            self.t("Export CSV", "Xuất CSV").to_owned()
                        };
                        bar.child(
                            Button::new("scout-export-csv")
                                .xsmall()
                                .outline()
                                .label(export_label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let uids = if !selected_uids.is_empty() {
                                        selected_uids.clone()
                                    } else {
                                        filtered_uids.clone()
                                    };
                                    this.export_dynamic_ca_csv(uids, "Scout".to_owned(), cx);
                                })),
                        )
                    })
                    .when(st.scanning, |bar| {
                        bar.child(
                            Button::new("scout-cancel-scan")
                                .xsmall()
                                .ghost()
                                .label(self.t("Cancel", "Hủy"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.scout_table.cancel_scan();
                                    cx.notify();
                                })),
                        )
                    })
                    .when(!st.scanning && st.rows.is_empty(), |bar| {
                        bar.child(
                            Button::new("scout-rescan")
                                .xsmall()
                                .primary()
                                .icon(IconName::RefreshCw)
                                .label(self.t("Scan All Players", "Quét toàn bộ cầu thủ"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.scout_table.scanned_generation = None;
                                    this.ensure_scout_index(cx);
                                    cx.notify();
                                })),
                        )
                    }),
            );

        // 2. Dynamic Custom Filter Builder (replacing hardcoded thresholds)
        let filter_bar = self.render_dynamic_filter_panel(cx);

        // 3. Selection & Mass Edit Bar
        let page_uids: Vec<u32> = filtered[offset..end]
            .iter()
            .map(|&i| st.rows[i].uid)
            .collect();
        let filtered_top_uids: Vec<u32> = filtered
            .iter()
            .take(super::super::mass_live::MAX_MASS_EDIT_PLAYERS)
            .map(|&i| st.rows[i].uid)
            .collect();
        if is_editor {
            self.live.set_active_list_target(
                list_selection::ActiveListKind::ScoutPlayers,
                filtered_top_uids.clone(),
            );
        }
        let sel_count = st.selected_uids.len();
        let all_page_selected =
            !page_uids.is_empty() && page_uids.iter().all(|u| st.selected_uids.contains(u));
        let all_top_selected = !filtered_top_uids.is_empty()
            && filtered_top_uids
                .iter()
                .all(|u| st.selected_uids.contains(u));
        let mass_bar = is_editor.then(|| {
            let page_toggle = page_uids.clone();
            let top_sel = filtered_top_uids.clone();
            let mass_open = st.mass_panel_open;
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
                            Button::new("scout-select-all")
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
                                    let now = list_selection::toggle_uid_selection(
                                        &mut this.live.scout_table.selected_uids,
                                        &top_sel,
                                    );
                                    if !now && this.live.scout_table.selected_uids.is_empty() {
                                        this.live.scout_table.mass_panel_open = false;
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("scout-select-page")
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
                                            this.live.scout_table.selected_uids.remove(u);
                                        }
                                        if this.live.scout_table.selected_uids.is_empty() {
                                            this.live.scout_table.mass_panel_open = false;
                                        }
                                    } else {
                                        for &u in &page_toggle {
                                            if this.live.scout_table.selected_uids.len()
                                                < super::super::mass_live::MAX_MASS_EDIT_PLAYERS
                                            {
                                                this.live.scout_table.selected_uids.insert(u);
                                            }
                                        }
                                    }
                                    cx.notify();
                                })),
                        )
                        .when(sel_count > 0, |row| {
                            row.child(
                                Button::new("scout-clear-sel")
                                    .xsmall()
                                    .ghost()
                                    .label(format!("{} ({sel_count})", self.t("Clear", "Bỏ chọn")))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.scout_table.selected_uids.clear();
                                        this.live.scout_table.mass_panel_open = false;
                                        cx.notify();
                                    })),
                            )
                        }),
                )
                .when(sel_count > 0, |bar| {
                    bar.child({
                        let btn = Button::new("scout-toggle-mass-drawer")
                            .xsmall()
                            .label(format!(
                                "{} ({sel_count})",
                                if mass_open {
                                    self.t("Hide Mass Edit", "Đóng Sửa hàng loạt")
                                } else {
                                    self.t("Mass Edit Selected", "Sửa hàng loạt")
                                }
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.mass_panel_open =
                                    !this.live.scout_table.mass_panel_open;
                                cx.notify();
                            }));
                        if mass_open {
                            btn.outline()
                        } else {
                            btn.primary()
                        }
                    })
                })
        });

        // 4. Sortable Table Header
        let sort_btn = |id: &'static str,
                        label: &'static str,
                        sort: ScoutSort,
                        w: Option<Pixels>,
                        right: bool,
                        cx: &mut Context<Self>| {
            let active = st.sort.same_column(sort);
            let text = if active {
                format!("{label} {}", if st.sort.is_desc() { "↓" } else { "↑" })
            } else {
                label.to_owned()
            };
            let mut el = div()
                .id(id)
                .cursor_pointer()
                .whitespace_nowrap()
                .text_xs()
                .font_weight(if active {
                    FontWeight::BOLD
                } else {
                    FontWeight::SEMIBOLD
                })
                .text_color(if active {
                    cx.theme().primary
                } else {
                    cx.theme().muted_foreground
                })
                .hover(|s| s.text_color(cx.theme().foreground))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.live.scout_table.sort = this.live.scout_table.sort.toggled(sort);
                    this.live.scout_table.offset = 0;
                    cx.notify();
                }))
                .child(text);
            if let Some(width) = w {
                el = el.w(width).flex_none();
            } else {
                el = el
                    .flex_1()
                    .min_w(px(super::columns::COL_NAME_MIN))
                    .truncate();
            }
            if right {
                el = el.text_right();
            }
            el
        };

        let col_vis = ScoutColVisibility {
            role: self.is_table_col_visible("scout.role"),
            fit: self.is_table_col_visible("scout.fit"),
            meta: self.is_table_col_visible("scout.meta"),
            gem: self.is_table_col_visible("scout.gem"),
            age: self.is_table_col_visible("scout.age"),
            club: self.is_table_col_visible("scout.club"),
            ca: self.is_table_col_visible("scout.ca"),
            pa: self.is_table_col_visible("scout.pa"),
            val: self.is_table_col_visible("scout.val"),
            ga: self.is_table_col_visible("scout.ga"),
            avg: self.is_table_col_visible("scout.avg"),
        };

        let header = div()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .flex()
            .items_center()
            .gap_2()
            .when(is_editor, |r| {
                let top_hdr = filtered_top_uids.clone();
                r.child(self.list_header_select_all_box(
                    "scout-hdr-select-all",
                    all_top_selected,
                    !filtered_top_uids.is_empty(),
                    move |this, _, _, cx| {
                        let now = list_selection::toggle_uid_selection(
                            &mut this.live.scout_table.selected_uids,
                            &top_hdr,
                        );
                        if !now && this.live.scout_table.selected_uids.is_empty() {
                            this.live.scout_table.mass_panel_open = false;
                        }
                        cx.notify();
                    },
                    cx,
                ))
            })
            .child(
                div()
                    .w(px(super::columns::COL_STAR))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_center()
                    .text_xs()
                    .child("★"),
            )
            .child(sort_btn(
                "sort-name",
                self.t("Player", "Cầu thủ"),
                ScoutSort::NameAsc,
                None,
                false,
                cx,
            ))
            .child({
                let pos_asc = st.sort == ScoutSort::PosAsc;
                let pos_desc = st.sort == ScoutSort::PosDesc;
                let lbl = if pos_asc {
                    format!("{} ↑", self.t("Pos", "VT"))
                } else if pos_desc {
                    format!("{} ↓", self.t("Pos", "VT"))
                } else {
                    self.t("Pos", "VT").to_owned()
                };
                div()
                    .id("sort-pos")
                    .w(px(super::columns::COL_POS))
                    .flex_none()
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .text_xs()
                    .font_weight(if pos_asc || pos_desc {
                        FontWeight::BOLD
                    } else {
                        FontWeight::SEMIBOLD
                    })
                    .text_color(if pos_asc || pos_desc {
                        cx.theme().primary
                    } else {
                        cx.theme().muted_foreground
                    })
                    .hover(|s| s.text_color(cx.theme().foreground))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.live.scout_table.sort =
                            if this.live.scout_table.sort == ScoutSort::PosAsc {
                                ScoutSort::PosDesc
                            } else {
                                ScoutSort::PosAsc
                            };
                        this.live.scout_table.offset = 0;
                        cx.notify();
                    }))
                    .child(lbl)
            })
            .when(col_vis.role, |r| {
                r.child(
                    div()
                        .w(px(super::columns::COL_ROLE))
                        .flex_none()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t("Best Role", "Vai trò tốt nhất")),
                )
            })
            .when(col_vis.fit, |r| {
                r.child(sort_btn(
                    "sort-fit",
                    "Fit",
                    ScoutSort::FitDesc,
                    Some(px(super::columns::COL_FIT)),
                    true,
                    cx,
                ))
            })
            .when(col_vis.meta, |r| {
                r.child(sort_btn(
                    "sort-meta",
                    "Meta",
                    ScoutSort::MetaDesc,
                    Some(px(super::columns::COL_META)),
                    true,
                    cx,
                ))
            })
            .when(col_vis.gem, |r| {
                r.child(sort_btn(
                    "sort-bargain",
                    self.t("Gem", "Hời"),
                    ScoutSort::BargainDesc,
                    Some(px(super::columns::COL_GEM)),
                    true,
                    cx,
                ))
            })
            .when(col_vis.age, |r| {
                r.child(sort_btn(
                    "sort-age",
                    self.t("Age", "Tuổi"),
                    ScoutSort::AgeAsc,
                    Some(px(super::columns::COL_AGE)),
                    true,
                    cx,
                ))
            })
            .when(col_vis.club, |r| {
                r.child(
                    div()
                        .w(px(super::columns::COL_CLUB))
                        .flex_none()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t("Club", "CLB")),
                )
            })
            .when(col_vis.ca, |r| {
                r.child(sort_btn(
                    "sort-ca",
                    "CA",
                    ScoutSort::CaDesc,
                    Some(px(super::columns::COL_CA)),
                    true,
                    cx,
                ))
            })
            .when(col_vis.pa, |r| {
                r.child(sort_btn(
                    "sort-pa",
                    "PA",
                    ScoutSort::PaDesc,
                    Some(px(super::columns::COL_PA)),
                    true,
                    cx,
                ))
            })
            .when(col_vis.val, |r| {
                r.child(sort_btn(
                    "sort-val",
                    self.t("Value", "Giá"),
                    ScoutSort::ValueDesc,
                    Some(px(super::columns::COL_VAL)),
                    true,
                    cx,
                ))
            })
            .when(col_vis.ga, |r| {
                r.child(sort_btn(
                    "sort-goals",
                    self.t("G/A", "B/KT"),
                    ScoutSort::GoalsDesc,
                    Some(px(super::columns::COL_GA)),
                    true,
                    cx,
                ))
            })
            .when(col_vis.avg, |r| {
                r.child(sort_btn(
                    "sort-avg",
                    self.t("Avg", "ĐTB"),
                    ScoutSort::AvgDesc,
                    Some(px(super::columns::COL_AVG)),
                    true,
                    cx,
                ))
            })
            .child(
                div()
                    .w(px(super::columns::COL_ACT))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_center()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("⇄"),
            );

        let mut body = div()
            .id("scout-table-body")
            .track_scroll(&st.scroll_handle)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col();

        if let Some(err) = &st.error {
            body = body.child(
                div()
                    .p_4()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(err.clone()),
            );
        } else if st.scanning && st.rows.is_empty() {
            body = body.child(
                div()
                    .p_6()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Scanning live player database (CA, PA, Best Role Fit, Meta Score, Stats)… takes ~1–2 seconds once per session.",
                        "Đang quét cơ sở dữ liệu cầu thủ (CA, PA, Role Fit, Meta Score, Thống kê)… chỉ mất ~1–2 giây một lần duy nhất.",
                    )),
            );
        } else if filtered.is_empty() {
            body = body.child(
                div()
                    .p_6()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No players match the current filters.",
                        "Không có cầu thủ nào khớp bộ lọc hiện tại.",
                    )),
            );
        } else {
            for (vis_idx, &row_idx) in filtered[offset..end].iter().enumerate() {
                body = body.child(self.render_scout_table_row(
                    vis_idx,
                    &st.rows[row_idx],
                    &col_vis,
                    is_editor,
                    cx,
                ));
            }
        }

        let pager = (total_matches > SCOUT_PAGE_SIZE).then(|| {
            div()
                .px_3()
                .py(px(6.))
                .border_t_1()
                .border_color(cx.theme().border)
                .flex()
                .items_center()
                .justify_between()
                .text_xs()
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{}–{end} / {total_matches}", offset + 1)),
                )
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .child(
                            Button::new("scout-prev")
                                .xsmall()
                                .outline()
                                .label(self.t("Prev", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.scout_table.offset =
                                        offset.saturating_sub(SCOUT_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("scout-next")
                                .xsmall()
                                .outline()
                                .label(self.t("Next", "Sau"))
                                .disabled(end >= total_matches)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.scout_table.offset = end;
                                    cx.notify();
                                })),
                        ),
                )
        });

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(preset_bar)
            .when(st.col_picker_open, |root| {
                root.child(self.render_column_picker_strip(
                    "scout-col-toggle",
                    SCOUT_TOGGLE_COLS,
                    cx,
                ))
            })
            .child(self.render_saved_filters_bar(cx))
            .child(filter_bar)
            .when_some(mass_bar, |root, bar| root.child(bar))
            .when_some(self.live_mass_edit_drawer(cx), |root, drawer| {
                root.child(drawer)
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p_3()
                    .rounded(px(10.))
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.75))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(header)
                    .child(body)
                    .when_some(pager, |card, p| card.child(p)),
            )
    }
}
