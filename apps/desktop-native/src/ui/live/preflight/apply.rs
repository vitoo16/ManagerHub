//! Async CAS preflight check, optional 1-click Quick Apply, explicit confirmed live apply,
//! and bit-exact compensating undo for Player live drafts.

use super::super::*;
use super::should_auto_confirm_quick_apply;
use crate::live_review::{
    Check, check_passing, compare_fields_extended, observed, project_extended,
};
use managerhub_fm_live::{
    PlayerFields,
    writer::{DraftPatchSet, FieldPatch, LiveField},
};
use std::num::NonZeroU32;

impl AppView {
    pub(in crate::ui::live) fn can_confirm_live_apply(&self) -> bool {
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return false;
        };
        let Some(reviewed) = self.live.review.reviewed.as_ref() else {
            return false;
        };
        !self.busy
            && !self.live.review.pending()
            && !obs.ticket().expired()
            && self.live.object == LiveObject::Player
            && self.live.selected == Some(reviewed.uid().get())
            && reviewed.generation() == obs.ticket().generation()
    }

    pub(in crate::ui::live) fn live_apply_confirm_label(&self) -> String {
        let count = self
            .live
            .review
            .reviewed
            .as_ref()
            .map_or(0, |r| r.patches().len());
        let ed = self
            .live_admission
            .as_ref()
            .and_then(|a| match a {
                Admission::Observed(o) => Some(o.edition().short_name()),
                _ => None,
            })
            .unwrap_or("FM");
        format!(
            "{} {ed} ({count})",
            self.t("Confirm Apply to", "Xác nhận ghi vào")
        )
    }

    pub(in crate::ui::live) fn can_undo_live_apply(&self) -> bool {
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return false;
        };
        let Some(receipt) = self.live.review.last_applied.as_ref() else {
            return false;
        };
        !self.busy
            && !self.live.review.pending()
            && !obs.ticket().expired()
            && receipt.generation() == obs.ticket().generation()
    }

    pub(in crate::ui::live) fn confirm_live_apply(&mut self, cx: &mut Context<Self>) {
        if !self.require_live_write_license(cx) {
            return;
        }
        if !self.can_confirm_live_apply() {
            self.live.draft_changed();
            cx.notify();
            return;
        }
        let Some(reviewed) = self.live.review.reviewed.take() else {
            return;
        };
        let Ok(confirmed) = reviewed.confirm(true) else {
            return;
        };
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let uid = confirmed.uid().get();
        let captured = obs.clone();
        let ticket = obs.ticket().clone();
        let worker = self.live.queries.worker.clone();
        let token = Arc::new(AtomicBool::new(false));
        self.live.review.checked = None;
        self.live.review.pending = Some(token.clone());
        let ed_name = obs.edition().short_name();
        self.live.apply_notice = Some(format!(
            "{} {ed_name}…",
            self.t(
                "Applying verified changes to running",
                "Đang ghi các thay đổi đã xác minh vào",
            )
        ));
        cx.notify();
        cx.spawn(async move |view, cx| {
            let stop = token.clone();
            let result = cx
                .background_spawn(async move {
                    let _guard = worker.lock().map_err(|_| {
                        managerhub_fm_live::writer::WriteError::SessionInvalid(LiveError::OsFailure)
                    })?;
                    captured.apply_patches(&confirmed, &stop)
                })
                .await;
            let _ = view.update(cx, |this, cx| {
                if this
                    .live
                    .review
                    .pending
                    .as_ref()
                    .is_some_and(|t| Arc::ptr_eq(t, &token))
                {
                    this.live.review.pending = None;
                }
                if !matches!(&this.live_admission, Some(Admission::Observed(obs)) if obs.ticket() == &ticket)
                {
                    return;
                }
                match result {
                    Ok(report) => {
                        let applied_count = report.applied().len();
                        let receipt = report.compensation_receipt();
                        if let Some(ref r) = receipt {
                            let target_name = this
                                .live_admission
                                .as_ref()
                                .and_then(|adm| match adm {
                                    Admission::Observed(o) => {
                                        o.roster().player(uid).map(|p| p.name().to_owned())
                                    }
                                    _ => None,
                                })
                                .unwrap_or_else(|| format!("Player #{uid}"));
                            this.live.audit_log.push_player(target_name, r.clone());
                        }
                        this.live.review.last_applied = receipt;
                        if report.is_complete() {
                            this.live.clear_player_drafts(uid);
                            this.live.queries.clear();
                            this.sync_live_queries(cx);
                            this.live.apply_notice = Some(format!(
                                "✓ UID {uid} · {} {applied_count} {} {ed_name} · {} {ed_name} {}",
                                this.t("Applied", "Đã ghi"),
                                this.t("fields to", "trường vào bộ nhớ"),
                                this.t("Use", "Hãy lưu game trong"),
                                this.t("Save Game to persist.", "để giữ vĩnh viễn."),
                            ));
                        } else {
                            this.live.review.unverified.insert(uid);
                            this.live.queries.clear();
                            this.sync_live_queries(cx);
                            let reason = report
                                .failure()
                                .map_or_else(String::new, ToString::to_string);
                            this.live.apply_notice = Some(format!(
                                "UID {uid} · {} ({applied_count}): {reason}",
                                this.t("Partial live write stopped", "Ghi trực tiếp dừng giữa chừng"),
                            ));
                        }
                    }
                    Err(managerhub_fm_live::writer::WriteError::SessionInvalid(live_err))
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
                        this.live.review.unverified.insert(uid);
                        this.live.apply_notice = Some(format!(
                            "UID {uid} · {}: {err}",
                            this.t("Live write blocked before mutation", "Đã chặn trước khi ghi"),
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::ui::live) fn undo_live_apply(&mut self, cx: &mut Context<Self>) {
        if !self.can_undo_live_apply() {
            return;
        }
        let Some(receipt) = self.live.review.last_applied.take() else {
            return;
        };
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let uid = receipt.uid().get();
        let captured = obs.clone();
        let ticket = obs.ticket().clone();
        let worker = self.live.queries.worker.clone();
        let token = Arc::new(AtomicBool::new(false));
        self.live.review.pending = Some(token.clone());
        let ed_name = obs.edition().short_name();
        self.live.apply_notice = Some(format!(
            "{} {ed_name}…",
            self.t(
                "Restoring previous memory values in",
                "Đang hoàn tác các giá trị bộ nhớ trước đó trong",
            )
        ));
        cx.notify();
        cx.spawn(async move |view, cx| {
            let stop = token.clone();
            let result = cx
                .background_spawn(async move {
                    let _guard = worker.lock().map_err(|_| {
                        managerhub_fm_live::writer::WriteError::SessionInvalid(LiveError::OsFailure)
                    })?;
                    captured.compensate_patches(&receipt, &stop)
                })
                .await;
            let _ = view.update(cx, |this, cx| {
                if this
                    .live
                    .review
                    .pending
                    .as_ref()
                    .is_some_and(|t| Arc::ptr_eq(t, &token))
                {
                    this.live.review.pending = None;
                }
                if !matches!(&this.live_admission, Some(Admission::Observed(obs)) if obs.ticket() == &ticket)
                {
                    return;
                }
                this.live.queries.clear();
                this.sync_live_queries(cx);
                match result {
                    Ok(report) if report.is_complete() => {
                        this.live.apply_notice = Some(format!(
                            "✓ UID {uid} · {} {} {} {ed_name}.",
                            this.t("Restored", "Đã hoàn tác"),
                            report.applied().len(),
                            this.t("fields in", "trường trong bộ nhớ"),
                        ));
                    }
                    Ok(report) => {
                        let reason = report
                            .failure()
                            .map_or_else(String::new, ToString::to_string);
                        this.live.apply_notice = Some(format!(
                            "UID {uid} · {}: {reason}",
                            this.t("Partial undo stopped", "Hoàn tác dừng giữa chừng"),
                        ));
                    }
                    Err(managerhub_fm_live::writer::WriteError::SessionInvalid(live_err))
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
                        this.live.apply_notice = Some(format!(
                            "UID {uid} · {}: {err}",
                            this.t("Undo blocked", "Đã chặn hoàn tác"),
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::ui) fn check_live_apply(&mut self, cx: &mut Context<Self>) {
        if self.live.total_draft_count() == 0 || self.live.review.pending() {
            return;
        }
        self.live.review.cancel();
        let Some(uid) = self
            .live
            .selected
            .filter(|_| self.live.object == LiveObject::Player)
        else {
            self.live.apply_notice = Some(
                self.t(
                    "Open the player with staged drafts to review & apply.",
                    "Hãy mở cầu thủ đang có bản nháp để kiểm tra & ghi.",
                )
                .into(),
            );
            cx.notify();
            return;
        };
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if self.busy
            || obs.ticket().expired()
            || !managerhub_fm_live::writer::is_supported_live_write_build(obs.build())
            || obs.roster().mode() != ObservationMode::EditorPreview
            || !obs.roster().player(uid).is_some_and(|p| {
                matches!(p.kind(), CandidateKind::Player | CandidateKind::PlayerStaff)
            })
        {
            self.live.apply_notice = Some(
                self.t(
                    "Open the original player in a valid Editor Preview session (FM2013 / FM2026). No write performed.",
                    "Mở đúng cầu thủ trong phiên Xem trước Editor (FM2013 / FM2026) còn hiệu lực. Chưa ghi vào game.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        let count = self.live.player_draft_count(uid);
        if count == 0 {
            self.live.apply_notice = Some(
                self.t(
                    "Open a player with local edits to review them.",
                    "Mở cầu thủ có thay đổi cục bộ để kiểm tra.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        let Some((original, baseline)) = obs.roster().player(uid).and_then(|player| {
            let input = analysis::build_rca_input(obs.roster(), player)?;
            input.actual_ca?;
            input.potential_ability?;
            Some((input, player.editor_values()?.clone()))
        }) else {
            self.live.review.complete(uid, Vec::new(), false);
            self.live.apply_notice = Some(
                self.t(
                    "Open Overview and wait for the ratings and ability data. No changes written.",
                    "Mở Tổng quan và chờ tải chỉ số cùng CA/PA. Chưa ghi thay đổi.",
                )
                .into(),
            );
            cx.notify();
            return;
        };
        let Some(projected) = project_extended(
            uid,
            &original,
            Some(&baseline),
            &self.live.review.originals,
            &self.live.draft_edits,
        )
        .filter(|_| !self.live.draft_text_edits.keys().any(|(id, _)| *id == uid)) else {
            self.live.apply_notice = Some(
                self.t(
                    "Review the selected player's verified fields with matching originals. Other drafts are kept locally.",
                    "Chỉ kiểm tra các trường đã xác minh của cầu thủ đang mở khi dữ liệu gốc khớp. Các bản nháp khác vẫn được giữ.",
                )
                .into(),
            );
            cx.notify();
            return;
        };
        let passing = observed(&original, "passing")
            .zip(
                self.live
                    .draft_edits
                    .get(&(uid, "passing".to_owned()))
                    .copied(),
            )
            .filter(|_| count == 1);
        let fields = PlayerFields::ALL;
        let Some(job) = obs.prepare_players(&[uid], fields) else {
            self.live.review.complete(uid, Vec::new(), false);
            self.live.apply_notice = Some(
                self.t("Cannot prepare a fresh read.", "Không thể đọc lại từ FM.")
                    .into(),
            );
            cx.notify();
            return;
        };
        let quick_apply_requested = self.live.review.quick_apply;
        let ticket = obs.ticket().clone();
        let worker = self.live.queries.worker.clone();
        let token = Arc::new(AtomicBool::new(false));
        self.live.review.pending = Some(token.clone());
        self.live.apply_notice = Some(
            self.t(
                "Reading ratings and CA/PA from FM…",
                "Đang đọc lại chỉ số và CA/PA từ FM…",
            )
            .into(),
        );
        cx.notify();
        cx.spawn(async move |view, cx| {
            let stop = token.clone();
            let result = cx
                .background_spawn(async move {
                    let _guard = worker.lock().map_err(|_| LiveError::OsFailure)?;
                    job.read_for_review(&stop)
                })
                .await;
            let _ = view.update(cx, |this, cx| {
                if !this
                    .live
                    .review
                    .pending
                    .as_ref()
                    .is_some_and(|t| Arc::ptr_eq(t, &token))
                {
                    return;
                }
                this.live.review.pending = None;
                this.live.apply_notice = None;
                cx.notify();
                let Some(Admission::Observed(current)) = &this.live_admission else {
                    return;
                };
                if current.ticket() != &ticket
                    || ticket.expired()
                    || token.load(Ordering::Acquire)
                    || this.live.selected != Some(uid)
                    || this.live.object != LiveObject::Player
                {
                    return;
                }
                if let Err(live_err) = &result
                    && game_switcher::is_terminal_game_loss(*live_err)
                {
                    this.disconnect_on_game_lost(ticket, ObservationCheck::Rejected(*live_err), cx);
                    return;
                }
                let fresh = result.ok().and_then(|projection| {
                    let [row] = projection.rows() else {
                        return None;
                    };
                    if row.uid() != uid
                        || !matches!(
                            row.kind(),
                            CandidateKind::Player | CandidateKind::PlayerStaff
                        )
                    {
                        return None;
                    }
                    let fresh_ev = row.editor_values()?;
                    let current_ev = current.roster().player(uid)?.editor_values()?;
                    let same_extended =
                        |a: &managerhub_fm_live::EditorValues,
                         b: &managerhub_fm_live::EditorValues| {
                            a.same_rating_inputs(b)
                                && a.hidden() == b.hidden()
                                && a.personality() == b.personality()
                                && a.vitals() == b.vitals()
                        };
                    let matches =
                        same_extended(&baseline, fresh_ev) && same_extended(current_ev, &baseline);
                    Some((
                        analysis::build_rca_input(current.roster(), row)?,
                        fresh_ev.clone(),
                        matches,
                    ))
                });
                let Some((fresh, fresh_ev, same_inputs)) = fresh else {
                    this.live.review.complete(uid, Vec::new(), false);
                    this.live.apply_notice = Some(
                        this.t(
                            "Could not verify current data. Drafts retained.",
                            "Không xác minh được dữ liệu hiện tại. Đã giữ bản nháp.",
                        )
                        .into(),
                    );
                    return;
                };
                let rows = compare_fields_extended(
                    uid,
                    &this.live.review.originals,
                    &this.live.draft_edits,
                    &fresh,
                    Some(&fresh_ev),
                );
                let unchanged =
                    this.live
                        .review
                        .complete(uid, rows, same_inputs && fresh == original);
                let valid_ability = projected
                    .actual_ca
                    .zip(projected.potential_ability)
                    .is_some_and(|(ca, pa)| {
                        (1.0..=200.0).contains(&ca) && (ca..=200.0).contains(&pa)
                    });
                let status = if !unchanged {
                    this.t(
                        "FM data changed. Draft retained.",
                        "Dữ liệu FM đã đổi. Đã giữ bản nháp.",
                    )
                } else if !valid_ability {
                    this.t(
                        "Check CA and PA before continuing.",
                        "Cần kiểm tra lại CA và PA.",
                    )
                } else {
                    this.t("Observed inputs still match.", "Dữ liệu gốc vẫn khớp.")
                };
                if unchanged
                    && valid_ability
                    && let Some((id, rows)) = &this.live.review.checked
                    && *id == uid
                    && let Some(nz_uid) = NonZeroU32::new(uid)
                {
                    let patches: Result<Vec<FieldPatch>, _> = rows
                        .iter()
                        .map(|row| {
                            let old = row.original.ok_or(
                                managerhub_fm_live::writer::WriteError::UnsupportedField(
                                    row.key.clone(),
                                ),
                            )?;
                            FieldPatch::new(LiveField::from_draft_key(&row.key)?, old, row.draft)
                        })
                        .collect();
                    this.live.review.reviewed = patches
                        .and_then(|list| DraftPatchSet::new(nz_uid, list))
                        .and_then(|draft| draft.review_against(current))
                        .ok();
                }
                let ready = this.live.review.reviewed.is_some();
                if should_auto_confirm_quick_apply(
                    quick_apply_requested && this.live.review.quick_apply,
                    unchanged,
                    valid_ability,
                    ready,
                ) {
                    this.confirm_live_apply(cx);
                    return;
                }
                let scope = if let Some((before, next)) = passing {
                    let latest = observed(&fresh, "passing").and_then(|v| u8::try_from(v).ok());
                    match check_passing(before, next, latest) {
                        Check::Changed(v) => format!(
                            "{} {before} → {next} · FM {v}",
                            this.t("Passing", "Chuyền bóng")
                        ),
                        Check::Matched => {
                            format!("{} {before} → {next}", this.t("Passing", "Chuyền bóng"))
                        }
                        Check::Invalid => this
                            .t("Invalid Passing data", "Chỉ số Chuyền bóng không hợp lệ")
                            .into(),
                    }
                } else {
                    format!("{count} {}", this.t("edits", "thay đổi"))
                };
                let tail = if ready {
                    this.t(
                        "Ready to confirm live apply.",
                        "Sẵn sàng xác nhận ghi vào game.",
                    )
                } else {
                    this.t("No write performed.", "Chưa ghi vào game.")
                };
                this.live.apply_notice = Some(format!("UID {uid} · {scope} · {status} {tail}"));
            });
        })
        .detach();
    }
}
