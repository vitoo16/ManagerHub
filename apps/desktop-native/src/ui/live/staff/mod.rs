//! Observed Staff browser & live 33-field Staff Editor (standalone ACTUAL_NON_PLAYER +
//! dual PlayerStaff), with full parity to Players:
//! - Inline `Filters (N)` + Quick Staff Filter presets switching to `staff_table`
//! - Live Quick Presets Hero Bar (`Peak CA = PA`, `Model Professional`, `Renew +3Y`)
//! - Live CAS-verified 8-Role Presets (`presets_tab.rs`), 18 Coaching/Scouting/Medical fields,
//!   CA/PA, 3 Reps, 8 Personality steppers, and Contract Wage/Expiry editing with bit-exact Undo.

mod presets_tab;

use super::*;
use crate::ui::live::scout_table::filters::ContractHorizon;
use crate::ui::live::squad_ops::{
    build_staff_model_pro_patches, build_staff_peak_patches, compute_extended_expiry_i32,
};
use crate::ui::live::staff_table::filters::{
    StaffAttrRule, StaffSort, StaffSpecialtyFilter, StaffViewMode, staff_attr_index,
};
use managerhub_fm_live::writer::{
    PersonalityField,
    entity_writer::{EntityField, EntityTarget, StaffField},
};
use managerhub_fm_live::{StaffFacet, StaffKind};
use std::num::NonZeroU32;

impl AppView {
    fn live_staff_tab_label(&self, tab: StaffTab) -> &'static str {
        match tab {
            StaffTab::Overview => self.t("Information", "Thông tin"),
            StaffTab::Coaching => self.t("Coaching & CA/PA", "Huấn luyện & CA/PA"),
            StaffTab::Contract => self.t("Contract", "Hợp đồng"),
            StaffTab::Career => self.t("Career", "Sự nghiệp"),
            StaffTab::Season => self.t("Season Stats", "Thống kê mùa"),
            StaffTab::Tactics => self.t("Personality & Tactics", "Tính cách & Chiến thuật"),
            StaffTab::Editor => self.t("Live Presets", "Preset Live"),
        }
    }

    fn staff_unknown(&self, labels: &[&'static str], cx: &App) -> Div {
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
                    .pb_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Not decoded in FM2013 live memory for this record.",
                        "Nhóm dữ liệu này chưa được giải mã từ bộ nhớ Live FM2013.",
                    )),
            )
            .children(
                labels
                    .iter()
                    .map(|label| property((*label).into(), self.missing_live().into(), cx)),
            )
    }

    fn live_staff_personality_card(
        &self,
        id_prefix: &'static str,
        target: Option<EntityTarget>,
        personality: Option<managerhub_fm_live::PersonalityAttributes>,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut card = div()
            .flex_1()
            .min_w(px(250.))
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
                    .child(self.t("PERSONALITY (LIVE 1–20)", "TÍNH CÁCH (CHỈNH LIVE 1–20)")),
            );
        if let (Some(p), Some(t)) = (personality, target) {
            let rows = [
                (
                    "adp",
                    PersonalityField::Adaptability,
                    self.t("Adaptability", "Thích nghi"),
                    p.adaptability,
                ),
                (
                    "amb",
                    PersonalityField::Ambition,
                    self.t("Ambition", "Tham vọng"),
                    p.ambition,
                ),
                (
                    "loy",
                    PersonalityField::Loyalty,
                    self.t("Loyalty", "Trung thành"),
                    p.loyalty,
                ),
                (
                    "pre",
                    PersonalityField::Pressure,
                    self.t("Pressure", "Chịu áp lực"),
                    p.pressure,
                ),
                (
                    "pro",
                    PersonalityField::Professionalism,
                    self.t("Professionalism", "Chuyên nghiệp"),
                    p.professionalism,
                ),
                (
                    "spo",
                    PersonalityField::Sportsmanship,
                    self.t("Sportsmanship", "Tinh thần thể thao"),
                    p.sportsmanship,
                ),
                (
                    "tmp",
                    PersonalityField::Temperament,
                    self.t("Temperament", "Kiềm chế"),
                    p.temperament,
                ),
                (
                    "con",
                    PersonalityField::Controversy,
                    self.t("Controversy", "Gây tranh cãi"),
                    p.controversy,
                ),
            ];
            for (suffix, pf, label, value) in rows {
                let id_key: &'static str = match (id_prefix, suffix) {
                    ("ov", "adp") => "stf-ov-p-adp",
                    ("ov", "amb") => "stf-ov-p-amb",
                    ("ov", "loy") => "stf-ov-p-loy",
                    ("ov", "pre") => "stf-ov-p-pre",
                    ("ov", "pro") => "stf-ov-p-pro",
                    ("ov", "spo") => "stf-ov-p-spo",
                    ("ov", "tmp") => "stf-ov-p-tmp",
                    ("ov", "con") => "stf-ov-p-con",
                    (_, "adp") => "stf-tc-p-adp",
                    (_, "amb") => "stf-tc-p-amb",
                    (_, "loy") => "stf-tc-p-loy",
                    (_, "pre") => "stf-tc-p-pre",
                    (_, "pro") => "stf-tc-p-pro",
                    (_, "spo") => "stf-tc-p-spo",
                    (_, "tmp") => "stf-tc-p-tmp",
                    _ => "stf-tc-p-con",
                };
                card = card.child(self.entity_stepper(
                    id_key,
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
            card = card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(if is_editor {
                        self.t(
                            "Personality data unavailable.",
                            "Không có dữ liệu tính cách.",
                        )
                    } else {
                        self.t("Visible in Editor mode.", "Hiển thị trong Chế độ Editor.")
                    }),
            );
        }
        card
    }

    fn live_staff_detail(
        &self,
        observation: &Observation,
        staff: StaffFacet<'_>,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let uid = staff.uid();
        let target = NonZeroU32::new(uid).map(EntityTarget::Staff);
        let roster = observation.roster();
        let editor = roster.mode() == ObservationMode::EditorPreview;
        let selected_tab = if self.live.staff_tab == StaffTab::Editor && !editor {
            StaffTab::Overview
        } else {
            self.live.staff_tab
        };
        let club_text = staff
            .club()
            .map(|link| format!("{} · UID {}", link.club().name(), link.club().uid()))
            .unwrap_or_else(|| self.t("Free Agent", "Tự do").into());
        let is_dual = staff.kind() == StaffKind::PlayerStaff;
        let sa_opt = staff.ability_and_ratings();
        let pers_opt = staff.personality();
        let first_expiry = staff
            .contracts()
            .and_then(|c| {
                let ContractObservation::Observed(rows) = c else {
                    return None;
                };
                rows.first().and_then(|r| r.expiry_date())
            })
            .filter(|d| !contract_date_is_unset(*d));

        let content = match selected_tab {
            StaffTab::Overview => {
                let mut left = div()
                    .flex_1()
                    .min_w(px(250.))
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
                            .child(self.t("STAFF INFORMATION", "THÔNG TIN NHÂN SỰ")),
                    )
                    .child(property(
                        self.t("Role Type", "Loại hồ sơ").into(),
                        if is_dual {
                            self.t("Player & Staff", "Cầu thủ kiêm Nhân sự").into()
                        } else {
                            self.t("Staff", "Nhân sự").into()
                        },
                        cx,
                    ))
                    .child(property(self.t("Club", "Câu lạc bộ").into(), club_text, cx))
                    .child(property("UID".into(), uid.to_string(), cx));
                if editor {
                    let valid_dob = staff.birth_date().filter(|d| !contract_date_is_unset(*d));
                    let age_dob = match (
                        valid_dob
                            .and_then(|_| staff.calendar_age(observation.candidate_game_date())),
                        valid_dob,
                    ) {
                        (Some(a), Some(d)) => format!("{a} {} ({d})", self.t("yo", "tuổi")),
                        (Some(a), None) => format!("{a} {}", self.t("yo", "tuổi")),
                        (None, Some(d)) => d.to_string(),
                        (None, None) => self.missing_live().to_owned(),
                    };
                    left = left
                        .child(property(
                            self.t("Age / Birth Date", "Tuổi / Ngày sinh").into(),
                            age_dob,
                            cx,
                        ))
                        .child(property(
                            self.t("Nationality", "Quốc tịch").into(),
                            staff
                                .primary_nation()
                                .map(|n| n.name().to_owned())
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ));
                    if let Some(sa) = sa_opt {
                        left = left
                            .child(property(
                                self.t("Staff CA / PA", "Năng lực / Tiềm năng (CA / PA)")
                                    .into(),
                                format!("{} / {}", sa.current_ability, sa.potential_ability),
                                cx,
                            ))
                            .child(property(
                                self.t(
                                    "Reputation (Home / Cur / World)",
                                    "Danh tiếng (Nội / Hiện / TG)",
                                )
                                .into(),
                                format!(
                                    "{} / {} / {}",
                                    sa.home_reputation, sa.current_reputation, sa.world_reputation
                                ),
                                cx,
                            ));
                    }
                }
                let mut actions = div().pt_1().flex().flex_wrap().gap_2();
                actions = actions.child(
                    Button::new("staff-ov-edit-coaching")
                        .xsmall()
                        .primary()
                        .label(self.t("Edit CA/PA & Coaching →", "Chỉnh CA/PA & Chỉ số →"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.staff_tab = StaffTab::Coaching;
                            cx.notify();
                        })),
                );
                if is_dual {
                    actions = actions.child(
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
                if let Some(link) = staff.club() {
                    let club_uid = link.club().uid();
                    if roster
                        .clubs()
                        .club(club_uid)
                        .is_some_and(|club| club.club() == link.club())
                    {
                        actions = actions.child(
                            Button::new("staff-open-linked-club")
                                .xsmall()
                                .outline()
                                .label(self.t("Open Club ↗", "Mở CLB ↗"))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_club(club_uid);
                                    cx.notify();
                                })),
                        );
                    }
                }
                left = left.child(actions);

                let right = self.live_staff_personality_card("ov", target, pers_opt, editor, cx);
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .child(left)
                    .child(right)
            }
            StaffTab::Coaching => self.live_staff_coaching_editor(staff, editor, false, cx),
            StaffTab::Contract => {
                let mut box_el = div().flex().flex_col().gap_3();
                if let Some(t) = target
                    && editor
                    && let Some(ContractObservation::Observed(rows)) = staff.contracts()
                    && let Some(first) = rows.first()
                {
                    let mut edit_card = div()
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
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(self.t(
                                    "STAFF LIVE CONTRACT EDITOR",
                                    "CHỈNH HỢP ĐỒNG NHÂN SỰ (LIVE)",
                                )),
                        );
                    if let Some(base_wage) = first.weekly_wage_gbp() {
                        edit_card = edit_card.child(self.entity_direct_input_row(
                            "staff-wage-set",
                            t,
                            EntityField::Staff(StaffField::ContractWeeklyWage),
                            self.t("Weekly Wage (GBP)", "Lương tuần (GBP)"),
                            base_wage,
                            super::direct_inputs::NumericParseMode::Integer {
                                allow_negative: false,
                            },
                            super::entity_edit::format_gbp_signed,
                            self.live.direct_inputs.staff_wage.clone(),
                            120.0,
                            editor,
                            cx,
                        ));
                    }
                    if let Some(exp) = first_expiry {
                        let date_i = |d: NaiveDate| {
                            d.year() * 10_000 + d.month() as i32 * 100 + d.day() as i32
                        };
                        let base_exp = date_i(exp);
                        let cur_exp = self.live.entity_editor.current_value(
                            t,
                            EntityField::Staff(StaffField::ContractExpiryDate),
                            base_exp,
                        );
                        let fmt_d = |v: i32| {
                            format!("{:04}-{:02}-{:02}", v / 10_000, (v / 100) % 100, v % 100)
                        };
                        edit_card = edit_card.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "{}: {}",
                                            self.t("Contract Expiry", "Ngày hết hạn"),
                                            fmt_d(cur_exp)
                                        )),
                                )
                                .child(div().flex().gap_1().children(
                                    [1u32, 3, 5].into_iter().map(|yrs| {
                                        let next = exp
                                            .checked_add_months(chrono::Months::new(yrs * 12))
                                            .map(date_i);
                                        Button::new(("staff-renew", yrs as usize))
                                            .xsmall()
                                            .outline()
                                            .disabled(next.is_none())
                                            .label(format!("+{yrs}{}", self.t("y", " năm")))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(n) = next {
                                                    this.live.entity_editor.stage(
                                                        t,
                                                        EntityField::Staff(
                                                            StaffField::ContractExpiryDate,
                                                        ),
                                                        base_exp,
                                                        n,
                                                    );
                                                    cx.notify();
                                                }
                                            }))
                                    }),
                                )),
                        );
                    }
                    box_el = box_el.child(edit_card);
                }
                box_el.child(self.live_contract_slots(staff.contracts(), cx))
            }
            StaffTab::Career => self.staff_unknown(
                &[
                    self.t("Employment history", "Lịch sử công tác"),
                    self.t("Appointments / roles", "Chức vụ / vai trò"),
                    self.t("Honours / awards", "Danh hiệu / giải thưởng"),
                    self.t("Career record", "Thành tích sự nghiệp"),
                ],
                cx,
            ),
            StaffTab::Season => self.live_season_stats(StatKind::Staff, cx),
            StaffTab::Tactics => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.live_staff_personality_card("tc", target, pers_opt, editor, cx))
                .child(self.staff_unknown(
                    &[
                        self.t("Preferred formation", "Sơ đồ ưa thích"),
                        self.t("Playing style", "Phong cách thi đấu"),
                        self.t("Tactical tendencies", "Xu hướng chiến thuật"),
                        self.t("Training preferences", "Ưu tiên huấn luyện"),
                    ],
                    cx,
                )),
            StaffTab::Editor => self.live_staff_presets_tab(target, sa_opt, cx),
        };

        // Header Live Quick Presets Strip (100% parity with Player Header)
        let can_peak = sa_opt.is_some_and(|sa| {
            sa.current_ability < sa.potential_ability && sa.potential_ability > 0
        });
        let can_pro = pers_opt.is_some();
        let can_renew = first_expiry
            .and_then(|d| compute_extended_expiry_i32(d, 3))
            .is_some();

        let mut header_actions = div().flex().flex_wrap().items_center().gap_1();
        if editor && let Some(t) = target {
            header_actions = header_actions
                .child(
                    Button::new("staff-hdr-peak")
                        .xsmall()
                        .primary()
                        .disabled(!can_peak || self.busy)
                        .label(self.t("Peak CA = PA", "Đạt đỉnh CA = PA"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(sa) = sa_opt {
                                for p in build_staff_peak_patches(&sa) {
                                    this.live.entity_editor.stage(
                                        t,
                                        p.field(),
                                        p.expected_old(),
                                        p.proposed_new(),
                                    );
                                }
                                cx.notify();
                            }
                        })),
                )
                .child(
                    Button::new("staff-hdr-pro")
                        .xsmall()
                        .outline()
                        .disabled(!can_pro || self.busy)
                        .label(self.t("Model Professional", "Chuyên nghiệp mẫu mực"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(pers) = pers_opt {
                                for p in build_staff_model_pro_patches(&pers) {
                                    this.live.entity_editor.stage(
                                        t,
                                        p.field(),
                                        p.expected_old(),
                                        p.proposed_new(),
                                    );
                                }
                                cx.notify();
                            }
                        })),
                )
                .child(
                    Button::new("staff-hdr-renew")
                        .xsmall()
                        .outline()
                        .disabled(!can_renew || self.busy)
                        .label(self.t("Renew +3Y", "Gia hạn +3 năm"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some((old_v, new_v)) =
                                first_expiry.and_then(|d| compute_extended_expiry_i32(d, 3))
                            {
                                this.live.entity_editor.stage(
                                    t,
                                    EntityField::Staff(StaffField::ContractExpiryDate),
                                    old_v,
                                    new_v,
                                );
                                cx.notify();
                            }
                        })),
                );
        }
        if is_dual {
            header_actions = header_actions.child(
                Button::new("staff-hdr-open-player")
                    .xsmall()
                    .ghost()
                    .label(self.t("Player Profile ↗", "Hồ sơ cầu thủ ↗"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.open_player(uid);
                        cx.notify();
                    })),
            );
        }

        let ca_pa_meta = sa_opt
            .map(|sa| format!(" · CA {}/{}", sa.current_ability, sa.potential_ability))
            .unwrap_or_default();
        let header = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                profiles::identity_surface(cx)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::BOLD)
                                    .child(staff.name().to_owned()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "UID #{uid} · {}{ca_pa_meta}",
                                        if is_dual {
                                            self.t("Player & Staff", "Cầu thủ kiêm Nhân sự")
                                        } else {
                                            self.t("Staff", "Nhân sự")
                                        }
                                    )),
                            ),
                    )
                    .child(header_actions),
            )
            .when_some(target, |hdr, t| {
                hdr.child(self.entity_action_bar("staff-hdr-act", t, editor, cx))
            })
            .child(
                div().flex().flex_wrap().gap_1().children(
                    [
                        StaffTab::Overview,
                        StaffTab::Coaching,
                        StaffTab::Contract,
                        StaffTab::Tactics,
                        StaffTab::Editor,
                        StaffTab::Career,
                        StaffTab::Season,
                    ]
                    .into_iter()
                    .filter(|tab| *tab != StaffTab::Editor || editor)
                    .enumerate()
                    .map(|(i, tab)| {
                        let button = Button::new(("live-staff-tab", i))
                            .small()
                            .label(self.live_staff_tab_label(tab))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.stats.cancel();
                                this.live.staff_tab = tab;
                                if tab == StaffTab::Season {
                                    this.ensure_live_layouts(cx);
                                }
                                cx.notify();
                            }));
                        profiles::section_button(button, selected_tab == tab, cx)
                    }),
                ),
            );
        profiles::profile_frame(
            "live-staff-profile",
            uid,
            selected_tab as usize,
            compact,
            header,
            content,
        )
    }

    pub(super) fn live_staff(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        if self.live.staff_view_mode == StaffViewMode::FilterTable {
            return self.live_staff_table_view(observation, cx);
        }

        let roster = observation.roster();
        let search = self.live.staff_search.read(cx).value().to_string();
        let active_filters = self.live.staff_table.active_filter_count(cx);
        let filter_label = if active_filters > 0 {
            format!("{} ({active_filters})", self.t("Filters", "Bộ lọc"))
        } else {
            self.t("Filters", "Bộ lọc").to_owned()
        };

        let quick_filter_strip = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .pb_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child({
                let btn = Button::new("staff-open-filters")
                    .xsmall()
                    .icon(IconName::Settings2)
                    .label(filter_label)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let typed = this.live.staff_search.read(cx).value().trim().to_owned();
                        if !typed.is_empty() {
                            this.live.staff_table.inputs.query.update(cx, |input, cx| {
                                input.set_value(typed, window, cx);
                            });
                        }
                        this.live.staff_view_mode = StaffViewMode::FilterTable;
                        cx.notify();
                    }));
                if active_filters > 0 {
                    btn.primary()
                } else {
                    btn.outline()
                }
            })
            .child(
                Button::new("staff-quick-coaches")
                    .xsmall()
                    .ghost()
                    .label(self.t("5★ Coaches", "HLV 5★"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.live.staff_table.clear_state_only();
                        this.live.staff_table.inputs.clear_all(window, cx);
                        this.live.staff_table.specialty = StaffSpecialtyFilter::Coaching;
                        this.live.staff_table.min_spec_score = Some(16);
                        this.live.staff_table.sort = StaffSort::SpecDesc;
                        this.live.staff_view_mode = StaffViewMode::FilterTable;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("staff-quick-scouts")
                    .xsmall()
                    .ghost()
                    .label(self.t("Scouts", "Tuyển trạch"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.live.staff_table.clear_state_only();
                        this.live.staff_table.inputs.clear_all(window, cx);
                        if let Some(jpa) = staff_attr_index("judging_ability") {
                            this.live.staff_table.attr_rules.push(StaffAttrRule {
                                attr_idx: jpa,
                                at_least: true,
                                value: 16,
                            });
                        }
                        if let Some(jpp) = staff_attr_index("judging_potential") {
                            this.live.staff_table.attr_rules.push(StaffAttrRule {
                                attr_idx: jpp,
                                at_least: true,
                                value: 16,
                            });
                        }
                        this.live.staff_table.sort = StaffSort::SpecDesc;
                        this.live.staff_view_mode = StaffViewMode::FilterTable;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("staff-quick-free")
                    .xsmall()
                    .ghost()
                    .label(self.t("Free", "Tự do"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.live.staff_table.clear_state_only();
                        this.live.staff_table.inputs.clear_all(window, cx);
                        this.live.staff_table.contract_horizon = ContractHorizon::FreeAgent;
                        this.live.staff_table.sort = StaffSort::CaDesc;
                        this.live.staff_view_mode = StaffViewMode::FilterTable;
                        cx.notify();
                    })),
            );

        let mut list = div()
            .min_h_0()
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
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Staff", "Ban huấn luyện & Nhân sự")),
            )
            .child(quick_filter_strip)
            .child(Input::new(&self.live.staff_search).disabled(self.busy));
        if let Some(page) = roster.browse_staff(&search, self.live.staff_offset, LIVE_PAGE_SIZE) {
            let total = page.total;
            let offset = page.offset;
            list = list
                .child(div().text_sm().child(format!(
                    "{}–{} / {total}",
                    if total == 0 { 0 } else { offset + 1 },
                    (offset + LIVE_PAGE_SIZE).min(total)
                )))
                .child(
                    div()
                        .id("live-staff-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|staff| {
                            let uid = staff.uid();
                            let ca_tag = staff
                                .ability_and_ratings()
                                .map(|a| format!("CA {}", a.current_ability))
                                .unwrap_or_else(|| {
                                    if staff.kind() == StaffKind::PlayerStaff {
                                        "P/S".to_owned()
                                    } else {
                                        "Staff".to_owned()
                                    }
                                });
                            Self::entity_list_row(
                                ("live-staff-row", uid as usize),
                                staff.name().to_owned(),
                                format!("{uid} · {ca_tag}"),
                                self.live.staff_selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if !this.busy {
                                        this.live.open_staff(uid);
                                        cx.notify();
                                    }
                                },
                            ))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("live-staff-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(self.busy || offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.staff_offset = offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-staff-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(self.busy || offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.staff_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .staff_selected
            .and_then(|uid| roster.staff(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select a staff member from the list or click Filters to search by CA/PA and 26 attributes.",
                            "Chọn nhân sự từ danh sách hoặc bấm Bộ lọc để lọc theo CA/PA và 26 chỉ số.",
                        ))
                        .into_any_element()
                },
                |staff| {
                    self.live_staff_detail(observation, staff, compact, cx)
                        .into_any_element()
                },
            );
        self.live_split(list, detail, compact, cx)
    }
}
