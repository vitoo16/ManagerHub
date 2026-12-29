//! Universal Filter-to-Mass-Edit Engine for Live FM2013 Players (up to 100 players per batch).
//!
//! Powered directly by the Scout Table multi-select (`selected_uids`), executing every patch
//! through `DraftPatchSet → review_against → confirm(true) → apply_patches` (full CAS +
//! readback verification) and storing `Vec<CompensationReceipt>` into `live.batch_receipts`
//! so a single click on `Undo Squad Batch` reverts the entire mass edit bit-for-bit.

use super::direct_inputs::{NumericParseMode, parse_direct_number};
use super::squad_ops::compute_extended_expiry_i32;
use super::*;
use managerhub_fm_live::{
    PlayerFields,
    writer::{
        CompensationReceipt, DraftPatchSet, FieldPatch, HiddenField, LiveField, PersonalityField,
    },
};
use std::num::NonZeroU32;

pub(super) const MAX_MASS_EDIT_PLAYERS: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LiveMassAction {
    HealAndInspire,
    ModelProfessional,
    DeltaCa(i32),
    MatchCaToPa,
    SetCa(i32),
    SetPa(i32),
    SetWeeklyWage(i32),
    RenewYears(i32),
}

pub(super) struct MassEditInputs {
    pub(super) ca_input: Entity<InputState>,
    pub(super) pa_input: Entity<InputState>,
    pub(super) wage_input: Entity<InputState>,
    _subscriptions: Vec<gpui::Subscription>,
}

impl MassEditInputs {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let mut subs = Vec::with_capacity(3);
        let mut mk = |window: &mut Window, cx: &mut Context<AppView>| {
            let entity = cx.new(|cx| InputState::new(window, cx));
            subs.push(cx.subscribe(&entity, |_this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }));
            entity
        };
        Self {
            ca_input: mk(window, cx),
            pa_input: mk(window, cx),
            wage_input: mk(window, cx),
            _subscriptions: subs,
        }
    }

    pub(super) fn localize(
        &self,
        language: Language,
        window: &mut Window,
        cx: &mut Context<AppView>,
    ) {
        for (input, en, vi) in [
            (&self.ca_input, "CA 1–200", "CA 1–200"),
            (&self.pa_input, "PA 1–200", "PA 1–200"),
            (&self.wage_input, "Wage £/wk (e.g. 15k)", "Lương (vd 15k)"),
        ] {
            input.update(cx, |s, cx| {
                s.set_placeholder(language.text(en, vi), window, cx);
            });
        }
    }
}

/// Computes a safe target CA respecting `[1, 200]` and optional PA ceiling when adding a delta.
pub(super) fn compute_mass_ca(current_ca: i32, pa: i32, delta_or_exact: Result<i32, i32>) -> i32 {
    match delta_or_exact {
        Ok(exact) => exact.clamp(1, 200),
        Err(delta) => {
            let ceiling = if pa > 0 { pa.clamp(1, 200) } else { 200 };
            (current_ca + delta).clamp(1, ceiling)
        }
    }
}

/// Safely caps a filtered UID slice to at most `cap` unique entries while preserving order.
pub(super) fn cap_mass_selection(uids: &[u32], cap: usize) -> Vec<u32> {
    let mut out = Vec::with_capacity(uids.len().min(cap));
    for &u in uids {
        if out.len() >= cap {
            break;
        }
        if !out.contains(&u) {
            out.push(u);
        }
    }
    out
}

fn build_patches_for_row(row: &CandidatePlayer, action: LiveMassAction) -> Vec<FieldPatch> {
    let Some(ev) = row.editor_values() else {
        return Vec::new();
    };
    let mut patches = Vec::new();
    let mut push = |field: LiveField, old: i32, next: i32| {
        if old != next
            && let Ok(p) = FieldPatch::new(field, old, next)
        {
            patches.push(p);
        }
    };
    match action {
        LiveMassAction::HealAndInspire => {
            if let Some(d) = ev.dynamic() {
                push(LiveField::Condition, i32::from(d.condition_x100), 10_000);
                push(
                    LiveField::MatchSharpness,
                    i32::from(d.match_sharpness_x100),
                    10_000,
                );
                push(LiveField::Jadedness, i32::from(d.jadedness), 0);
                push(LiveField::Morale, i32::from(d.morale), 20);
            }
        }
        LiveMassAction::ModelProfessional => {
            if let Some(p) = ev.personality() {
                push(
                    LiveField::Personality(PersonalityField::Professionalism),
                    i32::from(p.professionalism),
                    20,
                );
                push(
                    LiveField::Personality(PersonalityField::Ambition),
                    i32::from(p.ambition),
                    18,
                );
                push(
                    LiveField::Personality(PersonalityField::Loyalty),
                    i32::from(p.loyalty),
                    18,
                );
                push(
                    LiveField::Personality(PersonalityField::Pressure),
                    i32::from(p.pressure),
                    18,
                );
                push(
                    LiveField::Personality(PersonalityField::Sportsmanship),
                    i32::from(p.sportsmanship),
                    18,
                );
                push(
                    LiveField::Personality(PersonalityField::Temperament),
                    i32::from(p.temperament),
                    18,
                );
                push(
                    LiveField::Personality(PersonalityField::Adaptability),
                    i32::from(p.adaptability),
                    16,
                );
                push(
                    LiveField::Personality(PersonalityField::Controversy),
                    i32::from(p.controversy),
                    1,
                );
            }
            if let Some(h) = ev.hidden() {
                push(
                    LiveField::Hidden(HiddenField::Consistency),
                    i32::from(h.consistency),
                    18,
                );
                push(
                    LiveField::Hidden(HiddenField::ImportantMatches),
                    i32::from(h.important_matches),
                    18,
                );
                push(
                    LiveField::Hidden(HiddenField::InjuryProneness),
                    i32::from(h.injury_proneness),
                    1,
                );
                push(
                    LiveField::Hidden(HiddenField::Dirtiness),
                    i32::from(h.dirtiness),
                    1,
                );
            }
        }
        LiveMassAction::DeltaCa(delta) => {
            if let Some(ab) = ev.ability() {
                let old = i32::from(ab.current_ability);
                let next = compute_mass_ca(old, i32::from(ab.potential_ability), Err(delta));
                push(LiveField::CurrentAbility, old, next);
            }
        }
        LiveMassAction::MatchCaToPa => {
            if let Some(ab) = ev.ability()
                && ab.potential_ability > 0
            {
                let old = i32::from(ab.current_ability);
                let next = i32::from(ab.potential_ability).clamp(1, 200);
                push(LiveField::CurrentAbility, old, next);
            }
        }
        LiveMassAction::SetCa(val) => {
            if let Some(ab) = ev.ability() {
                let old = i32::from(ab.current_ability);
                let next = compute_mass_ca(old, i32::from(ab.potential_ability), Ok(val));
                push(LiveField::CurrentAbility, old, next);
            }
        }
        LiveMassAction::SetPa(val) => {
            if let Some(ab) = ev.ability() {
                let old = i32::from(ab.potential_ability);
                let next = val.clamp(1, 200);
                push(LiveField::PotentialAbility, old, next);
            }
        }
        LiveMassAction::SetWeeklyWage(wage) => {
            if let ContractObservation::Observed(rows) = ev.contracts()
                && let Some(old_wage) = rows.first().and_then(|c| c.weekly_wage_gbp())
            {
                push(LiveField::WeeklyWage, old_wage, wage.clamp(0, 5_000_000));
            }
        }
        LiveMassAction::RenewYears(years) => {
            if let ContractObservation::Observed(rows) = ev.contracts()
                && let Some(expiry) = rows.first().and_then(|c| c.expiry_date())
                && let Some((old_i, new_i)) = compute_extended_expiry_i32(expiry, years)
            {
                push(LiveField::ContractExpiryDate, old_i, new_i);
            }
        }
    }
    patches
}

impl AppView {
    pub(super) fn run_live_mass_action(
        &mut self,
        uids: Vec<u32>,
        action: LiveMassAction,
        cx: &mut Context<Self>,
    ) {
        if !self.require_live_write_license(cx) {
            return;
        }
        let uids = cap_mass_selection(&uids, MAX_MASS_EDIT_PLAYERS);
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
        let total_targets = uids.len();
        self.busy = true;
        self.live.apply_notice = Some(format!(
            "{} ({total_targets} {})…",
            self.t(
                "Applying live mass edit with CAS verification",
                "Đang áp dụng sửa hàng loạt có kiểm tra CAS"
            ),
            self.t("players", "cầu thủ")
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
                    let mut unchanged = 0usize;
                    let mut failed = 0usize;
                    let mut total_fields = 0usize;
                    for row in proj.rows() {
                        let patches = build_patches_for_row(row, action);
                        if patches.is_empty() {
                            unchanged += 1;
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
                                total_fields += report.applied().len();
                                if let Some(receipt) = report.compensation_receipt() {
                                    receipts.push(receipt);
                                }
                            }
                            _ => failed += 1,
                        }
                    }
                    Ok::<(Vec<CompensationReceipt>, usize, usize, usize), String>((
                        receipts,
                        total_fields,
                        unchanged,
                        failed,
                    ))
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.live.squad_cache_key = None;
                this.live.queries.clear();
                this.live.scout_table.invalidate();
                match outcome {
                    Ok((receipts, total_fields, unchanged, failed)) => {
                        let updated = receipts.len();
                        if !receipts.is_empty() {
                            this.live.audit_log.push_player_batch(
                                format!("{updated} {}", this.t("players", "cầu thủ")),
                                format!("Mass Edit ({updated} players, {total_fields} fields)"),
                                receipts.clone(),
                            );
                            this.live.batch_receipts = receipts;
                        }
                        this.live.apply_notice = Some(if failed == 0 {
                            format!(
                                "✓ {} {updated} {} ({total_fields} {}, {unchanged} {}) — {}",
                                this.t(
                                    "Live in FM2013 · Mass Edit applied to",
                                    "Đã ghi thẳng vào FM2013 · Sửa hàng loạt"
                                ),
                                this.t("player(s)", "cầu thủ"),
                                this.t("fields", "trường"),
                                this.t("unchanged", "không đổi"),
                                this.t(
                                    "No Ctrl+S needed · Save Game in FM2013 to keep on disk.",
                                    "Không cần Ctrl+S · Lưu game trong FM2013 để giữ xuống đĩa."
                                )
                            )
                        } else {
                            format!(
                                "{} {updated} ({total_fields} {}), {} {failed}.",
                                this.t("Mass Edit updated", "Đã cập nhật"),
                                this.t("fields", "trường"),
                                this.t("skipped/failed", "bỏ qua/lỗi")
                            )
                        });
                    }
                    Err(err) => {
                        this.live.apply_notice = Some(format!(
                            "{}: {err}",
                            this.t("Mass Edit failed", "Sửa hàng loạt thất bại")
                        ));
                    }
                }
                this.sync_live_queries(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Compact Mass Edit Drawer displayed above the Scout Table when `mass_panel_open` is true.
    pub(super) fn live_mass_edit_drawer(&self, cx: &mut Context<Self>) -> Option<Div> {
        let st = &self.live.scout_table;
        if !st.mass_panel_open || st.selected_uids.is_empty() {
            return None;
        }
        let selected: Vec<u32> = st.selected_uids.iter().copied().collect();
        let count = selected.len();
        let pos_int = NumericParseMode::Integer {
            allow_negative: false,
        };
        let ca_val = parse_direct_number(
            self.live.mass_inputs.ca_input.read(cx).value().as_ref(),
            pos_int,
            1,
            200,
        );
        let pa_val = parse_direct_number(
            self.live.mass_inputs.pa_input.read(cx).value().as_ref(),
            pos_int,
            1,
            200,
        );
        let wage_val = parse_direct_number(
            self.live.mass_inputs.wage_input.read(cx).value().as_ref(),
            pos_int,
            0,
            5_000_000,
        );

        let sel_heal = selected.clone();
        let sel_pro = selected.clone();
        let sel_d10 = selected.clone();
        let sel_cap = selected.clone();
        let sel_ren = selected.clone();
        let sel_frz = selected.clone();
        let sel_ca = selected.clone();
        let sel_pa = selected.clone();
        let sel_wage = selected;

        Some(
            div()
                .p_3()
                .rounded(px(10.))
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().primary.opacity(0.55))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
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
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(cx.theme().primary)
                                        .child(format!(
                                            "{} ({count} / max {MAX_MASS_EDIT_PLAYERS})",
                                            self.t("UNIVERSAL MASS EDIT", "SỬA HÀNG LOẠT LIVE")
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t(
                                            "Full CAS + Readback + 1-Click Batch Undo",
                                            "Kiểm tra CAS + Đọc đối chứng + Hoàn tác 1 chạm",
                                        )),
                                ),
                        )
                        .child(
                            Button::new("mass-drawer-close")
                                .xsmall()
                                .ghost()
                                .icon(IconName::Close)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.scout_table.mass_panel_open = false;
                                    cx.notify();
                                })),
                        ),
                )
                // Row 1: 1-Click Live Presets
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("mass-act-heal")
                                .xsmall()
                                .primary()
                                .icon(IconName::Heart)
                                .disabled(self.busy)
                                .label(self.t("Heal & Inspire 100%", "Hồi 100% TL & TT"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.run_live_mass_action(
                                        sel_heal.clone(),
                                        LiveMassAction::HealAndInspire,
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            Button::new("mass-act-model-pro")
                                .xsmall()
                                .outline()
                                .disabled(self.busy)
                                .label(self.t("Model Professional", "Hình mẫu chuyên nghiệp"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.run_live_mass_action(
                                        sel_pro.clone(),
                                        LiveMassAction::ModelProfessional,
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            Button::new("mass-act-ca-plus10")
                                .xsmall()
                                .outline()
                                .disabled(self.busy)
                                .label("CA +10 (≤ PA)")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.run_live_mass_action(
                                        sel_d10.clone(),
                                        LiveMassAction::DeltaCa(10),
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            Button::new("mass-act-ca-eq-pa")
                                .xsmall()
                                .outline()
                                .disabled(self.busy)
                                .label("CA = PA")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.run_live_mass_action(
                                        sel_cap.clone(),
                                        LiveMassAction::MatchCaToPa,
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            Button::new("mass-act-renew-3y")
                                .xsmall()
                                .outline()
                                .disabled(self.busy)
                                .label(self.t("Renew +3y", "Gia hạn +3 năm"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.run_live_mass_action(
                                        sel_ren.clone(),
                                        LiveMassAction::RenewYears(3),
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            Button::new("mass-act-freeze-fit")
                                .xsmall()
                                .outline()
                                .disabled(self.busy)
                                .label(self.t("Freeze Fit 100%", "Khóa TL 100%"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(Admission::Observed(obs)) = &this.live_admission {
                                        let mut added = 0usize;
                                        for &u in &sel_frz {
                                            if let Some(p) = obs.roster().player(u)
                                                && !this.live.freeze.is_fitness_frozen(u)
                                            {
                                                this.live
                                                    .freeze
                                                    .toggle_fitness(u, p.name().to_owned());
                                                added += 1;
                                            }
                                        }
                                        if added > 0 {
                                            this.live.apply_notice = Some(format!(
                                                "{} {added} {}",
                                                this.t(
                                                    "Frozen 100% fitness for",
                                                    "Đã khóa thể lực 100% cho"
                                                ),
                                                this.t("player(s).", "cầu thủ.")
                                            ));
                                            this.enforce_live_freezes(cx);
                                        }
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                // Row 2: Direct Typed Mass Set (CA, PA, Weekly Wage)
                .child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(cx.theme().border.opacity(0.55))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div().w(px(80.)).child(
                                        Input::new(&self.live.mass_inputs.ca_input).xsmall(),
                                    ),
                                )
                                .child(
                                    Button::new("mass-set-ca")
                                        .xsmall()
                                        .outline()
                                        .disabled(self.busy || ca_val.is_none())
                                        .label(self.t("Set CA", "Đặt CA"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            if let Some(v) = ca_val {
                                                this.live
                                                    .mass_inputs
                                                    .ca_input
                                                    .update(cx, |s, cx| {
                                                        s.set_value("", window, cx)
                                                    });
                                                this.run_live_mass_action(
                                                    sel_ca.clone(),
                                                    LiveMassAction::SetCa(v),
                                                    cx,
                                                );
                                            }
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div().w(px(80.)).child(
                                        Input::new(&self.live.mass_inputs.pa_input).xsmall(),
                                    ),
                                )
                                .child(
                                    Button::new("mass-set-pa")
                                        .xsmall()
                                        .outline()
                                        .disabled(self.busy || pa_val.is_none())
                                        .label(self.t("Set PA", "Đặt PA"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            if let Some(v) = pa_val {
                                                this.live
                                                    .mass_inputs
                                                    .pa_input
                                                    .update(cx, |s, cx| {
                                                        s.set_value("", window, cx)
                                                    });
                                                this.run_live_mass_action(
                                                    sel_pa.clone(),
                                                    LiveMassAction::SetPa(v),
                                                    cx,
                                                );
                                            }
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div().w(px(124.)).child(
                                        Input::new(&self.live.mass_inputs.wage_input).xsmall(),
                                    ),
                                )
                                .child(
                                    Button::new("mass-set-wage")
                                        .xsmall()
                                        .outline()
                                        .disabled(self.busy || wage_val.is_none())
                                        .label(self.t("Set Wage", "Đặt Lương"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            if let Some(v) = wage_val {
                                                this.live
                                                    .mass_inputs
                                                    .wage_input
                                                    .update(cx, |s, cx| {
                                                        s.set_value("", window, cx)
                                                    });
                                                this.run_live_mass_action(
                                                    sel_wage.clone(),
                                                    LiveMassAction::SetWeeklyWage(v),
                                                    cx,
                                                );
                                            }
                                        })),
                                ),
                        ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{cap_mass_selection, compute_mass_ca};

    #[test]
    fn mass_ca_delta_clamps_to_pa_while_exact_clamps_to_200() {
        assert_eq!(compute_mass_ca(130, 135, Err(10)), 135);
        assert_eq!(compute_mass_ca(130, 180, Err(10)), 140);
        assert_eq!(compute_mass_ca(5, 180, Err(-20)), 1);
        assert_eq!(compute_mass_ca(130, 135, Ok(190)), 190);
        assert_eq!(compute_mass_ca(130, 135, Ok(250)), 200);
    }

    #[test]
    fn cap_mass_selection_deduplicates_and_enforces_limit() {
        assert_eq!(cap_mass_selection(&[1, 2, 2, 3, 4], 3), vec![1, 2, 3]);
        assert_eq!(cap_mass_selection(&[], 100), Vec::<u32>::new());
    }
}
