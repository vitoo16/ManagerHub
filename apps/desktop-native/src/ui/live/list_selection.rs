//! Unified list selection target, Ctrl+A handler, and shared header checkbox for Player & Staff lists.

use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::live) enum ActiveListKind {
    SquadPlayers,
    ClubStaff,
    ScoutPlayers,
    ScoutStaff,
}

#[derive(Clone, Debug, Default)]
pub(in crate::ui::live) struct ActiveListTarget {
    pub(in crate::ui::live) kind: Option<ActiveListKind>,
    pub(in crate::ui::live) uids: Vec<u32>,
}

/// Toggles `target_uids` inside `selected`: if every UID in `target_uids` is already selected,
/// removes them all; otherwise inserts them all.
pub(in crate::ui::live) fn toggle_uid_selection(
    selected: &mut BTreeSet<u32>,
    target_uids: &[u32],
) -> bool {
    if target_uids.is_empty() {
        return false;
    }
    let all_selected = target_uids.iter().all(|u| selected.contains(u));
    if all_selected {
        for u in target_uids {
            selected.remove(u);
        }
        false
    } else {
        for &u in target_uids {
            selected.insert(u);
        }
        true
    }
}

impl LiveControls {
    pub(in crate::ui::live) fn clear_active_list_target(&self) {
        let mut target = self.active_list_target.borrow_mut();
        target.kind = None;
        target.uids.clear();
    }

    pub(in crate::ui::live) fn set_active_list_target(&self, kind: ActiveListKind, uids: Vec<u32>) {
        let mut target = self.active_list_target.borrow_mut();
        target.kind = Some(kind);
        target.uids = uids;
    }
}

impl AppView {
    /// Handles `Ctrl+A` when a live Player or Staff list is visible and no text input holds focus.
    pub(in crate::ui) fn trigger_live_select_all(&mut self, cx: &mut Context<Self>) -> bool {
        if self.busy {
            return false;
        }
        let (kind, uids) = {
            let target = self.live.active_list_target.borrow();
            let Some(kind) = target.kind else {
                return false;
            };
            if target.uids.is_empty() {
                return false;
            }
            (kind, target.uids.clone())
        };
        match kind {
            ActiveListKind::SquadPlayers => {
                toggle_uid_selection(&mut self.live.personal_squad_selected, &uids);
            }
            ActiveListKind::ClubStaff => {
                toggle_uid_selection(&mut self.live.club_staff_selected, &uids);
            }
            ActiveListKind::ScoutPlayers => {
                let now_selected =
                    toggle_uid_selection(&mut self.live.scout_table.selected_uids, &uids);
                if !now_selected && self.live.scout_table.selected_uids.is_empty() {
                    self.live.scout_table.mass_panel_open = false;
                }
            }
            ActiveListKind::ScoutStaff => {
                toggle_uid_selection(&mut self.live.staff_table.selected, &uids);
            }
        }
        cx.notify();
        true
    }

    /// Unified clickable header checkbox (`☑` / `☐`) for all Player & Staff tables.
    pub(in crate::ui::live) fn list_header_select_all_box(
        &self,
        id: &'static str,
        all_selected: bool,
        has_rows: bool,
        on_toggle: impl Fn(&mut Self, &gpui::ClickEvent, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .w(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .when(has_rows, |el| {
                el.cursor_pointer()
                    .on_click(cx.listener(on_toggle))
                    .hover(|s| s.text_color(cx.theme().primary))
            })
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(if all_selected && has_rows {
                cx.theme().primary
            } else {
                cx.theme().muted_foreground
            })
            .child(if all_selected && has_rows {
                "☑"
            } else {
                "☐"
            })
    }
}

#[cfg(test)]
mod tests {
    use super::toggle_uid_selection;
    use std::collections::BTreeSet;

    #[test]
    fn toggle_uid_selection_selects_all_then_unselects_all() {
        let mut set = BTreeSet::new();
        let uids = [10u32, 20, 30];
        assert!(toggle_uid_selection(&mut set, &uids));
        assert_eq!(set.len(), 3);
        assert!(!toggle_uid_selection(&mut set, &uids));
        assert!(set.is_empty());
    }

    #[test]
    fn toggle_uid_selection_completes_partial_selection_first() {
        let mut set = BTreeSet::from([10u32]);
        let uids = [10u32, 20, 30];
        assert!(toggle_uid_selection(&mut set, &uids));
        assert_eq!(set.len(), 3);
    }
}
