//! Live CAS-verified bulk operations for FM2013 Staff records (`Peak CA = PA`,
//! `Model Professional`, `Renew +3Y`) with per-staff `History` receipts.

use super::squad_ops::compute_extended_expiry_i32;
use super::*;
use managerhub_fm_live::{
    StaffAbilityAndRatings,
    writer::{
        PersonalityField,
        entity_writer::{
            EntityField, EntityFieldPatch, EntityPatchBatch, EntityTarget, StaffField,
        },
    },
};
use std::num::NonZeroU32;

const MAX_STAFF_BATCH: usize = 50;

/// Supported bulk & quick-action live operations for Staff.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui::live) enum StaffBulkOp {
    PeakCaToPa,
    ModelProfessional,
    Renew3Y,
    Full20ForRole,
    All18To20,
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
    /// Applies a live CAS-verified bulk operation (`Peak CA=PA`, `Model Professional`, `Renew +3Y`)
    /// to up to 50 selected Staff records and pushes each receipt into the session `History` stack.
    pub(in crate::ui::live) fn apply_bulk_staff_live_op(
        &mut self,
        mut staff_uids: Vec<u32>,
        op: StaffBulkOp,
        cx: &mut Context<Self>,
    ) {
        if !self.require_live_write_license(cx) {
            return;
        }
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
                    "Applying Staff Peak CA = PA live to FM…",
                    "Đang nâng CA = PA cho nhân sự trực tiếp vào FM…",
                ),
                StaffBulkOp::ModelProfessional => self.t(
                    "Applying Model Professional personality to Staff live…",
                    "Đang áp dụng tính cách Chuyên nghiệp mẫu mực cho nhân sự…",
                ),
                StaffBulkOp::Renew3Y => self.t(
                    "Extending Staff contracts +3 years live in FM…",
                    "Đang gia hạn hợp đồng nhân sự +3 năm trực tiếp trong FM…",
                ),
                StaffBulkOp::Full20ForRole => self.t(
                    "Applying Full 20 for Role to Staff live in FM…",
                    "Đang áp dụng Full 20 theo vai trò trực tiếp vào FM…",
                ),
                StaffBulkOp::All18To20 => self.t(
                    "Applying All 18 → 20/20 to Staff live in FM…",
                    "Đang nâng tất cả 18 chỉ số → 20/20 trực tiếp vào FM…",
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
                    let mut first_err: Option<String> = None;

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
                            StaffBulkOp::Full20ForRole => facet
                                .ability_and_ratings()
                                .map(|sa| {
                                    let role =
                                        super::staff::presets_tab::infer_staff_preset_role(
                                            facet, &sa,
                                        );
                                    super::staff::presets_tab::build_staff_role_full_20_patches(
                                        role,
                                        &sa,
                                        facet.personality().as_ref(),
                                        facet.roles().as_ref(),
                                    )
                                })
                                .unwrap_or_default(),
                            StaffBulkOp::All18To20 => facet
                                .ability_and_ratings()
                                .map(|sa| {
                                    super::staff::presets_tab::build_staff_all_20_patches(&sa)
                                })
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
                            StaffBulkOp::Full20ForRole => {
                                format!("Full 20 Role ({} fields)", patches.len())
                            }
                            StaffBulkOp::All18To20 => {
                                format!("All 18 → 20/20 ({} fields)", patches.len())
                            }
                        };
                        let target = EntityTarget::Staff(nz_uid);
                        let name = facet.name().to_owned();
                        match EntityPatchBatch::confirm(generation, target, patches, true)
                            .and_then(|b| obs_clone.apply_entity_patches(&b, &cancel))
                        {
                            Ok(report) => applied_entries.push((name, summary, report.receipt)),
                            Err(e) => {
                                if first_err.is_none() {
                                    first_err = Some(format!("{e:?}"));
                                }
                                failed += 1;
                            }
                        }
                    }
                    (applied_entries, skipped, failed, first_err)
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                let (entries, skipped, failed, first_err) = outcome;
                let applied = entries.len();
                for (name, summary, receipt) in entries {
                    this.live.audit_log.push_entity(name, summary, receipt);
                }
                this.live.apply_notice = Some(if failed == 0 {
                    format!(
                        "✓ {} {applied} {} ({skipped} {}).",
                        this.t(
                            "Live in FM2013 · Updated",
                            "Đã ghi thẳng vào FM2013 · Cập nhật"
                        ),
                        this.t(
                            "staff (Undo ready in History · Save Game in FM2013 to keep on disk)",
                            "nhân sự (Hoàn tác trong Lịch sử · Bấm Save Game trong FM2013 để lưu tệp)"
                        ),
                        this.t("already optimal/skipped", "đã tối ưu/bỏ qua")
                    )
                } else {
                    let detail = first_err
                        .as_deref()
                        .map(|e| format!(" — {e}"))
                        .unwrap_or_default();
                    format!(
                        "{} {applied}, {} {failed}, {} {skipped}.{detail}",
                        this.t("Updated staff live:", "Đã ghi nhân sự:"),
                        this.t("failed:", "lỗi:"),
                        this.t("skipped:", "bỏ qua:")
                    )
                });
                this.live.assistant.invalidate();
                this.ensure_assistant_report(cx);
                if applied > 0
                    && let Some(Admission::Observed(obs)) = &this.live_admission
                {
                    let ticket = obs.ticket().clone();
                    this.start(Request::RefreshLive(ticket), cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::build_staff_peak_patches;
    use managerhub_fm_live::StaffAbilityAndRatings;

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
        assert_eq!(patches[0].expected_old(), 120);
        assert_eq!(patches[0].proposed_new(), 160);
        assert!(
            patches
                .iter()
                .all(|p| p.expected_old() >= 12 || p.proposed_new() == 160)
        );
    }
}
