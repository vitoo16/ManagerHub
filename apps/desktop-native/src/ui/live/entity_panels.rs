//! Modular Live Editor panels for Club (Finances & Facilities), Staff (CA/PA & 18 Coaching/Scouting),
//! and Stadium (Capacity & Pitch), backed by [`super::entity_edit`].

use super::direct_inputs::NumericParseMode;
use super::entity_edit::format_gbp_signed;
use super::*;
use managerhub_fm_live::writer::entity_writer::{
    ClubField, EntityField, EntityTarget, StadiumField, StaffField,
};
use managerhub_fm_live::{ObservedStadium, RosterObservation, StaffFacet};
use std::num::NonZeroU32;

impl AppView {
    pub(super) fn live_club_finance_editor(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_editor = observation.roster().mode() == ObservationMode::EditorPreview;
        let uid = club.club().uid();
        let target = NonZeroU32::new(uid).map(EntityTarget::Club);
        let mut panel = div().flex().flex_col().gap_3();
        if let Some(t) = target {
            panel = panel.child(self.entity_action_bar("club-fin-act", t, is_editor, cx));
        }
        if let Some(fin) = club.details().and_then(|d| d.finance) {
            let mut card = div()
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap_1();
            let mut header = div()
                .pb_1()
                .border_b_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().primary)
                        .child(self.t("CLUB FINANCES (LIVE)", "TÀI CHÍNH CLB (LIVE)")),
                );
            if is_editor && let Some(t) = target {
                header = header.child(
                    Button::new("club-preset-sugardaddy")
                        .xsmall()
                        .primary()
                        .disabled(self.busy)
                        .label(self.t("Sugardaddy (+£100M)", "Tài phiệt (+£100M)"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let next_bal = fin.balance_gbp.saturating_add(100_000_000);
                            let next_tb =
                                fin.remaining_transfer_budget_gbp.saturating_add(50_000_000);
                            let next_sb = fin.season_transfer_budget_gbp.saturating_add(50_000_000);
                            let next_wb = fin.weekly_wage_budget_gbp.saturating_add(500_000);
                            this.live.entity_editor.stage(
                                t,
                                EntityField::Club(ClubField::BalanceGbp),
                                fin.balance_gbp,
                                next_bal,
                            );
                            this.live.entity_editor.stage(
                                t,
                                EntityField::Club(ClubField::RemainingTransferBudget),
                                fin.remaining_transfer_budget_gbp,
                                next_tb,
                            );
                            this.live.entity_editor.stage(
                                t,
                                EntityField::Club(ClubField::SeasonTransferBudget),
                                fin.season_transfer_budget_gbp,
                                next_sb,
                            );
                            this.live.entity_editor.stage(
                                t,
                                EntityField::Club(ClubField::WeeklyWageBudget),
                                fin.weekly_wage_budget_gbp,
                                next_wb,
                            );
                            cx.notify();
                        })),
                );
            }
            card = card.child(header);
            if let Some(t) = target {
                let signed_int = NumericParseMode::Integer {
                    allow_negative: true,
                };
                let pos_int = NumericParseMode::Integer {
                    allow_negative: false,
                };
                card = card
                    .child(self.entity_direct_input_row(
                        "club-bal",
                        t,
                        EntityField::Club(ClubField::BalanceGbp),
                        self.t("Cash Balance", "Số dư quỹ (Balance)"),
                        fin.balance_gbp,
                        signed_int,
                        format_gbp_signed,
                        self.live.direct_inputs.club_balance.clone(),
                        124.0,
                        is_editor,
                        cx,
                    ))
                    .child(self.entity_direct_input_row(
                        "club-tb",
                        t,
                        EntityField::Club(ClubField::RemainingTransferBudget),
                        self.t(
                            "Remaining Transfer Budget",
                            "Ngân sách chuyển nhượng còn lại",
                        ),
                        fin.remaining_transfer_budget_gbp,
                        pos_int,
                        format_gbp_signed,
                        self.live.direct_inputs.club_rem_xfer.clone(),
                        124.0,
                        is_editor,
                        cx,
                    ))
                    .child(self.entity_direct_input_row(
                        "club-stb",
                        t,
                        EntityField::Club(ClubField::SeasonTransferBudget),
                        self.t("Season Transfer Budget", "Ngân sách chuyển nhượng cả mùa"),
                        fin.season_transfer_budget_gbp,
                        pos_int,
                        format_gbp_signed,
                        self.live.direct_inputs.club_season_xfer.clone(),
                        124.0,
                        is_editor,
                        cx,
                    ))
                    .child(self.entity_direct_input_row(
                        "club-rev",
                        t,
                        EntityField::Club(ClubField::TransferRevenuePct),
                        self.t(
                            "Transfer Revenue Retained",
                            "Tỷ lệ giữ lại tiền bán cầu thủ",
                        ),
                        i32::from(fin.transfer_revenue_pct),
                        pos_int,
                        |v| format!("{v}%"),
                        self.live.direct_inputs.club_xfer_pct.clone(),
                        84.0,
                        is_editor,
                        cx,
                    ))
                    .child(self.entity_direct_input_row(
                        "club-wb",
                        t,
                        EntityField::Club(ClubField::WeeklyWageBudget),
                        self.t("Weekly Wage Budget", "Ngân sách lương tuần"),
                        fin.weekly_wage_budget_gbp,
                        pos_int,
                        format_gbp_signed,
                        self.live.direct_inputs.club_wage_budget.clone(),
                        124.0,
                        is_editor,
                        cx,
                    ))
                    .child(property(
                        self.t("Current Weekly Wage Bill", "Quỹ lương tuần đang chi")
                            .into(),
                        format_gbp_signed(fin.weekly_wage_used_gbp),
                        cx,
                    ))
                    .child(property(
                        self.t("Max Player Wage / wk", "Mức lương tối đa / tuần")
                            .into(),
                        format_gbp_signed(fin.max_wage_gbp),
                        cx,
                    ));
            }
            panel = panel.child(card);
        } else {
            panel = panel.child(
                div()
                    .p_3()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Full financial ledger is available for clubs in active playable leagues.",
                        "Sổ tài chính đầy đủ khả dụng cho các câu lạc bộ thuộc giải đấu đang kích hoạt.",
                    )),
            );
        }
        panel.child(self.live_club_contracts_and_finance(observation, club, true, cx))
    }

    pub(super) fn live_club_facilities_editor(
        &self,
        roster: &RosterObservation,
        club: &ObservedClub,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_editor = roster.mode() == ObservationMode::EditorPreview;
        let details = club.details();
        let uid = club.club().uid();
        let target = NonZeroU32::new(uid).map(EntityTarget::Club);
        let mut outer = div().flex().flex_col().gap_3();
        if let Some(t) = target {
            outer = outer.child(self.entity_action_bar("club-fac-act", t, is_editor, cx));
        }
        let mut grid = div().flex().flex_wrap().items_start().gap_3();
        let mut fac_card = div()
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
        let mut hdr = div()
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
                    .child(self.t("FACILITIES (1 – 20)", "CƠ SỞ VẬT CHẤT (1 – 20)")),
            );
        if is_editor
            && let Some(t) = target
            && let Some(fac) = details.and_then(|d| d.facilities)
        {
            let fin_corp = details
                .and_then(|d| d.finance)
                .map(|f| f.corporate_facilities);
            hdr = hdr.child(
                Button::new("club-preset-max-fac")
                    .xsmall()
                    .primary()
                    .disabled(self.busy)
                    .label(self.t("Max Facilities (20)", "Tối đa CSVC (20)"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        for (field, base) in [
                            (ClubField::TrainingFacilities, fac.training_facilities),
                            (ClubField::YouthFacilities, fac.youth_facilities),
                            (ClubField::JuniorCoaching, fac.junior_coaching),
                            (ClubField::YouthRecruitment, fac.youth_recruitment),
                        ] {
                            this.live.entity_editor.stage(
                                t,
                                EntityField::Club(field),
                                i32::from(base),
                                20,
                            );
                        }
                        if let Some(corp) = fin_corp {
                            this.live.entity_editor.stage(
                                t,
                                EntityField::Club(ClubField::CorporateFacilities),
                                i32::from(corp),
                                20,
                            );
                        }
                        cx.notify();
                    })),
            );
        }
        fac_card = fac_card.child(hdr);

        if let Some(fac) = details.and_then(|d| d.facilities)
            && let Some(t) = target
        {
            fac_card = fac_card
                .child(self.entity_stepper(
                    "club-f-tr",
                    t,
                    EntityField::Club(ClubField::TrainingFacilities),
                    self.t("Training Facilities", "Cơ sở tập luyện"),
                    i32::from(fac.training_facilities),
                    1,
                    |v| format!("{v}/20"),
                    is_editor,
                    cx,
                ))
                .child(self.entity_stepper(
                    "club-f-yf",
                    t,
                    EntityField::Club(ClubField::YouthFacilities),
                    self.t("Youth Facilities", "Cơ sở đào tạo trẻ"),
                    i32::from(fac.youth_facilities),
                    1,
                    |v| format!("{v}/20"),
                    is_editor,
                    cx,
                ))
                .child(self.entity_stepper(
                    "club-f-jc",
                    t,
                    EntityField::Club(ClubField::JuniorCoaching),
                    self.t("Junior Coaching", "Huấn luyện tuyến trẻ"),
                    i32::from(fac.junior_coaching),
                    1,
                    |v| format!("{v}/20"),
                    is_editor,
                    cx,
                ))
                .child(self.entity_stepper(
                    "club-f-yr",
                    t,
                    EntityField::Club(ClubField::YouthRecruitment),
                    self.t("Youth Recruitment", "Mạng lưới tuyển trẻ"),
                    i32::from(fac.youth_recruitment),
                    1,
                    |v| format!("{v}/20"),
                    is_editor,
                    cx,
                ));
            if let Some(fin) = details.and_then(|d| d.finance) {
                fac_card = fac_card.child(self.entity_stepper(
                    "club-f-corp",
                    t,
                    EntityField::Club(ClubField::CorporateFacilities),
                    self.t("Corporate Facilities", "Cơ sở thương mại"),
                    i32::from(fin.corporate_facilities),
                    1,
                    |v| format!("{v}/20"),
                    is_editor,
                    cx,
                ));
            }
            if let Some(rep) = details.and_then(|d| d.reputation) {
                fac_card = fac_card.child(self.entity_direct_input_row(
                    "club-f-rep",
                    t,
                    EntityField::Club(ClubField::Reputation),
                    self.t("Club Reputation", "Danh tiếng CLB"),
                    i32::from(rep),
                    NumericParseMode::Integer {
                        allow_negative: false,
                    },
                    |v| format!("{v} / 10,000"),
                    self.live.direct_inputs.club_rep.clone(),
                    84.0,
                    is_editor,
                    cx,
                ));
            }
            fac_card = fac_card
                .child(property(
                    self.t("Average Attendance", "Khán giả trung bình").into(),
                    fac.average_attendance.to_string(),
                    cx,
                ))
                .child(property(
                    self.t("Min / Max Attendance", "Khán giả thấp / cao nhất")
                        .into(),
                    format!("{} / {}", fac.min_attendance, fac.max_attendance),
                    cx,
                ));
        } else {
            fac_card = fac_card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Facility ratings unavailable for this club.",
                        "Không có dữ liệu cơ sở vật chất cho CLB này.",
                    )),
            );
        }
        grid = grid.child(fac_card);

        if let Some(st) = details
            .and_then(|d| d.stadium_uid)
            .and_then(|s_uid| roster.stadium(s_uid))
        {
            let st_uid = st.uid();
            let mut st_card = div()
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
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(self.t("HOME STADIUM", "SÂN VẬN ĐỘNG NHÀ")),
                        )
                        .child(
                            Button::new(("club-fac-stadium", st_uid as usize))
                                .xsmall()
                                .ghost()
                                .label(self.t("Open Stadium ↗", "Mở trang Sân ↗"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_stadium(st_uid);
                                    cx.notify();
                                })),
                        ),
                )
                .child(property(
                    self.t("Stadium Name", "Tên sân").into(),
                    st.name().to_owned(),
                    cx,
                ));
            if let Some(sd) = st.details() {
                st_card = st_card
                    .child(property(
                        self.t("Capacity", "Sức chứa").into(),
                        sd.capacity.to_string(),
                        cx,
                    ))
                    .child(property(
                        self.t("Seating Capacity", "Sức chứa ghế ngồi").into(),
                        sd.seating_capacity.to_string(),
                        cx,
                    ))
                    .child(property(
                        self.t("Expansion Capacity", "Sức chứa mở rộng tối đa")
                            .into(),
                        if sd.expansion_capacity > 0 {
                            sd.expansion_capacity.to_string()
                        } else {
                            self.missing_live().into()
                        },
                        cx,
                    ))
                    .child(property(
                        self.t("Pitch Condition", "Tình trạng mặt cỏ").into(),
                        format!("{:.0}%", f32::from(sd.pitch_condition) / 2.0),
                        cx,
                    ));
            }
            grid = grid.child(st_card);
        }
        outer.child(grid)
    }

    pub(super) fn live_stadium_editor(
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
            let features: Vec<&str> = [
                sd.has_undersoil_heating()
                    .then_some(self.t("Undersoil Heating", "Sưởi mặt cỏ")),
                sd.has_retractable_roof()
                    .then_some(self.t("Retractable Roof", "Mái vòm di động")),
                sd.is_covered().then_some(self.t("Covered", "Có mái che")),
            ]
            .into_iter()
            .flatten()
            .collect();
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
                .child(property(
                    self.t("Built Date", "Năm xây dựng").into(),
                    sd.build_date
                        .filter(|d| !contract_date_is_unset(*d))
                        .map(|d| d.to_string())
                        .unwrap_or_else(|| self.missing_live().into()),
                    cx,
                ))
                .child(property(
                    self.t("Facilities", "Tiện nghi").into(),
                    if features.is_empty() {
                        self.t("Standard", "Tiêu chuẩn").into()
                    } else {
                        features.join(" · ")
                    },
                    cx,
                ));
        }
        outer.child(grid.child(cap_card).child(info_card))
    }

    pub(super) fn live_staff_coaching_editor(
        &self,
        staff: StaffFacet<'_>,
        is_editor: bool,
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

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.entity_action_bar("staff-coach-act", target, is_editor, cx))
            .child(top_bar)
            .child(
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
                    )),
            )
    }
}
