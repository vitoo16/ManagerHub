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

/// Per-session staged drafts and Undo receipt for Club, Staff, and Stadium live edits.
#[derive(Default)]
pub(super) struct EntityEditorState {
    drafts: BTreeMap<(EntityKey, EntityField), (i32, i32)>,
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
        self.last_receipt = None;
        self.notice = None;
        self.busy = false;
    }

    pub(super) fn current_value(&self, target: EntityTarget, field: EntityField, base: i32) -> i32 {
        self.drafts
            .get(&(target.into(), field))
            .map_or(base, |&(_, proposed)| proposed)
    }

    pub(super) fn stage(&mut self, target: EntityTarget, field: EntityField, base: i32, next: i32) {
        let range = field.valid_range();
        let clamped = next.clamp(*range.start(), *range.end());
        let key = (target.into(), field);
        if clamped == base {
            self.drafts.remove(&key);
        } else {
            self.drafts.insert(key, (base, clamped));
        }
        self.notice = None;
    }

    pub(super) fn discard_target(&mut self, target: EntityTarget) {
        let k: EntityKey = target.into();
        self.drafts.retain(|(ek, _), _| *ek != k);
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
        self.live.entity_editor.busy = true;
        self.live.entity_editor.notice = Some(
            self.t(
                "Applying changes to FM2013…",
                "Đang ghi thay đổi vào FM2013…",
            )
            .into(),
        );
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
                            let n = report.fields_applied;
                            this.live.audit_log.push_entity(
                                target_name.clone(),
                                patch_summary.clone(),
                                report.receipt.clone(),
                            );
                            this.live.entity_editor.last_receipt = Some(report.receipt);
                            this.live.entity_editor.notice = Some(format!(
                                "{} ({n}). {}",
                                this.t("Applied to FM2013", "Đã ghi trực tiếp vào FM2013"),
                                this.t(
                                    "Use Save Game in FM2013 to keep on disk.",
                                    "Dùng Save Game trong FM2013 để lưu xuống đĩa.",
                                ),
                            ));
                        }
                        Err(err) => {
                            this.live.entity_editor.notice = Some(this.entity_error_text(&err));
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
        self.live.entity_editor.busy = true;
        self.live.entity_editor.notice = Some(
            self.t(
                "Restoring previous bytes in FM2013…",
                "Đang hoàn tác byte gốc trong FM2013…",
            )
            .into(),
        );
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
                            this.live.entity_editor.notice = Some(format!(
                                "{} ({}).",
                                this.t(
                                    "Restored original values in FM2013",
                                    "Đã khôi phục nguyên trạng giá trị gốc trong FM2013",
                                ),
                                report.fields_applied,
                            ));
                        }
                        Err(err) => {
                            this.live.entity_editor.notice = Some(this.entity_error_text(&err));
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
                            "{} ({count})",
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
        let mut row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .py(px(2.))
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.45))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            );
        let val_el = div()
            .text_xs()
            .font_weight(if modified {
                FontWeight::BOLD
            } else {
                FontWeight::SEMIBOLD
            })
            .text_color(if modified {
                cx.theme().primary
            } else {
                cx.theme().foreground
            })
            .child(display_fn(cur));
        if !is_editor {
            return row.child(val_el);
        }
        row = row.child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    Button::new((id, 1usize))
                        .xsmall()
                        .ghost()
                        .disabled(busy || cur <= min)
                        .label("−")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let next = cur.saturating_sub(step).clamp(min, max);
                            this.live.entity_editor.stage(target, field, base, next);
                            cx.notify();
                        })),
                )
                .child(val_el)
                .child(
                    Button::new((id, 2usize))
                        .xsmall()
                        .ghost()
                        .disabled(busy || cur >= max)
                        .label("+")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let next = cur.saturating_add(step).clamp(min, max);
                            this.live.entity_editor.stage(target, field, base, next);
                            cx.notify();
                        })),
                ),
        );
        row
    }
}
