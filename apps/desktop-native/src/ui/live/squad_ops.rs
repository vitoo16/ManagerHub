//! Practical 1-click Live Squad Operations:
//! - Background projection of the active club squad table (Cond%, Sharp%, Morale, CA/PA, Value, Pos, Age)
//! - 1-click Heal & Inspire Whole Squad (100% Condition, 100% Sharpness, 0 Jadedness, 20 Morale)
//! - 1-click Heal Single Player directly from the squad table
//! - 1-click bit-exact Batch Undo restoring every modified player's original raw bytes.
use super::*;
use managerhub_fm_live::{
    PlayerFields,
    writer::{CompensationReceipt, DraftPatchSet, FieldPatch, LiveField},
};
use std::num::NonZeroU32;

const MAX_SQUAD_BATCH_PLAYERS: usize = 80;

impl AppView {
    /// Lazily fetches `PlayerFields::ALL` for the visible My Squad page (~25 players, ~20ms)
    /// so the squad table shows real Condition %, Sharpness %, Morale, CA/PA, Value, and Squad #.
    pub(in crate::ui) fn sync_personal_squad_cache(&mut self, cx: &mut Context<Self>) {
        let needs_squad = self.live.matchday_hud
            || (self.live.object == LiveObject::Personal
                && self.live.personal_tab == personal::PersonalTab::MySquad);
        if !needs_squad || self.live.squad_cache_loading {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }
        let roster = obs.roster();
        let humans = roster.human_managers();
        let active_idx = self
            .live
            .personal_manager_index
            .min(humans.len().saturating_sub(1));
        let detected_club_uid = humans
            .get(active_idx)
            .and_then(|h| h.club())
            .map(|c| c.club().uid());
        let Some(club_uid) = self
            .live
            .personal_club_override
            .or(detected_club_uid)
            .filter(|&uid| roster.clubs().club(uid).is_some())
        else {
            return;
        };
        let key = (
            obs.ticket().generation(),
            club_uid,
            self.live.personal_squad_offset,
        );
        if self.live.squad_cache_key == Some(key) {
            return;
        }
        let Some(page) =
            roster.club_players(club_uid, self.live.personal_squad_offset, LIVE_PAGE_SIZE)
        else {
            return;
        };
        let uids: Vec<u32> = page.rows.iter().map(|p| p.uid()).collect();
        if uids.is_empty() {
            self.live.squad_cache_key = Some(key);
            return;
        }
        let Some(query) = obs.prepare_players(&uids, PlayerFields::ALL) else {
            return;
        };
        self.live.squad_cache_loading = true;
        cx.spawn(async move |this, cx| {
            let cancel = AtomicBool::new(false);
            let result = cx
                .background_spawn(async move { query.read(&cancel) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.live.squad_cache_loading = false;
                if let Ok(proj) = result {
                    this.live.squad_cache.clear();
                    for row in proj.rows() {
                        this.live.squad_cache.insert(row.uid(), row.clone());
                    }
                    this.live.squad_cache_key = Some(key);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// 1-click Live Heal & Inspire for a single player directly from the Squad Table.
    pub(super) fn heal_single_player_live(&mut self, uid: u32, cx: &mut Context<Self>) {
        self.run_live_heal_batch(vec![uid], false, cx);
    }

    /// 1-click Live Heal & Inspire for a selected list of players (bounded to 80 players).
    pub(super) fn heal_players_batch_live(&mut self, mut uids: Vec<u32>, cx: &mut Context<Self>) {
        uids.truncate(MAX_SQUAD_BATCH_PLAYERS);
        if uids.is_empty() {
            return;
        }
        self.run_live_heal_batch(uids, true, cx);
    }

    /// 1-click Live Contract Renewal (+N years) for a selected list of players with Batch Undo.
    pub(super) fn renew_players_contracts_live(
        &mut self,
        mut uids: Vec<u32>,
        years: i32,
        cx: &mut Context<Self>,
    ) {
        uids.truncate(MAX_SQUAD_BATCH_PLAYERS);
        if self.busy || uids.is_empty() {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }
        let obs_clone = (**obs).clone();
        self.busy = true;
        self.live.apply_notice = Some(format!(
            "{} (+{years}y)…",
            self.t(
                "Extending selected contracts live in FM2013",
                "Đang gia hạn hợp đồng trực tiếp trong FM2013"
            )
        ));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_spawn(async move {
                    let cancel = AtomicBool::new(false);
                    let proj = obs_clone
                        .prepare_players(&uids, PlayerFields::ALL)
                        .ok_or_else(|| "Observation expired or unavailable".to_owned())?
                        .read(&cancel)
                        .map_err(|e| format!("{e:?}"))?;
                    let mut receipts: Vec<CompensationReceipt> = Vec::new();
                    let mut skipped = 0usize;
                    let mut failed = 0usize;
                    for row in proj.rows() {
                        let Some(expiry) = row.editor_values().and_then(|ev| {
                            let ContractObservation::Observed(rows) = ev.contracts() else {
                                return None;
                            };
                            rows.first().and_then(|c| c.expiry_date())
                        }) else {
                            skipped += 1;
                            continue;
                        };
                        let Some((old_i32, new_i32)) = compute_extended_expiry_i32(expiry, years)
                        else {
                            skipped += 1;
                            continue;
                        };
                        let Some(nz_uid) = NonZeroU32::new(row.uid()) else {
                            continue;
                        };
                        let applied =
                            FieldPatch::new(LiveField::ContractExpiryDate, old_i32, new_i32)
                                .and_then(|p| DraftPatchSet::new(nz_uid, vec![p]))
                                .and_then(|d| d.review_against(&obs_clone))
                                .and_then(|r| r.confirm(true))
                                .and_then(|c| obs_clone.apply_patches(&c, &cancel));
                        match applied {
                            Ok(report) if report.is_complete() => {
                                if let Some(receipt) = report.compensation_receipt() {
                                    receipts.push(receipt);
                                }
                            }
                            _ => failed += 1,
                        }
                    }
                    Ok::<(Vec<CompensationReceipt>, usize, usize), String>((
                        receipts, skipped, failed,
                    ))
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.live.squad_cache_key = None;
                this.live.queries.clear();
                match outcome {
                    Ok((receipts, skipped, failed)) => {
                        let count = receipts.len();
                        if !receipts.is_empty() {
                            this.live.batch_receipts = receipts;
                        }
                        this.live.apply_notice = Some(if failed == 0 {
                            format!(
                                "{} {count} {} (+{years}y, {skipped} {}).",
                                this.t("Extended contracts for", "Đã gia hạn hợp đồng cho"),
                                this.t(
                                    "player(s) live in FM2013",
                                    "cầu thủ trực tiếp trong FM2013"
                                ),
                                this.t("skipped", "bỏ qua")
                            )
                        } else {
                            format!(
                                "{} {count}, {} {failed}.",
                                this.t("Renewed live:", "Đã gia hạn:"),
                                this.t("failed:", "lỗi:")
                            )
                        });
                    }
                    Err(err) => {
                        this.live.apply_notice = Some(format!(
                            "{}: {err}",
                            this.t("Bulk contract renewal failed", "Gia hạn hàng loạt thất bại")
                        ));
                    }
                }
                this.live.assistant.invalidate();
                this.ensure_assistant_report(cx);
                this.sync_personal_squad_cache(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// 1-click Live Heal & Inspire for the entire active club squad (bounded to 80 players).
    pub(super) fn heal_and_inspire_whole_squad(&mut self, club_uid: u32, cx: &mut Context<Self>) {
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let uids: Vec<u32> = obs
            .roster()
            .players()
            .iter()
            .filter(|p| p.club().is_some_and(|c| c.club().uid() == club_uid))
            .take(MAX_SQUAD_BATCH_PLAYERS)
            .map(|p| p.uid())
            .collect();
        if uids.is_empty() {
            return;
        }
        self.run_live_heal_batch(uids, true, cx);
    }

    fn run_live_heal_batch(&mut self, uids: Vec<u32>, is_squad: bool, cx: &mut Context<Self>) {
        if self.busy || uids.is_empty() {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }
        let obs_clone = (**obs).clone();
        self.busy = true;
        self.live.apply_notice = Some(
            self.t(
                "Applying Heal & Inspire 100% live to FM2013…",
                "Đang hồi 100% thể lực & tinh thần trực tiếp vào FM2013…",
            )
            .to_owned(),
        );
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_spawn(async move {
                    let cancel = AtomicBool::new(false);
                    let proj = obs_clone
                        .prepare_players(&uids, PlayerFields::ALL)
                        .ok_or_else(|| "Observation expired or unavailable".to_owned())?
                        .read(&cancel)
                        .map_err(|e| format!("{e:?}"))?;
                    let mut receipts: Vec<CompensationReceipt> = Vec::new();
                    let mut already_peak = 0usize;
                    let mut failed = 0usize;
                    for row in proj.rows() {
                        let Some(dyn_state) = row.editor_values().and_then(|e| e.dynamic()) else {
                            continue;
                        };
                        let mut patches = Vec::new();
                        if dyn_state.condition_x100 != 10_000
                            && let Ok(p) = FieldPatch::new(
                                LiveField::Condition,
                                i32::from(dyn_state.condition_x100),
                                10_000,
                            )
                        {
                            patches.push(p);
                        }
                        if dyn_state.match_sharpness_x100 != 10_000
                            && let Ok(p) = FieldPatch::new(
                                LiveField::MatchSharpness,
                                i32::from(dyn_state.match_sharpness_x100),
                                10_000,
                            )
                        {
                            patches.push(p);
                        }
                        if dyn_state.jadedness != 0
                            && let Ok(p) = FieldPatch::new(
                                LiveField::Jadedness,
                                i32::from(dyn_state.jadedness),
                                0,
                            )
                        {
                            patches.push(p);
                        }
                        if dyn_state.morale != 20
                            && let Ok(p) =
                                FieldPatch::new(LiveField::Morale, i32::from(dyn_state.morale), 20)
                        {
                            patches.push(p);
                        }
                        if let Some(inj) = row
                            .editor_values()
                            .and_then(|ev| ev.active_injuries().first())
                        {
                            if inj.minimum_days > 0
                                && let Ok(p) = FieldPatch::new(
                                    LiveField::PrimaryInjuryMinDays,
                                    i32::from(inj.minimum_days),
                                    0,
                                )
                            {
                                patches.push(p);
                            }
                            if inj.extra_days > 0
                                && let Ok(p) = FieldPatch::new(
                                    LiveField::PrimaryInjuryExtraDays,
                                    i32::from(inj.extra_days),
                                    0,
                                )
                            {
                                patches.push(p);
                            }
                        }
                        if patches.is_empty() {
                            already_peak += 1;
                            continue;
                        }
                        let Some(nz_uid) = NonZeroU32::new(row.uid()) else {
                            continue;
                        };
                        let applied = DraftPatchSet::new(nz_uid, patches)
                            .and_then(|d| d.review_against(&obs_clone))
                            .and_then(|r| r.confirm(true))
                            .and_then(|c| obs_clone.apply_patches(&c, &cancel));
                        match applied {
                            Ok(report) if report.is_complete() => {
                                if let Some(receipt) = report.compensation_receipt() {
                                    receipts.push(receipt);
                                }
                            }
                            _ => failed += 1,
                        }
                    }
                    Ok::<(Vec<CompensationReceipt>, usize, usize), String>((
                        receipts,
                        already_peak,
                        failed,
                    ))
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.live.squad_cache_key = None;
                match outcome {
                    Ok((receipts, already_peak, failed)) => {
                        let count = receipts.len();
                        if !receipts.is_empty() {
                            this.live.batch_receipts = receipts;
                        }
                        this.live.apply_notice = Some(if count == 0 && failed == 0 {
                            if is_squad {
                                this.t(
                                    "Every squad player is already at 100% Condition, 100% Sharpness, 0 Jadedness, and 20 Morale.",
                                    "Toàn đội đã ở mức 100% Thể lực, 100% Cảm giác bóng, 0 Mệt mỏi và Tinh thần 20.",
                                )
                                .to_owned()
                            } else {
                                this.t(
                                    "Player is already at peak fitness and morale.",
                                    "Cầu thủ đã đạt 100% thể lực & tinh thần tối đa.",
                                )
                                .to_owned()
                            }
                        } else if failed == 0 {
                            format!(
                                "{} {count} {} ({already_peak} {}).",
                                this.t("Healed & Inspired", "Đã hồi 100% thể lực & tinh thần cho"),
                                this.t("player(s) live in FM2013", "cầu thủ trực tiếp trong FM2013"),
                                this.t("already at peak", "đã đạt đỉnh sẵn")
                            )
                        } else {
                            format!(
                                "{} {count}, {} {failed}.",
                                this.t("Updated live:", "Đã ghi live:"),
                                this.t("skipped/failed:", "bỏ qua/lỗi:")
                            )
                        });
                    }
                    Err(err) => {
                        this.live.apply_notice = Some(format!(
                            "{}: {err}",
                            this.t("Live squad action failed", "Thao tác đội hình thất bại")
                        ));
                    }
                }
                this.live.assistant.invalidate();
                this.ensure_assistant_report(cx);
                this.sync_personal_squad_cache(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// 1-click bit-exact rollback of the last Heal & Inspire squad/player batch.
    pub(super) fn undo_live_squad_batch(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.live.batch_receipts.is_empty() {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let obs_clone = (**obs).clone();
        let receipts = std::mem::take(&mut self.live.batch_receipts);
        let total = receipts.len();
        self.busy = true;
        self.live.apply_notice = Some(
            self.t(
                "Restoring original squad fitness & morale bytes…",
                "Đang hoàn tác nguyên byte thể lực & tinh thần gốc…",
            )
            .to_owned(),
        );
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (restored, failed) = cx
                .background_spawn(async move {
                    let cancel = AtomicBool::new(false);
                    let mut restored = 0usize;
                    let mut failed = 0usize;
                    for receipt in receipts.into_iter().rev() {
                        match obs_clone.compensate_patches(&receipt, &cancel) {
                            Ok(rep) if rep.is_complete() => restored += 1,
                            _ => failed += 1,
                        }
                    }
                    (restored, failed)
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.live.squad_cache_key = None;
                this.live.apply_notice = Some(if failed == 0 {
                    format!(
                        "{} {restored}/{total} {}.",
                        this.t(
                            "Restored exact pre-write bytes for",
                            "Đã hoàn tác nguyên byte gốc cho"
                        ),
                        this.t("player(s)", "cầu thủ")
                    )
                } else {
                    format!(
                        "{} {restored}/{total} ({} {failed}).",
                        this.t("Partially restored", "Đã hoàn tác một phần"),
                        this.t("failed", "lỗi")
                    )
                });
                this.sync_personal_squad_cache(cx);
                cx.notify();
            });
        })
        .detach();
    }
}

/// Computes `(old_yyyymmdd, new_yyyymmdd)` for extending a valid FM2013 contract expiry date
/// by `years`, rejecting 1900 sentinel dates and handling leap days safely.
pub(super) fn compute_extended_expiry_i32(expiry: NaiveDate, years: i32) -> Option<(i32, i32)> {
    if contract_date_is_unset(expiry) || years <= 0 {
        return None;
    }
    let months = u32::try_from(years).ok()?.checked_mul(12)?;
    let next = expiry.checked_add_months(chrono::Months::new(months))?;
    let to_i32 = |d: NaiveDate| d.year() * 10_000 + d.month() as i32 * 100 + d.day() as i32;
    Some((to_i32(expiry), to_i32(next)))
}

#[cfg(test)]
mod tests {
    use super::compute_extended_expiry_i32;
    use chrono::NaiveDate;

    #[test]
    fn extends_valid_contract_dates_and_rejects_1900_sentinel() {
        let sentinel = NaiveDate::from_ymd_opt(1900, 1, 1).unwrap();
        assert_eq!(compute_extended_expiry_i32(sentinel, 3), None);

        let d = NaiveDate::from_ymd_opt(2013, 6, 30).unwrap();
        assert_eq!(
            compute_extended_expiry_i32(d, 3),
            Some((20_130_630, 20_160_630))
        );

        // Leap day clamped safely to Feb 28 on non-leap target year
        let leap = NaiveDate::from_ymd_opt(2012, 2, 29).unwrap();
        assert_eq!(
            compute_extended_expiry_i32(leap, 3),
            Some((20_120_229, 20_150_228))
        );
    }
}
