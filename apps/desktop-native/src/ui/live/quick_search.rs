//! Global Quick Search Command Palette (`Ctrl+K`) across all observed FM2013 entities:
//! Players, Clubs, Staff, Stadiums, Nations, and Competitions simultaneously in < 1 ms.
use super::*;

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
}

impl QuickSearchState {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        Self {
            open: false,
            input: cx.new(|cx| InputState::new(window, cx)),
        }
    }

    pub(in crate::ui) fn toggle(&mut self, window: &mut Window, cx: &mut Context<AppView>) {
        self.open = !self.open;
        if self.open {
            self.input.update(cx, |state, cx| {
                state.set_value("", window, cx);
                state.focus(window, cx);
            });
        }
    }

    pub(in crate::ui) fn close(&mut self) {
        self.open = false;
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
        let ql = q.to_lowercase();
        let uid_q = q.strip_prefix('#').unwrap_or(q).parse::<u32>().ok();

        let mut hits: Vec<QuickHit> = Vec::new();
        if !ql.is_empty() {
            // Players (top 8)
            for p in roster.players() {
                if uid_q == Some(p.uid()) || p.name().to_lowercase().contains(&ql) {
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
                if uid_q == Some(c.club().uid()) || c.club().name().to_lowercase().contains(&ql) {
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
            // Staff (top 5)
            if let Some(page) = roster.browse_staff(q, 0, 5) {
                for s in page.rows {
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
            // Stadiums (top 4)
            let mut stad_hits = 0usize;
            for s in roster.stadiums() {
                if uid_q == Some(s.uid()) || s.name().to_lowercase().contains(&ql) {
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
            if let Some(page) = roster.browse_nations(q, 0, 3) {
                for n in page.rows {
                    hits.push(QuickHit::Nation {
                        uid: n.uid(),
                        name: n.name().to_owned(),
                    });
                }
            }
            // Competitions (top 3)
            if let Some(page) = roster.browse_competitions(q, 0, 3) {
                for c in page.rows {
                    hits.push(QuickHit::Competition {
                        uid: c.uid(),
                        name: c.name().to_owned(),
                    });
                }
            }
        }

        let first_hit = hits.first().cloned();
        let hit_rows = hits.into_iter().enumerate().map(|(i, hit)| {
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
                                .font_weight(FontWeight::MEDIUM)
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
                    if event.keystroke.key == "escape" {
                        this.live.quick_search.close();
                        cx.stop_propagation();
                        cx.notify();
                    } else if event.keystroke.key == "enter"
                        && let Some(hit) = first_hit.clone()
                    {
                        this.jump_quick_hit(hit, cx);
                        cx.stop_propagation();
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
                                .when(ql.is_empty(), |box_el| {
                                    box_el.child(
                                        div()
                                            .p_4()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(self.t(
                                                "Type any Player, Club, Staff, Stadium, Nation, Competition, or #UID — Enter jumps to the top match, Esc closes.",
                                                "Gõ tên Cầu thủ, CLB, Nhân sự, Sân vận động, Quốc gia, Giải đấu hoặc #UID — Enter mở kết quả đầu, Esc đóng.",
                                            )),
                                    )
                                })
                                .when(!ql.is_empty(), |box_el| box_el.children(hit_rows)),
                        ),
                ),
        )
    }
}
