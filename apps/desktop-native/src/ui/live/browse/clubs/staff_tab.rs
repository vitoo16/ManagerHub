//! Embedded Club Staff tab (`CLUB = PLAYERS + STAFF + STADIUM`) with CA/PA,
//! Best Specialty rating, Age, Contract/Wage, Checkbox multi-select, and live Bulk Ops.

use super::super::super::squad_ops::StaffBulkOp;
use super::super::super::staff::{staff_job_badge, staff_role_rank, staff_role_short};
use super::super::super::*;
use managerhub_fm_live::{CandidateKind, StaffAbilityAndRatings, StaffJobCategory, StaffKind};
use std::collections::BTreeSet;

const COL_NAME_MIN: f32 = 148.0;
const COL_ROLE: f32 = 136.0;
const COL_SPEC: f32 = 132.0;
const COL_AGE: f32 = 36.0;
const COL_CAPA: f32 = 76.0;
const COL_WAGE: f32 = 76.0;
const COL_EXPIRY: f32 = 84.0;
const COL_ACT: f32 = 64.0;

/// Identifies the single highest coaching/scouting/medical department for a Staff member.
pub(in crate::ui::live) fn staff_best_specialty(
    sa: &StaffAbilityAndRatings,
) -> (&'static str, &'static str, u8) {
    let candidates: [(&'static str, &'static str, u8); 9] = [
        (
            "Attacking",
            "Tấn công",
            ((u16::from(sa.attacking) * 2 + u16::from(sa.tactical)) / 3) as u8,
        ),
        (
            "Defending",
            "Phòng ngự",
            ((u16::from(sa.defending) * 2 + u16::from(sa.tactical)) / 3) as u8,
        ),
        (
            "Tactics",
            "Chiến thuật",
            ((u16::from(sa.tactical) + u16::from(sa.tactical_knowledge)) / 2) as u8,
        ),
        ("Technical", "Kỹ thuật", sa.technical),
        ("Fitness", "Thể lực", sa.fitness),
        ("Goalkeepers", "Thủ môn", sa.goalkeepers),
        ("Youth", "Đào tạo trẻ", sa.working_with_youngsters),
        (
            "Scouting",
            "Tuyển trạch",
            ((u16::from(sa.judging_player_ability) + u16::from(sa.judging_player_potential)) / 2)
                as u8,
        ),
        ("Physio", "Y tế", sa.physiotherapy),
    ];
    candidates
        .into_iter()
        .max_by_key(|&(_, _, score)| score)
        .unwrap_or(("Staff", "Nhân sự", 0))
}

/// Counts unique staff linked to a club (human managers + standalone staff + dual PlayerStaff).
pub(super) fn count_club_staff(
    roster: &managerhub_fm_live::RosterObservation,
    club_uid: u32,
) -> usize {
    let mut seen = BTreeSet::new();
    for h in roster.human_managers() {
        if h.club().is_some_and(|c| c.club().uid() == club_uid) {
            seen.insert(h.uid());
        }
    }
    for s in roster.standalone_staff() {
        if s.club().is_some_and(|c| c.club().uid() == club_uid) {
            seen.insert(s.uid());
        }
    }
    for p in roster.players() {
        if p.kind() == CandidateKind::PlayerStaff
            && p.club().is_some_and(|c| c.club().uid() == club_uid)
        {
            seen.insert(p.uid());
        }
    }
    seen.len()
}

struct ClubStaffEntry {
    uid: u32,
    name: String,
    role_label: String,
    role_cat: StaffJobCategory,
    role_rank: u8,
    is_human: bool,
    is_dual: bool,
    age: Option<u32>,
    ca: Option<i16>,
    pa: Option<i16>,
    spec_en: &'static str,
    spec_vi: &'static str,
    spec_score: u8,
    weekly_wage: Option<i32>,
    expiry: Option<NaiveDate>,
}

impl AppView {
    pub(super) fn live_club_staff_tab(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let club_uid = club.club().uid();
        let game_date = observation.candidate_game_date();
        let is_editor = roster.mode() == ObservationMode::EditorPreview;
        let vi = self.language == Language::Vietnamese;

        let mut seen = BTreeSet::new();
        let mut entries: Vec<ClubStaffEntry> = Vec::new();
        let mut push_uid = |uid: u32, is_human: bool| {
            if !seen.insert(uid) {
                return;
            }
            let Some(facet) = roster.staff(uid) else {
                return;
            };
            let sa = facet.ability_and_ratings();
            let (role_label, role_cat) = staff_role_short(facet, vi);
            let role_rank = staff_role_rank(facet);
            let (spec_en, spec_vi, spec_score) =
                sa.as_ref()
                    .map(staff_best_specialty)
                    .unwrap_or(("Staff", "Nhân sự", 0));
            let first_contract = facet.contracts().and_then(|c| {
                let ContractObservation::Observed(rows) = c else {
                    return None;
                };
                rows.first()
            });
            let valid_dob = facet.birth_date().filter(|d| !contract_date_is_unset(*d));
            entries.push(ClubStaffEntry {
                uid,
                name: facet.name().to_owned(),
                role_label,
                role_cat,
                role_rank,
                is_human,
                is_dual: facet.kind() == StaffKind::PlayerStaff,
                age: valid_dob.and_then(|_| facet.calendar_age(game_date)),
                ca: sa.map(|a| a.current_ability),
                pa: sa.map(|a| a.potential_ability),
                spec_en,
                spec_vi,
                spec_score,
                weekly_wage: first_contract.and_then(|c| c.weekly_wage_gbp()),
                expiry: first_contract
                    .and_then(|c| c.expiry_date())
                    .filter(|d| !contract_date_is_unset(*d)),
            });
        };

        for h in roster.human_managers() {
            if h.club().is_some_and(|c| c.club().uid() == club_uid) {
                push_uid(h.uid(), true);
            }
        }
        for s in roster.standalone_staff() {
            if s.club().is_some_and(|c| c.club().uid() == club_uid) {
                push_uid(s.uid(), false);
            }
        }
        for p in roster.players() {
            if p.kind() == CandidateKind::PlayerStaff
                && p.club().is_some_and(|c| c.club().uid() == club_uid)
            {
                push_uid(p.uid(), false);
            }
        }

        // Sort: Human manager first, then authentic FM2013 club staff hierarchy (Manager -> Asst -> Coaches -> Scouts -> Physios -> Board), then CA desc.
        entries.sort_by(|a, b| {
            b.is_human
                .cmp(&a.is_human)
                .then_with(|| a.role_rank.cmp(&b.role_rank))
                .then_with(|| b.ca.cmp(&a.ca))
                .then_with(|| b.spec_score.cmp(&a.spec_score))
                .then_with(|| a.name.cmp(&b.name))
        });

        let total = entries.len();
        let all_uids: Vec<u32> = entries.iter().map(|e| e.uid).collect();
        if is_editor {
            self.live.set_active_list_target(
                list_selection::ActiveListKind::ClubStaff,
                all_uids.clone(),
            );
        }
        let selected_count = self.live.club_staff_selected.len();
        let all_selected = !all_uids.is_empty()
            && all_uids
                .iter()
                .all(|u| self.live.club_staff_selected.contains(u));

        let mut panel = div()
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
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                format!(
                                    "{} — {}",
                                    club.club().name(),
                                    self.t(
                                        "Coaching & Backroom Staff",
                                        "Ban huấn luyện & Nhân sự CLB"
                                    )
                                ),
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{total} {}",
                                        self.t("staff members", "nhân sự")
                                    )),
                            ),
                    )
                    .when(is_editor && !all_uids.is_empty(), |bar| {
                        let uids_toggle = all_uids.clone();
                        bar.child(
                            Button::new("club-staff-select-all")
                                .xsmall()
                                .outline()
                                .label(if all_selected {
                                    self.t("Unselect All", "Bỏ chọn hết").to_owned()
                                } else {
                                    format!(
                                        "{} ({})",
                                        self.t("Select All", "Chọn tất cả"),
                                        all_uids.len()
                                    )
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    list_selection::toggle_uid_selection(
                                        &mut this.live.club_staff_selected,
                                        &uids_toggle,
                                    );
                                    cx.notify();
                                })),
                        )
                    }),
            );

        if is_editor && selected_count > 0 {
            let selected_vec: Vec<u32> = self.live.club_staff_selected.iter().copied().collect();
            let peak_uids = selected_vec.clone();
            let pro_uids = selected_vec.clone();
            let renew_uids = selected_vec;
            panel = panel.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(cx
                        .theme()
                        .primary
                        .opacity(if self.dark { 0.14 } else { 0.09 }))
                    .border_1()
                    .border_color(cx.theme().primary.opacity(0.45))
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
                            .child(format!(
                                "{selected_count} {}",
                                self.t("staff selected", "nhân sự đang chọn")
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("club-staff-bulk-peak")
                                    .xsmall()
                                    .primary()
                                    .disabled(self.busy)
                                    .label(self.t("Peak CA = PA", "Đạt đỉnh CA = PA"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.apply_bulk_staff_live_op(
                                            peak_uids.clone(),
                                            StaffBulkOp::PeakCaToPa,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("club-staff-bulk-pro")
                                    .xsmall()
                                    .outline()
                                    .disabled(self.busy)
                                    .label(self.t("Model Pro", "Chuyên nghiệp mẫu mực"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.apply_bulk_staff_live_op(
                                            pro_uids.clone(),
                                            StaffBulkOp::ModelProfessional,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("club-staff-bulk-renew")
                                    .xsmall()
                                    .outline()
                                    .disabled(self.busy)
                                    .label(self.t("Renew +3y", "Gia hạn +3 năm"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.apply_bulk_staff_live_op(
                                            renew_uids.clone(),
                                            StaffBulkOp::Renew3Y,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("club-staff-bulk-clear")
                                    .xsmall()
                                    .ghost()
                                    .label(self.t("Clear", "Bỏ chọn"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.club_staff_selected.clear();
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }

        if entries.is_empty() {
            return panel.child(
                div()
                    .py_4()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No staff found for this club.",
                        "Chưa có nhân sự nào thuộc CLB này.",
                    )),
            );
        }

        let header = div()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().muted_foreground)
            .when(is_editor, |r| {
                let uids_hdr = all_uids.clone();
                r.child(self.list_header_select_all_box(
                    "club-staff-hdr-select-all",
                    all_selected,
                    !all_uids.is_empty(),
                    move |this, _, _, cx| {
                        list_selection::toggle_uid_selection(
                            &mut this.live.club_staff_selected,
                            &uids_hdr,
                        );
                        cx.notify();
                    },
                    cx,
                ))
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(COL_NAME_MIN))
                    .truncate()
                    .child(self.t("Staff", "Nhân sự")),
            )
            .child(
                div()
                    .w(px(COL_ROLE))
                    .flex_none()
                    .min_w_0()
                    .truncate()
                    .child(self.t("Role", "Vai trò")),
            )
            .child(
                div()
                    .w(px(COL_SPEC))
                    .flex_none()
                    .min_w_0()
                    .truncate()
                    .child(self.t("Best Specialty", "Chuyên môn")),
            )
            .child(
                div()
                    .w(px(COL_AGE))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child(self.t("Age", "Tuổi")),
            )
            .child(
                div()
                    .w(px(COL_CAPA))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child("CA / PA"),
            )
            .child(
                div()
                    .w(px(COL_WAGE))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child(self.t("Wage/wk", "Lương/tuần")),
            )
            .child(
                div()
                    .w(px(COL_EXPIRY))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child(self.t("Expiry", "Hết hạn")),
            )
            .child(
                div()
                    .w(px(COL_ACT))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .child(self.t("Edit", "Chỉnh")),
            );

        let mut table = div().flex().flex_col().child(header);
        for (idx, row) in entries.into_iter().enumerate() {
            let s_uid = row.uid;
            let checked = self.live.club_staff_selected.contains(&s_uid);
            let row_bg = if checked {
                cx.theme()
                    .primary
                    .opacity(if self.dark { 0.12 } else { 0.08 })
            } else if idx % 2 == 1 {
                cx.theme().muted.opacity(0.35)
            } else {
                Hsla::transparent_black()
            };
            let spec_color: Hsla = if row.spec_score >= 16 {
                cx.theme().primary
            } else if row.spec_score >= 13 {
                crate::theme::sky_accent(self.dark)
            } else {
                cx.theme().muted_foreground
            };
            let wage_txt = row
                .weekly_wage
                .map(|w| {
                    if w >= 1_000 {
                        format!("£{:.1}K", f64::from(w) / 1_000.0)
                    } else {
                        format!("£{w}")
                    }
                })
                .unwrap_or_else(|| "—".to_owned());

            table = table.child(
                div()
                    .id(("club-staff-row", s_uid as usize))
                    .px_3()
                    .py_2()
                    .rounded(px(5.))
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
                    .hover(|s| s.bg(cx.theme().accent))
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.open_entity_context_menu(
                                super::super::super::context_menu::ContextMenuTarget::Staff(s_uid),
                                ev,
                                cx,
                            );
                        }),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.open_staff(s_uid);
                        this.live.staff_tab = StaffTab::Coaching;
                        cx.notify();
                    }))
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .when(is_editor, |r| {
                        r.child(
                            div().w(px(24.)).flex_none().child(
                                Button::new(("club-staff-chk", s_uid as usize))
                                    .xsmall()
                                    .ghost()
                                    .label(if checked { "☑" } else { "☐" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.live.club_staff_selected.remove(&s_uid) {
                                            this.live.club_staff_selected.insert(s_uid);
                                        }
                                        cx.stop_propagation();
                                        cx.notify();
                                    })),
                            ),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(COL_NAME_MIN))
                            .flex()
                            .items_center()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(row.name.clone()),
                            )
                            .child(self.copy_name_button(
                                ("club-staff-copy-nm", s_uid as usize),
                                row.name,
                                cx,
                            ))
                            .when(row.is_human, |r| {
                                r.child(
                                    div()
                                        .px_1()
                                        .rounded_sm()
                                        .bg(cx.theme().primary.opacity(0.16))
                                        .text_color(cx.theme().primary)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(self.t("You", "Bạn")),
                                )
                            })
                            .when(row.is_dual, |r| {
                                r.child(
                                    div()
                                        .px_1()
                                        .rounded_sm()
                                        .bg(cx.theme().muted)
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t("Player", "Cầu thủ")),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w(px(COL_ROLE))
                            .flex_none()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .child(staff_job_badge(row.role_label, row.role_cat, self.dark)),
                    )
                    .child(
                        div()
                            .w(px(COL_SPEC))
                            .flex_none()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(spec_color)
                            .child(if row.spec_score > 0 {
                                format!(
                                    "{} · {}/20",
                                    self.t(row.spec_en, row.spec_vi),
                                    row.spec_score
                                )
                            } else {
                                "—".to_owned()
                            }),
                    )
                    .child(
                        div()
                            .w(px(COL_AGE))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(row.age.map(|a| a.to_string()).unwrap_or_else(|| "—".into())),
                    )
                    .child(
                        div()
                            .w(px(COL_CAPA))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(match (row.ca, row.pa) {
                                (Some(ca), Some(pa)) => format!("{ca} / {pa}"),
                                _ => "—".to_owned(),
                            }),
                    )
                    .child(
                        div()
                            .w(px(COL_WAGE))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(wage_txt),
                    )
                    .child(
                        div()
                            .w(px(COL_EXPIRY))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(
                                row.expiry
                                    .map(|d| d.to_string())
                                    .unwrap_or_else(|| "—".to_owned()),
                            ),
                    )
                    .child(
                        div().w(px(COL_ACT)).flex_none().flex().justify_end().child(
                            Button::new(("club-staff-edit", s_uid as usize))
                                .xsmall()
                                .outline()
                                .label(self.t("Edit", "Chỉnh"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_staff(s_uid);
                                    this.live.staff_tab = StaffTab::Coaching;
                                    cx.notify();
                                })),
                        ),
                    ),
            );
        }

        panel.child(table)
    }
}
