//! GPUI rendering for Live Scout Table 2.0 (Presets, Multi-Criteria Filters, Best Role Fit,
//! Bargain Score, Starred Shortlist ★, CSV Export, and Mass Edit multi-select).

use super::super::*;
use super::columns::SCOUT_TOGGLE_COLS;
use super::filters::ContractHorizon;
use super::{PlayerViewMode, SCOUT_PAGE_SIZE, ScoutSort};

impl AppView {
    pub(in crate::ui::live) fn live_scout_table_view(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let st = &self.live.scout_table;
        let query = managerhub_domain::search_text::fold_search_text(
            st.filter_input.read(cx).value().trim(),
        );
        let filtered = st.filtered_indices(&query);
        let total_matches = filtered.len();
        let offset = st
            .offset
            .min(total_matches.saturating_sub(1) / SCOUT_PAGE_SIZE * SCOUT_PAGE_SIZE);
        let end = (offset + SCOUT_PAGE_SIZE).min(total_matches);
        let is_editor = observation.roster().mode() == ObservationMode::EditorPreview;
        let shortlist_count = st.shortlist_uids.len();

        let fmt_money = |gbp: Option<i32>| -> String {
            let Some(v) = gbp else {
                return "—".to_owned();
            };
            if v >= 1_000_000 {
                format!("£{:.1}M", f64::from(v) / 1_000_000.0)
            } else if v >= 1_000 {
                format!("£{}K", v / 1_000)
            } else {
                format!("£{v}")
            }
        };

        // 1. Preset Strip (Wonderkids, Hidden Bargains, Elite, Expiring, Top Scorers, Shortlist ★, Export CSV)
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
                        bar.child(
                            Button::new("scout-export-csv")
                                .xsmall()
                                .outline()
                                .label(self.t("Export CSV", "Xuất CSV"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.export_scout_csv(export_indices.clone(), cx);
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
        let sel_count = st.selected_uids.len();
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
                            Button::new("scout-select-page")
                                .xsmall()
                                .outline()
                                .disabled(page_uids.is_empty())
                                .label(self.t("Select Page", "Chọn trang này"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    for &u in &page_toggle {
                                        if this.live.scout_table.selected_uids.len()
                                            < super::super::mass_live::MAX_MASS_EDIT_PLAYERS
                                        {
                                            this.live.scout_table.selected_uids.insert(u);
                                        }
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("scout-select-top100")
                                .xsmall()
                                .outline()
                                .disabled(filtered_top_uids.is_empty())
                                .label(format!(
                                    "{} ({})",
                                    self.t("Select Filtered", "Chọn kết quả lọc"),
                                    filtered_top_uids.len()
                                ))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.scout_table.selected_uids =
                                        top_sel.iter().copied().collect();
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
            let active = st.sort == sort;
            let text = if active {
                format!("{label} ↓")
            } else {
                label.to_owned()
            };
            let mut el = div()
                .id(id)
                .cursor_pointer()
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
                    this.live.scout_table.sort = sort;
                    this.live.scout_table.offset = 0;
                    cx.notify();
                }))
                .child(text);
            if let Some(width) = w {
                el = el.w(width).flex_none();
            } else {
                el = el.flex_1().min_w(px(140.));
            }
            if right {
                el = el.text_right();
            }
            el
        };

        let show_role = self.is_table_col_visible("scout.role");
        let show_fit = self.is_table_col_visible("scout.fit");
        let show_gem = self.is_table_col_visible("scout.gem");
        let show_age = self.is_table_col_visible("scout.age");
        let show_club = self.is_table_col_visible("scout.club");
        let show_ca = self.is_table_col_visible("scout.ca");
        let show_pa = self.is_table_col_visible("scout.pa");
        let show_val = self.is_table_col_visible("scout.val");
        let show_ga = self.is_table_col_visible("scout.ga");
        let show_avg = self.is_table_col_visible("scout.avg");

        let header = div()
            .px_3()
            .py(px(6.))
            .border_b_1()
            .border_color(cx.theme().border)
            .flex()
            .items_center()
            .gap_2()
            .when(is_editor, |r| r.child(div().w(px(24.)).flex_none()))
            .child(div().w(px(22.)).flex_none().text_xs().child("★"))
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
                    .w(px(46.))
                    .flex_none()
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
            .when(show_role, |r| {
                r.child(
                    div()
                        .w(px(128.))
                        .flex_none()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t("Best Role", "Vai trò tốt nhất")),
                )
            })
            .when(show_fit, |r| {
                r.child(sort_btn(
                    "sort-fit",
                    "Fit",
                    ScoutSort::FitDesc,
                    Some(px(44.)),
                    true,
                    cx,
                ))
            })
            .when(show_gem, |r| {
                r.child(sort_btn(
                    "sort-bargain",
                    self.t("Gem", "Hời"),
                    ScoutSort::BargainDesc,
                    Some(px(46.)),
                    true,
                    cx,
                ))
            })
            .when(show_age, |r| {
                r.child(sort_btn(
                    "sort-age",
                    self.t("Age", "Tuổi"),
                    ScoutSort::AgeAsc,
                    Some(px(38.)),
                    true,
                    cx,
                ))
            })
            .when(show_club, |r| {
                r.child(
                    div()
                        .w(px(116.))
                        .flex_none()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t("Club", "CLB")),
                )
            })
            .when(show_ca, |r| {
                r.child(sort_btn(
                    "sort-ca",
                    "CA",
                    ScoutSort::CaDesc,
                    Some(px(40.)),
                    true,
                    cx,
                ))
            })
            .when(show_pa, |r| {
                r.child(sort_btn(
                    "sort-pa",
                    "PA",
                    ScoutSort::PaDesc,
                    Some(px(44.)),
                    true,
                    cx,
                ))
            })
            .when(show_val, |r| {
                r.child(sort_btn(
                    "sort-val",
                    self.t("Value", "Giá"),
                    ScoutSort::ValueDesc,
                    Some(px(62.)),
                    true,
                    cx,
                ))
            })
            .when(show_ga, |r| {
                r.child(sort_btn(
                    "sort-goals",
                    self.t("G/A", "B/KT"),
                    ScoutSort::GoalsDesc,
                    Some(px(50.)),
                    true,
                    cx,
                ))
            })
            .when(show_avg, |r| {
                r.child(sort_btn(
                    "sort-avg",
                    self.t("Avg", "ĐTB"),
                    ScoutSort::AvgDesc,
                    Some(px(44.)),
                    true,
                    cx,
                ))
            })
            .child(
                div()
                    .w(px(28.))
                    .flex_none()
                    .text_center()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("⇄"),
            );

        let mut body = div()
            .id(("scout-table-body", offset))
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
                        "Scanning live FM2013 player database (CA, PA, Best Role Fit, Bargain Score, Stats)… takes ~1–2 seconds once per session.",
                        "Đang quét cơ sở dữ liệu FM2013 (CA, PA, Role Fit, Điểm món hời, Thống kê)… chỉ mất ~1–2 giây một lần duy nhất.",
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
                let row = &st.rows[row_idx];
                let uid = row.uid;
                let checked = st.selected_uids.contains(&uid);
                let starred = st.is_shortlisted(uid);
                let row_bg = if checked {
                    cx.theme()
                        .primary
                        .opacity(if self.dark { 0.12 } else { 0.08 })
                } else if vis_idx % 2 == 1 {
                    cx.theme().muted.opacity(0.32)
                } else {
                    Hsla::transparent_black()
                };
                let pa_highlight = row.pa.is_some_and(|p| p >= 160);
                let gem_highlight = row.bargain_score >= 75;
                body = body.child(
                    div()
                        .id(("scout-row", uid as usize))
                        .px_3()
                        .py(px(5.))
                        .bg(row_bg)
                        .border_b_1()
                        .border_color(cx.theme().border.opacity(0.4))
                        .hover(|s| s.bg(cx.theme().accent))
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Right,
                            cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.open_entity_context_menu(
                                    super::super::context_menu::ContextMenuTarget::Player(uid),
                                    ev,
                                    cx,
                                );
                            }),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.open_player(uid);
                            this.live.player_view_mode = PlayerViewMode::Profile;
                            cx.notify();
                        }))
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .when(is_editor, |r| {
                            r.child(
                                div().w(px(24.)).flex_none().child(
                                    Button::new(("scout-chk", uid as usize))
                                        .xsmall()
                                        .ghost()
                                        .label(if checked { "☑" } else { "☐" })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !this.live.scout_table.selected_uids.remove(&uid)
                                                && this.live.scout_table.selected_uids.len()
                                                    < super::super::mass_live::MAX_MASS_EDIT_PLAYERS
                                            {
                                                this.live.scout_table.selected_uids.insert(uid);
                                            }
                                            cx.stop_propagation();
                                            cx.notify();
                                        })),
                                ),
                            )
                        })
                        .child(
                            div().w(px(22.)).flex_none().child(
                                Button::new(("scout-star", uid as usize))
                                    .xsmall()
                                    .ghost()
                                    .label(if starred { "★" } else { "☆" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.scout_table.toggle_shortlist(uid);
                                        cx.stop_propagation();
                                        cx.notify();
                                    })),
                            ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(150.))
                                .flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .child(self.person_avatar(uid, &row.name, 24.0, cx))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .child(row.name.clone()),
                                                )
                                                .child(self.copy_name_button(
                                                    ("scout-copy-nm", uid as usize),
                                                    row.name.clone(),
                                                    cx,
                                                ))
                                                .when(row.pro_mentality, |r| {
                                                    r.child(
                                                        div()
                                                            .px_1()
                                                            .rounded_sm()
                                                            .bg(cx.theme().primary.opacity(0.16))
                                                            .text_color(cx.theme().primary)
                                                            .font_weight(FontWeight::BOLD)
                                                            .child("PRO"),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.))
                                                .text_color(cx.theme().muted_foreground)
                                                .truncate()
                                                .child(match row.cond_pct {
                                                    Some(c) => format!("#{uid} · {c}%"),
                                                    None => format!("#{uid}"),
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .w(px(46.))
                                .flex_none()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().primary)
                                .child(row.best_pos.clone()),
                        )
                        .when(show_role, |r| {
                            r.child(
                                div()
                                    .w(px(128.))
                                    .flex_none()
                                    .truncate()
                                    .text_color(cx.theme().foreground.opacity(0.85))
                                    .child(if row.best_role_duty.is_empty() {
                                        "—".to_owned()
                                    } else {
                                        row.best_role_duty.clone()
                                    }),
                            )
                        })
                        .when(show_fit, |r| {
                            r.child(
                                div()
                                    .w(px(44.))
                                    .flex_none()
                                    .text_right()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if row.best_fit.is_some_and(|f| f >= 72) {
                                        cx.theme().primary
                                    } else {
                                        cx.theme().foreground
                                    })
                                    .child(
                                        row.best_fit
                                            .map_or_else(|| "—".to_owned(), |f| f.to_string()),
                                    ),
                            )
                        })
                        .when(show_gem, |r| {
                            r.child(
                                div()
                                    .w(px(46.))
                                    .flex_none()
                                    .text_right()
                                    .font_weight(if gem_highlight {
                                        FontWeight::BOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if gem_highlight {
                                        rgb(0xf59e0b).into()
                                    } else {
                                        cx.theme().muted_foreground
                                    })
                                    .child(row.bargain_score.to_string()),
                            )
                        })
                        .when(show_age, |r| {
                            r.child(
                                div()
                                    .w(px(38.))
                                    .flex_none()
                                    .text_right()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(
                                        row.age.map_or_else(|| "—".to_owned(), |a| a.to_string()),
                                    ),
                            )
                        })
                        .when(show_club, |r| {
                            r.child(
                                div()
                                    .w(px(116.))
                                    .flex_none()
                                    .truncate()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if row.club.is_empty() {
                                        self.t("Free Agent", "Tự do").to_owned()
                                    } else {
                                        row.club.clone()
                                    }),
                            )
                        })
                        .when(show_ca, |r| {
                            r.child(
                                div()
                                    .w(px(40.))
                                    .flex_none()
                                    .text_right()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(
                                        row.ca.map_or_else(|| "—".to_owned(), |c| c.to_string()),
                                    ),
                            )
                        })
                        .when(show_pa, |r| {
                            r.child(
                                div()
                                    .w(px(44.))
                                    .flex_none()
                                    .text_right()
                                    .font_weight(if pa_highlight {
                                        FontWeight::BOLD
                                    } else {
                                        FontWeight::SEMIBOLD
                                    })
                                    .text_color(if pa_highlight {
                                        cx.theme().primary
                                    } else {
                                        cx.theme().foreground
                                    })
                                    .child(
                                        row.pa.map_or_else(|| "—".to_owned(), |p| p.to_string()),
                                    ),
                            )
                        })
                        .when(show_val, |r| {
                            r.child(
                                div()
                                    .w(px(62.))
                                    .flex_none()
                                    .text_right()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(fmt_money(row.value_gbp)),
                            )
                        })
                        .when(show_ga, |r| {
                            r.child(
                                div()
                                    .w(px(50.))
                                    .flex_none()
                                    .text_right()
                                    .text_color(if row.goals > 0 || row.assists > 0 {
                                        cx.theme().primary
                                    } else {
                                        cx.theme().muted_foreground
                                    })
                                    .child(format!("{}/{}", row.goals, row.assists)),
                            )
                        })
                        .when(show_avg, |r| {
                            r.child(
                                div()
                                    .w(px(44.))
                                    .flex_none()
                                    .text_right()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(row.avg_x100.map_or_else(
                                        || "—".to_owned(),
                                        |v| format!("{:.2}", f64::from(v) / 100.0),
                                    )),
                            )
                        })
                        .child(
                            div().w(px(28.)).flex_none().child(
                                Button::new(("scout-cmp", uid as usize))
                                    .xsmall()
                                    .ghost()
                                    .label("⇄")
                                    .tooltip(
                                        self.t(
                                            "Quick Compare side-by-side",
                                            "So sánh nhanh song song",
                                        ),
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.quick_compare_player(uid, cx);
                                    })),
                            ),
                        ),
                );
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
                    .rounded(px(10.))
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.75))
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(body)
                    .when_some(pager, |card, p| card.child(p)),
            )
    }
}
