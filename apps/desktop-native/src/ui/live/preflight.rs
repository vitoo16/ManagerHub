//! Live Editor draft preflight review, explicit confirmed live apply, and compensating undo.
use super::*;
use crate::live_review::{
    Check, FieldReview, check_passing, compare_fields_extended, observed, project_extended,
};
use managerhub_domain::rca::{self, AbilitySnapshot, DraftCa};
use managerhub_fm_live::{
    PlayerFields,
    writer::{CompensationReceipt, DraftPatchSet, FieldPatch, LiveField, ReviewedPatchSet},
};
use std::num::NonZeroU32;

#[derive(Default)]
pub(super) struct Review {
    pub(super) originals: std::collections::BTreeMap<(u32, String), i32>,
    pub(super) history: crate::live_review::DraftHistory,
    reviewed: Option<ReviewedPatchSet>,
    last_applied: Option<CompensationReceipt>,
    pending: Option<Arc<AtomicBool>>,
    checked: Option<(u32, Vec<FieldReview>)>,
    unverified: std::collections::BTreeSet<u32>,
}

impl Review {
    pub(super) fn pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn unverified(&self, uid: u32) -> bool {
        self.unverified.contains(&uid)
    }

    fn complete(&mut self, uid: u32, rows: Vec<FieldReview>, inputs_match: bool) -> bool {
        let matched = inputs_match && !rows.is_empty() && rows.iter().all(FieldReview::matches);
        if matched {
            self.unverified.remove(&uid);
        } else {
            self.unverified.insert(uid);
        }
        self.checked = (!rows.is_empty()).then_some((uid, rows));
        matched
    }

    pub(super) fn cancel(&mut self) {
        // Dismissing or editing a draft invalidates any pending review/apply handle.
        self.checked = None;
        self.reviewed = None;
        if let Some(token) = self.pending.take() {
            token.store(true, Ordering::Release);
        }
    }
}

impl LiveControls {
    pub(super) fn draft_changed(&mut self) {
        self.review.cancel();
        self.apply_notice = None;
    }

    pub(super) fn preview_ability(
        &self,
        obs: &Observation,
        player: &CandidatePlayer,
    ) -> Option<(AbilitySnapshot, DraftCa)> {
        let input = analysis::build_rca_input(obs.roster(), player)?;
        let uid = player.uid();
        if self.review.unverified(uid)
            || obs.ticket().expired()
            || obs.roster().mode() != ObservationMode::EditorPreview
            || self.draft_text_edits.keys().any(|(id, _)| *id == uid)
        {
            return None;
        }
        let draft = project_extended(
            uid,
            &input,
            player.editor_values(),
            &self.review.originals,
            &self.draft_edits,
        )?;
        Some(rca::inspect_fm2013_draft(&draft, obs.build()))
    }
}

impl AppView {
    pub(super) fn local_draft_summary(&self, p_uid: u32, draft_count: usize) -> String {
        let parts: Vec<String> = self
            .live
            .draft_edits
            .iter()
            .filter(|((id, _), _)| *id == p_uid)
            .map(|(key, v)| {
                let label = self.draft_field_label(&key.1);
                match self.live.review.originals.get(key) {
                    Some(original) => format!("{label} {original} → {v}"),
                    None => format!("{label} {v}"),
                }
            })
            .chain(
                self.live
                    .draft_text_edits
                    .iter()
                    .filter(|((id, _), _)| *id == p_uid)
                    .map(|((_, k), v)| format!("{k}={v}")),
            )
            .take(5)
            .collect();
        let summary = parts.join(" · ");
        if draft_count > 5 {
            format!("{summary} …")
        } else {
            summary
        }
    }

    fn draft_field_label(&self, key: &str) -> String {
        match key {
            "CA" | "PA" => key.into(),
            "consistency" => self.t("Consistency", "Ổn định").into(),
            "dirtiness" => self.t("Dirtiness", "Chơi tiểu xảo").into(),
            "important_matches" => self.t("Important Matches", "Trận đấu lớn").into(),
            "injury_proneness" => self.t("Injury Proneness", "Dễ chấn thương").into(),
            "versatility" => self.t("Versatility", "Đa năng").into(),
            "adaptability" => self.t("Adaptability", "Thích nghi").into(),
            "ambition" => self.t("Ambition", "Tham vọng").into(),
            "loyalty" => self.t("Loyalty", "Trung thành").into(),
            "pressure" => self.t("Pressure", "Chịu áp lực").into(),
            "professionalism" => self.t("Professionalism", "Chuyên nghiệp").into(),
            "sportsmanship" => self.t("Sportsmanship", "Tinh thần thể thao").into(),
            "temperament" => self.t("Temperament", "Kiềm chế").into(),
            "controversy" => self.t("Controversy", "Gây tranh cãi").into(),
            "home_reputation" => self.t("Home Rep", "Danh tiếng QN").into(),
            "current_reputation" => self.t("Current Rep", "Danh tiếng HT").into(),
            "world_reputation" => self.t("World Rep", "Danh tiếng TG").into(),
            "weight_kg" => self.t("Weight (kg)", "Cân nặng (kg)").into(),
            "height_cm" => self.t("Height (cm)", "Chiều cao (cm)").into(),
            "int_caps" => self.t("Int Caps", "Trận ĐTQG").into(),
            "u21_caps" => self.t("U21 Caps", "Trận U21").into(),
            "int_goals" => self.t("Int Goals", "Bàn ĐTQG").into(),
            "u21_goals" => self.t("U21 Goals", "Bàn U21").into(),
            "condition" => self.t("Match Condition", "Thể lực thi đấu").into(),
            "match_sharpness" => self.t("Match Sharpness", "Cảm giác bóng").into(),
            "jadedness" => self.t("Jadedness", "Độ mệt mỏi").into(),
            "morale" => self.t("Morale", "Tinh thần").into(),
            "market_value" => self.t("Market Value", "Giá trị thị trường").into(),
            "asking_price" => self.t("Asking Price", "Giá bán yêu cầu").into(),
            "weekly_wage" => self.t("Weekly Wage", "Lương tuần").into(),
            "squad_number" => self.t("Squad Number", "Số áo").into(),
            "contract_expiry_date" => self.t("Contract Expiry", "Hạn hợp đồng").into(),
            k if k.starts_with("pos:") => k[4..].to_owned(),
            k => self.live_attribute_label(k, k),
        }
    }

    pub(super) fn live_field_review(&self, uid: u32, cx: &mut Context<Self>) -> Option<Div> {
        let (id, rows) = self.live.review.checked.as_ref()?;
        if *id != uid || self.live.selected != Some(uid) || self.live.object != LiveObject::Player {
            return None;
        }
        let number = |v: Option<i32>| v.map_or_else(|| "—".to_owned(), |n| n.to_string());
        let line = || div().flex().flex_none().items_center().gap_1().text_sm();
        let name = || div().flex_1().min_w_0().truncate();
        let value = || div().flex_none().w(px(66.)).text_right();
        let status = || div().flex_none().w(px(85.)).text_right();
        let action = || div().flex_none().w(px(82.)).flex().justify_end();
        let header = line()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(name().child(self.t("Field", "Trường")))
            .child(value().child(self.t("Original", "Gốc")))
            .child(value().child(self.t("Draft", "Nháp")))
            .child(value().child(self.t("FM at check", "FM khi đọc")))
            .child(status().child(self.t("vs original", "So với gốc")))
            .child(action());
        let mut table = div()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .child(header);
        for (index, row) in rows.iter().enumerate() {
            let (text, color) = if row.matches() {
                (self.t("Same", "Khớp"), cx.theme().muted_foreground)
            } else if row.current.is_none() || row.original.is_none() {
                (self.t("Unknown", "Chưa rõ"), cx.theme().danger)
            } else {
                (self.t("Changed", "Đã đổi"), cx.theme().danger)
            };
            let mut button = action();
            if let Some(original) = row.original {
                let field = row.clone();
                button = button.child(
                    Button::new(("discard-reviewed-edit", index))
                        .outline()
                        .small()
                        .label(self.t("Discard", "Bỏ sửa"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let live = &mut this.live;
                            if live.selected == Some(uid)
                                && live.object == LiveObject::Player
                                && live.review.checked.as_ref().is_some_and(|(id, rows)| {
                                    *id == uid && rows.get(index) == Some(&field)
                                })
                            {
                                if matches!(field.key.as_str(), "CA" | "PA") {
                                    live.set_draft_value(
                                        uid,
                                        field.key.clone(),
                                        original,
                                        original,
                                        1,
                                        200,
                                    );
                                } else {
                                    this.edit_player_rating(
                                        uid,
                                        field.key.clone(),
                                        original,
                                        original,
                                        0,
                                    );
                                }
                                cx.notify();
                            }
                        })),
                );
            }
            table = table.child(
                line()
                    .child(name().child(self.draft_field_label(&row.key)))
                    .child(value().child(number(row.original)))
                    .child(
                        value()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(row.draft.to_string()),
                    )
                    .child(value().text_color(color).child(number(row.current)))
                    .child(status().text_color(color).child(text))
                    .child(button),
            );
        }
        Some(table)
    }

    fn ca_draft_choice(
        &self,
        uid: u32,
        preview: &AbilitySnapshot,
        decision: DraftCa,
    ) -> Option<(u16, u16, bool)> {
        let Admission::Observed(obs) = self.live_admission.as_ref()? else {
            return None;
        };
        let live = &self.live;
        if self.busy
            || obs.ticket().expired()
            || live.object != LiveObject::Player
            || live.selected != Some(uid)
            || live.review.pending()
            || live.review.unverified(uid)
            || live.draft_text_edits.keys().any(|(id, _)| *id == uid)
            || live
                .draft_edits
                .keys()
                .any(|(id, k)| *id == uid && matches!(k.as_str(), "CA" | "PA"))
        {
            return None;
        }
        let player = obs.roster().player(uid)?;
        if !matches!(
            player.kind(),
            CandidateKind::Player | CandidateKind::PlayerStaff
        ) {
            return None;
        }
        let next = match decision {
            DraftCa::Estimate(next) => next,
            DraftCa::AlreadyMatched => preview.ca?,
            _ => return None,
        };
        if preview.auto_match_available && preview.recommended_ca != Some(next) {
            return None;
        }
        Some((preview.ca?, next, preview.auto_match_available))
    }

    fn current_ca_choice(&self, uid: u32) -> Option<(u16, u16, bool)> {
        let Admission::Observed(obs) = self.live_admission.as_ref()? else {
            return None;
        };
        let (preview, decision) = self.live.preview_ability(obs, obs.roster().player(uid)?)?;
        self.ca_draft_choice(uid, &preview, decision)
    }

    pub(super) fn edit_player_rating(
        &mut self,
        uid: u32,
        key: String,
        base: i32,
        next: i32,
        min: i32,
    ) {
        if self.live.draft_value(uid, &key, base) == next.clamp(min, 20) {
            return;
        }
        let follow = self.live.review.history.follows_estimate(uid);
        self.live.set_draft_value(uid, key, base, next, min, 20);
        if follow && let Some((before, next, _)) = self.current_ca_choice(uid) {
            self.attach_estimated_ca(uid, before, next);
        }
    }

    fn attach_estimated_ca(&mut self, uid: u32, before: u16, next: u16) {
        let live = &mut self.live;
        live.review.history.follow_draft_ca(
            uid,
            before,
            next,
            &mut live.review.originals,
            &mut live.draft_edits,
        );
    }

    fn auto_match_ca_toggle(
        &self,
        uid: u32,
        preview: &AbilitySnapshot,
        decision: DraftCa,
        cx: &mut Context<Self>,
    ) -> Option<Button> {
        let on = self.live.review.history.follows_estimate(uid);
        let choice = self.ca_draft_choice(uid, preview, decision);
        let label = if on {
            self.t(
                "Stop Auto Match CA · remove draft estimate",
                "Tắt Auto Match CA · bỏ CA ước tính",
            )
            .to_owned()
        } else {
            let (before, next, _) = choice?;
            format!(
                "{} {before} → {next}",
                self.t(
                    "Enable Auto Match CA · estimated draft",
                    "Bật Auto Match CA · nháp ước tính"
                )
            )
        };
        Some(
            Button::new("follow-estimated-ca")
                .small()
                .outline()
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.live.selected != Some(uid)
                        || this.live.object != LiveObject::Player
                        || this.live.review.history.follows_estimate(uid) != on
                    {
                        return;
                    }
                    if on {
                        this.live.before_draft_change(uid);
                    } else if let Some((before, next, _)) = choice
                        && this.current_ca_choice(uid) == choice
                    {
                        this.live.before_draft_change(uid);
                        this.attach_estimated_ca(uid, before, next);
                    }
                    cx.notify();
                })),
        )
    }

    pub(super) fn ability_preview_card(
        &self,
        uid: u32,
        preview: &AbilitySnapshot,
        decision: DraftCa,
        cx: &mut Context<Self>,
    ) -> Div {
        let number = |n: Option<u16>| n.map_or_else(|| "—".to_owned(), |v| v.to_string());
        let mut card = div()
            .p_2()
            .rounded_md()
            .bg(cx.theme().muted)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!(
                        "{} · CA {} / PA {} · RCA {} · {}",
                        self.t("Local preview", "Dự tính theo bản nháp"),
                        number(preview.ca),
                        number(preview.pa),
                        number(preview.advisory_rca),
                        preview.rca_diagnostics.selected_position.unwrap_or("—"),
                    )),
            );
        let conflict = preview.ca.zip(preview.pa).is_some_and(|(ca, pa)| ca > pa);
        let warning = if conflict {
            Some(self.t("Draft CA exceeds PA.", "CA bản nháp vượt PA."))
        } else if preview.pa.is_none() || preview.ca.is_none() {
            Some(self.t(
                "CA or PA is unknown or dynamic.",
                "CA hoặc PA chưa xác định hoặc có giá trị động.",
            ))
        } else {
            None
        };
        if let Some(warning) = warning {
            card = card.child(div().text_sm().text_color(cx.theme().danger).child(warning));
        }
        if preview.exceeds_potential_ability {
            card = card.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Advisory RCA can exceed PA. This estimate does not change CA or PA.",
                        "RCA ước tính có thể vượt PA. Ước tính này không thay đổi CA hay PA.",
                    )),
            );
        }
        if preview.advisory_rca.is_none() {
            card = card.child(div().text_xs().child(self.t(
                "There is no reliable RCA for this profile.",
                "Chưa đủ dữ liệu để tính RCA cho hồ sơ này.",
            )));
        } else if preview.rca_diagnostics.observed_weight_coverage < 1.0 {
            card = card.child(div().text_xs().child(format!(
                "{} {:.1}%",
                self.t("Observed weight coverage", "Tỷ lệ trọng số có dữ liệu"),
                preview.rca_diagnostics.observed_weight_coverage * 100.0,
            )));
        }
        if let Some(gap) = preview.ca_minus_advisory_rca {
            card = card.child(div().text_xs().child(format!("CA − RCA {gap:+}")));
        }
        if let Some(toggle) = self.auto_match_ca_toggle(uid, preview, decision, cx) {
            card = card.child(toggle);
        }
        if let Some(choice @ (before, next, certified)) =
            self.ca_draft_choice(uid, preview, decision)
            && before != next
        {
            let label = if certified {
                self.t("Auto Match CA · draft", "Auto Match CA · bản nháp")
            } else {
                self.t(
                    "Use estimated CA in draft",
                    "Dùng CA ước tính trong bản nháp",
                )
            };
            card = card.child(
                Button::new("draft-match-ca")
                    .small()
                    .outline()
                    .label(format!("{label} {before} → {next}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.current_ca_choice(uid) == Some(choice) {
                            this.live.set_draft_value(
                                uid,
                                "CA".into(),
                                before.into(),
                                next.into(),
                                1,
                                200,
                            );
                            this.live.review.history.mark_derived_ca(uid);
                            cx.notify();
                        }
                    })),
            );
        }
        let derived = self.live.review.history.ca_is_derived(uid);
        if !derived
            && preview.advisory_rca.is_some()
            && !conflict
            && !preview.exceeds_potential_ability
        {
            let reason = match decision {
                DraftCa::AlreadyMatched => Some(self.t("CA already matches the estimate.", "CA đã khớp với ước tính.")),
                DraftCa::MultiplePositions => Some(self.t("Multiple positions affect cost. Review CA manually.", "Nhiều vị trí ảnh hưởng đến chi phí. Hãy xem lại CA thủ công.")),
                DraftCa::Fallback => Some(self.t("The position uses an approximation. Review CA manually.", "Vị trí đang dùng cách tính gần đúng. Hãy xem lại CA thủ công.")),
                DraftCa::Incomplete => Some(self.t("CA matching requires complete ratings, positions, foot values and fixed CA/PA.", "Cần đủ chỉ số, vị trí, hai chân và CA/PA cố định để đối chiếu CA.")),
                _ => None,
            };
            if let Some(reason) = reason {
                card = card.child(div().text_xs().child(reason));
            }
        }
        let note = if self.live.review.history.follows_estimate(uid) {
            self.t("Auto Match CA is active for this draft. Eligible rating edits recalculate estimated CA. PA stays fixed until you explicitly edit it.",
                   "Auto Match CA đang bật cho bản nháp này. Sửa chỉ số hợp lệ sẽ tính lại CA ước tính. PA giữ nguyên trừ khi bạn tự chỉnh.")
        } else if derived {
            self.t("This draft uses the estimated CA. Another edit clears it. PA stays fixed.",
                   "CA nháp đã lấy theo ước tính này. Sửa thêm chỉ số sẽ bỏ CA ước tính. PA giữ nguyên.")
        } else if preview.auto_match_available {
            self.t(
                "Only the draft CA changes. PA stays fixed.",
                "Chỉ đổi CA trong bản nháp. Giữ nguyên PA.",
            )
        } else {
            self.t("Auto Match CA is off. RCA is an estimate. Draft changes never adjust PA automatically.",
            "Auto Match CA đang tắt. RCA là ước tính. Chỉnh bản nháp không tự thay đổi PA.")
        };
        card.child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(note),
        )
    }

    pub(super) fn can_confirm_live_apply(&self) -> bool {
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

    pub(super) fn live_apply_confirm_label(&self) -> String {
        let count = self
            .live
            .review
            .reviewed
            .as_ref()
            .map_or(0, |r| r.patches().len());
        format!(
            "{} ({count})",
            self.t("Confirm Apply to FM2013", "Xác nhận ghi vào FM2013")
        )
    }

    pub(super) fn can_undo_live_apply(&self) -> bool {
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

    pub(super) fn confirm_live_apply(&mut self, cx: &mut Context<Self>) {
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
        self.live.apply_notice = Some(
            self.t(
                "Applying verified changes to running FM2013…",
                "Đang ghi các thay đổi đã xác minh vào FM2013…",
            )
            .into(),
        );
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
                        this.live.review.last_applied = report.compensation_receipt();
                        if report.is_complete() {
                            this.live.clear_player_drafts(uid);
                            this.live.queries.clear();
                            this.sync_live_queries(cx);
                            this.live.apply_notice = Some(format!(
                                "UID {uid} · {} {applied_count} {} · {}",
                                this.t("Applied", "Đã ghi"),
                                this.t("fields to FM2013 memory", "trường vào bộ nhớ FM2013"),
                                this.t(
                                    "Use FM2013 Save Game to persist.",
                                    "Hãy lưu game trong FM2013 để giữ vĩnh viễn.",
                                ),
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

    pub(super) fn undo_live_apply(&mut self, cx: &mut Context<Self>) {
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
        self.live.apply_notice = Some(
            self.t(
                "Restoring previous FM2013 memory values…",
                "Đang hoàn tác các giá trị bộ nhớ FM2013 trước đó…",
            )
            .into(),
        );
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
                            "UID {uid} · {} {} {}",
                            this.t("Restored", "Đã hoàn tác"),
                            report.applied().len(),
                            this.t("fields in FM2013 memory.", "trường trong bộ nhớ FM2013."),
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
            self.live.apply_notice = Some(self.t(
                "Only single-player drafts can be checked. Staff and contract changes remain local.",
                "Chỉ kiểm tra bản nháp của một cầu thủ. Thay đổi nhân sự và hợp đồng vẫn ở bản nháp.",
            ).into());
            cx.notify();
            return;
        };
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if self.busy
            || obs.ticket().expired()
            || obs.build() != "13.3.3f359652"
            || obs.roster().mode() != ObservationMode::EditorPreview
            || !obs.roster().player(uid).is_some_and(|p| {
                matches!(p.kind(), CandidateKind::Player | CandidateKind::PlayerStaff)
            })
        {
            self.live.apply_notice = Some(self.t(
                "Open the original player in a valid FM2013 Editor Preview session. No write performed.",
                "Mở đúng cầu thủ trong phiên Xem trước Editor FM2013 còn hiệu lực. Chưa ghi vào game.",
            ).into());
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
            self.live.apply_notice = Some(self.t(
                "Review the selected player's verified fields with matching originals. Other drafts are kept locally.",
                "Chỉ kiểm tra các trường đã xác minh của cầu thủ đang mở khi dữ liệu gốc khớp. Các bản nháp khác vẫn được giữ.",
            ).into());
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
                        "Sẵn sàng xác nhận ghi vào FM2013.",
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

#[cfg(test)]
mod tests {
    use super::Review;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    #[test]
    fn review_blocks_stale_estimates_even_if_rounded_values_match() {
        let mut review = Review::default();
        let row = super::FieldReview {
            key: "passing".into(),
            original: Some(14),
            current: Some(14),
            draft: 15,
        };
        assert!(!review.complete(66, vec![row.clone()], false));
        review.cancel();
        assert!(review.checked.is_none());
        assert!(review.unverified(66));
        assert!(!review.unverified(67));
        assert!(review.complete(67, vec![row.clone()], true));
        assert!(review.unverified(66));
        assert!(review.complete(66, vec![row], true));
        assert!(!review.unverified(66));
        assert!(!review.complete(66, Vec::new(), false));
        assert!(review.unverified(66));
        assert!(review.checked.is_none());
    }

    #[test]
    fn cancelling_a_review_retains_the_expected_value() {
        let token = Arc::new(AtomicBool::new(false));
        let mut review = Review {
            pending: Some(token.clone()),
            ..Default::default()
        };
        review.originals.insert((42, "passing".into()), 12);
        review.cancel();
        assert!(token.load(Ordering::Acquire));
        assert!(!review.pending());
        assert_eq!(review.originals.len(), 1);
    }
}
