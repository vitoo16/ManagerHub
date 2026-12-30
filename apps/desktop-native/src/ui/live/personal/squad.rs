//! Unified Live Club Squad Table used identically across EVERY club (`Clubs → Squad` AND
//! `Personal → My Squad`):
//! - Whole-squad anatomical Position sort (`GK → ST` ascending / `ST → GK` descending)
//! - Dedicated `Best Role` (`Vai trò tốt nhất`) column computed from FM2013 role weights
//! - Live Condition %, Sharpness %, Morale, CA/PA, G/A, Value, Squad #
//! - Checkbox multi-select & live Bulk Operations (Heal 100%, Freeze Fit 100%, Renew +3y)
//! - Per-row 1-click live Heal & Edit actions.

use super::super::*;
use crate::ui::live::scout_table::filters::position_pitch_order;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::ui::live) enum SquadSort {
    #[default]
    PosAsc,
    PosDesc,
    CaDesc,
    AgeAsc,
    CondAsc,
    ValueDesc,
    NameAsc,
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
        struct SquadItem<'a> {
            base: &'a CandidatePlayer,
            rich: &'a CandidatePlayer,
            best_pos: String,
            pos_rank: u8,
            best_role: String,
            age: Option<u32>,
            ca: i16,
            pa: i16,
            cond_x100: i16,
            value_gbp: i32,
        }

        let mut items: Vec<SquadItem<'_>> = active_uids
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
                SquadItem {
                    base,
                    rich,
                    best_pos,
                    pos_rank,
                    best_role,
                    age: ev.and_then(|e| e.calendar_age(game_date)),
                    ca: ab.map_or(-1, |a| a.current_ability),
                    pa: ab.map_or(-1, |a| a.potential_ability),
                    cond_x100: dyn_info.map_or(i16::MAX, |d| d.condition_x100),
                    value_gbp: dyn_info.map_or(-1, |d| d.market_value_gbp),
                }
            })
            .collect();

        let sort_mode = self.live.squad_sort;
        items.sort_by(|a, b| match sort_mode {
            SquadSort::PosAsc => a
                .pos_rank
                .cmp(&b.pos_rank)
                .then_with(|| b.ca.cmp(&a.ca))
                .then_with(|| a.base.name().cmp(b.base.name())),
            SquadSort::PosDesc => b
                .pos_rank
                .cmp(&a.pos_rank)
                .then_with(|| b.ca.cmp(&a.ca))
                .then_with(|| a.base.name().cmp(b.base.name())),
            SquadSort::CaDesc => {
                b.ca.cmp(&a.ca)
                    .then_with(|| b.pa.cmp(&a.pa))
                    .then_with(|| a.base.name().cmp(b.base.name()))
            }
            SquadSort::AgeAsc => a
                .age
                .unwrap_or(u32::MAX)
                .cmp(&b.age.unwrap_or(u32::MAX))
                .then_with(|| b.ca.cmp(&a.ca)),
            SquadSort::CondAsc => a
                .cond_x100
                .cmp(&b.cond_x100)
                .then_with(|| a.pos_rank.cmp(&b.pos_rank)),
            SquadSort::ValueDesc => b.value_gbp.cmp(&a.value_gbp).then_with(|| b.ca.cmp(&a.ca)),
            SquadSort::NameAsc => a.base.name().cmp(b.base.name()),
        });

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
        let page_uids: Vec<u32> = visible_slice.iter().map(|i| i.base.uid()).collect();
        let selected_count = self.live.personal_squad_selected.len();
        let all_page_selected = !page_uids.is_empty()
            && page_uids
                .iter()
                .all(|u| self.live.personal_squad_selected.contains(u));

        let map_mode = self.live.squad_map.view_mode == squad_map::SquadViewMode::TacticalMap;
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
                            .when(!map_mode && is_editor && !page_uids.is_empty(), |bar| {
                                let uids_toggle = page_uids.clone();
                                bar.child(
                                    Button::new("unified-squad-select-page")
                                        .xsmall()
                                        .outline()
                                        .label(if all_page_selected {
                                            self.t("Unselect Page", "Bỏ chọn trang")
                                        } else {
                                            self.t("Select Page", "Chọn cả trang")
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if all_page_selected {
                                                for u in &uids_toggle {
                                                    this.live.personal_squad_selected.remove(u);
                                                }
                                            } else {
                                                for &u in &uids_toggle {
                                                    this.live.personal_squad_selected.insert(u);
                                                }
                                            }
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

        let fmt_money_compact = |gbp: i32| -> String {
            if gbp >= 1_000_000 {
                format!("£{:.1}M", f64::from(gbp) / 1_000_000.0)
            } else if gbp >= 1_000 {
                format!("£{}K", gbp / 1_000)
            } else {
                format!("£{gbp}")
            }
        };

        let pos_hdr_label = match sort_mode {
            SquadSort::PosAsc => self.t("Pos ↑", "VT ↑"),
            SquadSort::PosDesc => self.t("Pos ↓", "VT ↓"),
            _ => self.t("Pos", "VT"),
        };
        let sort_hdr = |id: &'static str,
                        label: &'static str,
                        target: SquadSort,
                        active: bool,
                        cx: &mut Context<Self>| {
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
                    this.live.squad_sort = match (this.live.squad_sort, target) {
                        (SquadSort::PosAsc, SquadSort::PosAsc) => SquadSort::PosDesc,
                        (SquadSort::PosDesc, SquadSort::PosAsc) => SquadSort::PosAsc,
                        _ => target,
                    };
                    if is_personal_view {
                        this.live.personal_squad_offset = 0;
                    } else {
                        this.live.club_players_offset = 0;
                    }
                    cx.notify();
                }))
                .child(label)
        };

        let table_header = div()
            .px_2()
            .py(px(6.))
            .border_b_1()
            .border_color(cx.theme().border)
            .flex()
            .items_center()
            .gap(px(6.))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().muted_foreground)
            .when(is_editor, |r| r.child(div().w(px(24.)).flex_none()))
            .child(div().w(px(30.)).flex_none().whitespace_nowrap().child("#"))
            .child(div().flex_1().min_w(px(124.)).child(sort_hdr(
                "sq-sort-name",
                self.t("Player", "Cầu thủ"),
                SquadSort::NameAsc,
                sort_mode == SquadSort::NameAsc,
                cx,
            )))
            .child(div().w(px(48.)).flex_none().child(sort_hdr(
                "sq-sort-pos",
                pos_hdr_label,
                SquadSort::PosAsc,
                matches!(sort_mode, SquadSort::PosAsc | SquadSort::PosDesc),
                cx,
            )))
            .child(
                div()
                    .w(px(116.))
                    .flex_none()
                    .truncate()
                    .child(self.t("Best Role", "Vai trò tốt nhất")),
            )
            .child(
                div()
                    .w(px(36.))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child(sort_hdr(
                        "sq-sort-age",
                        self.t("Age", "Tuổi"),
                        SquadSort::AgeAsc,
                        sort_mode == SquadSort::AgeAsc,
                        cx,
                    )),
            )
            .child(div().w(px(52.)).flex_none().text_right().child(sort_hdr(
                "sq-sort-cond",
                self.t("Cond", "Thể lực"),
                SquadSort::CondAsc,
                sort_mode == SquadSort::CondAsc,
                cx,
            )))
            .child(
                div()
                    .w(px(46.))
                    .flex_none()
                    .text_right()
                    .child(self.t("Sharp", "CGB")),
            )
            .child(
                div()
                    .w(px(40.))
                    .flex_none()
                    .text_right()
                    .child(self.t("Mor", "TT")),
            )
            .child(div().w(px(62.)).flex_none().text_right().child(sort_hdr(
                "sq-sort-ca",
                "CA / PA",
                SquadSort::CaDesc,
                sort_mode == SquadSort::CaDesc,
                cx,
            )))
            .child(
                div()
                    .w(px(46.))
                    .flex_none()
                    .text_right()
                    .child(self.t("G / A", "B / KT")),
            )
            .child(div().w(px(58.)).flex_none().text_right().child(sort_hdr(
                "sq-sort-val",
                self.t("Value", "Giá trị"),
                SquadSort::ValueDesc,
                sort_mode == SquadSort::ValueDesc,
                cx,
            )))
            .child(
                div()
                    .w(px(122.))
                    .flex_none()
                    .text_right()
                    .child(self.t("Actions", "Thao tác")),
            );

        let mut table = div().flex().flex_col().child(table_header);
        for (idx, item) in visible_slice.iter().enumerate() {
            let player = item.base;
            let rich = item.rich;
            let p_uid = player.uid();
            let checked = self.live.personal_squad_selected.contains(&p_uid);
            let drafts = self.live.player_draft_count(p_uid);
            let is_dual = player.kind() == CandidateKind::PlayerStaff;
            let ev = rich.editor_values();
            let dyn_info = ev.and_then(|e| e.dynamic());
            let ability = ev.and_then(|e| e.ability());
            let squad_num = ev.and_then(|e| {
                let ContractObservation::Observed(rows) = e.contracts() else {
                    return None;
                };
                rows.first().and_then(|r| r.squad_number())
            });

            let cond_pct = dyn_info.map(|d| d.condition_percent());
            let sharp_pct = dyn_info.map(|d| d.sharpness_percent());
            let morale = dyn_info.map(|d| d.morale);
            let needs_heal = dyn_info.is_some_and(|d| {
                d.condition_x100 < 10_000
                    || d.match_sharpness_x100 < 10_000
                    || d.jadedness != 0
                    || d.morale < 20
            });
            let cond_color: Hsla = match cond_pct {
                Some(c) if c >= 90.0 => cx.theme().primary,
                Some(c) if c >= 75.0 => rgb(0xf59e0b).into(),
                Some(_) => cx.theme().danger,
                None => cx.theme().muted_foreground,
            };
            let pos_badge_color: Hsla = match item.pos_rank {
                0 => rgb(0xf59e0b).into(),
                1..=6 => rgb(0x38bdf8).into(),
                7..=13 => cx.theme().primary,
                _ => rgb(0xf43f5e).into(),
            };
            let row_bg = if checked {
                cx.theme()
                    .primary
                    .opacity(if self.dark { 0.12 } else { 0.08 })
            } else if idx % 2 == 1 {
                cx.theme().muted.opacity(0.35)
            } else {
                Hsla::transparent_black()
            };

            table = table.child(
                div()
                    .id(("unified-squad-row", p_uid as usize))
                    .px_2()
                    .py(px(5.))
                    .rounded(px(5.))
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
                                super::super::context_menu::ContextMenuTarget::Player(p_uid),
                                ev,
                                cx,
                            );
                        }),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.open_player(p_uid);
                        this.live.tab = LiveTab::Overview;
                        cx.notify();
                    }))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_xs()
                    .when(is_editor, |row| {
                        row.child(
                            div().w(px(24.)).flex_none().child(
                                Button::new(("squad-chk", p_uid as usize))
                                    .xsmall()
                                    .ghost()
                                    .label(if checked { "☑" } else { "☐" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.live.personal_squad_selected.remove(&p_uid) {
                                            this.live.personal_squad_selected.insert(p_uid);
                                        }
                                        cx.stop_propagation();
                                        cx.notify();
                                    })),
                            ),
                        )
                    })
                    .child(
                        div()
                            .w(px(30.))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_color(cx.theme().muted_foreground)
                            .child(
                                squad_num
                                    .map(|n| format!("{n}"))
                                    .unwrap_or_else(|| "—".to_owned()),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(124.))
                            .flex()
                            .items_center()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(player.name().to_owned()),
                            )
                            .child(self.copy_name_button(
                                ("squad-copy-nm", p_uid as usize),
                                player.name().to_owned(),
                                cx,
                            ))
                            .when_some(
                                (active_tier == squad_map::SquadTierTab::All)
                                    .then(|| player.team_membership())
                                    .flatten(),
                                |r, m| {
                                    r.child(
                                        div()
                                            .flex_none()
                                            .px(px(4.))
                                            .rounded_sm()
                                            .bg(cx.theme().primary.opacity(0.14))
                                            .text_size(px(10.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().primary)
                                            .child(m.short_label(self.vi())),
                                    )
                                },
                            )
                            .when(is_dual, |r| {
                                r.child(
                                    div()
                                        .px_1()
                                        .rounded_sm()
                                        .bg(cx.theme().muted)
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t("Staff", "NS")),
                                )
                            })
                            .when(drafts > 0, |r| {
                                r.child(
                                    div()
                                        .px_1()
                                        .rounded_sm()
                                        .bg(cx.theme().primary.opacity(0.18))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(cx.theme().primary)
                                        .child(format!("*{drafts}")),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w(px(48.))
                            .flex_none()
                            .font_weight(FontWeight::BOLD)
                            .text_color(pos_badge_color)
                            .child(item.best_pos.clone()),
                    )
                    .child(
                        div()
                            .w(px(116.))
                            .flex_none()
                            .truncate()
                            .text_color(cx.theme().muted_foreground)
                            .child(item.best_role.clone()),
                    )
                    .child(
                        div()
                            .w(px(36.))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(
                                item.age
                                    .map(|a| a.to_string())
                                    .unwrap_or_else(|| "—".to_owned()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(54.))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cond_color)
                            .child(
                                cond_pct
                                    .map(|c| format!("{c:.0}%"))
                                    .unwrap_or_else(|| "…".to_owned()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(48.))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(
                                sharp_pct
                                    .map(|s| format!("{s:.0}%"))
                                    .unwrap_or_else(|| "…".to_owned()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(44.))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(match morale {
                                Some(m) if m >= 16 => cx.theme().primary,
                                Some(m) if m <= 8 => cx.theme().danger,
                                _ => cx.theme().foreground,
                            })
                            .child(
                                morale
                                    .map(|m| format!("{m}/20"))
                                    .unwrap_or_else(|| "…".to_owned()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(66.))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(
                                ability
                                    .map(|a| {
                                        format!("{} / {}", a.current_ability, a.potential_ability)
                                    })
                                    .unwrap_or_else(|| "…".to_owned()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(46.))
                            .flex_none()
                            .text_right()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(
                                rich.season_stats()
                                    .and_then(|s| s.competitive)
                                    .filter(|c| c.goals > 0 || c.assists > 0)
                                    .map_or(cx.theme().muted_foreground, |_| cx.theme().primary),
                            )
                            .child(
                                rich.season_stats()
                                    .and_then(|s| s.competitive)
                                    .map(|c| format!("{} / {}", c.goals, c.assists))
                                    .unwrap_or_else(|| "0 / 0".to_owned()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(58.))
                            .flex_none()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(
                                dyn_info
                                    .map(|d| fmt_money_compact(d.market_value_gbp))
                                    .unwrap_or_else(|| "…".to_owned()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(122.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_1()
                            .when(is_editor && needs_heal, |bar| {
                                bar.child(
                                    Button::new(("unified-heal-one", p_uid as usize))
                                        .xsmall()
                                        .ghost()
                                        .icon(IconName::Heart)
                                        .tooltip(self.t(
                                            "Heal & Inspire 100% live",
                                            "Hồi 100% thể lực & tinh thần ngay",
                                        ))
                                        .disabled(self.busy)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.heal_single_player_live(p_uid, cx);
                                        })),
                                )
                            })
                            .child(
                                Button::new(("unified-compare-one", p_uid as usize))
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
                                        this.quick_compare_player(p_uid, cx);
                                    })),
                            )
                            .child(
                                Button::new(("unified-edit-attr", p_uid as usize))
                                    .xsmall()
                                    .outline()
                                    .label(self.t("Edit", "Chỉnh"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.open_player(p_uid);
                                        this.live.tab = LiveTab::Attributes;
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }
        panel.child(table)
    }
}
