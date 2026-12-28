//! Managed Club Squad table with Checkbox multi-select & live Bulk Operations
//! (Heal 100%, Freeze Fitness, Contract Renew +3y, Batch Undo).

use super::super::*;

impl AppView {
    pub(super) fn live_personal_squad_panel(
        &self,
        observation: &Observation,
        active_club: Option<&ObservedClub>,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let is_editor = roster.mode() == ObservationMode::EditorPreview;
        let mut panel = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2();

        let Some(club) = active_club else {
            let sample_clubs: Vec<_> = roster.clubs().rows().iter().take(12).collect();
            return panel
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
                            "No club contract was linked to the active manager. Pick a club below or open Linked Clubs.",
                            "Không tìm thấy hợp đồng CLB gắn với HLV hiện tại. Chọn nhanh CLB bên dưới hoặc mở tab CLB liên kết.",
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
                                    cx.notify();
                                }))
                        })),
                );
        };

        let c_uid = club.club().uid();
        let page = roster.club_players(c_uid, self.live.personal_squad_offset, LIVE_PAGE_SIZE);
        let total = page.as_ref().map_or(0, |p| p.total);
        let offset = page.as_ref().map_or(0, |p| p.offset);
        let end = page
            .as_ref()
            .map_or(0, |p| (offset + p.rows.len()).min(total));
        let page_uids: Vec<u32> = page
            .as_ref()
            .map(|p| p.rows.iter().map(|r| r.uid()).collect())
            .unwrap_or_default();
        let selected_count = self.live.personal_squad_selected.len();
        let all_page_selected = !page_uids.is_empty()
            && page_uids
                .iter()
                .all(|u| self.live.personal_squad_selected.contains(u));

        panel =
            panel.child(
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
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                format!(
                                    "{} — {}",
                                    club.club().name(),
                                    self.t("Squad Players", "Danh sách cầu thủ đội bóng")
                                ),
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{}–{end} / {total}",
                                        if total == 0 { 0 } else { offset + 1 },
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .when(is_editor && !page_uids.is_empty(), |bar| {
                                let uids_toggle = page_uids.clone();
                                bar.child(
                                    Button::new("personal-squad-select-page")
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
                            .when(total > LIVE_PAGE_SIZE, |bar| {
                                bar.child(
                                    Button::new("personal-squad-prev")
                                        .xsmall()
                                        .outline()
                                        .label(self.t("Prev", "Trước"))
                                        .disabled(offset == 0)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.personal_squad_offset =
                                                offset.saturating_sub(LIVE_PAGE_SIZE);
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("personal-squad-next")
                                        .xsmall()
                                        .outline()
                                        .label(self.t("Next", "Sau"))
                                        .disabled(end >= total)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.personal_squad_offset = end;
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            );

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

        if let Some(page) = page {
            let game_date = observation.candidate_game_date();
            let fmt_money_compact = |gbp: i32| -> String {
                if gbp >= 1_000_000 {
                    format!("£{:.1}M", f64::from(gbp) / 1_000_000.0)
                } else if gbp >= 1_000 {
                    format!("£{}K", gbp / 1_000)
                } else {
                    format!("£{gbp}")
                }
            };
            let table_header = div()
                .px_2()
                .py(px(6.))
                .border_b_1()
                .border_color(cx.theme().border)
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .when(is_editor, |r| r.child(div().w(px(24.)).flex_none()))
                .child(div().w(px(28.)).flex_none().child("#"))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(140.))
                        .child(self.t("Player", "Cầu thủ")),
                )
                .child(div().w(px(46.)).flex_none().child(self.t("Pos", "VT")))
                .child(
                    div()
                        .w(px(34.))
                        .flex_none()
                        .text_right()
                        .child(self.t("Age", "Tuổi")),
                )
                .child(
                    div()
                        .w(px(60.))
                        .flex_none()
                        .text_right()
                        .child(self.t("Cond", "Thể lực")),
                )
                .child(
                    div()
                        .w(px(54.))
                        .flex_none()
                        .text_right()
                        .child(self.t("Sharp", "CGB")),
                )
                .child(
                    div()
                        .w(px(46.))
                        .flex_none()
                        .text_right()
                        .child(self.t("Mor", "TT")),
                )
                .child(div().w(px(68.)).flex_none().text_right().child("CA / PA"))
                .child(
                    div()
                        .w(px(56.))
                        .flex_none()
                        .text_right()
                        .child(self.t("G / A", "B / KT")),
                )
                .child(
                    div()
                        .w(px(64.))
                        .flex_none()
                        .text_right()
                        .child(self.t("Value", "Giá trị")),
                )
                .child(
                    div()
                        .w(px(110.))
                        .flex_none()
                        .text_right()
                        .child(self.t("Actions", "Thao tác")),
                );

            let mut table = div().flex().flex_col().child(table_header);
            for (idx, player) in page.rows.into_iter().enumerate() {
                let p_uid = player.uid();
                let checked = self.live.personal_squad_selected.contains(&p_uid);
                let drafts = self.live.player_draft_count(p_uid);
                let is_dual = player.kind() == CandidateKind::PlayerStaff;
                let rich = self.live.squad_cache.get(&p_uid).unwrap_or(player);
                let ev = rich.editor_values();
                let dyn_info = ev.and_then(|e| e.dynamic());
                let ability = ev.and_then(|e| e.ability());
                let age = ev.and_then(|e| e.calendar_age(game_date));
                let squad_num = ev.and_then(|e| {
                    let ContractObservation::Observed(rows) = e.contracts() else {
                        return None;
                    };
                    rows.first().and_then(|r| r.squad_number())
                });
                let best_pos = roster
                    .familiarity_for(rich)
                    .and_then(|iter| iter.max_by_key(|(_, v)| *v))
                    .map(|(d, _)| d.native_code().to_owned())
                    .unwrap_or_else(|| "—".to_owned());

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
                        .id(("personal-squad-row", p_uid as usize))
                        .px_2()
                        .py(px(5.))
                        .rounded(px(5.))
                        .bg(row_bg)
                        .border_b_1()
                        .border_color(cx.theme().border.opacity(0.45))
                        .hover(|s| s.bg(cx.theme().accent))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.open_player(p_uid);
                            this.live.tab = LiveTab::Overview;
                            cx.notify();
                        }))
                        .flex()
                        .items_center()
                        .gap_2()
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
                                .w(px(28.))
                                .flex_none()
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
                                .min_w(px(140.))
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
                                .w(px(46.))
                                .flex_none()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().muted_foreground)
                                .child(best_pos),
                        )
                        .child(
                            div()
                                .w(px(34.))
                                .flex_none()
                                .text_right()
                                .text_color(cx.theme().muted_foreground)
                                .child(
                                    age.map(|a| a.to_string()).unwrap_or_else(|| "—".to_owned()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(60.))
                                .flex_none()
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
                                .w(px(54.))
                                .flex_none()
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
                                .w(px(46.))
                                .flex_none()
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
                                .w(px(68.))
                                .flex_none()
                                .text_right()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(
                                    ability
                                        .map(|a| {
                                            format!(
                                                "{} / {}",
                                                a.current_ability, a.potential_ability
                                            )
                                        })
                                        .unwrap_or_else(|| "…".to_owned()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(56.))
                                .flex_none()
                                .text_right()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(
                                    rich.season_stats()
                                        .and_then(|s| s.competitive)
                                        .filter(|c| c.goals > 0 || c.assists > 0)
                                        .map_or(cx.theme().muted_foreground, |_| {
                                            cx.theme().primary
                                        }),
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
                                .w(px(64.))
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
                                .w(px(110.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_1()
                                .when(needs_heal, |bar| {
                                    bar.child(
                                        Button::new(("personal-heal-one", p_uid as usize))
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
                                    Button::new(("personal-edit-attr", p_uid as usize))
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
            panel = panel.child(table);
        }
        panel
    }
}
