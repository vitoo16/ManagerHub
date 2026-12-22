//! Review never writes. Only a supervised Windows debug build can offer the paired QA trial.
use super::*;
use crate::live_review::{Check, check_passing, observed, project};
use managerhub_domain::rca::{self, AbilitySnapshot, DraftCa};
use managerhub_fm_live::PlayerFields;

#[derive(Default)]
pub(super) struct Review {
    pub(super) originals: std::collections::BTreeMap<(u32, String), i32>,
    pub(super) history: crate::live_review::DraftHistory,
    #[cfg(all(debug_assertions, feature = "watford-qa"))]
    qa_review: Option<managerhub_fm_live::WatfordReview>,
    #[cfg(all(debug_assertions, feature = "watford-qa"))]
    qa_consumed: bool,
    pending: Option<Arc<AtomicBool>>,
}

impl Review {
    pub(super) fn pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn cancel(&mut self) {
        #[cfg(all(debug_assertions, feature = "watford-qa"))]
        {
            self.qa_review = None;
        }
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
        if self.draft_text_edits.keys().any(|(id, _)| *id == uid) {
            return None;
        }
        let draft = project(uid, &input, &self.review.originals, &self.draft_edits)?;
        Some(rca::inspect_fm2013_draft(&draft, obs.build()))
    }
}

impl AppView {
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
            || !live.draft_text_edits.is_empty()
            || live
                .draft_edits
                .keys()
                .any(|(id, k)| *id != uid || matches!(k.as_str(), "CA" | "PA"))
        {
            return None;
        }
        let player = obs.roster().player(uid)?;
        if player.kind() != CandidateKind::Player {
            return None;
        }
        let DraftCa::Estimate(next) = decision else {
            return None;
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
        if let Some(choice @ (before, next, certified)) =
            self.ca_draft_choice(uid, preview, decision)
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
        let note = if derived {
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

    #[cfg(all(debug_assertions, feature = "watford-qa"))]
    pub(super) fn inspecting_qa(&self) -> bool {
        self.live
            .review
            .qa_review
            .as_ref()
            .is_some_and(|review| review.inspect_in_fm())
    }

    #[cfg(all(debug_assertions, feature = "watford-qa"))]
    pub(super) fn can_confirm_qa(&self) -> bool {
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return false;
        };
        !self.busy
            && self.live.object == LiveObject::Player
            && self.live.selected == Some(66)
            && self.live.total_draft_count() == 1
            && self.live.draft_edits.get(&(66, "passing".into())) == Some(&15)
            && self.live.review.originals.get(&(66, "passing".into())) == Some(&14)
            && self
                .live
                .review
                .qa_review
                .as_ref()
                .is_some_and(|q| q.current(obs))
    }

    #[cfg(all(debug_assertions, feature = "watford-qa"))]
    pub(super) fn confirm_qa(&mut self, cx: &mut Context<Self>) {
        if !self.can_confirm_qa() {
            self.live.draft_changed();
            cx.notify();
            return;
        }
        let Some(review) = self.live.review.qa_review.take() else {
            return;
        };
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        self.live.review.qa_consumed = true;
        let captured = obs.clone();
        let ticket = obs.ticket().clone();
        let worker = self.live.queries.worker.clone();
        let token = Arc::new(AtomicBool::new(false));
        self.live.review.pending = Some(token.clone());
        let prompt = if review.inspect_in_fm() {
            self.t("QA · Switch to Watford home now. After verified 15, inspect the profile and return home within 45s to restore 14. Do not save.",
                   "QA · Về trang chủ Watford ngay. Sau khi xác minh 15, xem hồ sơ và về trang chủ trong 45 giây để hoàn tác về 14. Không lưu.")
        } else {
            self.t(
            "QA · Return to the FM dashboard within 12 seconds. Keep it idle through verification and undo.",
            "QA · Về trang chủ FM trong 12 giây. Giữ nguyên đến khi xác minh và hoàn tác xong.",
        )
        };
        self.live.apply_notice = Some(prompt.into());
        cx.notify();
        cx.spawn(async move |view, cx| {
            let stop = token.clone();
            let result = cx.background_spawn(async move {
                let _guard = worker.lock().map_err(|_| LiveError::OsFailure)?;
                review.confirm_and_restore(captured, &stop)
            }).await;
            let _ = view.update(cx, |this, cx| {
                if !matches!(&this.live_admission, Some(Admission::Observed(obs)) if obs.ticket()==&ticket) {
                    return;
                }
                if this.live.review.pending.as_ref().is_some_and(|t| Arc::ptr_eq(t,&token)) {
                    this.live.review.pending = None;
                }
                if result.is_err() && token.load(Ordering::Acquire) && result != Err(LiveError::OsFailure) {
                    return;
                }
                let message = match result {
                    Ok(()) => this.t(
                        "QA · Passing 15 verified. Restored and verified 14.",
                        "QA · Đã xác minh Chuyền bóng 15, hoàn tác và đọc lại 14.",
                    ),
                    Err(LiveError::OsFailure) => this.t(
                        "QA result uncertain. Do not save or retry. Reload the disposable copy.",
                        "Chưa xác minh được kết quả QA. Không lưu hay thử lại. Nạp lại bản sao QA.",
                    ),
                    Err(_) => this.t(
                        "QA blocked before writing. Review the session and dashboard.",
                        "QA đã chặn trước khi ghi. Kiểm tra lại phiên và trang chủ FM.",
                    ),
                };
                this.live.queries.clear();
                this.live.apply_notice = Some(message.into());
                cx.notify();
            });
        }).detach();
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
            || !obs
                .roster()
                .player(uid)
                .is_some_and(|p| p.kind() == CandidateKind::Player)
        {
            self.live.apply_notice = Some(self.t(
                "Open the original player in a valid FM2013 Editor Preview session. No write performed.",
                "Mở đúng cầu thủ trong phiên Xem trước Editor FM2013 còn hiệu lực. Chưa ghi vào game.",
            ).into());
            cx.notify();
            return;
        }
        let Some(original) = obs
            .roster()
            .player(uid)
            .and_then(|p| analysis::build_rca_input(obs.roster(), p))
            .filter(|p| p.actual_ca.is_some() && p.potential_ability.is_some())
        else {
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
        let count = self.live.total_draft_count();
        let Some(projected) = project(
            uid,
            &original,
            &self.live.review.originals,
            &self.live.draft_edits,
        )
        .filter(|_| {
            self.live.draft_text_edits.is_empty()
                && self.live.draft_edits.keys().all(|(id, _)| *id == uid)
        }) else {
            self.live.apply_notice = Some(self.t(
                "Review requires one player's ratings, positions or CA/PA with matching originals. Mixed or conflicting drafts were kept.",
                "Chỉ kiểm tra chỉ số, vị trí hoặc CA/PA của một cầu thủ có dữ liệu gốc khớp. Giữ nguyên bản nháp hỗn hợp hoặc xung đột.",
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
        let fields = PlayerFields::RATINGS.with(PlayerFields::ABILITY);
        let Some(job) = obs.prepare_players(&[uid], fields) else {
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
                    if row.uid() != uid || row.kind() != CandidateKind::Player {
                        return None;
                    }
                    let matches = current
                        .roster()
                        .player(uid)?
                        .editor_values()?
                        .same_rating_inputs(row.editor_values()?);
                    Some((analysis::build_rca_input(current.roster(), row)?, matches))
                });
                let Some((fresh, same_inputs)) = fresh else {
                    this.live.apply_notice = Some(
                        this.t(
                            "Could not verify current data. Drafts retained.",
                            "Không xác minh được dữ liệu hiện tại. Đã giữ bản nháp.",
                        )
                        .into(),
                    );
                    return;
                };
                let unchanged = same_inputs && fresh == original;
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
                let scope = if let Some((before, next)) = passing {
                    let latest = observed(&fresh, "passing").and_then(|v| u8::try_from(v).ok());
                    match check_passing(before, next, latest) {
                        Check::Changed(v) => format!(
                            "{} {before} → {next} · FM {v}",
                            this.t("Passing", "Chuyền bóng")
                        ),
                        Check::Matched => {
                            #[cfg(all(debug_assertions, feature = "watford-qa"))]
                            if unchanged && valid_ability && !this.live.review.qa_consumed {
                                this.live.review.qa_review =
                                    managerhub_fm_live::WatfordReview::prepare(
                                        current, uid, before, next,
                                    );
                            }
                            format!("{} {before} → {next}", this.t("Passing", "Chuyền bóng"))
                        }
                        Check::Invalid => this
                            .t("Invalid Passing data", "Chỉ số Chuyền bóng không hợp lệ")
                            .into(),
                    }
                } else {
                    format!("{count} {}", this.t("edits", "thay đổi"))
                };
                this.live.apply_notice = Some(format!(
                    "UID {uid} · {scope} · {status} {}",
                    this.t("No write performed.", "Chưa ghi vào game."),
                ));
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
