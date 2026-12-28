//! Full 31-field Live Human Manager Editor (`HUMAN_NON_PLAYER`):
//! - Direct typed inputs for Manager CA, PA, Home / Current / World Reputations
//! - 18 Coaching, Mental & Scouting ratings (1–20) + 1-click Max All 20/20 + CA/PA 200
//! - 8 Live Personality ratings (1–20) backed by `EntityTarget::Staff` CAS + Undo.

use super::super::*;
use managerhub_fm_live::writer::{
    PersonalityField,
    entity_writer::{EntityField, EntityTarget, StaffField},
};
use std::num::NonZeroU32;

impl AppView {
    pub(super) fn live_personal_manager_panel(
        &self,
        observation: &Observation,
        human: Option<&managerhub_fm_live::ObservedStaff>,
        facet: Option<&managerhub_fm_live::StaffFacet<'_>>,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap_3();
        let Some(h) = human else {
            return panel.child(
                div()
                    .p_3()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No active Human Manager record was found in this observation.",
                        "Không tìm thấy bản ghi HLV người chơi trong phiên quan sát này.",
                    )),
            );
        };
        let uid = h.uid();
        let target = NonZeroU32::new(uid).map(EntityTarget::Staff);

        // Top 2-column grid: Manager Details & Contract (left) + Live Personality 1–20 (right)
        let mut info_card = div()
            .flex_1()
            .min_w(px(260.))
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .pb_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().primary)
                    .child(self.t("MANAGER DETAILS & CONTRACT", "THÔNG TIN & HỢP ĐỒNG HLV")),
            )
            .child(property(
                self.t("Full Name", "Họ tên").into(),
                h.name().to_owned(),
                cx,
            ))
            .child(property("UID".into(), uid.to_string(), cx))
            .child(property(
                self.t("Club", "Câu lạc bộ").into(),
                h.club()
                    .map(|c| format!("{} (UID {})", c.club().name(), c.club().uid()))
                    .unwrap_or_else(|| self.t("Unemployed", "Tự do").into()),
                cx,
            ))
            .child(property(
                self.t("Birth Date / Age", "Ngày sinh / Tuổi").into(),
                match (
                    facet.and_then(|f| f.birth_date()),
                    facet.and_then(|f| f.calendar_age(observation.candidate_game_date())),
                ) {
                    (Some(d), Some(a)) => format!("{d} ({a} {})", self.t("yo", "tuổi")),
                    (Some(d), None) => d.to_string(),
                    _ => self.missing_live().into(),
                },
                cx,
            ))
            .child(property(
                self.t("Nationality", "Quốc tịch").into(),
                facet
                    .and_then(|f| f.primary_nation())
                    .map(|n| n.name().to_owned())
                    .unwrap_or_else(|| self.missing_live().into()),
                cx,
            ));

        if let Some(f) = facet {
            info_card = info_card.child(self.live_contract_slots(f.contracts(), cx));
        }

        let mut pers_card = div()
            .flex_1()
            .min_w(px(260.))
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .pb_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(self.t("PERSONALITY (1–20 LIVE)", "TÍNH CÁCH HLV (1–20 LIVE)")),
                    )
                    .when_some(
                        target
                            .filter(|_| is_editor)
                            .zip(facet.and_then(|f| f.personality())),
                        |hdr, (t, p)| {
                            hdr.child(
                                Button::new("mgr-pers-model-pro")
                                    .xsmall()
                                    .outline()
                                    .disabled(self.busy)
                                    .label(self.t("Model Pro", "Chuẩn chuyên nghiệp"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        for (pf, base, goal) in [
                                            (PersonalityField::Adaptability, p.adaptability, 20),
                                            (PersonalityField::Ambition, p.ambition, 20),
                                            (PersonalityField::Loyalty, p.loyalty, 20),
                                            (PersonalityField::Pressure, p.pressure, 20),
                                            (
                                                PersonalityField::Professionalism,
                                                p.professionalism,
                                                20,
                                            ),
                                            (PersonalityField::Sportsmanship, p.sportsmanship, 18),
                                            (PersonalityField::Temperament, p.temperament, 18),
                                            (PersonalityField::Controversy, p.controversy, 1),
                                        ] {
                                            this.live.entity_editor.stage(
                                                t,
                                                EntityField::Staff(StaffField::Personality(pf)),
                                                i32::from(base),
                                                goal,
                                            );
                                        }
                                        cx.notify();
                                    })),
                            )
                        },
                    ),
            );
        if let Some(p) = facet.and_then(|f| f.personality())
            && let Some(t) = target
        {
            for (id, pf, label, value) in [
                (
                    "mgr-p-adp",
                    PersonalityField::Adaptability,
                    self.t("Adaptability", "Thích nghi"),
                    p.adaptability,
                ),
                (
                    "mgr-p-amb",
                    PersonalityField::Ambition,
                    self.t("Ambition", "Tham vọng"),
                    p.ambition,
                ),
                (
                    "mgr-p-loy",
                    PersonalityField::Loyalty,
                    self.t("Loyalty", "Trung thành"),
                    p.loyalty,
                ),
                (
                    "mgr-p-pre",
                    PersonalityField::Pressure,
                    self.t("Pressure", "Chịu áp lực"),
                    p.pressure,
                ),
                (
                    "mgr-p-pro",
                    PersonalityField::Professionalism,
                    self.t("Professionalism", "Chuyên nghiệp"),
                    p.professionalism,
                ),
                (
                    "mgr-p-spo",
                    PersonalityField::Sportsmanship,
                    self.t("Sportsmanship", "Tinh thần thể thao"),
                    p.sportsmanship,
                ),
                (
                    "mgr-p-tmp",
                    PersonalityField::Temperament,
                    self.t("Temperament", "Kiềm chế"),
                    p.temperament,
                ),
                (
                    "mgr-p-con",
                    PersonalityField::Controversy,
                    self.t("Controversy", "Gây tranh cãi"),
                    p.controversy,
                ),
            ] {
                pers_card = pers_card.child(self.entity_stepper(
                    id,
                    t,
                    EntityField::Staff(StaffField::Personality(pf)),
                    label,
                    i32::from(value),
                    1,
                    |v| v.to_string(),
                    is_editor,
                    cx,
                ));
            }
        } else {
            pers_card = pers_card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Personality block unavailable for this manager.",
                        "Không đọc được khối tính cách cho HLV này.",
                    )),
            );
        }

        // Full 31-field Staff Coaching + CA/PA + 3 Reputations Live Editor right below!
        if let Some(f) = facet.copied() {
            panel = panel.child(self.live_staff_coaching_editor(f, is_editor, true, false, cx));
        }
        panel = panel.child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_3()
                .child(info_card)
                .child(pers_card),
        );
        panel
    }
}
