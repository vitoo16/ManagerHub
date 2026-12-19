//! Live read-only rehearsal. No write handle, consent token or cached authorization.
use super::*;
use managerhub_domain::rca::{self, AbilitySnapshot, RcaPlayerInput};
use managerhub_fm_live::PlayerFields;

#[derive(Default)]
pub(super) struct Review {
    pub(super) originals: std::collections::BTreeMap<(u32, String), i32>,
    pending: Option<Arc<AtomicBool>>,
}

impl Review {
    pub(super) fn pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn cancel(&mut self) {
        if let Some(token) = self.pending.take() {
            token.store(true, Ordering::Release);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Check {
    Matched,
    Changed(u8),
    Invalid,
}

fn check_passing(before: i32, proposed: i32, fresh: Option<u8>) -> Check {
    if !(1..=20).contains(&before) || !(1..=20).contains(&proposed) || before == proposed {
        return Check::Invalid;
    }
    match fresh {
        Some(v @ 1..=20) if i32::from(v) == before => Check::Matched,
        Some(v @ 1..=20) => Check::Changed(v),
        _ => Check::Invalid,
    }
}

fn observed(input: &RcaPlayerInput, key: &str) -> Option<i32> {
    let value = match key {
        "CA" => input.actual_ca?,
        "PA" => input.potential_ability?,
        "leftFoot" => input.left_foot?,
        "rightFoot" => input.right_foot?,
        _ => match key.strip_prefix("pos:") {
            Some(code) => *input.positions.get(code)?,
            None => *input.attributes.get(analysis::model_key(key))?,
        },
    };
    let max = if matches!(key, "CA" | "PA") { 200.0 } else { 20.0 };
    (value.fract() == 0.0 && (1.0..=max).contains(&value)).then_some(value as i32)
}

fn overlay(input: &mut RcaPlayerInput, key: &str, value: i32) -> bool {
    let number = f64::from(value);
    match key {
        "CA" if (1..=200).contains(&value) => input.actual_ca = Some(number),
        "PA" if (1..=200).contains(&value) => input.potential_ability = Some(number),
        "leftFoot" if (1..=20).contains(&value) && input.left_foot.is_some() => {
            input.left_foot = Some(number);
        }
        "rightFoot" if (1..=20).contains(&value) && input.right_foot.is_some() => {
            input.right_foot = Some(number);
        }
        _ => {
            if let Some(position) = key.strip_prefix("pos:") {
                if !(0..=20).contains(&value) || !analysis::ALL_POSITIONS.contains(&position) {
                    return false;
                }
                input.positions.insert(position.to_owned(), number);
            } else {
                let Some(attr) = input.attributes.get_mut(analysis::model_key(key)) else {
                    return false;
                };
                if !(1..=20).contains(&value) {
                    return false;
                }
                *attr = number;
            }
        }
    }
    true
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
    ) -> Option<AbilitySnapshot> {
        let mut input = analysis::build_rca_input(obs.roster(), player)?;
        let uid = player.uid();
        let mut changed = false;
        for ((id, key), value) in &self.draft_edits {
            if *id == uid {
                changed |= overlay(&mut input, key, *value);
            }
        }
        changed.then(|| rca::inspect_ability(&input, Some("FM2013"), Some(obs.build())))
    }
}

impl AppView {
    pub(super) fn ability_preview_card(&self, preview: &AbilitySnapshot, cx: &App) -> Div {
        let number = |n: Option<u16>| n.map_or_else(|| "—".to_owned(), |v| v.to_string());
        let mut card = div().p_2().rounded_md().bg(cx.theme().muted).flex().flex_col().gap_1()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(format!(
                "{} · CA {} / PA {} · RCA {} · {}",
                self.t("Local preview", "Dự tính theo bản nháp"),
                number(preview.ca), number(preview.pa), number(preview.advisory_rca),
                preview.rca_diagnostics.selected_position.unwrap_or("—"),
            )));
        let conflict = preview.ca.zip(preview.pa).is_some_and(|(ca, pa)| ca > pa);
        let warning = if conflict {
            Some(self.t("Draft CA exceeds PA.", "CA bản nháp vượt PA."))
        } else if preview.pa.is_none() || preview.ca.is_none() {
            Some(self.t("CA or PA is unknown or dynamic.", "CA hoặc PA chưa xác định hoặc có giá trị động."))
        } else if preview.exceeds_potential_ability {
            Some(self.t("Advisory RCA exceeds PA. PA stays unchanged.", "RCA tham khảo vượt PA. Ứng dụng giữ nguyên PA."))
        } else {
            None
        };
        if let Some(warning) = warning {
            card = card.child(div().text_sm().text_color(cx.theme().danger).child(warning));
        }
        if preview.advisory_rca.is_none() {
            card = card.child(div().text_xs().child(self.t(
                "There is no reliable RCA for this profile.",
                "Chưa đủ dữ liệu để tính RCA cho hồ sơ này.",
            )));
        } else if preview.rca_diagnostics.observed_weight_coverage < 1.0 {
            card = card.child(div().text_xs().child(format!("{} {:.1}%",
                self.t("Observed weight coverage", "Tỷ lệ trọng số có dữ liệu"),
                preview.rca_diagnostics.observed_weight_coverage * 100.0,
            )));
        }
        if let Some(gap) = preview.ca_minus_advisory_rca {
            card = card.child(div().text_xs().child(format!("CA − RCA {gap:+}")));
        }
        card.child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
            "Auto Match CA is off. The FM2013 calculation is advisory and cannot change CA or PA.",
            "Auto Match CA đang tắt. Công thức FM2013 chỉ dùng để tham khảo, không tự thay đổi CA hoặc PA.",
        )))
    }

    pub(in crate::ui) fn check_live_apply(&mut self, cx: &mut Context<Self>) {
        if self.live.total_draft_count() == 0 || self.live.review.pending() {
            return;
        }
        let Some(uid) = self.live.selected.filter(|_| self.live.object == LiveObject::Player) else {
            self.live.apply_notice = Some(self.t(
                "Only single-player drafts can be checked. Staff and contract changes remain local.",
                "Chỉ kiểm tra bản nháp của một cầu thủ. Thay đổi nhân sự và hợp đồng vẫn ở bản nháp.",
            ).into());
            cx.notify();
            return;
        };
        let Some(Admission::Observed(obs)) = &self.live_admission else { return };
        if self.busy || obs.ticket().expired() || obs.build() != "13.3.3f359652"
            || obs.roster().mode() != ObservationMode::EditorPreview
            || !obs.roster().player(uid).is_some_and(|p| p.kind() == CandidateKind::Player)
        {
            self.live.apply_notice = Some(self.t(
                "Open the original player in a valid FM2013 Editor Preview session. No write performed.",
                "Mở đúng cầu thủ trong phiên Xem trước Editor FM2013 còn hiệu lực. Chưa ghi vào game.",
            ).into());
            cx.notify();
            return;
        }
        let Some(original) = obs.roster().player(uid)
            .and_then(|p| analysis::build_rca_input(obs.roster(), p))
            .filter(|p| p.actual_ca.is_some() && p.potential_ability.is_some())
        else {
            self.live.apply_notice = Some(self.t(
                "Open Overview and wait for the ratings and ability data. No changes written.",
                "Mở Tổng quan và chờ tải chỉ số cùng CA/PA. Chưa ghi thay đổi.",
            ).into());
            cx.notify();
            return;
        };
        let mut projected = original.clone();
        let count = self.live.total_draft_count();
        let supported = self.live.draft_text_edits.is_empty()
            && self.live.draft_edits.iter().all(|(key, next)| {
                key.0 == uid
                    && self.live.review.originals.get(key).is_some_and(|old| {
                        old != next && observed(&original, &key.1) == Some(*old)
                    })
                    && overlay(&mut projected, &key.1, *next)
            });
        if !supported {
            self.live.apply_notice = Some(self.t(
                "Review requires one player's ratings, positions or CA/PA with matching originals. Mixed or conflicting drafts were kept.",
                "Chỉ kiểm tra chỉ số, vị trí hoặc CA/PA của một cầu thủ có dữ liệu gốc khớp. Giữ nguyên bản nháp hỗn hợp hoặc xung đột.",
            ).into());
            cx.notify();
            return;
        }
        let passing = observed(&original, "passing").zip(
            self.live.draft_edits.get(&(uid, "passing".to_owned())).copied(),
        ).filter(|_| count == 1);
        let fields = PlayerFields::RATINGS.with(PlayerFields::ABILITY);
        let Some(job) = obs.prepare_players(&[uid], fields) else {
            self.live.apply_notice = Some(self.t("Cannot prepare a fresh read.", "Không thể đọc lại từ FM.").into());
            cx.notify();
            return;
        };
        let ticket = obs.ticket().clone();
        let worker = self.live.queries.worker.clone();
        let token = Arc::new(AtomicBool::new(false));
        self.live.review.pending = Some(token.clone());
        self.live.apply_notice = Some(self.t("Reading ratings and CA/PA from FM…", "Đang đọc lại chỉ số và CA/PA từ FM…").into());
        cx.notify();
        cx.spawn(async move |view, cx| {
            let stop = token.clone();
            let result = cx.background_spawn(async move {
                let _guard = worker.lock().map_err(|_| LiveError::OsFailure)?;
                job.read(&stop)
            }).await;
            let _ = view.update(cx, |this, cx| {
                if !this.live.review.pending.as_ref().is_some_and(|t| Arc::ptr_eq(t, &token)) {
                    return;
                }
                this.live.review.pending = None;
                this.live.apply_notice = None;
                cx.notify();
                let Some(Admission::Observed(current)) = &this.live_admission else { return };
                if current.ticket() != &ticket || ticket.expired() || token.load(Ordering::Acquire)
                    || this.live.selected != Some(uid) || this.live.object != LiveObject::Player
                {
                    return;
                }
                let fresh = result.ok().and_then(|projection| {
                    let [row] = projection.rows() else { return None };
                    if row.uid() != uid || row.kind() != CandidateKind::Player {
                        return None;
                    }
                    analysis::build_rca_input(current.roster(), row)
                });
                let Some(fresh) = fresh else {
                    this.live.apply_notice = Some(this.t(
                        "Could not verify current data. Drafts retained.",
                        "Không xác minh được dữ liệu hiện tại. Đã giữ bản nháp.",
                    ).into());
                    return;
                };
                let unchanged = fresh == original;
                let status = if !unchanged {
                    this.t("FM data changed. Draft retained.", "Dữ liệu FM đã đổi. Đã giữ bản nháp.")
                } else if projected.actual_ca.zip(projected.potential_ability)
                    .is_none_or(|(ca, pa)| !(1.0..=200.0).contains(&ca) || !(ca..=200.0).contains(&pa))
                {
                    this.t("Check CA and PA before continuing.", "Cần kiểm tra lại CA và PA.")
                } else {
                    this.t("Observed inputs still match.", "Dữ liệu gốc vẫn khớp.")
                };
                let scope = if let Some((before, next)) = passing {
                    let latest = observed(&fresh, "passing").and_then(|v| u8::try_from(v).ok());
                    match check_passing(before, next, latest) {
                        Check::Changed(v) => format!("{} {before} → {next} · FM {v}", this.t("Passing", "Chuyền bóng")),
                        Check::Matched => format!("{} {before} → {next}", this.t("Passing", "Chuyền bóng")),
                        Check::Invalid => this.t("Invalid Passing data", "Chỉ số Chuyền bóng không hợp lệ").into(),
                    }
                } else {
                    format!("{count} {}", this.t("edits", "thay đổi"))
                };
                this.live.apply_notice = Some(format!(
                    "UID {uid} · {scope} · {status} {}",
                    this.t("No write performed.", "Chưa ghi vào game."),
                ));
            });
        }).detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_passing_must_match_the_original_even_if_fm_now_equals_the_draft() {
        assert_eq!(check_passing(12, 13, Some(12)), Check::Matched);
        assert_eq!(check_passing(12, 13, Some(13)), Check::Changed(13));
        assert_eq!(check_passing(12, 13, None), Check::Invalid);
        assert_eq!(check_passing(12, 12, Some(12)), Check::Invalid);
        assert_eq!(check_passing(12, 21, Some(12)), Check::Invalid);
    }

    #[test]
    fn preview_changes_only_explicit_inputs_and_never_infers_ca_or_pa() {
        let mut original = RcaPlayerInput {
            actual_ca: Some(140.0),
            potential_ability: Some(160.0),
            left_foot: Some(9.0),
            ..Default::default()
        };
        original.attributes.insert("vision".into(), 13.0);
        original.positions.insert("ST".into(), 16.0);
        let mut draft = original.clone();
        assert!(overlay(&mut draft, "creativity", 17));
        assert!(overlay(&mut draft, "leftFoot", 14));
        assert!(overlay(&mut draft, "pos:ST", 19));
        assert_eq!(observed(&draft, "creativity"), Some(17));
        assert_eq!(observed(&draft, "pos:ST"), Some(19));
        assert_eq!(observed(&draft, "leftFoot"), Some(14));
        assert_eq!(observed(&original, "creativity"), Some(13));
        assert!(!overlay(&mut draft, "staff:ca", 200));
        assert!(!overlay(&mut draft, "CA", 201));
        assert!(!overlay(&mut draft, "pos:unknown", 20));
        assert_eq!(draft.actual_ca, original.actual_ca);
        assert_eq!(draft.potential_ability, original.potential_ability);
        let summary = rca::inspect_ability(&draft, Some("FM2013"), Some("13.3.3f359652"));
        assert!(!summary.auto_match_available);
        assert_eq!(summary.recommended_ca, None);
    }

    #[test]
    fn cancelling_a_review_retains_the_expected_value() {
        let token = Arc::new(AtomicBool::new(false));
        let mut review = Review { pending: Some(token.clone()), ..Default::default() };
        review.originals.insert((42, "passing".into()), 12);
        review.cancel();
        assert!(token.load(Ordering::Acquire));
        assert!(!review.pending());
        assert_eq!(review.originals.len(), 1);
    }
}
