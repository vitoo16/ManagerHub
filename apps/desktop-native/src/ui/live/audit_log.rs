//! Multi-Step Live Undo Stack & Session Audit Log Drawer (`LiveAuditState`).
//!
//! Records up to 30 recent CAS-verified FM2013 live write transactions in the active
//! session across Players, Clubs, Staff, Stadiums, Nations, and Competitions, letting
//! users inspect exact `old → new` changes and trigger bit-exact compensating Undo on
//! any active entry (or `Undo Latest` in reverse stack order).

use super::*;
use managerhub_fm_live::writer::{
    CompensationReceipt,
    entity_writer::{EntityCompensationReceipt, EntityTarget},
};

const MAX_AUDIT_ENTRIES: usize = 30;

#[derive(Clone)]
pub(in crate::ui::live) enum LiveAuditReceipt {
    Player(CompensationReceipt),
    PlayerBatch(Vec<CompensationReceipt>),
    Entity(EntityCompensationReceipt),
}

impl LiveAuditReceipt {
    fn generation(&self) -> u64 {
        match self {
            Self::Player(r) => r.generation(),
            Self::PlayerBatch(list) => list.first().map_or(0, CompensationReceipt::generation),
            Self::Entity(r) => r.generation(),
        }
    }
}

#[derive(Clone)]
pub(in crate::ui::live) struct LiveAuditEntry {
    pub id: u64,
    pub timestamp: String,
    pub entity_kind: &'static str,
    pub target_uid: u32,
    pub target_name: String,
    pub summary: String,
    pub field_count: usize,
    pub undone: bool,
    pub receipt: LiveAuditReceipt,
}

#[derive(Default)]
pub(in crate::ui) struct LiveAuditState {
    pub(in crate::ui) open: bool,
    pub(in crate::ui::live) busy: bool,
    entries: Vec<LiveAuditEntry>,
    next_id: u64,
}

impl LiveAuditState {
    pub(in crate::ui) fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub(in crate::ui) fn close(&mut self) {
        self.open = false;
    }

    pub(in crate::ui::live) fn clear(&mut self) {
        self.entries.clear();
        self.busy = false;
        self.open = false;
    }

    pub(in crate::ui) fn active_count_for_generation(&self, generation: u64) -> usize {
        self.entries
            .iter()
            .filter(|e| !e.undone && e.receipt.generation() == generation)
            .count()
    }

    pub(in crate::ui::live) fn latest_active_id(&self, generation: u64) -> Option<u64> {
        self.entries
            .iter()
            .rev()
            .find(|e| !e.undone && e.receipt.generation() == generation)
            .map(|e| e.id)
    }

    pub(in crate::ui::live) fn push_player(
        &mut self,
        target_name: String,
        receipt: CompensationReceipt,
    ) {
        let fields = receipt.fields();
        let field_count = fields.len();
        let summary = summarize_player_receipt(fields);
        let target_uid = receipt.uid().get();
        self.push_entry(
            "Player",
            target_uid,
            target_name,
            summary,
            field_count,
            LiveAuditReceipt::Player(receipt),
        );
    }

    pub(in crate::ui::live) fn push_player_batch(
        &mut self,
        target_name: String,
        summary: String,
        receipts: Vec<CompensationReceipt>,
    ) {
        if receipts.is_empty() {
            return;
        }
        let field_count: usize = receipts.iter().map(|r| r.fields().len()).sum();
        let first_uid = receipts[0].uid().get();
        self.push_entry(
            "Squad",
            first_uid,
            target_name,
            summary,
            field_count,
            LiveAuditReceipt::PlayerBatch(receipts),
        );
    }

    pub(in crate::ui::live) fn push_entity(
        &mut self,
        target_name: String,
        summary: String,
        receipt: EntityCompensationReceipt,
    ) {
        let entity_kind = match receipt.target() {
            EntityTarget::Club(_) => "Club",
            EntityTarget::Staff(_) => "Staff",
            EntityTarget::Stadium(_) => "Stadium",
            EntityTarget::Nation(_) => "Nation",
            EntityTarget::Competition(_) => "Competition",
        };
        let target_uid = receipt.target().uid();
        let field_count = receipt.len();
        self.push_entry(
            entity_kind,
            target_uid,
            target_name,
            summary,
            field_count,
            LiveAuditReceipt::Entity(receipt),
        );
    }

    fn push_entry(
        &mut self,
        entity_kind: &'static str,
        target_uid: u32,
        target_name: String,
        summary: String,
        field_count: usize,
        receipt: LiveAuditReceipt,
    ) {
        self.next_id += 1;
        let timestamp = chrono::Local::now().format("%H:%M:%S").to_string();
        self.entries.push(LiveAuditEntry {
            id: self.next_id,
            timestamp,
            entity_kind,
            target_uid,
            target_name,
            summary,
            field_count,
            undone: false,
            receipt,
        });
        if self.entries.len() > MAX_AUDIT_ENTRIES {
            let excess = self.entries.len() - MAX_AUDIT_ENTRIES;
            self.entries.drain(0..excess);
        }
    }

    pub(in crate::ui::live) fn entry(&self, id: u64) -> Option<&LiveAuditEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub(in crate::ui::live) fn mark_undone(&mut self, id: u64) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.undone = true;
        }
    }
}

fn summarize_player_receipt(fields: &[managerhub_fm_live::writer::AppliedField]) -> String {
    let mut parts: Vec<String> = fields
        .iter()
        .take(4)
        .map(|f| format!("{} {}→{}", f.field(), f.before_display(), f.after_display()))
        .collect();
    if fields.len() > 4 {
        parts.push(format!("+{} more", fields.len() - 4));
    }
    parts.join(", ")
}

pub(in crate::ui::live) fn resolve_entity_display_name(
    roster: &managerhub_fm_live::RosterObservation,
    target: EntityTarget,
) -> String {
    match target {
        EntityTarget::Club(id) => roster
            .clubs()
            .club(id.get())
            .map(|c| c.club().name().to_owned())
            .unwrap_or_else(|| format!("Club #{}", id.get())),
        EntityTarget::Staff(id) => roster
            .staff(id.get())
            .map(|s| s.name().to_owned())
            .unwrap_or_else(|| format!("Staff #{}", id.get())),
        EntityTarget::Stadium(id) => roster
            .stadiums()
            .iter()
            .find(|s| s.uid() == id.get())
            .map(|s| s.name().to_owned())
            .unwrap_or_else(|| format!("Stadium #{}", id.get())),
        EntityTarget::Nation(id) => roster
            .nations()
            .iter()
            .find(|n| n.uid() == id.get())
            .map(|n| n.name().to_owned())
            .unwrap_or_else(|| format!("Nation #{}", id.get())),
        EntityTarget::Competition(id) => roster
            .competitions()
            .iter()
            .find(|c| c.uid() == id.get())
            .map(|c| c.name().to_owned())
            .unwrap_or_else(|| format!("Competition #{}", id.get())),
    }
}

impl AppView {
    pub(in crate::ui::live) fn undo_audit_entry(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.busy || self.live.audit_log.busy || self.live.review.pending() {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let generation = obs.ticket().generation();
        let Some(entry) = self.live.audit_log.entry(id).cloned() else {
            return;
        };
        if entry.undone || entry.receipt.generation() != generation {
            return;
        }
        let captured = obs.clone();
        let ticket = obs.ticket().clone();
        let worker = self.live.queries.worker.clone();
        self.live.audit_log.busy = true;
        self.live.apply_notice = Some(
            self.t(
                "Reverting recorded FM2013 transaction…",
                "Đang hoàn tác giao dịch đã ghi vào FM2013…",
            )
            .into(),
        );
        cx.notify();

        let receipt = entry.receipt.clone();
        cx.spawn(async move |view, cx| {
            let result: Result<usize, String> = cx
                .background_spawn(async move {
                    let cancel = AtomicBool::new(false);
                    match receipt {
                        LiveAuditReceipt::Player(r) => {
                            let _guard = worker
                                .lock()
                                .map_err(|_| "worker lock poisoned".to_owned())?;
                            let rep = captured
                                .compensate_patches(&r, &cancel)
                                .map_err(|e| e.to_string())?;
                            if rep.is_complete() {
                                Ok(rep.applied().len())
                            } else {
                                Err(rep
                                    .failure()
                                    .map_or_else(|| "partial undo".into(), ToString::to_string))
                            }
                        }
                        LiveAuditReceipt::PlayerBatch(receipts) => {
                            let mut total_fields = 0usize;
                            for r in receipts.into_iter().rev() {
                                let rep = captured
                                    .compensate_patches(&r, &cancel)
                                    .map_err(|e| e.to_string())?;
                                if !rep.is_complete() {
                                    return Err(rep
                                        .failure()
                                        .map_or_else(|| "partial batch undo".into(), ToString::to_string));
                                }
                                total_fields += rep.applied().len();
                            }
                            Ok(total_fields)
                        }
                        LiveAuditReceipt::Entity(r) => {
                            let rep = captured
                                .compensate_entity_patches(&r, &cancel)
                                .map_err(|e| format!("{e:?}"))?;
                            Ok(rep.fields_applied)
                        }
                    }
                })
                .await;

            let _ = view.update(cx, |this, cx| {
                this.live.audit_log.busy = false;
                if !matches!(&this.live_admission, Some(Admission::Observed(o)) if o.ticket() == &ticket)
                {
                    return;
                }
                match result {
                    Ok(count) => {
                        this.live.audit_log.mark_undone(id);
                        this.live.squad_cache_key = None;
                        this.live.queries.clear();
                        this.sync_live_queries(cx);
                        this.sync_personal_squad_cache(cx);
                        this.live.apply_notice = Some(format!(
                            "✓ {} (#{}) · {} {count} {}.",
                            entry.target_name,
                            entry.target_uid,
                            this.t("Reverted", "Đã hoàn tác"),
                            this.t("fields in FM2013 memory", "trường trong bộ nhớ FM2013"),
                        ));
                    }
                    Err(reason) => {
                        this.live.apply_notice = Some(format!(
                            "{} (#{}) · {}: {reason}",
                            entry.target_name,
                            entry.target_uid,
                            this.t("Undo blocked", "Đã chặn hoàn tác"),
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Slide-over Session Audit Log & Multi-Step Live Undo Drawer overlay.
    pub(in crate::ui) fn live_audit_log_overlay(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        if !self.live.audit_log.open {
            return None;
        }
        let generation = observation.ticket().generation();
        let active_count = self.live.audit_log.active_count_for_generation(generation);
        let latest_id = self.live.audit_log.latest_active_id(generation);
        let emerald = crate::theme::emerald_accent(self.dark);
        let amber = crate::theme::amber_accent(self.dark);

        let rows: Vec<Div> = self
            .live
            .audit_log
            .entries
            .iter()
            .rev()
            .map(|entry| {
                let id = entry.id;
                let same_gen = entry.receipt.generation() == generation;
                let can_undo = !entry.undone && same_gen && !self.live.audit_log.busy && !self.busy;
                let status_label = if entry.undone {
                    self.t("Undone", "Đã hoàn tác")
                } else if !same_gen {
                    self.t("Previous session", "Phiên trước")
                } else {
                    self.t("Applied", "Đang áp dụng")
                };
                div()
                    .p_3()
                    .rounded(px(8.))
                    .bg(cx
                        .theme()
                        .muted
                        .opacity(if entry.undone { 0.25 } else { 0.5 }))
                    .border_1()
                    .border_color(if entry.undone {
                        cx.theme().border.opacity(0.5)
                    } else if same_gen {
                        emerald.opacity(0.45)
                    } else {
                        amber.opacity(0.4)
                    })
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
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
                                    .child(
                                        div()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded_sm()
                                            .bg(cx.theme().primary.opacity(0.16))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().primary)
                                            .child(entry.entity_kind),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(if entry.entity_kind == "Squad" {
                                                entry.target_name.clone()
                                            } else {
                                                format!(
                                                    "{} (#{})",
                                                    entry.target_name, entry.target_uid
                                                )
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(entry.timestamp.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(entry.summary.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if entry.undone {
                                        cx.theme().muted_foreground
                                    } else if same_gen {
                                        emerald
                                    } else {
                                        amber
                                    })
                                    .child(format!(
                                        "{status_label} · {} {}",
                                        entry.field_count,
                                        self.t("fields", "trường")
                                    )),
                            )
                            .when(can_undo, |row| {
                                row.child(
                                    Button::new(("audit-undo", id as usize))
                                        .xsmall()
                                        .outline()
                                        .icon(IconName::Undo2)
                                        .label(self.t("Undo", "Hoàn tác"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.undo_audit_entry(id, cx);
                                        })),
                                )
                            }),
                    )
            })
            .collect();

        Some(
            div()
                .id("audit-log-backdrop")
                .absolute()
                .inset_0()
                .bg(Hsla::black().opacity(0.4))
                .flex()
                .justify_end()
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                    if event.keystroke.key == "escape" {
                        this.live.audit_log.close();
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .w(px(440.))
                        .max_w_full()
                        .h_full()
                        .bg(cx.theme().sidebar)
                        .border_l_1()
                        .border_color(cx.theme().border)
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .p_3()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            Icon::new(IconName::Undo2)
                                                .size(px(15.))
                                                .text_color(cx.theme().primary),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::BOLD)
                                                .child(format!(
                                                    "{} ({active_count})",
                                                    self.t("Live Change History", "Nhật ký ghi Live")
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .when_some(latest_id, |bar, id| {
                                            bar.child(
                                                Button::new("audit-undo-latest")
                                                    .xsmall()
                                                    .primary()
                                                    .disabled(self.live.audit_log.busy || self.busy)
                                                    .label(self.t("Undo Latest", "Hoàn tác mới nhất"))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.undo_audit_entry(id, cx);
                                                    })),
                                            )
                                        })
                                        .child(
                                            Button::new("audit-close")
                                                .xsmall()
                                                .ghost()
                                                .icon(IconName::Close)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.live.audit_log.close();
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id("audit-log-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .p_3()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .when(rows.is_empty(), |box_el| {
                                    box_el.child(
                                        div()
                                            .p_4()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(self.t(
                                                "No live writes recorded in this session yet. Every confirmed Apply to FM2013 is logged here with 1-click bit-exact Undo.",
                                                "Chưa có lần ghi trực tiếp nào trong phiên này. Mọi giao dịch đã ghi vào FM2013 sẽ hiển thị tại đây để hoàn tác từng bước.",
                                            )),
                                    )
                                })
                                .children(rows),
                        ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{LiveAuditEntry, LiveAuditReceipt, LiveAuditState, MAX_AUDIT_ENTRIES};
    use managerhub_fm_live::writer::entity_writer::{EntityCompensationReceipt, EntityTarget};
    use std::num::NonZeroU32;

    #[test]
    fn audit_state_caps_entries_and_tracks_active_undo_order() {
        let mut state = LiveAuditState::default();
        assert_eq!(state.active_count_for_generation(1), 0);
        assert_eq!(state.latest_active_id(1), None);

        let dummy_receipt = EntityCompensationReceipt::empty_for_test(
            1,
            EntityTarget::Club(NonZeroU32::new(7).unwrap()),
        );
        for i in 0..(MAX_AUDIT_ENTRIES + 5) {
            state.push_entity(
                format!("Club {i}"),
                format!("Balance +{i}"),
                dummy_receipt.clone(),
            );
        }
        assert_eq!(state.entries.len(), MAX_AUDIT_ENTRIES);
        assert_eq!(state.active_count_for_generation(1), MAX_AUDIT_ENTRIES);
        let top = state.latest_active_id(1).unwrap();
        state.mark_undone(top);
        assert_eq!(state.active_count_for_generation(1), MAX_AUDIT_ENTRIES - 1);
        assert_eq!(state.latest_active_id(1), Some(top - 1));
        state.clear();
        assert_eq!(state.active_count_for_generation(1), 0);
        let _ = std::any::type_name::<LiveAuditEntry>();
        let _ = std::any::type_name::<LiveAuditReceipt>();
    }
}
