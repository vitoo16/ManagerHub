//! Unified Live Club Squad Table used identically across EVERY club (`Clubs → Squad` AND
//! `Personal → My Squad`):
//! - Whole-squad anatomical Position sort (`GK → ST` ascending / `ST → GK` descending)
//! - Dedicated `Best Role` (`Vai trò tốt nhất`) column computed from FM2013 role weights
//! - Live Condition %, Sharpness %, Morale, CA/PA, G/A, Value, Squad #
//! - Checkbox multi-select & live Bulk Operations (Heal 100%, Freeze Fit 100%, Renew +3y)
//! - Per-row 1-click live Heal & Edit actions.

use super::super::*;
use super::squad_row::SquadRowData;
use crate::ui::live::scout_table::columns::SQUAD_TOGGLE_COLS;
use crate::ui::live::scout_table::filters::position_pitch_order;

pub(super) const COL_NUM: f32 = 28.0;
pub(super) const COL_NAME_MIN: f32 = 156.0;
pub(super) const COL_POS: f32 = 48.0;
pub(super) const COL_ROLE: f32 = 124.0;
pub(super) const COL_AGE: f32 = 36.0;
pub(super) const COL_COND: f32 = 56.0;
pub(super) const COL_SHARP: f32 = 52.0;
pub(super) const COL_MOR: f32 = 48.0;
pub(super) const COL_CAPA: f32 = 80.0;
pub(super) const COL_GA: f32 = 64.0;
pub(super) const COL_VAL: f32 = 64.0;
pub(super) const COL_ACT: f32 = 120.0;

/// Sortable Squad Table column.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::ui::live) enum SquadSortKey {
    #[default]
    Pos,
    Name,
    Age,
    Cond,
    Sharp,
    Morale,
    Ca,
    Pa,
    Goals,
    Value,
}

impl SquadSortKey {
    /// Natural first-click direction: text/position/age ascend, ability/value metrics descend.
    const fn default_desc(self) -> bool {
        !matches!(self, Self::Pos | Self::Name | Self::Age)
    }
}

/// Column + direction; clicking the active header toggles ascending/descending.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::ui::live) struct SquadSort {
    pub key: SquadSortKey,
    pub desc: bool,
}

impl SquadSort {
    pub(in crate::ui::live) const POS_ASC: Self = Self {
        key: SquadSortKey::Pos,
        desc: false,
    };

    /// Same column toggles direction; a new column starts in its natural direction.
    pub(in crate::ui::live) const fn clicked(self, key: SquadSortKey) -> Self {
        if self.key as u8 == key as u8 {
            Self {
                key,
                desc: !self.desc,
            }
        } else {
            Self {
                key,
                desc: key.default_desc(),
            }
        }
    }
}

impl Default for SquadSort {
    fn default() -> Self {
        Self::POS_ASC
    }
}

fn cmp_opt_ord<T: Ord>(a: Option<T>, b: Option<T>, desc: bool) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (Some(x), Some(y)) => {
            if desc {
                y.cmp(&x)
            } else {
                x.cmp(&y)
            }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn compare_rows(a: &SquadRowData<'_>, b: &SquadRowData<'_>, sort: SquadSort) -> std::cmp::Ordering {
    let primary = match sort.key {
        SquadSortKey::Pos => {
            let ord = a.pos_rank.cmp(&b.pos_rank);
            if sort.desc { ord.reverse() } else { ord }
        }
        SquadSortKey::Name => {
            let ord = a.base.name().cmp(b.base.name());
            if sort.desc { ord.reverse() } else { ord }
        }
        SquadSortKey::Age => cmp_opt_ord(a.age, b.age, sort.desc),
        SquadSortKey::Cond => cmp_opt_ord(
            (a.cond_x100 >= 0).then_some(a.cond_x100),
            (b.cond_x100 >= 0).then_some(b.cond_x100),
            sort.desc,
        ),
        SquadSortKey::Sharp => cmp_opt_ord(
            (a.sharp_x100 >= 0).then_some(a.sharp_x100),
            (b.sharp_x100 >= 0).then_some(b.sharp_x100),
            sort.desc,
        ),
        SquadSortKey::Morale => cmp_opt_ord(
            (a.morale >= 0).then_some(a.morale),
            (b.morale >= 0).then_some(b.morale),
            sort.desc,
        ),
        SquadSortKey::Ca => cmp_opt_ord(
            (a.ca >= 0).then_some((a.ca, a.pa)),
            (b.ca >= 0).then_some((b.ca, b.pa)),
            sort.desc,
        ),
        SquadSortKey::Pa => cmp_opt_ord(
            (a.pa >= 0).then_some((a.pa, a.ca)),
            (b.pa >= 0).then_some((b.pa, b.ca)),
            sort.desc,
        ),
        SquadSortKey::Goals => cmp_opt_ord(
            (a.goals >= 0).then_some(a.goals),
            (b.goals >= 0).then_some(b.goals),
            sort.desc,
        ),
        SquadSortKey::Value => cmp_opt_ord(
            (a.value_gbp >= 0).then_some(a.value_gbp),
            (b.value_gbp >= 0).then_some(b.value_gbp),
            sort.desc,
        ),
    };
    primary
        .then_with(|| b.ca.cmp(&a.ca))
        .then_with(|| a.base.name().cmp(b.base.name()))
}

impl AppView {
    pub(super) fn live_personal_squad_panel(
        &self,
        observation: &Observation,
        active_club: Option<&ObservedClub>,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let Some(club) = active_club else {
            let sample_clubs: Vec<_> = roster.clubs().rows().iter().take(12).collect();
            return div()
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
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Select Your Managed Club", "Chọn CLB bạn đang dẫn dắt")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "No club contract was linked to the active manager. Pick a club below or browse Clubs.",
                            "Không tìm thấy hợp đồng CLB gắn với HLV hiện tại. Chọn nhanh CLB bên dưới hoặc mở danh sách CLB.",
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .children(sample_clubs.into_iter().map(|c| {
                            let c_uid = c.club().uid();
                            Button::new(("personal-pick-club", c_uid as usize))
                                .small()
                                .outline()
                                .label(format!("{} ({})", c.club().name(), c.observed_links()))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.personal_club_override = Some(c_uid);
                                    this.live.personal_squad_offset = 0;
                                    this.live.personal_squad_selected.clear();
                                    this.live.squad_cache_key = None;
                                    cx.notify();
                                }))
                        })),
                );
        };
        self.live_unified_squad_table(observation, club, true, cx)
    }

    /// Unified rich Squad Table rendered identically for BOTH the user's managed club
    /// and EVERY other club in the FM2013 world.
    pub(in crate::ui::live) fn live_unified_squad_table(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        is_personal_view: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let is_editor = roster.mode() == ObservationMode::EditorPreview;
        let c_uid = club.club().uid();
        let game_date = observation.candidate_game_date();
        let cache_matches_club =
            self.live.squad_cache_key == Some((observation.ticket().generation(), c_uid));

        let partition = squad_map::ClubSquadPartition::build(roster, club, self.vi());
        let requested_tier = self
            .live
            .squad_map
            .selected_tiers
            .get(&c_uid)
            .copied()
            .unwrap_or(squad_map::SquadTierTab::FirstTeam);
        let active_tier = partition.resolve_tab(requested_tier);
        let active_uids = partition.uids_for(active_tier);

        // Gather active squad-tier players, enriching from `squad_cache` when projected for this club.
        let mut items: Vec<SquadRowData<'_>> = active_uids
            .iter()
            .filter_map(|&uid| roster.player(uid))
            .map(|base| {
                let rich = if cache_matches_club {
                    self.live.squad_cache.get(&base.uid()).unwrap_or(base)
                } else {
                    base
                };
                let best_pos = roster
                    .familiarity_for(rich)
                    .and_then(|iter| iter.max_by_key(|(_, v)| *v))
                    .map(|(d, _)| d.native_code().to_owned())
                    .unwrap_or_else(|| "—".to_owned());
                let pos_rank = position_pitch_order(&best_pos);
                let best_role = if cache_matches_club {
                    self.live
                        .squad_roles
                        .get(&base.uid())
                        .cloned()
                        .unwrap_or_else(|| "—".to_owned())
                } else {
                    "…".to_owned()
                };
                let ev = rich.editor_values();
                let ab = ev.and_then(|e| e.ability());
                let dyn_info = ev.and_then(|e| e.dynamic());
                SquadRowData {
                    base,
                    rich,
                    best_pos,
                    pos_rank,
                    best_role,
                    age: ev.and_then(|e| e.calendar_age(game_date)),
                    ca: ab.map_or(-1, |a| a.current_ability),
                    pa: ab.map_or(-1, |a| a.potential_ability),
                    cond_x100: dyn_info.map_or(-1, |d| d.condition_x100),
                    sharp_x100: dyn_info.map_or(-1, |d| d.match_sharpness_x100),
                    morale: dyn_info.map_or(-1, |d| i16::from(d.morale)),
                    goals: rich
                        .season_stats()
                        .and_then(|s| s.competitive)
                        .map_or(-1, |c| i64::from(c.goals)),
                    value_gbp: dyn_info.map_or(-1, |d| d.market_value_gbp),
                }
            })
            .collect();

        let sort_mode = self.live.squad_sort;
        items.sort_by(|a, b| compare_rows(a, b, sort_mode));

        let total = items.len();
        let raw_offset = if is_personal_view {
            self.live.personal_squad_offset
        } else {
            self.live.club_players_offset
        };
        let max_offset = total.saturating_sub(1) / LIVE_PAGE_SIZE * LIVE_PAGE_SIZE;
        let offset = raw_offset.min(max_offset);
        let end = (offset + LIVE_PAGE_SIZE).min(total);
        let visible_slice = if offset < total {
            &items[offset..end]
        } else {
            &[]
        };
        let all_uids: Vec<u32> = items.iter().map(|i| i.base.uid()).collect();
        let selected_count = self.live.personal_squad_selected.len();
        let all_selected = !all_uids.is_empty()
            && all_uids
                .iter()
                .all(|u| self.live.personal_squad_selected.contains(u));

        let map_mode = self.live.squad_map.view_mode == squad_map::SquadViewMode::TacticalMap;
        if !map_mode && is_editor {
            self.live.set_active_list_target(
                list_selection::ActiveListKind::SquadPlayers,
                all_uids.clone(),
            );
        }
        let view_toggle = div()
            .flex()
            .items_center()
            .gap_1()
            .p(px(2.))
            .rounded(px(7.))
            .bg(cx.theme().muted)
            .border_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("unified-squad-mode-map")
                    .xsmall()
                    .label(self.t("Tactical Map", "Bản đồ chiến thuật"))
                    .map(|b| if map_mode { b.primary() } else { b.ghost() })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.live.squad_map.view_mode = squad_map::SquadViewMode::TacticalMap;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("unified-squad-mode-list")
                    .xsmall()
                    .label(self.t("Squad List", "Danh sách"))
                    .map(|b| if !map_mode { b.primary() } else { b.ghost() })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.live.squad_map.view_mode = squad_map::SquadViewMode::List;
                        cx.notify();
                    })),
            );

        let mut panel = div()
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
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                format!(
                                    "{} — {}",
                                    club.club().name(),
                                    if map_mode {
                                        self.t(
                                            "Tactical Depth Map",
                                            "Bản đồ chiến thuật & chiều sâu",
                                        )
                                    } else {
                                        self.t("Squad Players", "Danh sách cầu thủ đội bóng")
                                    }
                                ),
                            ))
                            .when(!map_mode, |row| {
                                row.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "{}–{end} / {total}",
                                            if total == 0 { 0 } else { offset + 1 },
                                        )),
                                )
                            })
                            .when(self.live.squad_cache_loading && !cache_matches_club, |r| {
                                r.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().primary)
                                        .child(self.t("Loading live stats…", "Đang tải chỉ số…")),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(view_toggle)
                            .when(!map_mode, |bar| {
                                let (vis, tot) = self.visible_col_counts(SQUAD_TOGGLE_COLS);
                                let open = self.live.scout_table.squad_col_picker_open;
                                let btn = Button::new("unified-squad-col-picker")
                                    .xsmall()
                                    .label(format!("{} ({vis}/{tot})", self.t("Columns", "Cột")))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.scout_table.squad_col_picker_open =
                                            !this.live.scout_table.squad_col_picker_open;
                                        cx.notify();
                                    }));
                                bar.child(if open { btn.primary() } else { btn.outline() })
                            })
                            .when(!map_mode && is_editor && !all_uids.is_empty(), |bar| {
                                let uids_toggle = all_uids.clone();
                                bar.child(
                                    Button::new("unified-squad-select-all")
                                        .xsmall()
                                        .outline()
                                        .label(if all_selected {
                                            self.t("Unselect All", "Bỏ chọn hết").to_owned()
                                        } else {
                                            format!(
                                                "{} ({})",
                                                self.t("Select All", "Chọn tất cả"),
                                                all_uids.len()
                                            )
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            list_selection::toggle_uid_selection(
                                                &mut this.live.personal_squad_selected,
                                                &uids_toggle,
                                            );
                                            cx.notify();
                                        })),
                                )
                            })
                            .when(!map_mode && total > LIVE_PAGE_SIZE, |bar| {
                                bar.child(
                                    Button::new("unified-squad-prev")
                                        .xsmall()
                                        .outline()
                                        .label(self.t("Prev", "Trước"))
                                        .disabled(offset == 0)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let next = offset.saturating_sub(LIVE_PAGE_SIZE);
                                            if is_personal_view {
                                                this.live.personal_squad_offset = next;
                                            } else {
                                                this.live.club_players_offset = next;
                                            }
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("unified-squad-next")
                                        .xsmall()
                                        .outline()
                                        .label(self.t("Next", "Sau"))
                                        .disabled(end >= total)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if is_personal_view {
                                                this.live.personal_squad_offset = end;
                                            } else {
                                                this.live.club_players_offset = end;
                                            }
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            );

        panel = panel.child(self.render_squad_tier_tabs(
            c_uid,
            &partition,
            active_tier,
            is_personal_view,
            cx,
        ));

        if map_mode {
            return panel.child(self.live_squad_tactical_map_panel(
                observation,
                club,
                active_uids,
                active_tier,
                cx,
            ));
        }

        // Bulk Operations Strip when >= 1 squad player is selected
        if is_editor && selected_count > 0 {
            let selected_vec: Vec<u32> =
                self.live.personal_squad_selected.iter().copied().collect();
            let heal_uids = selected_vec.clone();
            let freeze_uids = selected_vec.clone();
            let export_uids = selected_vec.clone();
            let export_club = club.club().name().to_owned();
            let renew_uids = selected_vec;
            panel = panel.child(
                div()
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
                                self.t("players selected", "cầu thủ đang chọn")
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("squad-bulk-export-csv")
                                    .xsmall()
                                    .outline()
                                    .label(format!(
                                        "{} ({selected_count})",
                                        self.t("Export CSV", "Xuất CSV")
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.export_dynamic_ca_csv(
                                            export_uids.clone(),
                                            export_club.clone(),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("squad-bulk-heal")
                                    .xsmall()
                                    .primary()
                                    .icon(IconName::Heart)
                                    .disabled(self.busy)
                                    .label(self.t("Heal 100%", "Hồi 100%"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.heal_players_batch_live(heal_uids.clone(), cx);
                                    })),
                            )
                            .child(
                                Button::new("squad-bulk-freeze-fit")
                                    .xsmall()
                                    .outline()
                                    .disabled(self.busy)
                                    .label(self.t("Freeze Fit 100%", "Khóa TL 100%"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(Admission::Observed(obs)) = &this.live_admission
                                        {
                                            let mut added = 0usize;
                                            for &u in &freeze_uids {
                                                if let Some(p) = obs.roster().player(u)
                                                    && !this.live.freeze.is_fitness_frozen(u)
                                                {
                                                    this.live
                                                        .freeze
                                                        .toggle_fitness(u, p.name().to_owned());
                                                    added += 1;
                                                }
                                            }
                                            if added > 0 {
                                                this.live.apply_notice = Some(format!(
                                                    "{} {added} {}",
                                                    this.t(
                                                        "Frozen 100% fitness for",
                                                        "Đã khóa thể lực 100% cho"
                                                    ),
                                                    this.t("player(s).", "cầu thủ.")
                                                ));
                                                this.enforce_live_freezes(cx);
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("squad-bulk-renew-3y")
                                    .xsmall()
                                    .outline()
                                    .disabled(self.busy)
                                    .label(self.t("Renew +3y", "Gia hạn +3 năm"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.renew_players_contracts_live(
                                            renew_uids.clone(),
                                            3,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("squad-bulk-clear")
                                    .xsmall()
                                    .ghost()
                                    .label(self.t("Clear", "Bỏ chọn"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.personal_squad_selected.clear();
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }

        if self.live.scout_table.squad_col_picker_open {
            panel = panel.child(self.render_column_picker_strip(
                "squad-col-toggle",
                SQUAD_TOGGLE_COLS,
                cx,
            ));
        }

        let show_role = self.is_table_col_visible("squad.role");
        let show_age = self.is_table_col_visible("squad.age");
        let show_cond = self.is_table_col_visible("squad.cond");
        let show_sharp = self.is_table_col_visible("squad.sharp");
        let show_mor = self.is_table_col_visible("squad.mor");
        let show_capa = self.is_table_col_visible("squad.capa");
        let show_ga = self.is_table_col_visible("squad.ga");
        let show_val = self.is_table_col_visible("squad.val");

        let sort_hdr = |id: &'static str,
                        label: &'static str,
                        target: SquadSortKey,
                        cx: &mut Context<Self>| {
            let active = sort_mode.key == target;
            let text = if active {
                format!("{label} {}", if sort_mode.desc { "↓" } else { "↑" })
            } else {
                label.to_owned()
            };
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
                .whitespace_nowrap()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.live.squad_sort = this.live.squad_sort.clicked(target);
                    if is_personal_view {
                        this.live.personal_squad_offset = 0;
                    } else {
                        this.live.club_players_offset = 0;
                    }
                    cx.notify();
                }))
                .child(text)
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
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().muted_foreground)
            .when(is_editor, |r| {
                let uids_hdr = all_uids.clone();
                r.child(self.list_header_select_all_box(
                    "unified-squad-hdr-select-all",
                    all_selected,
                    !all_uids.is_empty(),
                    move |this, _, _, cx| {
                        list_selection::toggle_uid_selection(
                            &mut this.live.personal_squad_selected,
                            &uids_hdr,
                        );
                        cx.notify();
                    },
                    cx,
                ))
            })
            .child(
                div()
                    .w(px(COL_NUM))
                    .flex_none()
                    .whitespace_nowrap()
                    .child("#"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(COL_NAME_MIN))
                    .truncate()
                    .child(sort_hdr(
                        "sq-sort-name",
                        self.t("Player", "Cầu thủ"),
                        SquadSortKey::Name,
                        cx,
                    )),
            )
            .child(
                div()
                    .w(px(COL_POS))
                    .flex_none()
                    .whitespace_nowrap()
                    .child(sort_hdr(
                        "sq-sort-pos",
                        self.t("Pos", "VT"),
                        SquadSortKey::Pos,
                        cx,
                    )),
            )
            .when(show_role, |r| {
                r.child(
                    div()
                        .w(px(COL_ROLE))
                        .flex_none()
                        .min_w_0()
                        .truncate()
                        .child(self.t("Best Role", "Vai trò tốt nhất")),
                )
            })
            .when(show_age, |r| {
                r.child(
                    div()
                        .w(px(COL_AGE))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .child(sort_hdr(
                            "sq-sort-age",
                            self.t("Age", "Tuổi"),
                            SquadSortKey::Age,
                            cx,
                        )),
                )
            })
            .when(show_cond, |r| {
                r.child(
                    div()
                        .w(px(COL_COND))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .child(sort_hdr(
                            "sq-sort-cond",
                            self.t("Cond", "Thể lực"),
                            SquadSortKey::Cond,
                            cx,
                        )),
                )
            })
            .when(show_sharp, |r| {
                r.child(
                    div()
                        .w(px(COL_SHARP))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .child(sort_hdr(
                            "sq-sort-sharp",
                            self.t("Sharp", "CGB"),
                            SquadSortKey::Sharp,
                            cx,
                        )),
                )
            })
            .when(show_mor, |r| {
                r.child(
                    div()
                        .w(px(COL_MOR))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .child(sort_hdr(
                            "sq-sort-mor",
                            self.t("Mor", "TT"),
                            SquadSortKey::Morale,
                            cx,
                        )),
                )
            })
            .when(show_capa, |r| {
                // Split header: CA and PA are independently sortable halves.
                r.child(
                    div()
                        .w(px(COL_CAPA))
                        .flex_none()
                        .whitespace_nowrap()
                        .flex()
                        .justify_end()
                        .gap_1()
                        .child(sort_hdr("sq-sort-ca", "CA", SquadSortKey::Ca, cx))
                        .child("/")
                        .child(sort_hdr("sq-sort-pa", "PA", SquadSortKey::Pa, cx)),
                )
            })
            .when(show_ga, |r| {
                r.child(
                    div()
                        .w(px(COL_GA))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .child(sort_hdr(
                            "sq-sort-ga",
                            self.t("G / A", "B / KT"),
                            SquadSortKey::Goals,
                            cx,
                        )),
                )
            })
            .when(show_val, |r| {
                r.child(
                    div()
                        .w(px(COL_VAL))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .child(sort_hdr(
                            "sq-sort-val",
                            self.t("Value", "Giá trị"),
                            SquadSortKey::Value,
                            cx,
                        )),
                )
            })
            .child(
                div()
                    .w(px(COL_ACT))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child(self.t("Actions", "Thao tác")),
            );

        let mut table = div().flex().flex_col().child(table_header);
        for (idx, item) in visible_slice.iter().enumerate() {
            table =
                table.child(self.render_unified_squad_row(idx, item, active_tier, is_editor, cx));
        }
        panel.child(table)
    }
}
