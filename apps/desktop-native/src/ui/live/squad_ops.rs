//! Practical 1-click Live Squad Operations:
//! - Background projection of the active club squad table (Cond%, Sharp%, Morale, CA/PA, Value, Pos, Age)
//! - 1-click Heal & Inspire Whole Squad (100% Condition, 100% Sharpness, 0 Jadedness, 20 Morale)
//! - 1-click Heal Single Player directly from the squad table
//! - 1-click bit-exact Batch Undo restoring every modified player's original raw bytes.
use super::*;
use crate::live_review::model_key;
use managerhub_fm_live::{
    PlayerFields,
    writer::{CompensationReceipt, DraftPatchSet, FieldPatch, LiveField},
};
use std::{collections::BTreeMap, num::NonZeroU32};

pub(in crate::ui::live) use super::staff_bulk_ops::{
    StaffBulkOp, build_staff_model_pro_patches, build_staff_peak_patches,
};

const MAX_SQUAD_BATCH_PLAYERS: usize = 80;
const MAX_SQUAD_CACHE_PLAYERS: usize = 150;

impl AppView {
    /// Lazily fetches `PlayerFields::ALL` + Best Role for the ENTIRE active club squad
    /// (up to 100 players, ~35ms) identically for BOTH `Personal → My Squad` AND any club
    /// opened in `Clubs → Squad`, enabling whole-squad `GK ↔ ST` sorting, Best Role display,
    /// Condition/Sharpness/Morale, CA/PA, Value, and 1-click Live Heal.
    pub(in crate::ui) fn sync_personal_squad_cache(&mut self, cx: &mut Context<Self>) {
        let on_club_squad =
            self.live.object == LiveObject::Club && self.live.club_tab == ClubTab::LinkedPlayers;
        let on_personal_squad = self.live.matchday_hud
            || (self.live.object == LiveObject::Personal
                && self.live.personal_tab == personal::PersonalTab::MySquad);
        if (!on_club_squad && !on_personal_squad) || self.live.squad_cache_loading {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }
        let roster = obs.roster();
        let club_uid = if on_club_squad {
            self.live
                .club_selected
                .filter(|&uid| roster.clubs().club(uid).is_some())
        } else {
            let humans = roster.human_managers();
            let active_idx = self
                .live
                .personal_manager_index
                .min(humans.len().saturating_sub(1));
            let detected_club_uid = humans
                .get(active_idx)
                .and_then(|h| h.club())
                .map(|c| c.club().uid());
            self.live
                .personal_club_override
                .or(detected_club_uid)
                .filter(|&uid| roster.clubs().club(uid).is_some())
        };
        let Some(club_uid) = club_uid else {
            return;
        };
        let key = (obs.ticket().generation(), club_uid);
        if self.live.squad_cache_key == Some(key) {
            return;
        }
        let Some(club) = roster.clubs().club(club_uid) else {
            return;
        };
        let uids: Vec<u32> = club
            .player_uids()
            .iter()
            .copied()
            .take(MAX_SQUAD_CACHE_PLAYERS)
            .collect();
        if uids.is_empty() {
            self.live.squad_cache.clear();
            self.live.squad_roles.clear();
            self.live.squad_cache_key = Some(key);
            return;
        }
        let Some(query) = obs.prepare_players(&uids, PlayerFields::ALL) else {
            return;
        };
        let obs_clone = (**obs).clone();
        self.live.squad_cache_loading = true;
        cx.spawn(async move |this, cx| {
            let cancel = AtomicBool::new(false);
            let result = cx
                .background_spawn(async move {
                    let proj = query.read(&cancel)?;
                    let roster = obs_clone.roster();
                    let mut roles_map = BTreeMap::new();
                    for row in proj.rows() {
                        let best_pos = roster
                            .familiarity_for(row)
                            .and_then(|iter| iter.max_by_key(|(_, v)| *v))
                            .map(|(d, _)| d.native_code().to_owned());
                        if let Some(pos) = best_pos {
                            let mut attr_map: BTreeMap<&str, u8> = BTreeMap::new();
                            if let Some(ratings) = roster.ratings_for(row) {
                                for (def, val) in ratings {
                                    attr_map.insert(model_key(def.key()), val);
                                }
                            }
                            let (_, duty_label, _) =
                                scout_table::best_role_for_position(&pos, &attr_map);
                            if !duty_label.is_empty() {
                                roles_map.insert(row.uid(), duty_label);
                            }
                        }
                    }
                    Ok::<(managerhub_fm_live::PlayerProjection, BTreeMap<u32, String>), LiveError>(
                        (proj, roles_map),
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.live.squad_cache_loading = false;
                if let Ok((proj, roles_map)) = result {
                    this.live.squad_cache.clear();
                    for row in proj.rows() {
                        this.live.squad_cache.insert(row.uid(), row.clone());
                    }
                    this.live.squad_roles = roles_map;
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
        if !self.require_live_write_license(cx) {
            return;
        }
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
                            this.live.audit_log.push_player_batch(
                                format!("{count} {}", this.t("players", "cầu thủ")),
                                format!("Renew +{years}Y ({count} players)"),
                                receipts.clone(),
                            );
                            this.live.batch_receipts = receipts;
                        }
                        this.live.apply_notice = Some(if failed == 0 {
                            format!(
                                "✓ {} {count} {} (+{years}y, {skipped} {}) — {}",
                                this.t(
                                    "Live in FM2013 · Extended contracts for",
                                    "Đã ghi thẳng vào FM2013 · Gia hạn HĐ cho"
                                ),
                                this.t("player(s)", "cầu thủ"),
                                this.t("skipped", "bỏ qua"),
                                this.t(
                                    "No Ctrl+S needed · Save Game in FM2013 to keep on disk.",
                                    "Không cần Ctrl+S · Lưu game trong FM2013 để giữ xuống đĩa."
                                )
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

    /// 1-click Live Injury-Only Heal (clears `PrimaryInjuryMinDays` & `PrimaryInjuryExtraDays` to 0
    /// via CAS + Readback + History while leaving Condition, Sharpness, Jadedness, and Morale untouched).
    pub(super) fn heal_player_injury_only_live(&mut self, uid: u32, cx: &mut Context<Self>) {
        if !self.require_live_write_license(cx) || self.busy {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }
        let target_name = obs
            .roster()
            .player(uid)
            .map(|p| p.name().to_owned())
            .unwrap_or_else(|| format!("#{uid}"));
        let obs_clone = (**obs).clone();
        self.busy = true;
        self.live.apply_notice = Some(
            self.t(
                "Clearing injury days in FM2013 (fitness & morale untouched)…",
                "Đang xóa ngày chấn thương trong FM2013 (giữ nguyên thể lực & tinh thần)…",
            )
            .to_owned(),
        );
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_spawn(async move {
                    let cancel = AtomicBool::new(false);
                    let proj = obs_clone
                        .prepare_players(&[uid], PlayerFields::ALL)
                        .ok_or_else(|| "Observation expired or unavailable".to_owned())?
                        .read(&cancel)
                        .map_err(|e| format!("{e:?}"))?;
                    let Some(row) = proj.rows().first() else {
                        return Err("Player not found in live session".to_owned());
                    };
                    let mut patches = Vec::new();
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
                        return Ok(None);
                    }
                    let nz_uid = NonZeroU32::new(uid).ok_or_else(|| "Invalid UID".to_owned())?;
                    let report = DraftPatchSet::new(nz_uid, patches)
                        .and_then(|d| d.review_against(&obs_clone))
                        .and_then(|r| r.confirm(true))
                        .and_then(|c| obs_clone.apply_patches(&c, &cancel))
                        .map_err(|e| format!("{e:?}"))?;
                    if report.is_complete() {
                        Ok(report.compensation_receipt())
                    } else {
                        Err("Injury days CAS write incomplete".to_owned())
                    }
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.live.squad_cache_key = None;
                this.live.queries.clear();
                match outcome {
                    Ok(Some(receipt)) => {
                        this.live
                            .audit_log
                            .push_player(target_name.clone(), receipt);
                        this.live.apply_notice = Some(format!(
                            "✓ {} {target_name} ({}) — {}",
                            this.t(
                                "Live in FM2013 · Cleared injury days for",
                                "Đã ghi thẳng vào FM2013 · Đã xóa ngày chấn thương cho"
                            ),
                            this.t(
                                "Condition & Morale untouched",
                                "giữ nguyên Thể lực & Tinh thần"
                            ),
                            this.t(
                                "No Ctrl+S needed · Clears on next game day.",
                                "Không cần Ctrl+S · Khỏi hoàn toàn vào ngày game tới."
                            )
                        ));
                    }
                    Ok(None) => {
                        this.live.apply_notice = Some(
                            this.t(
                                "✓ Player already has 0 active injury days in FM2013.",
                                "✓ Cầu thủ đã có 0 ngày chấn thương trong FM2013.",
                            )
                            .to_owned(),
                        );
                    }
                    Err(err) => {
                        this.live.apply_notice = Some(format!(
                            "{}: {err}",
                            this.t("Heal injury failed", "Chữa chấn thương thất bại")
                        ));
                    }
                }
                this.live.assistant.invalidate();
                this.sync_live_queries(cx);
                this.sync_personal_squad_cache(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// 1-click Live Ban Removal (shrinks `std::vector<PlayerBan*>::end = begin` via CAS +
    /// Readback + `History` bit-exact Undo, preserving heap `begin` & `capacity` untouched).
    pub(super) fn remove_player_bans_live(&mut self, uid: u32, cx: &mut Context<Self>) {
        if !self.require_live_write_license(cx) || self.busy {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }
        let target_name = obs
            .roster()
            .player(uid)
            .map(|p| p.name().to_owned())
            .unwrap_or_else(|| format!("#{uid}"));
        let obs_clone = (**obs).clone();
        self.busy = true;
        self.live.apply_notice = Some(
            self.t(
                "Removing active suspensions live in FM2013…",
                "Đang xóa thẻ phạt / treo giò trực tiếp trong FM2013…",
            )
            .to_owned(),
        );
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_spawn(async move {
                    let cancel = AtomicBool::new(false);
                    let proj = obs_clone
                        .prepare_players(&[uid], PlayerFields::ALL)
                        .ok_or_else(|| "Observation expired or unavailable".to_owned())?
                        .read(&cancel)
                        .map_err(|e| format!("{e:?}"))?;
                    let Some(row) = proj.rows().first() else {
                        return Err("Player not found in live session".to_owned());
                    };
                    let ban_count = row
                        .editor_values()
                        .and_then(|ev| ev.dynamic())
                        .map_or(0, |d| d.ban_count);
                    if ban_count == 0 {
                        return Ok(None);
                    }
                    let nz_uid = NonZeroU32::new(uid).ok_or_else(|| "Invalid UID".to_owned())?;
                    let patch = FieldPatch::new(LiveField::ActiveBanCount, i32::from(ban_count), 0)
                        .map_err(|e| format!("{e}"))?;
                    let report = DraftPatchSet::new(nz_uid, vec![patch])
                        .and_then(|d| d.review_against(&obs_clone))
                        .and_then(|r| r.confirm(true))
                        .and_then(|c| obs_clone.apply_patches(&c, &cancel))
                        .map_err(|e| format!("{e}"))?;
                    if report.is_complete() {
                        Ok(report.compensation_receipt())
                    } else {
                        Err("Active ban removal CAS write incomplete".to_owned())
                    }
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.live.squad_cache_key = None;
                this.live.queries.clear();
                match outcome {
                    Ok(Some(receipt)) => {
                        this.live
                            .audit_log
                            .push_player(target_name.clone(), receipt);
                        this.live.apply_notice = Some(format!(
                            "✓ {} {target_name} — {}",
                            this.t(
                                "Live in FM2013 · Cleared active bans for",
                                "Đã ghi thẳng vào FM2013 · Đã xóa treo giò cho"
                            ),
                            this.t(
                                "No Ctrl+S needed · 1-click Undo available in History.",
                                "Không cần Ctrl+S · Có sẵn Hoàn tác 1 chạm trong Lịch sử."
                            )
                        ));
                    }
                    Ok(None) => {
                        this.live.apply_notice = Some(
                            this.t(
                                "✓ Player already has 0 active bans in FM2013.",
                                "✓ Cầu thủ hiện không có thẻ phạt/treo giò nào trong FM2013.",
                            )
                            .to_owned(),
                        );
                    }
                    Err(err) => {
                        this.live.apply_notice = Some(format!(
                            "{}: {err}",
                            this.t("Remove bans failed", "Xóa treo giò thất bại")
                        ));
                    }
                }
                this.live.assistant.invalidate();
                this.sync_live_queries(cx);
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
        if !self.require_live_write_license(cx) {
            return;
        }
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
                this.live.queries.clear();
                match outcome {
                    Ok((receipts, already_peak, failed)) => {
                        let count = receipts.len();
                        if !receipts.is_empty() {
                            let label = if is_squad {
                                format!("{count} {}", this.t("squad players", "cầu thủ đội hình"))
                            } else {
                                format!("UID #{}", receipts[0].uid().get())
                            };
                            this.live.audit_log.push_player_batch(
                                label,
                                format!("Heal & Inspire 100% ({count} players)"),
                                receipts.clone(),
                            );
                            this.live.batch_receipts = receipts;
                        }
                        this.live.apply_notice = Some(if count == 0 && failed == 0 {
                            if is_squad {
                                this.t(
                                    "✓ Already synced in FM2013: every squad player is at 100% Condition, 100% Sharpness, 0 Jadedness & 20 Morale (no Save/Ctrl+S needed — use Save Game in FM2013 to save file).",
                                    "✓ Đã đồng bộ sẵn trong FM2013: toàn đội đã đạt 100% Thể lực, 100% Cảm giác bóng, 0 Mệt mỏi & Tinh thần 20 (không cần bấm Save/Ctrl+S — bấm Save Game trong FM2013 để lưu tệp).",
                                )
                                .to_owned()
                            } else {
                                this.t(
                                    "✓ Already synced in FM2013: player is at 100% fitness and 20/20 morale (no Save/Ctrl+S needed).",
                                    "✓ Đã đồng bộ sẵn trong FM2013: cầu thủ đã đạt 100% thể lực & tinh thần 20/20 (không cần bấm Save/Ctrl+S).",
                                )
                                .to_owned()
                            }
                        } else if failed == 0 {
                            format!(
                                "✓ {} {count} {} ({already_peak} {}) — {}",
                                this.t("Live in FM2013 · Healed & Inspired", "Đã ghi thẳng vào FM2013 · Hồi 100% cho"),
                                this.t("player(s)", "cầu thủ"),
                                this.t("already at peak", "đã đạt đỉnh sẵn"),
                                this.t(
                                    "No Ctrl+S needed · Save Game in FM2013 to keep on disk.",
                                    "Không cần Ctrl+S · Lưu game trong FM2013 để giữ xuống đĩa."
                                )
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
                this.sync_live_queries(cx);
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
                this.live.queries.clear();
                this.live.apply_notice = Some(if failed == 0 {
                    format!(
                        "✓ {} {restored}/{total} {}.",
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
                this.sync_live_queries(cx);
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
