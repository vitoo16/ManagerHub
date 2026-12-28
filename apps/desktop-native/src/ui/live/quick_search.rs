//! Global Quick Search Command Palette (`Ctrl+K`) across all observed FM2013 entities:
//! Players, Clubs, Staff, Stadiums, Nations, and Competitions simultaneously in < 1 ms,
//! with Vietnamese & European diacritic-insensitive matching and `↑/↓/Enter/Esc` navigation.
use super::*;
use managerhub_domain::search_text::{contains_folded, fold_search_text};
use std::collections::BTreeSet;

#[derive(Clone)]
enum QuickHit {
    Player {
        uid: u32,
        name: String,
        meta: String,
    },
    Club {
        uid: u32,
        name: String,
        meta: String,
    },
    Staff {
        uid: u32,
        name: String,
        meta: String,
    },
    Stadium {
        uid: u32,
        name: String,
        meta: String,
    },
    Nation {
        uid: u32,
        name: String,
    },
    Competition {
        uid: u32,
        name: String,
    },
}

pub(in crate::ui) struct QuickSearchState {
    pub(in crate::ui) open: bool,
    pub(super) input: Entity<InputState>,
    pub(super) selected_index: usize,
    pub(super) last_query: String,
}

impl QuickSearchState {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        Self {
            open: false,
            input: cx.new(|cx| InputState::new(window, cx)),
            selected_index: 0,
            last_query: String::new(),
        }
    }

    pub(in crate::ui) fn toggle(&mut self, window: &mut Window, cx: &mut Context<AppView>) {
        self.open = !self.open;
        self.selected_index = 0;
        self.last_query.clear();
        if self.open {
            self.input.update(cx, |state, cx| {
                state.set_value("", window, cx);
                state.focus(window, cx);
            });
        }
    }

    pub(in crate::ui) fn close(&mut self) {
        self.open = false;
        self.selected_index = 0;
    }

    fn move_selection(&mut self, delta: isize, total: usize) {
        if total == 0 {
            self.selected_index = 0;
            return;
        }
        let cur = self.selected_index.min(total - 1) as isize;
        self.selected_index = (cur + delta).rem_euclid(total as isize) as usize;
    }
}

impl AppView {
    fn jump_quick_hit(&mut self, hit: QuickHit, cx: &mut Context<Self>) {
        self.live.quick_search.close();
        match hit {
            QuickHit::Player { uid, .. } => {
                self.live.open_player(uid);
                self.live.player_view_mode = scout_table::PlayerViewMode::Profile;
            }
            QuickHit::Club { uid, .. } => {
                self.live.open_club(uid);
            }
            QuickHit::Staff { uid, .. } => {
                self.live.open_staff(uid);
            }
            QuickHit::Stadium { uid, .. } => {
                self.live.open_stadium(uid);
            }
            QuickHit::Nation { uid, .. } => {
                self.live.object = LiveObject::Nation;
                self.live.nation_selected = Some(uid);
                self.live.compact_detail = true;
            }
            QuickHit::Competition { uid, .. } => {
                self.live.object = LiveObject::Competition;
                self.live.comp_selected = Some(uid);
                self.live.compact_detail = true;
            }
        }
        cx.notify();
    }

    /// Floating `Ctrl+K` Command Palette searching Players, Clubs, Staff, Stadiums, Nations, Comps.
    pub(in crate::ui) fn live_quick_search_overlay(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        if !self.live.quick_search.open {
            return None;
        }
        let roster = observation.roster();
        let raw_q = self.live.quick_search.input.read(cx).value();
        let q = raw_q.trim();
        let needle = fold_search_text(q);
        let uid_q = q.strip_prefix('#').unwrap_or(q).parse::<u32>().ok();

        let mut hits: Vec<QuickHit> = Vec::new();
        if !needle.is_empty() {
            // Players (top 8)
            for p in roster.players() {
                if uid_q == Some(p.uid()) || contains_folded(p.name(), &needle) {
                    let meta = p
                        .club()
                        .map(|c| format!("{} · #{}", c.club().name(), p.uid()))
                        .unwrap_or_else(|| format!("#{}", p.uid()));
                    hits.push(QuickHit::Player {
                        uid: p.uid(),
                        name: p.name().to_owned(),
                        meta,
                    });
                    if hits.len() >= 8 {
                        break;
                    }
                }
            }
            // Clubs (top 5)
            let mut club_hits = 0usize;
            for c in roster.clubs().rows() {
                if uid_q == Some(c.club().uid()) || contains_folded(c.club().name(), &needle) {
                    hits.push(QuickHit::Club {
                        uid: c.club().uid(),
                        name: c.club().name().to_owned(),
                        meta: format!("{} {}", c.observed_links(), self.t("players", "cầu thủ")),
                    });
                    club_hits += 1;
                    if club_hits >= 5 {
                        break;
                    }
                }
            }
            // Staff (top 5: standalone + dual PlayerStaff with diacritic-insensitive matching)
            let mut staff_seen = BTreeSet::new();
            for s in roster.standalone_staff() {
                if staff_seen.len() >= 5 {
                    break;
                }
                if uid_q == Some(s.uid()) || contains_folded(s.name(), &needle) {
                    staff_seen.insert(s.uid());
                    hits.push(QuickHit::Staff {
                        uid: s.uid(),
                        name: s.name().to_owned(),
                        meta: s
                            .club()
                            .map(|c| c.club().name().to_owned())
                            .unwrap_or_else(|| format!("#{}", s.uid())),
                    });
                }
            }
            if staff_seen.len() < 5 {
                for p in roster.players() {
                    if staff_seen.len() >= 5 {
                        break;
                    }
                    if p.kind() == CandidateKind::PlayerStaff
                        && !staff_seen.contains(&p.uid())
                        && (uid_q == Some(p.uid()) || contains_folded(p.name(), &needle))
                    {
                        staff_seen.insert(p.uid());
                        hits.push(QuickHit::Staff {
                            uid: p.uid(),
                            name: p.name().to_owned(),
                            meta: p
                                .club()
                                .map(|c| c.club().name().to_owned())
                                .unwrap_or_else(|| format!("#{}", p.uid())),
                        });
                    }
                }
            }
            // Stadiums (top 4)
            let mut stad_hits = 0usize;
            for s in roster.stadiums() {
                if uid_q == Some(s.uid()) || contains_folded(s.name(), &needle) {
                    hits.push(QuickHit::Stadium {
                        uid: s.uid(),
                        name: s.name().to_owned(),
                        meta: s
                            .details()
                            .map(|d| format!("{} {}", d.capacity, self.t("cap", "chỗ")))
                            .unwrap_or_else(|| format!("#{}", s.uid())),
                    });
                    stad_hits += 1;
                    if stad_hits >= 4 {
                        break;
                    }
                }
            }
            // Nations (top 3)
            let mut nation_hits = 0usize;
            for n in roster.nations() {
                if uid_q == Some(n.uid()) || contains_folded(n.name(), &needle) {
                    hits.push(QuickHit::Nation {
                        uid: n.uid(),
                        name: n.name().to_owned(),
                    });
                    nation_hits += 1;
                    if nation_hits >= 3 {
                        break;
                    }
                }
            }
            // Competitions (top 3)
            let mut comp_hits = 0usize;
            for c in roster.competitions() {
                if uid_q == Some(c.uid()) || contains_folded(c.name(), &needle) {
                    hits.push(QuickHit::Competition {
                        uid: c.uid(),
                        name: c.name().to_owned(),
                    });
                    comp_hits += 1;
                    if comp_hits >= 3 {
                        break;
                    }
                }
            }
        }

        let total_hits = hits.len();
        let active_idx = if self.live.quick_search.last_query != needle {
            0
        } else if total_hits > 0 {
            self.live.quick_search.selected_index.min(total_hits - 1)
        } else {
            0
        };
        let active_hit = hits.get(active_idx).cloned();
        let needle_for_keys = needle.clone();

        let hit_rows = hits.into_iter().enumerate().map(|(i, hit)| {
            let is_selected = i == active_idx;
            let (badge, icon, title, meta) = match &hit {
                QuickHit::Player { name, meta, .. } => (
                    self.t("Player", "Cầu thủ"),
                    IconName::User,
                    name.clone(),
                    meta.clone(),
                ),
                QuickHit::Club { name, meta, .. } => (
                    self.t("Club", "CLB"),
                    IconName::Building2,
                    name.clone(),
                    meta.clone(),
                ),
                QuickHit::Staff { name, meta, .. } => (
                    self.t("Staff", "Nhân sự"),
                    IconName::Settings2,
                    name.clone(),
                    meta.clone(),
                ),
                QuickHit::Stadium { name, meta, .. } => (
                    self.t("Stadium", "Sân VĐ"),
                    IconName::Map,
                    name.clone(),
                    meta.clone(),
                ),
                QuickHit::Nation { name, .. } => (
                    self.t("Nation", "Quốc gia"),
                    IconName::Globe,
                    name.clone(),
                    String::new(),
                ),
                QuickHit::Competition { name, .. } => (
                    self.t("Competition", "Giải đấu"),
                    IconName::ChartPie,
                    name.clone(),
                    String::new(),
                ),
            };
            div()
                .id(("quick-search-hit", i))
                .px_3()
                .py(px(7.))
                .rounded(px(6.))
                .cursor_pointer()
                .bg(if is_selected {
                    cx.theme()
                        .primary
                        .opacity(if self.dark { 0.22 } else { 0.14 })
                } else {
                    Hsla::transparent_black()
                })
                .border_1()
                .border_color(if is_selected {
                    cx.theme().primary.opacity(0.6)
                } else {
                    Hsla::transparent_black()
                })
                .hover(|s| s.bg(cx.theme().accent))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.jump_quick_hit(hit.clone(), cx);
                }))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .flex_1()
                        .child(Icon::new(icon).size(px(14.)).text_color(cx.theme().primary))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(if is_selected {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .truncate()
                                .child(title),
                        )
                        .child(
                            div()
                                .px_1()
                                .rounded_sm()
                                .bg(cx.theme().muted)
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(badge),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(meta),
                )
        });

        Some(
            div()
                .id("quick-search-backdrop")
                .absolute()
                .inset_0()
                .bg(Hsla::black().opacity(0.45))
                .flex()
                .justify_center()
                .items_start()
                .pt(px(64.))
                .px_4()
                .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                    if this.live.quick_search.last_query != needle_for_keys {
                        this.live.quick_search.last_query = needle_for_keys.clone();
                        this.live.quick_search.selected_index = 0;
                    }
                    match event.keystroke.key.as_str() {
                        "escape" => {
                            this.live.quick_search.close();
                            cx.stop_propagation();
                            cx.notify();
                        }
                        "down" => {
                            this.live.quick_search.move_selection(1, total_hits);
                            cx.stop_propagation();
                            cx.notify();
                        }
                        "up" => {
                            this.live.quick_search.move_selection(-1, total_hits);
                            cx.stop_propagation();
                            cx.notify();
                        }
                        "enter" => {
                            if let Some(hit) = active_hit.clone() {
                                this.jump_quick_hit(hit, cx);
                                cx.stop_propagation();
                            }
                        }
                        _ => {}
                    }
                }))
                .child(
                    div()
                        .w_full()
                        .max_w(px(580.))
                        .rounded(px(12.))
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(cx.theme().primary.opacity(0.6))
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .child(
                            div()
                                .p_3()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Icon::new(IconName::Search)
                                        .size(px(16.))
                                        .text_color(cx.theme().primary),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .child(Input::new(&self.live.quick_search.input).small()),
                                )
                                .child(
                                    Button::new("quick-search-close")
                                        .xsmall()
                                        .ghost()
                                        .icon(IconName::Close)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.live.quick_search.close();
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .id("quick-search-results")
                                .max_h(px(380.))
                                .overflow_y_scroll()
                                .p_2()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .when(needle.is_empty(), |box_el| {
                                    box_el.child(
                                        div()
                                            .p_4()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(self.t(
                                                "Type any Player, Club, Staff, Stadium, Nation, Competition, or #UID (accent-insensitive).",
                                                "Gõ tên Cầu thủ, CLB, Nhân sự, Sân VĐ, Quốc gia, Giải đấu hoặc #UID (hỗ trợ không dấu).",
                                            )),
                                    )
                                })
                                .when(!needle.is_empty() && total_hits == 0, |box_el| {
                                    box_el.child(
                                        div()
                                            .p_4()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(self.t(
                                                "No matching records found.",
                                                "Không tìm thấy dữ liệu phù hợp.",
                                            )),
                                    )
                                })
                                .when(!needle.is_empty() && total_hits > 0, |box_el| {
                                    box_el.children(hit_rows)
                                }),
                        )
                        .child(
                            div()
                                .px_3()
                                .py(px(6.))
                                .border_t_1()
                                .border_color(cx.theme().border)
                                .bg(cx.theme().muted.opacity(0.4))
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t(
                                    "↑↓ Navigate · Enter Open · Esc Close",
                                    "↑↓ Chọn dòng · Enter Mở · Esc Đóng",
                                ))
                                .when(total_hits > 0, |bar| {
                                    bar.child(format!("{}/{}", active_idx + 1, total_hits))
                                }),
                        ),
                ),
        )
    }
}
