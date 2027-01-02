//! Clean 3-column FMRTE Studio Overview tab for Staff:
//! Col 1: Profile & Contract Snapshot | Col 2: Ability CA/PA + Top 5 Specialties | Col 3: Live Personality (1–20).

use super::super::*;
use super::presets_tab::ranked_staff_specialties;
use super::roles::{staff_job_badge, staff_role_display};
use managerhub_fm_live::writer::entity_writer::EntityTarget;
use managerhub_fm_live::{StaffAbilityAndRatings, StaffFacet, StaffKind};

impl AppView {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn live_staff_overview_tab(
        &self,
        observation: &Observation,
        staff: StaffFacet<'_>,
        target: Option<EntityTarget>,
        sa_opt: Option<StaffAbilityAndRatings>,
        first_wage: Option<i32>,
        first_expiry: Option<NaiveDate>,
        editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let uid = staff.uid();
        let roster = observation.roster();
        let is_dual = staff.kind() == StaffKind::PlayerStaff;
        let club_link = staff.club().filter(|link| {
            roster
                .clubs()
                .club(link.club().uid())
                .is_some_and(|club| club.club() == link.club())
        });

        let kv = |label: &'static str, value: String, cx: &App| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2()
                .py_1()
                .border_b_1()
                .border_color(cx.theme().border.opacity(0.45))
                .text_xs()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .child(
                    div()
                        .whitespace_nowrap()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(value),
                )
        };
        let valid_dob = staff.birth_date().filter(|d| !contract_date_is_unset(*d));
        let age_dob = match (
            valid_dob.and_then(|_| staff.calendar_age(observation.candidate_game_date())),
            valid_dob,
        ) {
            (Some(a), Some(d)) => format!("{a} {} ({d})", self.t("yo", "tuổi")),
            (Some(a), None) => format!("{a} {}", self.t("yo", "tuổi")),
            (None, Some(d)) => d.to_string(),
            (None, None) => "—".to_owned(),
        };

        let vi = self.language == Language::Vietnamese;
        let (role_label, role_cat, is_active_job) = staff_role_display(staff, vi);

        // Column 1: Profile & Contract Snapshot + Staff Roles (1–20) Matrix
        let mut profile_card =
            div()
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
                        .pb_2()
                        .mb_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().primary)
                        .child(self.t("PROFILE & CONTRACT", "HỒ SƠ & HỢP ĐỒNG")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .border_b_1()
                        .border_color(cx.theme().border.opacity(0.45))
                        .text_xs()
                        .child(div().text_color(cx.theme().muted_foreground).child(
                            if is_active_job {
                                self.t("Current Role", "Vai trò hiện tại")
                            } else {
                                self.t("Preferred Role", "Vai trò sở trường")
                            },
                        ))
                        .child(staff_job_badge(role_label, role_cat, self.dark)),
                )
                .when(is_dual, |card| {
                    card.child(kv(
                        self.t("Profile Class", "Phân loại"),
                        self.t("Player & Staff", "Cầu thủ kiêm Nhân sự").to_owned(),
                        cx,
                    ))
                })
                .child(kv(
                    self.t("Club", "Câu lạc bộ"),
                    staff
                        .club()
                        .map(|l| l.club().name().to_owned())
                        .unwrap_or_else(|| self.t("Free Agent", "Tự do").to_owned()),
                    cx,
                ))
                .child(kv("UID", format!("#{uid}"), cx));
        if editor {
            profile_card = profile_card
                .child(kv(self.t("Age / DOB", "Tuổi / Ngày sinh"), age_dob, cx))
                .child(kv(
                    self.t("Nationality", "Quốc tịch"),
                    staff
                        .primary_nation()
                        .map(|n| n.name().to_owned())
                        .unwrap_or_else(|| "—".to_owned()),
                    cx,
                ))
                .child(kv(
                    self.t("Weekly Wage", "Lương tuần"),
                    first_wage
                        .map(super::super::entity_edit::format_gbp_signed)
                        .unwrap_or_else(|| "—".to_owned()),
                    cx,
                ))
                .child(kv(
                    self.t("Contract Expiry", "Hết hạn HĐ"),
                    first_expiry
                        .map(|d| d.to_string())
                        .unwrap_or_else(|| "—".to_owned()),
                    cx,
                ));
        }
        let mut links_bar = div().pt_2().flex().flex_wrap().gap_1();
        if let Some(link) = club_link {
            let club_uid = link.club().uid();
            links_bar = links_bar.child(
                Button::new("staff-open-linked-club")
                    .xsmall()
                    .outline()
                    .label(format!("{} ↗", link.club().name()))
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.open_club(club_uid);
                        cx.notify();
                    })),
            );
        }
        if is_dual {
            links_bar = links_bar.child(
                Button::new("staff-open-player")
                    .xsmall()
                    .outline()
                    .label(self.t("Player Profile ↗", "Hồ sơ Cầu thủ ↗"))
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.open_player(uid);
                        cx.notify();
                    })),
            );
        }
        links_bar = links_bar.child(
            Button::new("staff-ov-edit-contract")
                .xsmall()
                .ghost()
                .label(self.t("Contract →", "Hợp đồng →"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.live.staff_tab = StaffTab::Contract;
                    cx.notify();
                })),
        );
        profile_card = profile_card.child(links_bar);

        let col1 = div().flex_1().min_w(px(265.)).child(profile_card);

        // Column 2: Ability KPI + 3 Reputations + Top 5 Specialties visual bars
        let mut col2 =
            div()
                .flex_1()
                .min_w(px(270.))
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
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(self.t(
                                    "ABILITY & TOP SPECIALTIES",
                                    "NĂNG LỰC & CHUYÊN MÔN NỔI BẬT",
                                )),
                        )
                        .child(
                            Button::new("staff-ov-edit-attrs")
                                .xsmall()
                                .primary()
                                .label(self.t("Edit All →", "Chỉnh chỉ số →"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.staff_tab = StaffTab::Coaching;
                                    cx.notify();
                                })),
                        ),
                );
        if editor && let Some(sa) = sa_opt {
            let inferred_role = super::presets_tab::infer_staff_preset_role(staff, &sa);
            let rca_snap = super::presets_tab::live_staff_rca(
                &self.live.entity_editor,
                target,
                &sa,
                inferred_role,
            );
            let cur_ca = target.map_or(i32::from(sa.current_ability), |t| {
                self.live.entity_editor.current_value(
                    t,
                    managerhub_fm_live::writer::entity_writer::EntityField::Staff(
                        managerhub_fm_live::writer::entity_writer::StaffField::CurrentAbility,
                    ),
                    i32::from(sa.current_ability),
                )
            });
            let cur_pa = target.map_or(i32::from(sa.potential_ability), |t| {
                self.live.entity_editor.current_value(
                    t,
                    managerhub_fm_live::writer::entity_writer::EntityField::Staff(
                        managerhub_fm_live::writer::entity_writer::StaffField::PotentialAbility,
                    ),
                    i32::from(sa.potential_ability),
                )
            });
            let rca_label = if rca_snap.delta_from_ca != 0 {
                format!("{} ({:+})", rca_snap.advisory_rca, rca_snap.delta_from_ca)
            } else {
                rca_snap.advisory_rca.to_string()
            };
            let kpi_box = |lbl: &'static str, val: String, accent: bool, cx: &App| {
                div()
                    .flex_1()
                    .px_2()
                    .py_2()
                    .rounded(px(6.))
                    .bg(if accent {
                        cx.theme()
                            .primary
                            .opacity(if self.dark { 0.16 } else { 0.10 })
                    } else {
                        cx.theme().muted.opacity(0.55)
                    })
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(lbl),
                    )
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(if accent {
                                cx.theme().primary
                            } else {
                                cx.theme().foreground
                            })
                            .child(val),
                    )
            };
            col2 = col2
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(kpi_box("CA", cur_ca.to_string(), false, cx))
                        .child(kpi_box("PA", cur_pa.to_string(), true, cx))
                        .child(kpi_box("RCA", rca_label, true, cx))
                        .child(kpi_box(
                            self.t("World Rep", "DT Thế giới"),
                            sa.world_reputation.to_string(),
                            false,
                            cx,
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "{}: {} / {} / {}",
                            self.t("Rep (Home / Cur / World)", "Danh tiếng (Nội / Hiện / TG)"),
                            sa.home_reputation,
                            sa.current_reputation,
                            sa.world_reputation
                        )),
                );
            let sky = crate::theme::sky_accent(self.dark);
            let amber = crate::theme::amber_accent(self.dark);
            let top_specs = ranked_staff_specialties(&sa);
            let mut bars = div().pt_1().flex().flex_col().gap_2();
            for (en, vn, score) in top_specs.into_iter().take(5) {
                let ratio = f32::from(score.min(20)) / 20.0;
                let bar_col: Hsla = if score >= 16 {
                    cx.theme().primary
                } else if score >= 13 {
                    sky
                } else {
                    amber
                };
                bars = bars.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(div().font_weight(FontWeight::MEDIUM).child(self.t(en, vn)))
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(bar_col)
                                        .child(format!("{score}/20")),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(5.))
                                .rounded_full()
                                .bg(cx.theme().muted)
                                .overflow_hidden()
                                .child(div().h_full().w(relative(ratio)).bg(bar_col)),
                        ),
                );
            }
            col2 = col2.child(bars);
        } else {
            col2 = col2.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Switch to Editor mode to view & edit CA/PA and specialties.",
                        "Chuyển sang Chế độ Editor để xem & chỉnh CA/PA và chuyên môn.",
                    )),
            );
        }

        // Spoken Languages & Relations cards (from dual PlayerProjection or lazy Staff cache)
        let generation = observation.ticket().generation();
        let (langs, rels): (
            &[managerhub_fm_live::SpokenLanguage],
            &[managerhub_fm_live::PersonRelation],
        ) = if is_dual {
            (staff.spoken_languages(), staff.relations())
        } else if let Some((_, _, meta)) = self
            .live
            .staff_meta_cache
            .as_ref()
            .filter(|(g, u, _)| *g == generation && *u == uid)
        {
            (&meta.spoken_languages, &meta.relations)
        } else {
            (&[], &[])
        };

        // Column 3: Staff Roles (1–20) + Spoken Languages & Relations (Personality lives once in Attributes & Presets)
        let mut col3 = div()
            .flex_1()
            .min_w(px(260.))
            .flex()
            .flex_col()
            .gap_3()
            .child(self.live_staff_roles_overview_card(staff, target, editor, cx));
        if editor {
            col3 = col3.child(self.live_person_meta_cards(
                roster,
                langs,
                rels,
                super::super::person_meta_panel::PersonMetaTarget::Staff(target),
                true,
                cx,
            ));
        }

        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap_3()
            .child(col1)
            .child(col2)
            .child(col3)
    }
}
