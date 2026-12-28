//! Practical 1-click Live Squad Operations:
//! - Background projection of the active club squad table (Cond%, Sharp%, Morale, CA/PA, Value, Pos, Age)
//! - 1-click Heal & Inspire Whole Squad (100% Condition, 100% Sharpness, 0 Jadedness, 20 Morale)
//! - 1-click Heal Single Player directly from the squad table
//! - 1-click bit-exact Batch Undo restoring every modified player's original raw bytes.
use super::*;
use crate::live_review::model_key;
use managerhub_fm_live::{
    PlayerFields, StaffAbilityAndRatings,
    writer::{
        CompensationReceipt, DraftPatchSet, FieldPatch, LiveField, PersonalityField,
        entity_writer::{
            EntityField, EntityFieldPatch, EntityPatchBatch, EntityTarget, StaffField,
        },
    },
};
use std::{collections::BTreeMap, num::NonZeroU32};

const MAX_SQUAD_BATCH_PLAYERS: usize = 80;
const MAX_SQUAD_CACHE_PLAYERS: usize = 100;
const MAX_STAFF_BATCH: usize = 50;

/// Supported bulk live operations for Staff (used in both Club → Staff and Global Staff Filter Table).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui::live) enum StaffBulkOp {
    PeakCaToPa,
    ModelProfessional,
    Renew3Y,
}

/// Computes realistic live Staff patches to raise `CA` to `PA` and proportionally boost
/// the staff member's core specialty attributes (respecting their existing archetype).
pub(in crate::ui::live) fn build_staff_peak_patches(
    sa: &StaffAbilityAndRatings,
) -> Vec<EntityFieldPatch> {
    let ca = i32::from(sa.current_ability);
    let pa = i32::from(sa.potential_ability);
    if !(1..=200).contains(&ca) || !(1..=200).contains(&pa) || ca >= pa {
        return Vec::new();
    }
    let mut patches = Vec::new();
    if let Ok(p) = EntityFieldPatch::new(EntityField::Staff(StaffField::CurrentAbility), ca, pa) {
        patches.push(p);
    }
    // Proportional headroom scaling across the staff's strongest specialty ratings.
    // ~10 CA points ≈ +1 rating point across core attributes, capped at +6 per attribute and max 20.
    let gap = pa - ca;
    let boost = ((gap + 7) / 10).clamp(1, 6);
    let mut ratings: [(StaffField, u8); 18] = [
        (StaffField::Attacking, sa.attacking),
        (StaffField::Defending, sa.defending),
        (StaffField::Fitness, sa.fitness),
        (StaffField::Goalkeepers, sa.goalkeepers),
        (StaffField::ManManagement, sa.man_management),
        (StaffField::Mental, sa.mental),
        (StaffField::PlayerCoaching, sa.player_coaching),
        (StaffField::Tactical, sa.tactical),
        (StaffField::Technical, sa.technical),
        (
            StaffField::WorkingWithYoungsters,
            sa.working_with_youngsters,
        ),
        (StaffField::Adaptability, sa.adaptability),
        (StaffField::Determination, sa.determination),
        (StaffField::JudgingPlayerAbility, sa.judging_player_ability),
        (
            StaffField::JudgingPlayerPotential,
            sa.judging_player_potential,
        ),
        (StaffField::LevelOfDiscipline, sa.level_of_discipline),
        (StaffField::Motivating, sa.motivating),
        (StaffField::Physiotherapy, sa.physiotherapy),
        (StaffField::TacticalKnowledge, sa.tactical_knowledge),
    ];
    ratings.sort_by_key(|a| std::cmp::Reverse(a.1));
    for (idx, (field, cur)) in ratings.into_iter().enumerate() {
        // Focus growth on core strengths (top 7 attributes or any already >= 12) so a Physio
        // stays a Physio and a GK Coach stays a GK Coach.
        if cur == 0 || cur >= 20 || (idx >= 7 && cur < 12) {
            continue;
        }
        let target = (i32::from(cur) + boost).min(20);
        if target > i32::from(cur)
            && let Ok(p) = EntityFieldPatch::new(EntityField::Staff(field), i32::from(cur), target)
        {
            patches.push(p);
        }
    }
    patches
}

/// Computes live `Model Professional` personality patches for a Staff member.
pub(in crate::ui::live) fn build_staff_model_pro_patches(
    p: &managerhub_fm_live::PersonalityAttributes,
) -> Vec<EntityFieldPatch> {
    let targets = [
        (PersonalityField::Professionalism, p.professionalism, 20),
        (PersonalityField::Pressure, p.pressure, 20),
        (PersonalityField::Ambition, p.ambition, 18),
        (PersonalityField::Loyalty, p.loyalty, 18),
        (PersonalityField::Sportsmanship, p.sportsmanship, 18),
        (PersonalityField::Temperament, p.temperament, 18),
        (PersonalityField::Controversy, p.controversy, 1),
    ];
    targets
        .into_iter()
        .filter_map(|(pf, cur, target)| {
            if i32::from(cur) == target {
                return None;
            }
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::Personality(pf)),
                i32::from(cur),
                target,
            )
            .ok()
        })
        .collect()
}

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

    /// Applies a live CAS-verified bulk operation (`Peak CA=PA`, `Model Professional`, `Renew +3Y`)
    /// to up to 50 selected Staff records and pushes each receipt into the session `History` stack.
    pub(in crate::ui::live) fn apply_bulk_staff_live_op(
        &mut self,
        mut staff_uids: Vec<u32>,
        op: StaffBulkOp,
        cx: &mut Context<Self>,
    ) {
        staff_uids.truncate(MAX_STAFF_BATCH);
        if self.busy || self.live.entity_editor.busy || staff_uids.is_empty() {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }
        let obs_clone = (**obs).clone();
        let generation = obs.ticket().generation();
        self.busy = true;
        self.live.apply_notice = Some(
            match op {
                StaffBulkOp::PeakCaToPa => self.t(
                    "Applying Staff Peak CA = PA live to FM2013…",
                    "Đang nâng CA = PA cho nhân sự trực tiếp vào FM2013…",
                ),
                StaffBulkOp::ModelProfessional => self.t(
                    "Applying Model Professional personality to Staff live…",
                    "Đang áp dụng tính cách Chuyên nghiệp mẫu mực cho nhân sự…",
                ),
                StaffBulkOp::Renew3Y => self.t(
                    "Extending Staff contracts +3 years live in FM2013…",
                    "Đang gia hạn hợp đồng nhân sự +3 năm trực tiếp trong FM2013…",
                ),
            }
            .to_owned(),
        );
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_spawn(async move {
                    let cancel = AtomicBool::new(false);
                    let roster = obs_clone.roster();
                    let mut applied_entries: Vec<(
                        String,
                        String,
                        managerhub_fm_live::writer::entity_writer::EntityCompensationReceipt,
                    )> = Vec::new();
                    let mut skipped = 0usize;
                    let mut failed = 0usize;

                    for uid in staff_uids {
                        let Some(nz_uid) = NonZeroU32::new(uid) else {
                            skipped += 1;
                            continue;
                        };
                        let Some(facet) = roster.staff(uid) else {
                            skipped += 1;
                            continue;
                        };
                        let patches = match op {
                            StaffBulkOp::PeakCaToPa => facet
                                .ability_and_ratings()
                                .map(|sa| build_staff_peak_patches(&sa))
                                .unwrap_or_default(),
                            StaffBulkOp::ModelProfessional => facet
                                .personality()
                                .map(|p| build_staff_model_pro_patches(&p))
                                .unwrap_or_default(),
                            StaffBulkOp::Renew3Y => {
                                let expiry = facet.contracts().and_then(|c| {
                                    let ContractObservation::Observed(rows) = c else {
                                        return None;
                                    };
                                    rows.first().and_then(|r| r.expiry_date())
                                });
                                expiry
                                    .and_then(|d| compute_extended_expiry_i32(d, 3))
                                    .and_then(|(old_v, new_v)| {
                                        EntityFieldPatch::new(
                                            EntityField::Staff(StaffField::ContractExpiryDate),
                                            old_v,
                                            new_v,
                                        )
                                        .ok()
                                    })
                                    .into_iter()
                                    .collect()
                            }
                        };
                        if patches.is_empty() {
                            skipped += 1;
                            continue;
                        }
                        let summary = match op {
                            StaffBulkOp::PeakCaToPa => {
                                format!("Peak CA=PA ({} fields)", patches.len())
                            }
                            StaffBulkOp::ModelProfessional => {
                                format!("Model Professional ({} fields)", patches.len())
                            }
                            StaffBulkOp::Renew3Y => "Contract +3Y".to_owned(),
                        };
                        let target = EntityTarget::Staff(nz_uid);
                        let name = facet.name().to_owned();
                        match EntityPatchBatch::confirm(generation, target, patches, true)
                            .and_then(|b| obs_clone.apply_entity_patches(&b, &cancel))
                        {
                            Ok(report) => applied_entries.push((name, summary, report.receipt)),
                            Err(_) => failed += 1,
                        }
                    }
                    (applied_entries, skipped, failed)
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                let (entries, skipped, failed) = outcome;
                let applied = entries.len();
                for (name, summary, receipt) in entries {
                    this.live.audit_log.push_entity(name, summary, receipt);
                }
                this.live.apply_notice = Some(if failed == 0 {
                    format!(
                        "{} {applied} {} ({skipped} {}).",
                        this.t("Updated", "Đã ghi live cho"),
                        this.t(
                            "staff live in FM2013 (Undo ready in History)",
                            "nhân sự vào FM2013 (Có thể hoàn tác trong Lịch sử)"
                        ),
                        this.t("already optimal/skipped", "đã tối ưu/bỏ qua")
                    )
                } else {
                    format!(
                        "{} {applied}, {} {failed}, {} {skipped}.",
                        this.t("Updated staff live:", "Đã ghi nhân sự:"),
                        this.t("failed:", "lỗi:"),
                        this.t("skipped:", "bỏ qua:")
                    )
                });
                this.live.assistant.invalidate();
                this.ensure_assistant_report(cx);
                cx.notify();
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
    use super::{build_staff_peak_patches, compute_extended_expiry_i32};
    use chrono::NaiveDate;
    use managerhub_fm_live::StaffAbilityAndRatings;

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

    #[test]
    fn staff_peak_patches_raise_ca_and_specialty_ratings() {
        let sa = StaffAbilityAndRatings {
            current_ability: 120,
            potential_ability: 160,
            home_reputation: 4000,
            current_reputation: 4000,
            world_reputation: 3000,
            attacking: 15,
            defending: 7,
            fitness: 8,
            goalkeepers: 3,
            man_management: 13,
            mental: 14,
            player_coaching: 14,
            tactical: 15,
            technical: 16,
            working_with_youngsters: 13,
            adaptability: 11,
            determination: 14,
            judging_player_ability: 10,
            judging_player_potential: 10,
            level_of_discipline: 12,
            motivating: 13,
            physiotherapy: 2,
            tactical_knowledge: 14,
        };
        let patches = build_staff_peak_patches(&sa);
        assert!(!patches.is_empty());
        // First patch raises CA 120 -> 160
        assert_eq!(patches[0].expected_old(), 120);
        assert_eq!(patches[0].proposed_new(), 160);
        // Should not touch low unrelated attributes like Physiotherapy (2) or Goalkeepers (3)
        assert!(
            patches
                .iter()
                .all(|p| p.expected_old() >= 12 || p.proposed_new() == 160)
        );
    }
}
