//! Shared profile surfaces and one-row navigation for the live workspace.
use super::*;
use managerhub_fm_live::RosterObservation;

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
            LiveObject::Player => self.selected.map(OpenTab::Player),
            LiveObject::Staff => self.staff_selected.map(OpenTab::Staff),
            LiveObject::Club => self.club_selected.map(OpenTab::Club),
            LiveObject::Stadium => self.stadium_selected.map(OpenTab::Stadium),
            _ => None,
        }
    }
}

fn tab_window(count: usize, active: Option<usize>, compact: bool) -> std::ops::Range<usize> {
    let capacity = if compact { 3 } else { 5 };
    let start = active.unwrap_or(0) / capacity * capacity;
    start..(start + capacity).min(count)
}

impl AppView {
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
        let mut row = div().flex().min_w_0().items_center().gap_1().pb_1();
        if range.len() < tabs.len() {
            let prev = tabs[range.start.checked_sub(1).unwrap_or(tabs.len() - 1)];
            let next = tabs[range.end % tabs.len()];
            let step = |id: &'static str, label: &'static str, tab, cx: &mut Context<Self>| {
                Button::new(id)
                    .small()
                    .ghost()
                    .label(label)
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.activate_tab(tab);
                        cx.notify();
                    }))
            };
            row = row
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
            let (kind, uid, name, drafts) = match tab {
                OpenTab::Player(id) => (
                    self.t("P", "CT"),
                    id,
                    roster.player(id).map(|p| p.name().to_owned()),
                    self.live.player_draft_count(id),
                ),
                OpenTab::Staff(id) => (
                    self.t("S", "NS"),
                    id,
                    roster.staff(id).map(|s| s.name().to_owned()),
                    self.live.player_draft_count(id),
                ),
                OpenTab::Club(id) => (
                    self.t("C", "CLB"),
                    id,
                    roster.clubs().club(id).map(|c| c.club().name().to_owned()),
                    0,
                ),
                OpenTab::Stadium(id) => (
                    self.t("ST", "SVĐ"),
                    id,
                    roster.stadium(id).map(|s| s.name().to_owned()),
                    0,
                ),
            };
            let title = name
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("#{uid}"));
            let subtitle = if compact {
                None
            } else {
                let club = match tab {
                    OpenTab::Player(id) => roster
                        .player(id)
                        .and_then(|p| p.club().map(|link| link.club().name().to_owned())),
                    _ => None,
                };
                Some(club.unwrap_or_else(|| format!("UID #{uid}")))
            };
            let ink = if active {
                cx.theme().primary
            } else {
                cx.theme().foreground
            };
            row = row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(if active { ink } else { cx.theme().border })
                    .bg(if active {
                        cx.theme().accent
                    } else {
                        cx.theme().sidebar
                    })
                    .child(
                        div()
                            .id(("global-open-tab", i))
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .items_center()
                            .gap_1()
                            .pl_2()
                            .py_1()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(ink)
                            .hover(|s| s.bg(cx.theme().muted))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.busy {
                                    this.live.activate_tab(tab);
                                    cx.notify();
                                }
                            }))
                            .child(div().flex_none().font_weight(FontWeight::BOLD).child(kind))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(div().truncate().child(title))
                                    .when_some(subtitle, |el, sub| {
                                        el.child(
                                            div()
                                                .truncate()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(sub),
                                        )
                                    }),
                            )
                            .when(drafts > 0, |chip| {
                                chip.child(
                                    div()
                                        .flex_none()
                                        .text_color(cx.theme().primary)
                                        .child(format!("*{drafts}")),
                                )
                            }),
                    )
                    .child(
                        Button::new(("close-global-tab", i))
                            .xsmall()
                            .ghost()
                            .label("×")
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.close_tab(tab);
                                cx.notify();
                            })),
                    ),
            );
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use super::tab_window;

    #[test]
    fn active_profile_is_visible_at_both_widths() {
        for compact in [true, false] {
            for count in 1..=10 {
                for i in 0..count {
                    let range = tab_window(count, Some(i), compact);
                    assert!(range.contains(&i));
                    assert!(range.len() <= if compact { 3 } else { 5 });
                    assert!(range.end <= count);
                }
            }
        }
        assert_eq!(tab_window(10, None, true), 0..3);
        assert_eq!(tab_window(10, Some(9), true), 9..10);
    }
}
