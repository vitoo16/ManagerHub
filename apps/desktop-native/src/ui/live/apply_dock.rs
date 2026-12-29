//! Unified Live Save (`Ctrl+S`) Dispatcher & Persistent Bottom Apply Dock.
//!
//! Covers EVERY live-editable target across ManagerHub so `Ctrl+S`, `Ctrl+Z`, and the bottom
//! apply bar behave consistently everywhere:
//! - Players (`draft_edits` -> CAS Preflight / Quick Apply -> Confirm)
//! - Clubs, Staff, Human Manager (`Personal → Manager`), Stadiums (including `Club → Stadium`),
//!   Nations, and Competitions (`entity_editor` -> CAS Live Apply)
//! - Cross-tab pending drafts (jumps straight to the unsaved Player or Entity)
//! - Instant 1-click live actions (`Heal & Inspire Whole Squad`, `Mass Edit`, `Renew +3Y`):
//!   shows unmistakable green `✓` confirmation that changes are already live in FM2013
//!   (and pressing `Ctrl+S` confirms zero pending drafts instead of failing silently).

use super::*;
use managerhub_fm_live::writer::entity_writer::EntityTarget;
use std::num::NonZeroU32;

impl AppView {
    /// Resolves the active non-player [`EntityTarget`] currently displayed on screen, if any.
    pub(super) fn active_entity_target(&self) -> Option<EntityTarget> {
        let Admission::Observed(obs) = self.live_admission.as_ref()? else {
            return None;
        };
        let roster = obs.roster();
        match self.live.object {
            LiveObject::Club => {
                let club_uid = self.live.club_selected?;
                if self.live.club_tab == ClubTab::Stadium {
                    let st_uid = roster
                        .clubs()
                        .club(club_uid)
                        .and_then(|c| c.details())
                        .and_then(|d| d.stadium_uid)?;
                    NonZeroU32::new(st_uid).map(EntityTarget::Stadium)
                } else {
                    NonZeroU32::new(club_uid).map(EntityTarget::Club)
                }
            }
            LiveObject::Staff => {
                if self.live.staff_view_mode == staff_table::StaffViewMode::FilterTable {
                    return None;
                }
                self.live
                    .staff_selected
                    .and_then(NonZeroU32::new)
                    .map(EntityTarget::Staff)
            }
            LiveObject::Personal if self.live.personal_tab == personal::PersonalTab::Manager => {
                let humans = roster.human_managers();
                let idx = self
                    .live
                    .personal_manager_index
                    .min(humans.len().saturating_sub(1));
                humans
                    .get(idx)
                    .and_then(|h| NonZeroU32::new(h.uid()))
                    .map(EntityTarget::Staff)
            }
            LiveObject::Stadium => self
                .live
                .stadium_selected
                .and_then(NonZeroU32::new)
                .map(EntityTarget::Stadium),
            LiveObject::Nation => self
                .live
                .nation_selected
                .and_then(NonZeroU32::new)
                .map(EntityTarget::Nation),
            LiveObject::Competition => self
                .live
                .comp_selected
                .and_then(NonZeroU32::new)
                .map(EntityTarget::Competition),
            _ => None,
        }
    }

    pub(super) fn jump_to_entity_target(&mut self, target: EntityTarget, cx: &mut Context<Self>) {
        self.live.matchday_hud = false;
        match target {
            EntityTarget::Club(id) => {
                self.live.open_club(id.get());
                self.live.club_tab = ClubTab::Finance;
            }
            EntityTarget::Staff(id) => {
                self.live.open_staff(id.get());
            }
            EntityTarget::Stadium(id) => {
                self.live.open_stadium(id.get());
            }
            EntityTarget::Nation(id) => {
                self.live.object = LiveObject::Nation;
                self.live.nation_selected = Some(id.get());
                self.live.compact_detail = true;
            }
            EntityTarget::Competition(id) => {
                self.live.object = LiveObject::Competition;
                self.live.comp_selected = Some(id.get());
                self.live.compact_detail = true;
            }
        }
        cx.notify();
    }

    /// Unified `Ctrl+S` handler across the entire Live Editor workspace.
    pub(in crate::ui) fn trigger_live_save(&mut self, cx: &mut Context<Self>) {
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if self.busy || obs.ticket().expired() {
            return;
        }
        if obs.roster().mode() != ObservationMode::EditorPreview {
            self.live.apply_notice = Some(
                self.t(
                    "Switch to Editor mode to write changes to FM2013.",
                    "Chuyển sang chế độ Editor để ghi thay đổi vào FM2013.",
                )
                .into(),
            );
            cx.notify();
            return;
        }

        // 1. Active Player already reviewed cleanly -> confirm immediately on second Ctrl+S.
        if self.can_confirm_live_apply() {
            self.confirm_live_apply(cx);
            return;
        }

        // 2. Active Player has staged drafts -> run CAS preflight / Quick Apply.
        if !self.live.matchday_hud
            && self.live.object == LiveObject::Player
            && self.live.player_view_mode == scout_table::PlayerViewMode::Profile
            && let Some(uid) = self.live.selected
            && self.live.player_draft_count(uid) > 0
        {
            self.check_live_apply(cx);
            return;
        }

        // 3. Active Entity (Club, Staff, Human Manager, Stadium, Nation, Competition) has staged drafts.
        if !self.live.matchday_hud
            && let Some(target) = self.active_entity_target()
            && self.live.entity_editor.count_for(target) > 0
        {
            self.apply_entity_drafts(target, cx);
            return;
        }

        // 4. Staged drafts exist on another tab -> jump directly to that Player or Entity so
        //    the user sees exactly what will be written before applying.
        if let Some(uid) = self.live.first_pending_player_uid() {
            let count = self.live.player_draft_count(uid);
            let name = obs
                .roster()
                .player(uid)
                .map(|p| p.name().to_owned())
                .unwrap_or_else(|| format!("UID #{uid}"));
            self.live.matchday_hud = false;
            self.live.open_player(uid);
            self.live.apply_notice = Some(format!(
                "{name} · {count} {} — {}",
                self.t("pending edit(s) found", "chỉnh sửa chờ ghi"),
                self.t(
                    "Press Ctrl+S again or click Apply below to write to FM2013.",
                    "Nhấn Ctrl+S lần nữa hoặc bấm Ghi ở thanh đáy để ghi vào FM2013.",
                )
            ));
            cx.notify();
            return;
        }
        if let Some(target) = self.live.entity_editor.first_pending_target() {
            let count = self.live.entity_editor.count_for(target);
            let name = audit_log::resolve_entity_display_name(obs.roster(), target);
            self.jump_to_entity_target(target, cx);
            self.live.apply_notice = Some(format!(
                "{name} · {count} {} — {}",
                self.t("pending edit(s) found", "chỉnh sửa chờ ghi"),
                self.t(
                    "Press Ctrl+S again or click Apply below to write to FM2013.",
                    "Nhấn Ctrl+S lần nữa hoặc bấm Ghi ở thanh đáy để ghi vào FM2013.",
                )
            ));
            cx.notify();
            return;
        }

        // 5. Zero pending drafts anywhere -> never fail silently! Explain live sync status clearly.
        let generation = obs.ticket().generation();
        let has_applied_in_session = !self.live.batch_receipts.is_empty()
            || self.can_undo_live_apply()
            || self.live.entity_editor.last_receipt().is_some()
            || self.live.audit_log.active_count_for_generation(generation) > 0;
        self.live.apply_notice = Some(
            if has_applied_in_session {
                self.t(
                    "✓ All changes are already written live to FM2013 (0 pending drafts). Use Save Game inside FM2013 to save your .fm file to disk.",
                    "✓ Tất cả thay đổi đã được ghi thẳng vào FM2013 (không còn nháp chờ). Hãy bấm Save Game trong FM2013 để lưu tệp .fm xuống đĩa.",
                )
            } else {
                self.t(
                    "✓ No pending drafts — 1-click actions (Heal & Inspire, Mass Edit) apply live to FM2013 immediately; FM2013 saves your .fm file.",
                    "✓ Không có bản nháp chờ ghi — các thao tác 1 chạm (Hồi 100%, Sửa hàng loạt) tự ghi thẳng vào FM2013 ngay lập tức; lưu tệp .fm trong FM2013.",
                )
            }
            .to_owned(),
        );
        cx.notify();
    }

    /// Persistent bottom action dock surfacing pending edits (Players AND Clubs/Staff/Manager/
    /// Stadium/Nation/Competition), cross-tab unsaved alerts, `Ctrl+S` live apply, green `✓`
    /// instant-write confirmations, and 1-click Undo right at the bottom edge.
    pub(super) fn live_apply_dock(&self, cx: &mut Context<Self>) -> Option<Div> {
        let selected_player_uid = (!self.live.matchday_hud
            && self.live.object == LiveObject::Player
            && self.live.player_view_mode == scout_table::PlayerViewMode::Profile)
            .then_some(self.live.selected)
            .flatten();
        let player_draft_count =
            selected_player_uid.map_or(0, |uid| self.live.player_draft_count(uid));

        let active_entity = if self.live.matchday_hud {
            None
        } else {
            self.active_entity_target()
        };
        let active_entity_drafts =
            active_entity.map_or(0, |t| self.live.entity_editor.count_for(t));

        // Detect edits pending on another tab/object so they are never silently forgotten.
        let other_player_uid = (player_draft_count == 0 && active_entity_drafts == 0)
            .then(|| self.live.first_pending_player_uid())
            .flatten();
        let other_entity =
            (player_draft_count == 0 && active_entity_drafts == 0 && other_player_uid.is_none())
                .then(|| self.live.entity_editor.first_pending_target())
                .flatten();

        let has_notice = self.live.apply_notice.is_some();
        let can_confirm = self.can_confirm_live_apply();
        let can_undo_apply = self.can_undo_live_apply();
        let can_undo_entity = active_entity
            .is_some_and(|t| self.live.entity_editor.has_receipt_for(t))
            || self.live.entity_editor.last_receipt().is_some();
        let has_batch_undo = !self.live.batch_receipts.is_empty();

        let any_pending = player_draft_count > 0
            || active_entity_drafts > 0
            || other_player_uid.is_some()
            || other_entity.is_some();
        if !any_pending
            && !has_notice
            && !can_confirm
            && !can_undo_apply
            && !can_undo_entity
            && !has_batch_undo
        {
            return None;
        }

        let roster = match &self.live_admission {
            Some(Admission::Observed(obs)) => Some(obs.roster()),
            _ => None,
        };
        let is_success_notice = self
            .live
            .apply_notice
            .as_deref()
            .is_some_and(|s| s.starts_with('✓'));

        let summary_text = if player_draft_count > 0
            && !can_confirm
            && let Some(uid) = selected_player_uid
        {
            format!(
                "{player_draft_count} {} · {}",
                self.t("pending edits", "thay đổi chưa ghi"),
                self.local_draft_summary(uid, player_draft_count)
            )
        } else if active_entity_drafts > 0
            && let Some(target) = active_entity
        {
            let name = roster
                .map(|r| audit_log::resolve_entity_display_name(r, target))
                .unwrap_or_else(|| format!("UID #{}", target.uid()));
            format!(
                "{name} · {active_entity_drafts} {} — {}",
                self.t("unsaved live edit(s)", "chỉnh sửa chờ ghi"),
                self.t(
                    "Press Ctrl+S or click Apply to write to FM2013.",
                    "Nhấn Ctrl+S hoặc bấm Ghi để áp dụng vào FM2013."
                )
            )
        } else if let Some(uid) = other_player_uid {
            let count = self.live.player_draft_count(uid);
            let name = roster
                .and_then(|r| r.player(uid))
                .map(|p| p.name().to_owned())
                .unwrap_or_else(|| format!("UID #{uid}"));
            format!(
                "{name} · {count} {} {}",
                self.t(
                    "unsaved edit(s) on another tab",
                    "chỉnh sửa chưa ghi ở tab khác"
                ),
                self.t("(Ctrl+S to jump & review)", "(nhấn Ctrl+S để mở & ghi)")
            )
        } else if let Some(target) = other_entity {
            let count = self.live.entity_editor.count_for(target);
            let name = roster
                .map(|r| audit_log::resolve_entity_display_name(r, target))
                .unwrap_or_else(|| format!("UID #{}", target.uid()));
            format!(
                "{name} · {count} {} {}",
                self.t(
                    "unsaved edit(s) on another tab",
                    "chỉnh sửa chưa ghi ở tab khác"
                ),
                self.t("(Ctrl+S to jump & apply)", "(nhấn Ctrl+S để mở & ghi)")
            )
        } else if let Some(notice) = &self.live.apply_notice {
            notice.clone()
        } else if has_batch_undo {
            format!(
                "✓ {} {}",
                self.live.batch_receipts.len(),
                self.t(
                    "player(s) updated live in FM2013 — Save Game in FM2013 to keep on disk, or Undo below.",
                    "cầu thủ đã cập nhật trực tiếp trong FM2013 — bấm Save Game trong FM2013 để lưu tệp, hoặc Hoàn tác bên dưới."
                )
            )
        } else {
            self.t(
                "✓ Last live write verified in FM2013 — 1-click Undo available.",
                "✓ Lần ghi FM2013 gần nhất đã xác minh — có thể hoàn tác 1 chạm.",
            )
            .to_owned()
        };

        let highlight_green = can_confirm || (is_success_notice && !any_pending);
        let highlight_pending = any_pending && !can_confirm;
        let amber: Hsla = if self.dark {
            rgb(0xf59e0b).into()
        } else {
            rgb(0xb45309).into()
        };

        Some(
            div()
                .flex_none()
                .px_4()
                .py_2()
                .bg(cx.theme().sidebar)
                .border_t_1()
                .border_color(if highlight_green {
                    cx.theme().primary.opacity(0.65)
                } else if highlight_pending {
                    amber.opacity(0.7)
                } else {
                    cx.theme().border
                })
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
                        .flex_1()
                        .min_w_0()
                        .child(
                            Icon::new(if highlight_green {
                                IconName::CircleCheck
                            } else if highlight_pending {
                                IconName::TriangleAlert
                            } else {
                                IconName::Info
                            })
                            .size(px(15.))
                            .text_color(if highlight_green {
                                cx.theme().primary
                            } else if highlight_pending {
                                amber
                            } else {
                                cx.theme().muted_foreground
                            }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().foreground)
                                .child(summary_text),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        // 1. Confirmed Player preflight -> Confirm Apply
                        .when(can_confirm, |bar| {
                            bar.child(
                                Button::new("confirm-live-apply")
                                    .small()
                                    .primary()
                                    .icon(IconName::Check)
                                    .label(self.live_apply_confirm_label())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_live_apply(cx);
                                    })),
                            )
                        })
                        // 2. Active Player pending edits -> Quick Apply toggle + Check/Apply (Ctrl+S)
                        .when(
                            player_draft_count > 0 && !can_confirm && !self.live.review.pending(),
                            |bar| {
                                let quick_on = self.live.review.quick_apply;
                                bar.child({
                                    let toggle = Button::new("dock-toggle-quick-apply")
                                        .small()
                                        .label(if quick_on {
                                            self.t("Quick Apply: ON", "Ghi nhanh: BẬT")
                                        } else {
                                            self.t("Quick Apply: OFF", "Ghi nhanh: TẮT")
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.live.review.quick_apply =
                                                !this.live.review.quick_apply;
                                            cx.notify();
                                        }));
                                    if quick_on {
                                        toggle.outline()
                                    } else {
                                        toggle.ghost()
                                    }
                                })
                                .child(
                                    Button::new("dock-check-apply")
                                        .small()
                                        .primary()
                                        .icon(IconName::Check)
                                        .label(if quick_on {
                                            self.t(
                                                "Quick Apply to FM (Ctrl+S)",
                                                "Ghi thẳng vào FM (Ctrl+S)",
                                            )
                                        } else {
                                            self.t(
                                                "Review & Apply (Ctrl+S)",
                                                "Kiểm tra & Ghi FM (Ctrl+S)",
                                            )
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.check_live_apply(cx);
                                        })),
                                )
                            },
                        )
                        .when(player_draft_count > 0, |bar| {
                            let uid = selected_player_uid.unwrap_or_default();
                            bar.child(
                                Button::new("dock-undo-draft")
                                    .small()
                                    .outline()
                                    .icon(IconName::Undo2)
                                    .label(self.t("Undo (Ctrl+Z)", "Hoàn tác (Ctrl+Z)"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.undo_live_draft(cx);
                                    })),
                            )
                            .child(
                                Button::new("dock-discard-draft")
                                    .small()
                                    .ghost()
                                    .label(self.t("Discard", "Hủy nháp"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.clear_player_drafts(uid);
                                        cx.notify();
                                    })),
                            )
                        })
                        // 3. Active Entity (Club / Staff / Manager / Stadium / Nation / Comp) drafts
                        .when(active_entity_drafts > 0, |bar| {
                            let Some(target) = active_entity else {
                                return bar;
                            };
                            let busy = self.busy || self.live.entity_editor.busy;
                            bar.child(
                                Button::new("dock-apply-entity")
                                    .small()
                                    .primary()
                                    .icon(IconName::Check)
                                    .disabled(busy)
                                    .label(format!(
                                        "{} ({active_entity_drafts}) · Ctrl+S",
                                        self.t("Apply to FM2013", "Ghi vào FM2013")
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.apply_entity_drafts(target, cx);
                                    })),
                            )
                            .child(
                                Button::new("dock-undo-entity-draft")
                                    .small()
                                    .outline()
                                    .icon(IconName::Undo2)
                                    .disabled(busy)
                                    .label(self.t("Undo (Ctrl+Z)", "Hoàn tác (Ctrl+Z)"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.undo_live_draft(cx);
                                    })),
                            )
                            .child(
                                Button::new("dock-discard-entity-draft")
                                    .small()
                                    .ghost()
                                    .disabled(busy)
                                    .label(self.t("Discard", "Hủy nháp"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.entity_editor.discard_target(target);
                                        cx.notify();
                                    })),
                            )
                        })
                        // 4. Cross-tab pending edits -> 1-click jump straight to unsaved target
                        .when_some(other_player_uid, |bar, uid| {
                            bar.child(
                                Button::new("dock-jump-unsaved-player")
                                    .small()
                                    .primary()
                                    .label(self.t("Open & Apply →", "Mở & Ghi →"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.matchday_hud = false;
                                        this.live.open_player(uid);
                                        cx.notify();
                                    })),
                            )
                        })
                        .when_some(other_entity, |bar, target| {
                            bar.child(
                                Button::new("dock-jump-unsaved-entity")
                                    .small()
                                    .primary()
                                    .label(self.t("Open & Apply →", "Mở & Ghi →"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.jump_to_entity_target(target, cx);
                                    })),
                            )
                        })
                        // 5. Post-write 1-click Undo controls
                        .when(can_undo_apply && !any_pending, |bar| {
                            bar.child(
                                Button::new("undo-live-apply")
                                    .small()
                                    .outline()
                                    .icon(IconName::Undo2)
                                    .label(self.t("Undo Live Apply", "Hoàn tác ghi FM"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.undo_live_apply(cx);
                                    })),
                            )
                        })
                        .when(can_undo_entity && !can_undo_apply && !any_pending, |bar| {
                            bar.child(
                                Button::new("dock-undo-entity-apply")
                                    .small()
                                    .outline()
                                    .icon(IconName::Undo2)
                                    .disabled(self.busy || self.live.entity_editor.busy)
                                    .label(self.t("Undo Live Apply", "Hoàn tác ghi FM"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.undo_entity_apply(cx);
                                    })),
                            )
                        })
                        .when(has_batch_undo && !any_pending, |bar| {
                            bar.child(
                                Button::new("undo-squad-batch")
                                    .small()
                                    .outline()
                                    .icon(IconName::Undo2)
                                    .label(self.t("Undo Squad Batch", "Hoàn tác đội hình"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.undo_live_squad_batch(cx);
                                    })),
                            )
                        })
                        .when(has_notice, |bar| {
                            bar.child(
                                Button::new("dismiss-live-review")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::Close)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.draft_changed();
                                        this.live.entity_editor.clear_notice();
                                        cx.notify();
                                    })),
                            )
                        }),
                ),
        )
    }
}
