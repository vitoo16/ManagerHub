//! Modular Live Editor panels for Club (Finances & Facilities), Staff (CA/PA & 18 Coaching/Scouting),
//! and Stadium (Capacity & Pitch), backed by [`super::entity_edit`].

use super::super::direct_inputs::NumericParseMode;
use super::super::*;
use managerhub_fm_live::writer::{
    PersonalityField,
    entity_writer::{EntityField, EntityTarget, StadiumField, StaffField},
};
use managerhub_fm_live::{ObservedStadium, RosterObservation, StaffFacet};
use std::num::NonZeroU32;

impl AppView {
    pub(in crate::ui::live) fn live_stadium_editor(
        &self,
        roster: &RosterObservation,
        stadium: &ObservedStadium,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_editor = roster.mode() == ObservationMode::EditorPreview;
        let target = NonZeroU32::new(stadium.uid()).map(EntityTarget::Stadium);
        let mut outer = div().flex().flex_col().gap_3();
        if let Some(t) = target {
            outer = outer.child(self.entity_action_bar("stadium-act", t, is_editor, cx));
        }
        let grid = div().flex().flex_wrap().items_start().gap_3();
        let mut cap_card = div()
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
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().primary)
                    .child(self.t("CAPACITY (LIVE)", "SỨC CHỨA (LIVE)")),
            );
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
            .gap_1();
        let mut info_hdr = div()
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
                    .child(self.t("PITCH & INFRASTRUCTURE", "MẶT SÂN & HẠ TẦNG")),
            );
        if is_editor
            && let Some(t) = target
            && let Some(sd) = stadium.details()
        {
            info_hdr = info_hdr.child(
                Button::new("stadium-preset-pitch")
                    .xsmall()
                    .primary()
                    .disabled(self.busy || sd.pitch_condition >= 200)
                    .label(self.t("Perfect Pitch (100%)", "Mặt cỏ 100%"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.entity_editor.stage(
                            t,
                            EntityField::Stadium(StadiumField::PitchCondition),
                            i32::from(sd.pitch_condition),
                            200,
                        );
                        cx.notify();
                    })),
            );
        }
        info_card = info_card.child(info_hdr);

        if let Some(sd) = stadium.details()
            && let Some(t) = target
        {
            let pos_int = NumericParseMode::Integer {
                allow_negative: false,
            };
            cap_card = cap_card
                .child(self.entity_direct_input_row(
                    "st-cap",
                    t,
                    EntityField::Stadium(StadiumField::Capacity),
                    self.t("Total Capacity", "Tổng sức chứa"),
                    sd.capacity,
                    pos_int,
                    |v| v.to_string(),
                    self.live.direct_inputs.stad_cap.clone(),
                    92.0,
                    is_editor,
                    cx,
                ))
                .child(self.entity_direct_input_row(
                    "st-seat",
                    t,
                    EntityField::Stadium(StadiumField::SeatingCapacity),
                    self.t("Seating Capacity", "Ghế ngồi"),
                    sd.seating_capacity,
                    pos_int,
                    |v| v.to_string(),
                    self.live.direct_inputs.stad_seat.clone(),
                    92.0,
                    is_editor,
                    cx,
                ))
                .child(self.entity_direct_input_row(
                    "st-exp",
                    t,
                    EntityField::Stadium(StadiumField::ExpansionCapacity),
                    self.t("Expansion Capacity", "Mở rộng tối đa"),
                    sd.expansion_capacity,
                    pos_int,
                    |v| v.to_string(),
                    self.live.direct_inputs.stad_exp.clone(),
                    92.0,
                    is_editor,
                    cx,
                ))
                .child(property(
                    self.t("Used Capacity", "Sức chứa sử dụng").into(),
                    sd.used_capacity.to_string(),
                    cx,
                ))
                .child(property(
                    self.t("All-Seater Comp Capacity", "Giải đấu toàn ghế")
                        .into(),
                    if sd.all_seater_capacity > 0 {
                        sd.all_seater_capacity.to_string()
                    } else {
                        self.missing_live().into()
                    },
                    cx,
                ));

            if let Some(owner) = sd
                .owner_club_uid
                .and_then(|c_uid| roster.clubs().club(c_uid))
            {
                let c_uid = owner.club().uid();
                info_card = info_card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("Owner Club", "CLB chủ quản")),
                        )
                        .child(
                            Button::new(("stadium-owner-club", c_uid as usize))
                                .xsmall()
                                .ghost()
                                .label(format!("{} ↗", owner.club().name()))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_club(c_uid);
                                    cx.notify();
                                })),
                        ),
                );
            } else {
                info_card = info_card.child(property(
                    self.t("Owner Club", "CLB chủ quản").into(),
                    self.missing_live().into(),
                    cx,
                ));
            }
            let cur_extras = self.live.entity_editor.current_value(
                t,
                EntityField::Stadium(StadiumField::Extras),
                i32::from(sd.extras),
            );
            let extra_toggles: [(u8, &str, &str); 3] = [
                (0x02, "Under-Soil Heating", "Sưởi mặt cỏ"),
                (0x01, "Retractable Roof", "Mái vòm di động"),
                (0x04, "Covered", "Mái che"),
            ];
            info_card = info_card
                .child(self.entity_direct_input_row(
                    "st-pitch",
                    t,
                    EntityField::Stadium(StadiumField::PitchCondition),
                    self.t("Pitch Condition", "Tình trạng mặt cỏ"),
                    i32::from(sd.pitch_condition),
                    NumericParseMode::PercentScaled { scale: 2.0 },
                    |v| format!("{:.0}%", f32::from(v as u8) / 2.0),
                    self.live.direct_inputs.stad_pitch.clone(),
                    76.0,
                    is_editor,
                    cx,
                ))
                .child(self.entity_direct_input_row(
                    "st-decay",
                    t,
                    EntityField::Stadium(StadiumField::Decay),
                    self.t("Stadium Decay (0 = New)", "Độ xuống cấp (0 = Mới)"),
                    i32::from(sd.decay.min(100)),
                    pos_int,
                    |v| format!("{v}/100"),
                    self.live.direct_inputs.stad_decay.clone(),
                    76.0,
                    is_editor,
                    cx,
                ))
                .child(property(
                    self.t("Built Date", "Năm xây dựng").into(),
                    sd.build_date
                        .filter(|d| !contract_date_is_unset(*d))
                        .map(|d| d.to_string())
                        .unwrap_or_else(|| self.missing_live().into()),
                    cx,
                ))
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t(
                                    "Stadium Extras (Live Toggle)",
                                    "Tiện nghi sân (Bật/tắt Live)",
                                )),
                        )
                        .child(div().flex().flex_wrap().gap_1().children(
                            extra_toggles.into_iter().map(|(bit, en, vi_l)| {
                                let on = (cur_extras as u8 & bit) != 0;
                                let btn = Button::new(("st-extra-bit", bit as usize))
                                    .xsmall()
                                    .disabled(!is_editor || self.busy)
                                    .label(format!(
                                        "{} {}",
                                        if on { "✓" } else { "+" },
                                        self.t(en, vi_l)
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let next = (cur_extras as u8 ^ bit) as i32;
                                        this.live.entity_editor.stage(
                                            t,
                                            EntityField::Stadium(StadiumField::Extras),
                                            i32::from(sd.extras),
                                            next,
                                        );
                                        cx.notify();
                                    }));
                                if on { btn.primary() } else { btn.outline() }
                            }),
                        )),
                );
        }
        outer.child(grid.child(cap_card).child(info_card))
    }

    pub(in crate::ui::live) fn live_staff_coaching_editor(
        &self,
        staff: StaffFacet<'_>,
        is_editor: bool,
        show_action_bar: bool,
        include_personality: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(sa) = staff.ability_and_ratings() else {
            return div()
                .p_3()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(if is_editor {
                    self.t(
                        "Staff coaching attributes unavailable for this record.",
                        "Không có dữ liệu chỉ số huấn luyện cho nhân sự này.",
                    )
                } else {
                    self.t(
                        "Switch to Editor mode to view & edit Staff CA/PA and 18 coaching/scouting attributes.",
                        "Chuyển sang Chế độ Editor để xem & chỉnh CA/PA và 18 chỉ số huấn luyện/tuyển trạch.",
                    )
                });
        };
        let Some(target) = NonZeroU32::new(staff.uid()).map(EntityTarget::Staff) else {
            return div();
        };
        let coaching_fields: &[(&'static str, StaffField, &'static str, u8)] = &[
            (
                "stf-att",
                StaffField::Attacking,
                self.t("Attacking", "Tấn công"),
                sa.attacking,
            ),
            (
                "stf-def",
                StaffField::Defending,
                self.t("Defending", "Phòng ngự"),
                sa.defending,
            ),
            (
                "stf-fit",
                StaffField::Fitness,
                self.t("Fitness", "Thể lực"),
                sa.fitness,
            ),
            (
                "stf-gk",
                StaffField::Goalkeepers,
                self.t("Goalkeepers", "Thủ môn"),
                sa.goalkeepers,
            ),
            (
                "stf-men",
                StaffField::Mental,
                self.t("Mental", "Tinh thần"),
                sa.mental,
            ),
            (
                "stf-tac",
                StaffField::Tactical,
                self.t("Tactical", "Chiến thuật"),
                sa.tactical,
            ),
            (
                "stf-tec",
                StaffField::Technical,
                self.t("Technical", "Kỹ thuật"),
                sa.technical,
            ),
            (
                "stf-man",
                StaffField::ManManagement,
                self.t("Man Management", "Quản lý nhân sự"),
                sa.man_management,
            ),
            (
                "stf-yng",
                StaffField::WorkingWithYoungsters,
                self.t("Working with Youngsters", "Đào tạo trẻ"),
                sa.working_with_youngsters,
            ),
            (
                "stf-plc",
                StaffField::PlayerCoaching,
                self.t("Player Coaching", "Huấn luyện cầu thủ"),
                sa.player_coaching,
            ),
        ];
        let mental_fields: &[(&'static str, StaffField, &'static str, u8)] = &[
            (
                "stf-adp",
                StaffField::Adaptability,
                self.t("Adaptability", "Thích nghi"),
                sa.adaptability,
            ),
            (
                "stf-det",
                StaffField::Determination,
                self.t("Determination", "Quyết tâm"),
                sa.determination,
            ),
            (
                "stf-dis",
                StaffField::LevelOfDiscipline,
                self.t("Level of Discipline", "Kỷ luật"),
                sa.level_of_discipline,
            ),
            (
                "stf-mot",
                StaffField::Motivating,
                self.t("Motivating", "Động viên"),
                sa.motivating,
            ),
            (
                "stf-tk",
                StaffField::TacticalKnowledge,
                self.t("Tactical Knowledge", "Kiến thức chiến thuật"),
                sa.tactical_knowledge,
            ),
        ];
        let scouting_fields: &[(&'static str, StaffField, &'static str, u8)] = &[
            (
                "stf-jpa",
                StaffField::JudgingPlayerAbility,
                self.t("Judging Player Ability", "Đánh giá năng lực (JPA)"),
                sa.judging_player_ability,
            ),
            (
                "stf-jpp",
                StaffField::JudgingPlayerPotential,
                self.t("Judging Player Potential", "Đánh giá tiềm năng (JPP)"),
                sa.judging_player_potential,
            ),
            (
                "stf-phy",
                StaffField::Physiotherapy,
                self.t("Physiotherapy", "Vật lý trị liệu"),
                sa.physiotherapy,
            ),
        ];

        let build_group = |title: &'static str,
                           rows: &[(&'static str, StaffField, &'static str, u8)],
                           cx: &mut Context<Self>| {
            let mut card = div()
                .flex_1()
                .min_w(px(230.))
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
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().primary)
                        .child(title),
                );
            for &(id, field, label, val) in rows {
                card = card.child(self.entity_stepper(
                    id,
                    target,
                    EntityField::Staff(field),
                    label,
                    i32::from(val),
                    1,
                    |v| v.to_string(),
                    is_editor,
                    cx,
                ));
            }
            card
        };

        let pos_int = NumericParseMode::Integer {
            allow_negative: false,
        };
        let top_bar = div()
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
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .pb_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(self.t(
                                "ABILITY & REPUTATION (DIRECT INPUT)",
                                "NĂNG LỰC & DANH TIẾNG (NHẬP TRỰC TIẾP)",
                            )),
                    )
                    .when(is_editor, |hdr| {
                        hdr.child(
                            Button::new("staff-live-max-20")
                                .xsmall()
                                .primary()
                                .disabled(self.busy)
                                .label(
                                    self.t("Max All 20/20 + CA/PA 200", "Tối đa 20/20 + CA/PA 200"),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.entity_editor.stage(
                                        target,
                                        EntityField::Staff(StaffField::CurrentAbility),
                                        i32::from(sa.current_ability),
                                        200,
                                    );
                                    this.live.entity_editor.stage(
                                        target,
                                        EntityField::Staff(StaffField::PotentialAbility),
                                        i32::from(sa.potential_ability),
                                        200,
                                    );
                                    for (field, base) in [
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
                                        (
                                            StaffField::JudgingPlayerAbility,
                                            sa.judging_player_ability,
                                        ),
                                        (
                                            StaffField::JudgingPlayerPotential,
                                            sa.judging_player_potential,
                                        ),
                                        (StaffField::LevelOfDiscipline, sa.level_of_discipline),
                                        (StaffField::Motivating, sa.motivating),
                                        (StaffField::Physiotherapy, sa.physiotherapy),
                                        (StaffField::TacticalKnowledge, sa.tactical_knowledge),
                                    ] {
                                        this.live.entity_editor.stage(
                                            target,
                                            EntityField::Staff(field),
                                            i32::from(base),
                                            20,
                                        );
                                    }
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(220.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(self.entity_direct_input_row(
                                "stf-ca",
                                target,
                                EntityField::Staff(StaffField::CurrentAbility),
                                self.t("Current Ability (CA)", "Năng lực (CA)"),
                                i32::from(sa.current_ability),
                                pos_int,
                                |v| v.to_string(),
                                self.live.direct_inputs.staff_ca.clone(),
                                72.0,
                                is_editor,
                                cx,
                            ))
                            .child(self.entity_direct_input_row(
                                "stf-pa",
                                target,
                                EntityField::Staff(StaffField::PotentialAbility),
                                self.t("Potential Ability (PA)", "Tiềm năng (PA)"),
                                i32::from(sa.potential_ability),
                                pos_int,
                                |v| v.to_string(),
                                self.live.direct_inputs.staff_pa.clone(),
                                72.0,
                                is_editor,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(240.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(self.entity_direct_input_row(
                                "stf-rep-home",
                                target,
                                EntityField::Staff(StaffField::HomeReputation),
                                self.t("Home Reputation", "Danh tiếng quốc nội"),
                                i32::from(sa.home_reputation),
                                pos_int,
                                |v| v.to_string(),
                                self.live.direct_inputs.staff_home_rep.clone(),
                                80.0,
                                is_editor,
                                cx,
                            ))
                            .child(self.entity_direct_input_row(
                                "stf-rep-cur",
                                target,
                                EntityField::Staff(StaffField::CurrentReputation),
                                self.t("Current Reputation", "Danh tiếng hiện tại"),
                                i32::from(sa.current_reputation),
                                pos_int,
                                |v| v.to_string(),
                                self.live.direct_inputs.staff_cur_rep.clone(),
                                80.0,
                                is_editor,
                                cx,
                            ))
                            .child(self.entity_direct_input_row(
                                "stf-rep-world",
                                target,
                                EntityField::Staff(StaffField::WorldReputation),
                                self.t("World Reputation", "Danh tiếng thế giới"),
                                i32::from(sa.world_reputation),
                                pos_int,
                                |v| v.to_string(),
                                self.live.direct_inputs.staff_world_rep.clone(),
                                80.0,
                                is_editor,
                                cx,
                            )),
                    ),
            );

        let grid = if include_personality {
            // Balanced 3-Column Studio Grid: Coaching (10) | Mental, Scouting & Medical (8) | Personality (8)
            let mut mental_and_scout = div()
                .flex_1()
                .min_w(px(240.))
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .pb_1()
                        .mb(px(2.))
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().primary)
                        .child(self.t("MENTAL & TACTICAL (5)", "TINH THẦN & CHIẾN THUẬT (5)")),
                );
            for &(id, field, label, val) in mental_fields {
                mental_and_scout = mental_and_scout.child(self.entity_stepper(
                    id,
                    target,
                    EntityField::Staff(field),
                    label,
                    i32::from(val),
                    1,
                    |v| v.to_string(),
                    is_editor,
                    cx,
                ));
            }
            mental_and_scout = mental_and_scout.child(
                div()
                    .pt_2()
                    .pb_1()
                    .mb(px(2.))
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().primary)
                    .child(self.t("SCOUTING & MEDICAL (3)", "TUYỂN TRẠCH & Y TẾ (3)")),
            );
            for &(id, field, label, val) in scouting_fields {
                mental_and_scout = mental_and_scout.child(self.entity_stepper(
                    id,
                    target,
                    EntityField::Staff(field),
                    label,
                    i32::from(val),
                    1,
                    |v| v.to_string(),
                    is_editor,
                    cx,
                ));
            }

            let mut pers_col = div()
                .flex_1()
                .min_w(px(240.))
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .pb_1()
                        .mb(px(2.))
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().primary)
                        .child(self.t("PERSONALITY (8)", "TÍNH CÁCH (8)")),
                );
            if let Some(p) = staff.personality() {
                for (id, pf, label, val) in [
                    (
                        "stf-ed-p-adp",
                        PersonalityField::Adaptability,
                        self.t("Adaptability", "Thích nghi"),
                        p.adaptability,
                    ),
                    (
                        "stf-ed-p-amb",
                        PersonalityField::Ambition,
                        self.t("Ambition", "Tham vọng"),
                        p.ambition,
                    ),
                    (
                        "stf-ed-p-loy",
                        PersonalityField::Loyalty,
                        self.t("Loyalty", "Trung thành"),
                        p.loyalty,
                    ),
                    (
                        "stf-ed-p-pre",
                        PersonalityField::Pressure,
                        self.t("Pressure", "Chịu áp lực"),
                        p.pressure,
                    ),
                    (
                        "stf-ed-p-pro",
                        PersonalityField::Professionalism,
                        self.t("Professionalism", "Chuyên nghiệp"),
                        p.professionalism,
                    ),
                    (
                        "stf-ed-p-spo",
                        PersonalityField::Sportsmanship,
                        self.t("Sportsmanship", "Tinh thần thể thao"),
                        p.sportsmanship,
                    ),
                    (
                        "stf-ed-p-tmp",
                        PersonalityField::Temperament,
                        self.t("Temperament", "Kiềm chế"),
                        p.temperament,
                    ),
                    (
                        "stf-ed-p-con",
                        PersonalityField::Controversy,
                        self.t("Controversy", "Gây tranh cãi"),
                        p.controversy,
                    ),
                ] {
                    pers_col = pers_col.child(self.entity_stepper(
                        id,
                        target,
                        EntityField::Staff(StaffField::Personality(pf)),
                        label,
                        i32::from(val),
                        1,
                        |v| v.to_string(),
                        is_editor,
                        cx,
                    ));
                }
            } else {
                pers_col = pers_col.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Personality unavailable for this record.",
                            "Không có dữ liệu tính cách.",
                        )),
                );
            }

            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_3()
                .child(build_group(
                    self.t("COACHING (10)", "HUẤN LUYỆN (10)"),
                    coaching_fields,
                    cx,
                ))
                .child(mental_and_scout)
                .child(pers_col)
        } else {
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_3()
                .child(build_group(
                    self.t("COACHING (10)", "HUẤN LUYỆN (10)"),
                    coaching_fields,
                    cx,
                ))
                .child(build_group(
                    self.t("MENTAL & TACTICAL (5)", "TINH THẦN & CHIẾN THUẬT (5)"),
                    mental_fields,
                    cx,
                ))
                .child(build_group(
                    self.t("SCOUTING & MEDICAL (3)", "TUYỂN TRẠCH & Y TẾ (3)"),
                    scouting_fields,
                    cx,
                ))
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .when(show_action_bar, |col| {
                col.child(self.entity_action_bar("staff-coach-act", target, is_editor, cx))
            })
            .child(top_bar)
            .child(grid)
    }
}
