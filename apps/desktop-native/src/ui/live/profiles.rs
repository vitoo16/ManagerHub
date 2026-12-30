//! Shared profile surfaces, sleek IDE-grade Object Tab Bar (with high-contrast entity badges,
//! clear 24×24px close button, middle-click close, and right-click context menu).

use super::*;
use gpui::{ClipboardItem, MouseButton, MouseDownEvent};
use managerhub_fm_live::RosterObservation;
use managerhub_fm_live::writer::entity_writer::EntityTarget;
use std::num::NonZeroU32;

pub(super) fn identity_surface(cx: &App) -> Div {
    div()
        .px_4()
        .py_3()
        .rounded(px(10.))
        .bg(cx.theme().sidebar)
        .border_1()
        .border_color(cx.theme().border.opacity(0.75))
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_3()
}

pub(super) fn section_button(button: Button, active: bool, cx: &App) -> Div {
    div()
        .pb(px(2.))
        .border_b_2()
        .border_color(if active {
            cx.theme().primary
        } else {
            Hsla::transparent_black()
        })
        .child(button.ghost())
}

// The header can be taller than the viewport with drafts or a long translation.
// Keep only the outer workspace navigation pinned in that case.
pub(super) fn profile_frame(
    kind: &'static str,
    uid: u32,
    section: usize,
    scroll_header: bool,
    header: Div,
    content: impl IntoElement,
) -> Div {
    let viewport = div()
        .id((kind, uid as usize))
        .flex_1()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_2();
    let scroll = div()
        .id(("profile-section", section))
        .flex_1()
        .min_h_0()
        .min_w_0()
        .overflow_y_scroll()
        .pb_4();
    let frame = if scroll_header {
        viewport.child(scroll.child(header.child(content)))
    } else {
        viewport
            .child(header.flex_none())
            .child(scroll.child(content))
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(frame)
}

impl LiveControls {
    pub(super) fn cycle_profile(&mut self, forward: bool) {
        let count = self.open_tabs.len();
        if count == 0 {
            return;
        }
        let active = self.active_profile();
        let index = self.open_tabs.iter().position(|tab| Some(*tab) == active);
        let next = match (index, forward) {
            (Some(i), true) => (i + 1) % count,
            (Some(i), false) => (i + count - 1) % count,
            (None, true) => 0,
            (None, false) => count - 1,
        };
        self.activate_tab(self.open_tabs[next]);
    }

    pub(super) fn active_profile(&self) -> Option<OpenTab> {
        match self.object {
            LiveObject::Player => {
                if self.player_view_mode == scout_table::PlayerViewMode::ScoutTable
                    || self.selected.is_none()
                {
                    Some(OpenTab::Search(LiveObject::Player))
                } else {
                    self.selected.map(OpenTab::Player)
                }
            }
            LiveObject::Staff => {
                if self.staff_view_mode == staff_table::StaffViewMode::FilterTable
                    || self.staff_selected.is_none()
                {
                    Some(OpenTab::Search(LiveObject::Staff))
                } else {
                    self.staff_selected.map(OpenTab::Staff)
                }
            }
            LiveObject::Club => Some(
                self.club_selected
                    .map_or(OpenTab::Search(LiveObject::Club), OpenTab::Club),
            ),
            LiveObject::Stadium => Some(
                self.stadium_selected
                    .map_or(OpenTab::Search(LiveObject::Stadium), OpenTab::Stadium),
            ),
            _ => None,
        }
    }
}

fn tab_window(count: usize, active: Option<usize>, compact: bool) -> std::ops::Range<usize> {
    let capacity = if compact { 4 } else { 7 };
    let start = active.unwrap_or(0) / capacity * capacity;
    start..(start + capacity).min(count)
}

fn tab_badge_color(tab: OpenTab) -> Hsla {
    match tab {
        OpenTab::Search(_) => rgb(0x14B8A6).into(),  // Teal
        OpenTab::Player(_) => rgb(0x10B981).into(),  // Emerald
        OpenTab::Staff(_) => rgb(0x38BDF8).into(),   // Sky
        OpenTab::Club(_) => rgb(0xF59E0B).into(),    // Amber
        OpenTab::Stadium(_) => rgb(0xA78BFA).into(), // Violet
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum LiveTabKeyAction {
    CloseActive,
    Next,
    Prev,
}

/// Matches IDE-style live tab navigation shortcuts (`Ctrl+W`, `Ctrl+Tab`, `Ctrl+Shift+Tab`).
pub(in crate::ui) fn live_tab_key_action(keystroke: &gpui::Keystroke) -> Option<LiveTabKeyAction> {
    let m = keystroke.modifiers;
    if !m.control || m.alt || m.platform || m.function {
        return None;
    }
    match (keystroke.key.as_str(), m.shift) {
        ("w", false) => Some(LiveTabKeyAction::CloseActive),
        ("tab", false) => Some(LiveTabKeyAction::Next),
        ("tab", true) => Some(LiveTabKeyAction::Prev),
        _ => None,
    }
}

impl AppView {
    /// Handles `Ctrl+W` (close active object tab) and `Ctrl+Tab` / `Ctrl+Shift+Tab` (cycle tabs).
    pub(in crate::ui) fn handle_live_tab_keystroke(
        &mut self,
        keystroke: &gpui::Keystroke,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(action) = live_tab_key_action(keystroke) else {
            return false;
        };
        if self.busy
            || self.live.open_tabs.is_empty()
            || !matches!(self.live_admission, Some(Admission::Observed(_)))
        {
            return false;
        }
        match action {
            LiveTabKeyAction::CloseActive => {
                if let Some(active) = self.live.active_profile() {
                    self.live.close_tab(active);
                    cx.notify();
                    return true;
                }
                false
            }
            LiveTabKeyAction::Next => {
                self.live.cycle_profile(true);
                cx.notify();
                true
            }
            LiveTabKeyAction::Prev => {
                self.live.cycle_profile(false);
                cx.notify();
                true
            }
        }
    }

    /// 1-click Compare (`⇄`) from Squad or Scout Table rows.
    /// Keeps an existing pinned baseline when comparing a new target; otherwise pins the currently
    /// viewed player (if different) and opens `target_uid` directly on the Compare tab.
    pub(super) fn quick_compare_player(&mut self, target_uid: u32, cx: &mut Context<Self>) {
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let obs = obs.clone();
        let roster = obs.roster();
        if roster.player(target_uid).is_none() {
            return;
        }
        let key = analysis::analysis_key(&obs);
        self.live.analysis.sync_observation(key);
        let existing_pin = self
            .live
            .analysis
            .compare_uid
            .filter(|&u| u != target_uid && roster.player(u).is_some());
        let fallback_pin = self
            .live
            .selected
            .filter(|&u| u != target_uid && roster.player(u).is_some());
        if let Some(pin) = existing_pin.or(fallback_pin) {
            self.live.analysis.pin_compare(key, roster, pin);
        } else {
            self.live.analysis.pin_compare(key, roster, target_uid);
            let name = roster
                .player(target_uid)
                .map(|p| p.name().to_owned())
                .unwrap_or_else(|| format!("#{target_uid}"));
            self.live.apply_notice = Some(format!(
                "{} {name} — {}",
                self.t("Pinned comparison baseline:", "Đã ghim cầu thủ đối chiếu:"),
                self.t(
                    "click ⇄ on another player to compare side-by-side.",
                    "bấm ⇄ ở cầu thủ khác để so sánh song song."
                )
            ));
        }
        self.live.open_player(target_uid);
        self.live.player_view_mode = scout_table::PlayerViewMode::Profile;
        self.live.tab = LiveTab::Compare;
        self.sync_live_queries(cx);
        cx.notify();
    }

    fn resolve_tab_meta(
        &self,
        roster: &RosterObservation,
        tab: OpenTab,
    ) -> (&'static str, u32, String, String, usize) {
        let entity_drafts = |target: Option<EntityTarget>| {
            target.map_or(0, |t| self.live.entity_editor.count_for(t))
        };
        let (kind, uid, name, sub, drafts) = match tab {
            OpenTab::Search(obj) => {
                let title = match obj {
                    LiveObject::Player => self.t("Player Search", "Tìm Cầu thủ"),
                    LiveObject::Staff => self.t("Staff Search", "Tìm Nhân sự"),
                    LiveObject::Club => self.t("Club Search", "Tìm CLB"),
                    LiveObject::Stadium => self.t("Stadium Search", "Tìm Sân VĐ"),
                    _ => self.t("Search", "Tìm kiếm"),
                };
                (
                    "🔍",
                    0,
                    Some(title.to_owned()),
                    Some(self.t("Search & Filter", "Bảng lọc & tìm kiếm").to_owned()),
                    0,
                )
            }
            OpenTab::Player(id) => (
                self.t("P", "CT"),
                id,
                roster.player(id).map(|p| p.name().to_owned()),
                roster
                    .player(id)
                    .and_then(|p| p.club().map(|link| link.club().name().to_owned())),
                self.live.player_draft_count(id),
            ),
            OpenTab::Staff(id) => (
                self.t("S", "NS"),
                id,
                roster.staff(id).map(|s| s.name().to_owned()),
                roster
                    .staff(id)
                    .and_then(|s| s.club().map(|link| link.club().name().to_owned())),
                entity_drafts(NonZeroU32::new(id).map(EntityTarget::Staff)),
            ),
            OpenTab::Club(id) => (
                self.t("C", "CLB"),
                id,
                roster.clubs().club(id).map(|c| c.club().name().to_owned()),
                roster
                    .clubs()
                    .club(id)
                    .map(|c| format!("{} {}", c.observed_links(), self.t("players", "cầu thủ"))),
                entity_drafts(NonZeroU32::new(id).map(EntityTarget::Club)),
            ),
            OpenTab::Stadium(id) => (
                self.t("ST", "SVĐ"),
                id,
                roster.stadium(id).map(|s| s.name().to_owned()),
                roster
                    .stadium(id)
                    .and_then(|s| s.details().map(|d| format!("{} cap", d.capacity))),
                entity_drafts(NonZeroU32::new(id).map(EntityTarget::Stadium)),
            ),
        };
        let title = name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("#{uid}"));
        let subtitle = sub.unwrap_or_else(|| format!("#{uid}"));
        (kind, uid, title, subtitle, drafts)
    }

    pub(super) fn profile_strip(
        &self,
        roster: &RosterObservation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let tabs = &self.live.open_tabs;
        let current = self.live.active_profile();
        let index = tabs.iter().position(|tab| Some(*tab) == current);
        let range = tab_window(tabs.len(), index, compact);
        let tab_width = if compact { px(152.) } else { px(198.) };

        let mut bar = div()
            .w_full()
            .min_w_0()
            .pb(px(6.))
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.75))
            .flex()
            .items_center()
            .justify_between()
            .gap_2();

        let mut left_tabs = div().flex_1().min_w_0().flex().items_center().gap(px(6.));

        if range.len() < tabs.len() {
            let prev = tabs[range.start.checked_sub(1).unwrap_or(tabs.len() - 1)];
            let next = tabs[range.end % tabs.len()];
            let step = |id: &'static str, label: &'static str, tab, cx: &mut Context<Self>| {
                Button::new(id)
                    .xsmall()
                    .outline()
                    .label(label)
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.activate_tab(tab);
                        cx.notify();
                    }))
            };
            left_tabs = left_tabs
                .child(step("profiles-prev", "‹", prev, cx))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{}–{}/{}", range.start + 1, range.end, tabs.len())),
                )
                .child(step("profiles-next", "›", next, cx));
        }

        for i in range {
            let tab = tabs[i];
            let active = Some(tab) == current;
            let (kind, _uid, title, subtitle, drafts) = self.resolve_tab_meta(roster, tab);
            let badge_color = tab_badge_color(tab);

            let tab_bg = if active {
                if self.dark {
                    cx.theme().accent
                } else {
                    cx.theme().background
                }
            } else {
                cx.theme()
                    .sidebar
                    .opacity(if self.dark { 0.72 } else { 0.85 })
            };
            let tab_hover_bg = if active {
                tab_bg
            } else {
                cx.theme().accent.opacity(0.65)
            };
            let border_col = if active {
                cx.theme().border
            } else {
                cx.theme().border.opacity(0.55)
            };

            let close_btn = div()
                .id(("close-global-tab", i))
                .flex_none()
                .w(px(24.))
                .h(px(24.))
                .rounded(px(6.))
                .cursor_pointer()
                .bg(if active {
                    cx.theme().muted.opacity(0.65)
                } else {
                    cx.theme().muted.opacity(0.28)
                })
                .hover(|s| {
                    s.bg(cx
                        .theme()
                        .danger
                        .opacity(if self.dark { 0.28 } else { 0.16 }))
                        .text_color(cx.theme().danger)
                })
                .flex()
                .items_center()
                .justify_center()
                .text_color(if active {
                    cx.theme().foreground.opacity(0.85)
                } else {
                    cx.theme().muted_foreground
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if !this.busy {
                        this.live.close_tab(tab);
                        cx.notify();
                    }
                }))
                .child(Icon::new(IconName::Close).size(px(12.)));

            left_tabs = left_tabs.child(
                div()
                    .id(("global-open-tab", i))
                    .w(tab_width)
                    .flex_none()
                    .h(px(40.))
                    .px(px(8.))
                    .rounded(px(8.))
                    .bg(tab_bg)
                    .border_1()
                    .border_color(border_col)
                    .when(active, |el| {
                        el.border_t_2().border_color(cx.theme().primary)
                    })
                    .hover(move |s| s.bg(tab_hover_bg))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if !this.busy {
                                this.live.close_tab(tab);
                                cx.notify();
                            }
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.live.close_all_overlays();
                            this.live.tab_context_menu = Some((
                                tab,
                                f32::from(event.position.x),
                                f32::from(event.position.y),
                            ));
                            cx.notify();
                        }),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.busy {
                            this.live.activate_tab(tab);
                            cx.notify();
                        }
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .child(
                                div()
                                    .flex_none()
                                    .px(px(5.))
                                    .py(px(2.))
                                    .rounded(px(4.))
                                    .bg(badge_color.opacity(if self.dark { 0.22 } else { 0.14 }))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(badge_color)
                                    .child(kind),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_xs()
                                                    .font_weight(if active {
                                                        FontWeight::SEMIBOLD
                                                    } else {
                                                        FontWeight::MEDIUM
                                                    })
                                                    .text_color(if active {
                                                        cx.theme().foreground
                                                    } else {
                                                        cx.theme().foreground.opacity(0.84)
                                                    })
                                                    .child(title),
                                            )
                                            .when(drafts > 0, |r| {
                                                r.child(
                                                    div()
                                                        .flex_none()
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(cx.theme().primary)
                                                        .child(format!("*{drafts}")),
                                                )
                                            }),
                                    )
                                    .when(!compact, |col| {
                                        col.child(
                                            div()
                                                .truncate()
                                                .text_xs()
                                                .text_color(
                                                    cx.theme().muted_foreground.opacity(0.85),
                                                )
                                                .child(subtitle),
                                        )
                                    }),
                            ),
                    )
                    .child(close_btn),
            );
        }

        bar = bar.child(left_tabs);
        if tabs.len() >= 2 {
            bar = bar.child(
                Button::new("close-all-open-tabs")
                    .xsmall()
                    .ghost()
                    .icon(IconName::Close)
                    .label(self.t("Close all", "Đóng tất cả"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.live.close_all_tabs();
                        cx.notify();
                    })),
            );
        }
        bar
    }

    /// Floating right-click context menu for any tab in the Object Tab Bar.
    pub(in crate::ui) fn live_tab_context_menu_overlay(
        &self,
        observation: &Observation,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (tab, raw_x, raw_y) = self.live.tab_context_menu?;
        let tabs = &self.live.open_tabs;
        let idx = tabs.iter().position(|&t| t == tab)?;
        let roster = observation.roster();
        let (_kind, uid, title, _sub, _drafts) = self.resolve_tab_meta(roster, tab);
        let is_active = self.live.active_profile() == Some(tab);
        let has_others = tabs.len() > 1;
        let has_right = idx + 1 < tabs.len();

        let vp = window.viewport_size();
        let vw = f32::from(vp.width);
        let vh = f32::from(vp.height);
        let menu_w = 228.0_f32;
        let menu_h = 248.0_f32;
        let left = raw_x.clamp(8.0, (vw - menu_w - 8.0).max(8.0));
        let top = raw_y.clamp(8.0, (vh - menu_h - 8.0).max(8.0));

        type MenuAction = Box<dyn Fn(&mut AppView, &mut Context<AppView>)>;
        let menu_item = |id: &'static str,
                         icon: IconName,
                         label: String,
                         enabled: bool,
                         danger: bool,
                         on_click: MenuAction,
                         cx: &mut Context<Self>| {
            let fg = if !enabled {
                cx.theme().muted_foreground.opacity(0.45)
            } else if danger {
                cx.theme().danger
            } else {
                cx.theme().foreground
            };
            let hover_bg = if danger {
                cx.theme().danger.opacity(0.14)
            } else {
                cx.theme().accent
            };
            div()
                .id(id)
                .w_full()
                .px_2()
                .py(px(6.))
                .rounded(px(5.))
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .when(enabled, |el| {
                    el.cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            on_click(this, cx);
                            cx.notify();
                        }))
                })
                .child(Icon::new(icon).size(px(13.)).text_color(fg))
                .child(div().truncate().child(label))
        };

        let mut menu = div()
            .id("tab-context-menu-card")
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(menu_w))
            .p(px(6.))
            .rounded(px(10.))
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(2.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px_2()
                    .py(px(4.))
                    .mb(px(2.))
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.75))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(title.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("#{uid}")),
                    ),
            );

        if !is_active {
            menu = menu.child(menu_item(
                "tab-ctx-open",
                IconName::ArrowRight,
                self.t("Open Tab", "Mở tab này").to_owned(),
                !self.busy,
                false,
                Box::new(move |this, _| this.live.activate_tab(tab)),
                cx,
            ));
        }

        menu = menu
            .child(menu_item(
                "tab-ctx-close",
                IconName::Close,
                self.t("Close Tab", "Đóng tab này").to_owned(),
                !self.busy,
                false,
                Box::new(move |this, _| this.live.close_tab(tab)),
                cx,
            ))
            .child(menu_item(
                "tab-ctx-close-others",
                IconName::Close,
                self.t("Close Other Tabs", "Đóng các tab khác").to_owned(),
                !self.busy && has_others,
                false,
                Box::new(move |this, _| this.live.close_other_tabs(tab)),
                cx,
            ))
            .child(menu_item(
                "tab-ctx-close-right",
                IconName::ArrowRight,
                self.t("Close Tabs to the Right", "Đóng các tab bên phải")
                    .to_owned(),
                !self.busy && has_right,
                false,
                Box::new(move |this, _| this.live.close_tabs_to_right(tab)),
                cx,
            ))
            .child(menu_item(
                "tab-ctx-close-all",
                IconName::Close,
                self.t("Close All Tabs", "Đóng tất cả tab").to_owned(),
                !self.busy,
                true,
                Box::new(|this, _| this.live.close_all_tabs()),
                cx,
            ))
            .child(
                div()
                    .my(px(2.))
                    .h(px(1.))
                    .bg(cx.theme().border.opacity(0.65)),
            )
            .child(menu_item(
                "tab-ctx-copy-name",
                IconName::Copy,
                self.t("Copy Name", "Sao chép tên").to_owned(),
                !matches!(tab, OpenTab::Search(_)),
                false,
                Box::new(move |this, cx| {
                    this.live.tab_context_menu = None;
                    this.copy_text_with_notice(title.clone(), "Copied name", "Đã sao chép tên", cx);
                }),
                cx,
            ))
            .child(menu_item(
                "tab-ctx-copy-uid",
                IconName::Copy,
                format!("{} (#{uid})", self.t("Copy UID", "Sao chép UID")),
                !matches!(tab, OpenTab::Search(_)),
                false,
                Box::new(move |this, cx| {
                    let uid_str = tab.uid().to_string();
                    cx.write_to_clipboard(ClipboardItem::new_string(uid_str.clone()));
                    this.live.tab_context_menu = None;
                    this.live.apply_notice = Some(format!(
                        "{}: #{uid_str}",
                        this.t("Copied UID to clipboard", "Đã sao chép UID vào bộ nhớ tạm")
                    ));
                }),
                cx,
            ));

        Some(
            div()
                .id("tab-context-menu-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.live.tab_context_menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.live.tab_context_menu = None;
                        cx.notify();
                    }),
                )
                .child(menu)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{LiveTabKeyAction, OpenTab, live_tab_key_action, tab_window};

    #[test]
    fn live_tab_shortcuts_match_ctrl_w_and_ctrl_tab_precisely() {
        let parse = |s: &'static str| gpui_kit::gpui::Keystroke::parse(s).unwrap();
        assert_eq!(
            live_tab_key_action(&parse("ctrl-w")),
            Some(LiveTabKeyAction::CloseActive)
        );
        assert_eq!(
            live_tab_key_action(&parse("ctrl-tab")),
            Some(LiveTabKeyAction::Next)
        );
        assert_eq!(
            live_tab_key_action(&parse("ctrl-shift-tab")),
            Some(LiveTabKeyAction::Prev)
        );
        for ignored in ["w", "tab", "shift-tab", "ctrl-shift-w", "alt-tab", "ctrl-s"] {
            assert_eq!(live_tab_key_action(&parse(ignored)), None, "{ignored}");
        }
    }

    #[test]
    fn active_profile_is_visible_at_both_widths() {
        for compact in [true, false] {
            for count in 1..=10 {
                for i in 0..count {
                    let range = tab_window(count, Some(i), compact);
                    assert!(range.contains(&i));
                    assert!(range.len() <= if compact { 4 } else { 7 });
                    assert!(range.end <= count);
                }
            }
        }
        assert_eq!(tab_window(10, None, true), 0..4);
        assert_eq!(tab_window(10, Some(9), true), 8..10);
    }

    #[test]
    fn open_tab_uid_extracts_underlying_id() {
        assert_eq!(OpenTab::Player(66).uid(), 66);
        assert_eq!(OpenTab::Staff(2020287).uid(), 2020287);
        assert_eq!(OpenTab::Club(732).uid(), 732);
        assert_eq!(OpenTab::Stadium(606).uid(), 606);
    }
}
