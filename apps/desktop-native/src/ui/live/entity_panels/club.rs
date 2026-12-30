//! Modular Live Editor panels for Club (Finances & Facilities), Staff (CA/PA & 18 Coaching/Scouting),
//! and Stadium (Capacity & Pitch), backed by [`super::entity_edit`].

use super::super::direct_inputs::NumericParseMode;
use super::super::entity_edit::format_gbp_signed;
use super::super::*;
use managerhub_fm_live::RosterObservation;
use managerhub_fm_live::writer::entity_writer::{ClubField, EntityField, EntityTarget};
use std::num::NonZeroU32;

impl AppView {
    pub(in crate::ui::live) fn live_club_finance_editor(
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
                    .child(self.entity_direct_input_row(
                        "club-max-wage",
                        t,
                        EntityField::Club(ClubField::MaxWageGbp),
                        self.t("Max Player Wage / wk", "Mức lương tối đa / tuần"),
                        fin.max_wage_gbp.max(0),
                        pos_int,
                        format_gbp_signed,
                        self.live.direct_inputs.club_max_wage.clone(),
                        124.0,
                        is_editor,
                        cx,
                    ))
                    .child(property(
                        self.t("Current Weekly Wage Bill", "Quỹ lương tuần đang chi")
                            .into(),
                        format_gbp_signed(fin.weekly_wage_used_gbp),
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
        panel
            .child(self.live_club_governance_and_debts_cards(observation, club, cx))
            .child(self.live_club_contracts_and_finance(observation, club, true, cx))
    }

    pub(in crate::ui::live) fn live_club_facilities_editor(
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
            if let Some(mor) = details
                .and_then(|d| d.morale)
                .filter(|&m| (1..=20).contains(&m))
            {
                fac_card = fac_card.child(self.entity_stepper(
                    "club-f-morale",
                    t,
                    EntityField::Club(ClubField::Morale),
                    self.t("Club Morale", "Tinh thần CLB"),
                    i32::from(mor),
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
            let pos_int = NumericParseMode::Integer {
                allow_negative: false,
            };
            fac_card = fac_card
                .child(self.entity_direct_input_row(
                    "club-att-avg",
                    t,
                    EntityField::Club(ClubField::AverageAttendance),
                    self.t("Average Attendance", "Khán giả trung bình"),
                    fac.average_attendance,
                    pos_int,
                    |v| v.to_string(),
                    self.live.direct_inputs.club_avg_att.clone(),
                    88.0,
                    is_editor,
                    cx,
                ))
                .child(self.entity_direct_input_row(
                    "club-att-min",
                    t,
                    EntityField::Club(ClubField::MinAttendance),
                    self.t("Min Attendance", "Khán giả thấp nhất"),
                    fac.min_attendance,
                    pos_int,
                    |v| v.to_string(),
                    self.live.direct_inputs.club_min_att.clone(),
                    88.0,
                    is_editor,
                    cx,
                ))
                .child(self.entity_direct_input_row(
                    "club-att-max",
                    t,
                    EntityField::Club(ClubField::MaxAttendance),
                    self.t("Max Attendance", "Khán giả cao nhất"),
                    fac.max_attendance,
                    pos_int,
                    |v| v.to_string(),
                    self.live.direct_inputs.club_max_att.clone(),
                    88.0,
                    is_editor,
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
}
