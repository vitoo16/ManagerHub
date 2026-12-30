//! Modular Live Editor state, fail-closed apply/undo dispatch, and reusable GPUI controls
//! for Club, Staff (including Human Manager & Dual PlayerStaff), and Stadium live writes.

use super::*;
use managerhub_fm_live::writer::entity_writer::{
    EntityCompensationReceipt, EntityField, EntityFieldPatch, EntityPatchBatch, EntityTarget,
    EntityWriteError,
};
use std::collections::BTreeMap;

/// Hashable key pairing an [`EntityTarget`] with an [`EntityField`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum EntityKey {
    Club(u32),
    Staff(u32),
    Stadium(u32),
    Nation(u32),
    Competition(u32),
}

impl From<EntityTarget> for EntityKey {
    fn from(target: EntityTarget) -> Self {
        match target {
            EntityTarget::Club(id) => Self::Club(id.get()),
            EntityTarget::Staff(id) => Self::Staff(id.get()),
            EntityTarget::Stadium(id) => Self::Stadium(id.get()),
            EntityTarget::Nation(id) => Self::Nation(id.get()),
            EntityTarget::Competition(id) => Self::Competition(id.get()),
        }
    }
}

impl EntityKey {
    fn to_target(self) -> Option<EntityTarget> {
        use std::num::NonZeroU32;
        match self {
            Self::Club(id) => NonZeroU32::new(id).map(EntityTarget::Club),
            Self::Staff(id) => NonZeroU32::new(id).map(EntityTarget::Staff),
            Self::Stadium(id) => NonZeroU32::new(id).map(EntityTarget::Stadium),
            Self::Nation(id) => NonZeroU32::new(id).map(EntityTarget::Nation),
            Self::Competition(id) => NonZeroU32::new(id).map(EntityTarget::Competition),
        }
    }
}

struct EntityUndoEntry {
    key: EntityKey,
    field: EntityField,
    previous: Option<(i32, i32)>,
}

/// Per-session staged drafts, Ctrl+Z undo stack, and Undo receipt for Club, Staff, Stadium,
/// Nation, and Competition live edits.
#[derive(Default)]
pub(super) struct EntityEditorState {
    drafts: BTreeMap<(EntityKey, EntityField), (i32, i32)>,
    undo_stack: Vec<EntityUndoEntry>,
    last_receipt: Option<EntityCompensationReceipt>,
    notice: Option<String>,
    pub(super) busy: bool,
}

impl EntityEditorState {
    pub(super) fn has_drafts(&self) -> bool {
        !self.drafts.is_empty()
    }

    pub(super) fn reset(&mut self) {
        self.drafts.clear();
        self.undo_stack.clear();
        self.last_receipt = None;
        self.notice = None;
        self.busy = false;
    }

    pub(super) fn clear_notice(&mut self) {
        self.notice = None;
    }

    pub(super) fn last_receipt(&self) -> Option<&EntityCompensationReceipt> {
        self.last_receipt.as_ref().filter(|r| !r.is_empty())
    }

    pub(super) fn first_pending_target(&self) -> Option<EntityTarget> {
        self.drafts.keys().next().and_then(|(ek, _)| ek.to_target())
    }

    pub(super) fn current_value(&self, target: EntityTarget, field: EntityField, base: i32) -> i32 {
        self.drafts
            .get(&(target.into(), field))
            .map_or(base, |&(_, proposed)| proposed)
    }

    pub(super) fn stage(&mut self, target: EntityTarget, field: EntityField, base: i32, next: i32) {
        let range = field.valid_range();
        let clamped = next.clamp(*range.start(), *range.end());
        let ek: EntityKey = target.into();
        let key = (ek, field);
        let prev = self.drafts.get(&key).copied();
        let next_entry = (clamped != base).then_some((base, clamped));
        if prev == next_entry {
            return;
        }
        self.undo_stack.push(EntityUndoEntry {
            key: ek,
            field,
            previous: prev,
        });
        if self.undo_stack.len() > 128 {
            self.undo_stack.remove(0);
        }
        match next_entry {
            Some(pair) => {
                self.drafts.insert(key, pair);
            }
            None => {
                self.drafts.remove(&key);
            }
        }
        self.notice = None;
    }

    pub(super) fn undo_last_for(&mut self, target: EntityTarget) -> bool {
        let ek: EntityKey = target.into();
        let Some(pos) = self.undo_stack.iter().rposition(|entry| entry.key == ek) else {
            return false;
        };
        let entry = self.undo_stack.remove(pos);
        match entry.previous {
            Some(pair) => {
                self.drafts.insert((ek, entry.field), pair);
            }
            None => {
                self.drafts.remove(&(ek, entry.field));
            }
        }
        self.notice = None;
        true
    }

    pub(super) fn discard_target(&mut self, target: EntityTarget) {
        let k: EntityKey = target.into();
        self.drafts.retain(|(ek, _), _| *ek != k);
        self.undo_stack.retain(|entry| entry.key != k);
        self.notice = None;
    }

    pub(super) fn count_for(&self, target: EntityTarget) -> usize {
        let k: EntityKey = target.into();
        self.drafts.keys().filter(|(ek, _)| *ek == k).count()
    }

    pub(super) fn patches_for(&self, target: EntityTarget) -> Vec<EntityFieldPatch> {
        let k: EntityKey = target.into();
        self.drafts
            .iter()
            .filter(|((ek, _), _)| *ek == k)
            .filter_map(|((_, field), &(orig, prop))| {
                EntityFieldPatch::new(*field, orig, prop).ok()
            })
            .collect()
    }

    pub(super) fn has_receipt_for(&self, target: EntityTarget) -> bool {
        self.last_receipt
            .as_ref()
            .is_some_and(|r| r.target() == target && !r.is_empty())
    }
}

pub(super) fn format_gbp_signed(amount: i32) -> String {
    let s = amount.unsigned_abs().to_string();
    let mut out = String::new();
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if amount < 0 {
        format!("-£{formatted}")
    } else {
        format!("£{formatted}")
    }
}

impl AppView {
    fn entity_error_text(&self, err: &EntityWriteError) -> String {
        match err {
            EntityWriteError::StaleValue {
                field,
                expected,
                observed,
            } => format!(
                "{} {field}: {} {expected}, FM {observed}. {}",
                self.t("Value changed in FM for", "Giá trị trong FM đã đổi ở"),
                self.t("expected", "dự kiến"),
                self.t(
                    "Refresh live session and retry.",
                    "Hãy làm mới phiên Live rồi thử lại."
                ),
            ),
            EntityWriteError::ReadOnlyMode => self
                .t(
                    "Switch to Editor mode to apply changes.",
                    "Chuyển sang chế độ Editor để ghi thay đổi.",
                )
                .into(),
            EntityWriteError::SessionInvalid(_) => self
                .t(
                    "FM2013 session changed or expired. Refresh live session.",
                    "Phiên FM2013 đã đổi ngày hoặc hết hạn. Hãy làm mới phiên Live.",
                )
                .into(),
            EntityWriteError::UnsupportedTarget => self
                .t(
                    "Target entity is no longer valid in FM2013 memory.",
                    "Đối tượng không còn hợp lệ trong bộ nhớ FM2013.",
                )
                .into(),
            other => format!(
                "{}: {other:?}",
                self.t("Live apply failed", "Ghi trực tiếp thất bại")
            ),
        }
    }

    pub(super) fn apply_entity_drafts(&mut self, target: EntityTarget, cx: &mut Context<Self>) {
        if !self.require_live_write_license(cx) {
            return;
        }
        if self.busy || self.live.entity_editor.busy {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let patches = self.live.entity_editor.patches_for(target);
        if patches.is_empty() {
            return;
        }
        let patch_summary: String = {
            let mut parts: Vec<String> = patches
                .iter()
                .take(4)
                .map(|p| format!("{} {}→{}", p.field(), p.expected_old(), p.proposed_new()))
                .collect();
            if patches.len() > 4 {
                parts.push(format!("+{} more", patches.len() - 4));
            }
            parts.join(", ")
        };
        let target_name = super::audit_log::resolve_entity_display_name(obs.roster(), target);
        let generation = obs.ticket().generation();
        let batch = match EntityPatchBatch::confirm(generation, target, patches, true) {
            Ok(b) => b,
            Err(err) => {
                self.live.entity_editor.notice = Some(self.entity_error_text(&err));
                cx.notify();
                return;
            }
        };
        let obs_clone = obs.clone();
        let ticket = obs.ticket().clone();
        let ed_name = obs.edition().short_name();
        self.live.entity_editor.busy = true;
        self.live.entity_editor.notice = Some(format!(
            "{} {ed_name}…",
            self.t("Applying changes to", "Đang ghi thay đổi vào"),
        ));
        cx.notify();

        let task = cx.background_spawn(async move {
            let cancel = AtomicBool::new(false);
            obs_clone.apply_entity_patches(&batch, &cancel)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = cx.update(|cx| {
                this.update(cx, |this, cx| {
                    this.live.entity_editor.busy = false;
                    match result {
                        Ok(report) => {
                            this.live.entity_editor.discard_target(target);
                            this.live.staff_meta_cache = None;
                            this.live.club_meta_cache = None;
                            let n = report.fields_applied;
                            this.live.audit_log.push_entity(
                                target_name.clone(),
                                patch_summary.clone(),
                                report.receipt.clone(),
                            );
                            this.live.entity_editor.last_receipt = Some(report.receipt);
                            let msg = format!(
                                "✓ {} · {} {ed_name} ({n}). {} {ed_name} {}",
                                target_name,
                                this.t("Applied live to", "Đã ghi trực tiếp vào"),
                                this.t("Use Save Game in", "Dùng Save Game trong"),
                                this.t("to keep on disk.", "để lưu xuống đĩa."),
                            );
                            this.live.entity_editor.notice = Some(msg.clone());
                            this.live.apply_notice = Some(msg);
                        }
                        Err(EntityWriteError::SessionInvalid(live_err))
                            if game_switcher::is_terminal_game_loss(live_err) =>
                        {
                            this.disconnect_on_game_lost(
                                ticket,
                                ObservationCheck::Rejected(live_err),
                                cx,
                            );
                            return;
                        }
                        Err(err) => {
                            let msg = this.entity_error_text(&err);
                            this.live.entity_editor.notice = Some(msg.clone());
                            this.live.apply_notice = Some(msg);
                        }
                    }
                    cx.notify();
                })
            });
        })
        .detach();
    }

    pub(super) fn undo_entity_apply(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.live.entity_editor.busy {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let Some(receipt) = self.live.entity_editor.last_receipt.clone() else {
            return;
        };
        let obs_clone = obs.clone();
        let ticket = obs.ticket().clone();
        let ed_name = obs.edition().short_name();
        self.live.entity_editor.busy = true;
        self.live.entity_editor.notice = Some(format!(
            "{} {ed_name}…",
            self.t(
                "Restoring previous bytes in",
                "Đang hoàn tác byte gốc trong"
            ),
        ));
        cx.notify();

        let task = cx.background_spawn(async move {
            let cancel = AtomicBool::new(false);
            obs_clone.compensate_entity_patches(&receipt, &cancel)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = cx.update(|cx| {
                this.update(cx, |this, cx| {
                    this.live.entity_editor.busy = false;
                    match result {
                        Ok(report) => {
                            this.live.entity_editor.last_receipt = None;
                            this.live.staff_meta_cache = None;
                            this.live.club_meta_cache = None;
                            let msg = format!(
                                "✓ {} {ed_name} ({}).",
                                this.t(
                                    "Restored original values in",
                                    "Đã khôi phục nguyên trạng giá trị gốc trong",
                                ),
                                report.fields_applied,
                            );
                            this.live.entity_editor.notice = Some(msg.clone());
                            this.live.apply_notice = Some(msg);
                        }
                        Err(EntityWriteError::SessionInvalid(live_err))
                            if game_switcher::is_terminal_game_loss(live_err) =>
                        {
                            this.disconnect_on_game_lost(
                                ticket,
                                ObservationCheck::Rejected(live_err),
                                cx,
                            );
                            return;
                        }
                        Err(err) => {
                            let msg = this.entity_error_text(&err);
                            this.live.entity_editor.notice = Some(msg.clone());
                            this.live.apply_notice = Some(msg);
                        }
                    }
                    cx.notify();
                })
            });
        })
        .detach();
    }

    /// Reusable live edit toolbar for Club, Staff, and Stadium profiles (Editor mode only).
    pub(super) fn entity_action_bar(
        &self,
        id_prefix: &'static str,
        target: EntityTarget,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        if !is_editor {
            return div();
        }
        let count = self.live.entity_editor.count_for(target);
        let can_undo = self.live.entity_editor.has_receipt_for(target);
        let notice = self.live.entity_editor.notice.clone();
        if count == 0 && !can_undo && notice.is_none() {
            return div();
        }
        let busy = self.busy || self.live.entity_editor.busy;
        let mut bar = div()
            .p_2()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(if count > 0 {
                cx.theme().primary
            } else {
                cx.theme().border
            })
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2();
        let left_text = if let Some(msg) = notice {
            msg
        } else if count > 0 {
            format!(
                "{count} {} · {}",
                self.t("unsaved live edit(s)", "chỉnh sửa chờ ghi"),
                self.t(
                    "Verified CAS write with bit-exact Undo",
                    "Ghi kiểm chứng CAS kèm Hoàn tác nguyên byte",
                ),
            )
        } else {
            self.t(
                "Last live write can be undone.",
                "Có thể hoàn tác lần ghi trực tiếp gần nhất.",
            )
            .into()
        };
        bar = bar.child(
            div()
                .text_xs()
                .text_color(cx.theme().foreground)
                .child(left_text),
        );
        let mut actions = div().flex().flex_wrap().gap_1();
        if count > 0 {
            actions = actions
                .child(
                    Button::new((id_prefix, 1usize))
                        .xsmall()
                        .primary()
                        .disabled(busy)
                        .label(format!(
                            "{} ({count}) · Ctrl+S",
                            self.t("Apply to FM2013", "Ghi vào FM2013")
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.apply_entity_drafts(target, cx);
                        })),
                )
                .child(
                    Button::new((id_prefix, 2usize))
                        .xsmall()
                        .outline()
                        .disabled(busy)
                        .label(self.t("Discard", "Hủy nháp"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.entity_editor.discard_target(target);
                            cx.notify();
                        })),
                );
        }
        if can_undo {
            actions = actions.child(
                Button::new((id_prefix, 3usize))
                    .xsmall()
                    .outline()
                    .disabled(busy)
                    .label(self.t("Undo Live Apply", "Hoàn tác ghi FM"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.undo_entity_apply(cx);
                    })),
            );
        }
        bar.child(actions)
    }

    /// Reusable compact inline stepper row for Club, Staff, and Stadium live fields.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn entity_stepper(
        &self,
        id: &'static str,
        target: EntityTarget,
        field: EntityField,
        label: &'static str,
        base: i32,
        step: i32,
        display_fn: impl Fn(i32) -> String,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let cur = self.live.entity_editor.current_value(target, field, base);
        let modified = cur != base;
        let range = field.valid_range();
        let min = *range.start();
        let max = *range.end();
        let busy = self.busy || self.live.entity_editor.busy;
        let is_rating_20 = min == 1 && max == 20;
        let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
        let tier_color: Hsla = if is_rating_20 {
            attribute_tier(i64::from(cur), false)
                .map(|tier| rgb(palette[tier]).into())
                .unwrap_or(cx.theme().foreground)
        } else if modified {
            cx.theme().primary
        } else {
            cx.theme().foreground
        };
        let badge_bg = tier_color.opacity(if self.dark { 0.18 } else { 0.13 });
        let delta = cur - base;

        let mut row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_1()
            .px_2()
            .py(px(3.))
            .rounded_sm()
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.45))
            .hover(|s| s.bg(cx.theme().accent.opacity(0.55)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .font_weight(if modified {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if modified {
                        cx.theme().primary
                    } else {
                        cx.theme().muted_foreground
                    })
                    .child(label),
            );
        let val_el = if is_rating_20 {
            div()
                .flex_none()
                .min_w(px(32.))
                .px_1()
                .h(px(22.))
                .rounded_sm()
                .bg(badge_bg)
                .when(modified, |b| b.border_1().border_color(cx.theme().primary))
                .flex()
                .items_center()
                .justify_center()
                .whitespace_nowrap()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(tier_color)
                .child(display_fn(cur))
        } else {
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_xs()
                .font_weight(if modified {
                    FontWeight::BOLD
                } else {
                    FontWeight::SEMIBOLD
                })
                .text_color(tier_color)
                .child(display_fn(cur))
        };
        if !is_editor {
            return row.child(val_el);
        }
        let step_btn = |btn_id: (&'static str, usize),
                        sym: &'static str,
                        disabled: bool,
                        next: i32,
                        cx: &mut Context<Self>| {
            div()
                .id(btn_id)
                .w(px(20.))
                .h(px(20.))
                .rounded_sm()
                .bg(cx.theme().muted)
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(if disabled {
                    cx.theme().muted_foreground.opacity(0.38)
                } else {
                    cx.theme().foreground
                })
                .when(!disabled, |el| {
                    el.cursor_pointer()
                        .hover(|s| s.bg(cx.theme().accent))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.entity_editor.stage(target, field, base, next);
                            cx.notify();
                        }))
                })
                .child(sym)
        };
        let dec_next = cur.saturating_sub(step).clamp(min, max);
        let inc_next = cur.saturating_add(step).clamp(min, max);
        row = row.child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .when(modified, |r| {
                    r.child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().primary)
                            .child(format!("{delta:+}")),
                    )
                })
                .child(step_btn(
                    (id, 1usize),
                    "−",
                    busy || cur <= min,
                    dec_next,
                    cx,
                ))
                .child(val_el)
                .child(step_btn(
                    (id, 2usize),
                    "+",
                    busy || cur >= max,
                    inc_next,
                    cx,
                )),
        );
        row
    }
}

#[cfg(test)]
mod tests {
    use super::EntityEditorState;
    use managerhub_fm_live::writer::entity_writer::{ClubField, EntityField, EntityTarget};
    use std::num::NonZeroU32;

    #[test]
    fn entity_editor_tracks_pending_target_and_undoes_per_target() {
        let mut ed = EntityEditorState::default();
        let club = EntityTarget::Club(NonZeroU32::new(732).unwrap());
        let bal = EntityField::Club(ClubField::BalanceGbp);

        assert!(!ed.has_drafts());
        assert_eq!(ed.first_pending_target(), None);

        ed.stage(club, bal, 1_000_000, 5_000_000);
        ed.stage(club, bal, 1_000_000, 9_000_000);
        assert_eq!(ed.count_for(club), 1);
        assert_eq!(ed.current_value(club, bal, 1_000_000), 9_000_000);
        assert_eq!(ed.first_pending_target(), Some(club));

        assert!(ed.undo_last_for(club));
        assert_eq!(ed.current_value(club, bal, 1_000_000), 5_000_000);

        assert!(ed.undo_last_for(club));
        assert_eq!(ed.count_for(club), 0);
        assert!(!ed.has_drafts());
        assert!(!ed.undo_last_for(club));
    }
}
