//! Bilingual FM2013 Staff Job Role badges, Overview 10-Role proficiency matrix,
//! and live CAS-verified 10-Role editor (`*(person + 316) + 0..=9`).

use super::super::*;
use managerhub_fm_live::writer::entity_writer::{
    EntityField, EntityTarget, StaffField, StaffRoleField,
};
use managerhub_fm_live::{StaffFacet, StaffJobCategory, StaffJobType, StaffRoles};

pub(in crate::ui::live) fn staff_job_color(cat: StaffJobCategory, dark: bool) -> Hsla {
    let hex = match (cat, dark) {
        (StaffJobCategory::Management, true) => 0x34d399,
        (StaffJobCategory::Management, false) => 0x059669,
        (StaffJobCategory::Coaching, true) => 0x38bdf8,
        (StaffJobCategory::Coaching, false) => 0x0284c7,
        (StaffJobCategory::Scouting, true) => 0xfbbf24,
        (StaffJobCategory::Scouting, false) => 0xd97706,
        (StaffJobCategory::Medical, true) => 0xfb7185,
        (StaffJobCategory::Medical, false) => 0xe11d48,
        (StaffJobCategory::Board, true) => 0xc084fc,
        (StaffJobCategory::Board, false) => 0x7c3aed,
        (StaffJobCategory::Other, true) => 0x94a3b8,
        (StaffJobCategory::Other, false) => 0x475569,
    };
    rgb(hex).into()
}

pub(in crate::ui::live) fn staff_job_badge(
    label: String,
    cat: StaffJobCategory,
    dark: bool,
) -> Div {
    let col = staff_job_color(cat, dark);
    div()
        .px(px(7.))
        .py(px(1.5))
        .rounded(px(5.))
        .bg(col.opacity(if dark { 0.16 } else { 0.11 }))
        .border_1()
        .border_color(col.opacity(if dark { 0.42 } else { 0.34 }))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(col)
        .truncate()
        .child(label)
}

fn role_label_category(en: &str) -> StaffJobCategory {
    match en {
        "Manager" | "Assistant Manager" => StaffJobCategory::Management,
        "Coach" | "Goalkeeping Coach" | "Fitness Coach" | "Head of Youth Dev" => {
            StaffJobCategory::Coaching
        }
        "Scout" => StaffJobCategory::Scouting,
        "Physio" => StaffJobCategory::Medical,
        "Director of Football" | "Chairman" => StaffJobCategory::Board,
        _ => StaffJobCategory::Other,
    }
}

/// Returns `(label, category, is_active_contract_job)` for Staff headers and Overview.
pub(in crate::ui::live) fn staff_role_display(
    staff: StaffFacet<'_>,
    vi: bool,
) -> (String, StaffJobCategory, bool) {
    if let Some(jt) = staff.job_type()
        && !matches!(jt, StaffJobType::Free | StaffJobType::Unknown(_))
    {
        let label = if vi { jt.label_vi() } else { jt.label_en() };
        return (label.to_owned(), jt.category(), true);
    }
    if let Some(roles) = staff.roles() {
        let (en, vn, score) = roles.primary_role();
        if score >= 12 {
            let role_txt = if vi { vn } else { en };
            return (
                format!("{} · {role_txt}", if vi { "Tự do" } else { "Free" }),
                role_label_category(en),
                false,
            );
        }
    }
    if staff.club().is_none() {
        (
            if vi { "Tự do" } else { "Free Agent" }.to_owned(),
            StaffJobCategory::Other,
            false,
        )
    } else {
        (
            if vi { "Nhân sự" } else { "Staff" }.to_owned(),
            StaffJobCategory::Other,
            false,
        )
    }
}

/// Compact `(short_label, category)` for tables and sidebar lists.
pub(in crate::ui::live) fn staff_role_short(
    staff: StaffFacet<'_>,
    vi: bool,
) -> (String, StaffJobCategory) {
    if let Some(jt) = staff.job_type()
        && !matches!(jt, StaffJobType::Free | StaffJobType::Unknown(_))
    {
        let label = if vi { jt.short_vi() } else { jt.short_en() };
        return (label.to_owned(), jt.category());
    }
    if let Some(roles) = staff.roles() {
        let (en, vn, score) = roles.primary_role();
        if score >= 12 {
            let short = match (en, vi) {
                ("Assistant Manager", false) => "Asst. Manager",
                ("Goalkeeping Coach", false) => "GK Coach",
                ("Head of Youth Dev", false) => "Head of Youth",
                ("Director of Football", false) => "Dir. of Football",
                ("Physio", true) => "Bác sĩ",
                ("Director of Football", true) => "GĐ Bóng đá",
                ("Head of Youth Dev", true) => "Trưởng ĐT trẻ",
                ("Scout", true) => "Tuyển trạch",
                (_, true) => vn,
                (_, false) => en,
            };
            return (short.to_owned(), role_label_category(en));
        }
    }
    (
        if staff.club().is_none() {
            if vi { "Tự do" } else { "Free" }
        } else if vi {
            "Nhân sự"
        } else {
            "Staff"
        }
        .to_owned(),
        StaffJobCategory::Other,
    )
}

/// Club hierarchy rank (`1 = Manager`, `3 = Asst Manager`, ..., `22 = Free`).
pub(in crate::ui::live) fn staff_role_rank(staff: StaffFacet<'_>) -> u8 {
    if let Some(jt) = staff.job_type() {
        return jt.hierarchy_rank();
    }
    if let Some(roles) = staff.roles() {
        let (en, _, score) = roles.primary_role();
        if score >= 12 {
            return match en {
                "Manager" => 30,
                "Assistant Manager" => 31,
                "Coach" => 32,
                "Goalkeeping Coach" => 33,
                "Fitness Coach" => 34,
                "Head of Youth Dev" => 35,
                "Scout" => 36,
                "Physio" => 37,
                "Director of Football" => 38,
                "Chairman" => 39,
                _ => 40,
            };
        }
    }
    50
}

pub(super) fn staff_role_rows(
    roles: StaffRoles,
    vi: bool,
) -> [(&'static str, StaffRoleField, &'static str, u8); 10] {
    let pick = |en: &'static str, vn: &'static str| if vi { vn } else { en };
    [
        (
            "stf-role-mgr",
            StaffRoleField::Manager,
            pick("Manager", "HLV Trưởng"),
            roles.manager,
        ),
        (
            "stf-role-ast",
            StaffRoleField::AssistantManager,
            pick("Assistant Manager", "Trợ lý HLV"),
            roles.assistant_manager,
        ),
        (
            "stf-role-coa",
            StaffRoleField::Coach,
            pick("Coach", "Huấn luyện viên"),
            roles.coach,
        ),
        (
            "stf-role-gkc",
            StaffRoleField::GoalkeepingCoach,
            pick("Goalkeeping Coach", "HLV Thủ môn"),
            roles.goalkeeping_coach,
        ),
        (
            "stf-role-fit",
            StaffRoleField::FitnessCoach,
            pick("Fitness Coach", "HLV Thể lực"),
            roles.fitness_coach,
        ),
        (
            "stf-role-hyd",
            StaffRoleField::HeadOfYouthDevelopment,
            pick("Head of Youth Dev", "Trưởng đào tạo trẻ"),
            roles.head_of_youth_development,
        ),
        (
            "stf-role-sct",
            StaffRoleField::Scout,
            pick("Scout", "Tuyển trạch viên"),
            roles.scout,
        ),
        (
            "stf-role-phy",
            StaffRoleField::Physio,
            pick("Physio", "Bác sĩ vật lý trị liệu"),
            roles.physio,
        ),
        (
            "stf-role-dof",
            StaffRoleField::DirectorOfFootball,
            pick("Director of Football", "Giám đốc bóng đá"),
            roles.director_of_football,
        ),
        (
            "stf-role-chm",
            StaffRoleField::Chairman,
            pick("Chairman", "Chủ tịch"),
            roles.chairman,
        ),
    ]
}

impl AppView {
    /// Compact 2-column Staff Roles (1–20) matrix for Staff Overview Column 1.
    pub(super) fn live_staff_roles_overview_card(
        &self,
        staff: StaffFacet<'_>,
        target: Option<EntityTarget>,
        editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let vi = self.language == Language::Vietnamese;
        let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
        let mut card = div()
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
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(self.t("STAFF ROLES (1–20)", "VAI TRÒ NHÂN SỰ (1–20)")),
                    )
                    .when(editor && staff.roles().is_some(), |hdr| {
                        hdr.child(
                            Button::new("staff-ov-edit-roles")
                                .xsmall()
                                .ghost()
                                .label(self.t("Edit →", "Chỉnh →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.staff_tab = StaffTab::Coaching;
                                    cx.notify();
                                })),
                        )
                    }),
            );

        if let Some(roles) = staff.roles() {
            let rows = staff_role_rows(roles, vi);
            let mut top_row = div().flex().flex_wrap().gap_2();
            let mut bot_row = div().flex().flex_wrap().gap_2();
            for (idx, (_, rf, label, base)) in rows.into_iter().enumerate() {
                let cur = target.map_or(i32::from(base), |t| {
                    self.live.entity_editor.current_value(
                        t,
                        EntityField::Staff(StaffField::Role(rf)),
                        i32::from(base),
                    )
                });
                let strong = cur >= 10;
                let tier_col: Hsla = attribute_tier(i64::from(cur), true)
                    .map(|tier| rgb(palette[tier]).into())
                    .unwrap_or(cx.theme().muted_foreground);
                let pill_bg = if strong {
                    tier_col.opacity(if self.dark { 0.18 } else { 0.12 })
                } else {
                    cx.theme().muted.opacity(0.45)
                };
                let item = div()
                    .flex_1()
                    .min_w(px(148.))
                    .px_2()
                    .py(px(5.))
                    .rounded(px(6.))
                    .bg(cx
                        .theme()
                        .muted
                        .opacity(if self.dark { 0.30 } else { 0.45 }))
                    .border_1()
                    .border_color(if cur >= 15 {
                        tier_col.opacity(0.45)
                    } else {
                        cx.theme().border.opacity(0.55)
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .font_weight(if cur >= 15 {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if strong {
                                cx.theme().foreground
                            } else {
                                cx.theme().muted_foreground
                            })
                            .child(label),
                    )
                    .child(
                        div()
                            .w(px(26.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(pill_bg)
                            .text_center()
                            .font_weight(FontWeight::BOLD)
                            .text_color(if strong {
                                tier_col
                            } else {
                                cx.theme().muted_foreground
                            })
                            .child(cur.to_string()),
                    );
                if idx < 5 {
                    top_row = top_row.child(item);
                } else {
                    bot_row = bot_row.child(item);
                }
            }
            card = card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(top_row)
                    .child(bot_row),
            );
        } else {
            card = card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(if editor {
                        self.t(
                            "Board-only staff record (no 1–20 coaching/backroom role ratings in FM2013).",
                            "Nhân sự ban lãnh đạo (FM2013 không gán điểm vai trò 1–20 cho hồ sơ này).",
                        )
                    } else {
                        self.t(
                            "Switch to Editor mode to view Staff Roles (1–20).",
                            "Chuyển sang Chế độ Editor để xem Vai trò nhân sự (1–20).",
                        )
                    }),
            );
        }
        card
    }

    /// Full live CAS-editable 10-Role proficiency editor inside Staff `Attributes & Presets`.
    pub(super) fn live_staff_roles_editor_card(
        &self,
        target: Option<EntityTarget>,
        roles_opt: Option<StaffRoles>,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let vi = self.language == Language::Vietnamese;
        let (Some(t), Some(roles)) = (target, roles_opt) else {
            return div();
        };
        let rows = staff_role_rows(roles, vi);
        let mut left = div().flex_1().min_w(px(240.)).flex().flex_col().gap(px(2.));
        let mut right = div().flex_1().min_w(px(240.)).flex().flex_col().gap(px(2.));
        for (idx, (id, rf, label, val)) in rows.into_iter().enumerate() {
            let row = self.entity_stepper(
                id,
                t,
                EntityField::Staff(StaffField::Role(rf)),
                label,
                i32::from(val),
                1,
                |v| v.to_string(),
                is_editor,
                cx,
            );
            if idx < 5 {
                left = left.child(row);
            } else {
                right = right.child(row);
            }
        }
        div()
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
                            .child(self.t(
                                "STAFF ROLES PROFICIENCY (LIVE 1–20)",
                                "ĐỘ PHÙ HỢP VAI TRÒ NHÂN SỰ (LIVE 1–20)",
                            )),
                    )
                    .when(is_editor, |hdr| {
                        hdr.child(
                            Button::new("staff-roles-max-20")
                                .xsmall()
                                .outline()
                                .disabled(self.busy)
                                .label(self.t("All Roles 20/20", "Tất cả vai trò 20/20"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    for (_, rf, _, base) in staff_role_rows(roles, false) {
                                        this.live.entity_editor.stage(
                                            t,
                                            EntityField::Staff(StaffField::Role(rf)),
                                            i32::from(base),
                                            20,
                                        );
                                    }
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(div().flex().flex_wrap().gap_4().child(left).child(right))
    }
}
