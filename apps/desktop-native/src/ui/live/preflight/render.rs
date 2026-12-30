//! GPUI rendering for Live Editor draft summaries, field review table, and Auto Match CA controls.

use super::super::*;
use crate::live_review::FieldReview;
use managerhub_domain::rca::{AbilitySnapshot, DraftCa};

impl AppView {
    pub(in crate::ui::live) fn local_draft_summary(
        &self,
        p_uid: u32,
        draft_count: usize,
    ) -> String {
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
            "ppm_low" => self
                .t("Preferred Moves (1–32)", "Thói quen PPM (1–32)")
                .into(),
            "ppm_high" => self
                .t("Preferred Moves (33–64)", "Thói quen PPM (33–64)")
                .into(),
            "injury_min_days" => self
                .t("Injury Min Days", "Chấn thương (ngày tối thiểu)")
                .into(),
            "injury_extra_days" => self
                .t("Injury Max Days", "Chấn thương (ngày tối đa)")
                .into(),
            "min_fee_release" => self.t("Min Fee Release Clause", "Phí giải phóng HĐ").into(),
            "birth_date" => self.t("Birth Date (DOB)", "Ngày sinh (DOB)").into(),
            "squad_status" => self.t("Squad Status", "Vai trò đội hình").into(),
            "contract_happiness" => self.t("Contract Happiness", "Mức hài lòng HĐ").into(),
            k if k.starts_with("pos:") => k[4..].to_owned(),
            k => self.live_attribute_label(k, k),
        }
    }

    pub(in crate::ui::live) fn live_field_review(
        &self,
        uid: u32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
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
                let field: FieldReview = row.clone();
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

    pub(in crate::ui::live) fn edit_player_rating(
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
}
