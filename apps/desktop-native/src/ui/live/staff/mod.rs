//! Observed Staff browser & clean 4-tab live 33-field Staff Workspace:
//! 1. `Overview` — 3-column FMRTE Studio layout (Profile & Contract | CA/PA & Top 5 Specialties | Live Personality)
//! 2. `Attributes & Presets` — Inline 8-Role Live Presets + CA/PA/Reps + balanced 3-col grid (10 Coaching | 8 Mental/Scouting/Medical | 8 Personality)
//! 3. `Contract` — Side-by-side Live Wage/Expiry editor + Contract slots
//! 4. `Season Stats` — Observed public season statistics.

mod overview_tab;
pub(super) mod presets_tab;
mod roles;

pub(in crate::ui::live) use roles::{
    staff_job_badge, staff_role_display, staff_role_rank, staff_role_short,
};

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
            StaffTab::Overview => self.t("Overview", "Tổng quan"),
            StaffTab::Coaching => self.t("Attributes & Presets", "Chỉ số & Preset"),
            StaffTab::Contract => self.t("Contract", "Hợp đồng"),
            StaffTab::Season => self.t("Season Stats", "Thống kê mùa"),
        }
    }

    fn live_staff_personality_card(
        &self,
        target: Option<EntityTarget>,
        personality: Option<managerhub_fm_live::PersonalityAttributes>,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut card = div()
            .flex_1()
            .min_w(px(260.))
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
                    .child(self.t("PERSONALITY (LIVE 1–20)", "TÍNH CÁCH (LIVE 1–20)")),
            );
        if let (Some(p), Some(t)) = (personality, target) {
            for (id_key, pf, label, value) in [
                (
                    "stf-ov-p-adp",
                    PersonalityField::Adaptability,
                    self.t("Adaptability", "Thích nghi"),
                    p.adaptability,
                ),
                (
                    "stf-ov-p-amb",
                    PersonalityField::Ambition,
                    self.t("Ambition", "Tham vọng"),
                    p.ambition,
                ),
                (
                    "stf-ov-p-loy",
                    PersonalityField::Loyalty,
                    self.t("Loyalty", "Trung thành"),
                    p.loyalty,
                ),
                (
                    "stf-ov-p-pre",
                    PersonalityField::Pressure,
                    self.t("Pressure", "Chịu áp lực"),
                    p.pressure,
                ),
                (
                    "stf-ov-p-pro",
                    PersonalityField::Professionalism,
                    self.t("Professionalism", "Chuyên nghiệp"),
                    p.professionalism,
                ),
                (
                    "stf-ov-p-spo",
                    PersonalityField::Sportsmanship,
                    self.t("Sportsmanship", "Tinh thần thể thao"),
                    p.sportsmanship,
                ),
                (
                    "stf-ov-p-tmp",
                    PersonalityField::Temperament,
                    self.t("Temperament", "Kiềm chế"),
                    p.temperament,
                ),
                (
                    "stf-ov-p-con",
                    PersonalityField::Controversy,
                    self.t("Controversy", "Gây tranh cãi"),
                    p.controversy,
                ),
            ] {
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
        let selected_tab = self.live.staff_tab;
        let is_dual = staff.kind() == StaffKind::PlayerStaff;
        let sa_opt = staff.ability_and_ratings();
        let pers_opt = staff.personality();
        let first_contract = staff.contracts().and_then(|c| {
            let ContractObservation::Observed(rows) = c else {
                return None;
            };
            rows.first()
        });
        let first_expiry = first_contract
            .and_then(|r| r.expiry_date())
            .filter(|d| !contract_date_is_unset(*d));
        let first_wage = first_contract.and_then(|r| r.weekly_wage_gbp());

        let content = match selected_tab {
            StaffTab::Overview => self.live_staff_overview_tab(
                observation,
                staff,
                target,
                sa_opt,
                pers_opt,
                first_wage,
                first_expiry,
                editor,
                cx,
            ),
            StaffTab::Coaching => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.live_staff_role_preset_strip(target, sa_opt, editor, cx))
                .child(self.live_staff_coaching_editor(staff, editor, false, true, cx))
                .child(self.live_staff_roles_editor_card(target, staff.roles(), editor, cx)),
            StaffTab::Contract => {
                let mut left_edit = div()
                    .flex_1()
                    .min_w(px(280.))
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
                            .child(self.t(
                                "STAFF LIVE CONTRACT EDITOR",
                                "CHỈNH HỢP ĐỒNG NHÂN SỰ (LIVE)",
                            )),
                    );
                if let Some(t) = target
                    && editor
                    && first_contract.is_some()
                {
                    if let Some(base_wage) = first_wage {
                        left_edit = left_edit.child(self.entity_direct_input_row(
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
                        left_edit = left_edit.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .pt_1()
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
                } else {
                    left_edit = left_edit.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "No active club contract observed for this staff member.",
                                "Nhân sự này hiện không có hợp đồng CLB đang hiệu lực.",
                            )),
                    );
                }
                let right_slots = div()
                    .flex_1()
                    .min_w(px(280.))
                    .child(self.live_contract_slots(staff.contracts(), cx));
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .child(left_edit)
                    .child(right_slots)
            }
            StaffTab::Season => self.live_season_stats(StatKind::Staff, cx),
        };

        // Header Live Quick Presets Strip (100% parity with Player Header)
        let vi = self.language == Language::Vietnamese;
        let can_peak = sa_opt.is_some_and(|sa| {
            sa.current_ability < sa.potential_ability && sa.potential_ability > 0
        });
        let can_pro = pers_opt.is_some();
        let can_renew = first_expiry
            .and_then(|d| compute_extended_expiry_i32(d, 3))
            .is_some();
        let detected_role = sa_opt.map(|sa| presets_tab::infer_staff_preset_role(staff, &sa));
        let roles_opt = staff.roles();

        let mut header_actions = div().flex().flex_wrap().items_center().gap_1();
        if editor && let Some(t) = target {
            if let (Some(sa), Some(role)) = (sa_opt, detected_role) {
                let role_lbl = role.label(vi);
                header_actions = header_actions.child(
                    Button::new("staff-hdr-full-20-role")
                        .xsmall()
                        .primary()
                        .disabled(self.busy)
                        .label(format!(
                            "★ {} ({role_lbl})",
                            self.t("Full 20", "Full 20")
                        ))
                        .tooltip(self.t(
                            "Stage Full 20/20 for all key ratings of this staff member's role + CA/PA 200. Press Ctrl+S to apply.",
                            "Nạp Full 20/20 toàn bộ chỉ số cốt lõi theo đúng vai trò của nhân sự này + CA/PA 200. Nhấn Ctrl+S để ghi.",
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.staff_preset_role = role;
                            presets_tab::stage_staff_role_full_20(
                                &mut this.live.entity_editor,
                                t,
                                role,
                                &sa,
                                pers_opt.as_ref(),
                                roles_opt.as_ref(),
                            );
                            cx.notify();
                        })),
                );
            }
            header_actions = header_actions
                .child(
                    Button::new("staff-hdr-peak")
                        .xsmall()
                        .outline()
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

        let vi = self.language == Language::Vietnamese;
        let (role_label, role_cat, _) = staff_role_display(staff, vi);
        let ca_pa_meta = sa_opt
            .map(|sa| format!(" · CA {}/{}", sa.current_ability, sa.potential_ability))
            .unwrap_or_default();
        let club_badge = staff.club().map(|l| l.club().name().to_owned());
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
                                    .id(("staff-hdr-name", uid as usize))
                                    .cursor_pointer()
                                    .text_xl()
                                    .font_weight(FontWeight::BOLD)
                                    .on_mouse_down(
                                        gpui::MouseButton::Right,
                                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                            cx.stop_propagation();
                                            this.open_entity_context_menu(
                                                context_menu::ContextMenuTarget::Staff(uid),
                                                ev,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(staff.name().to_owned()),
                            )
                            .child({
                                let copy_name = staff.name().to_owned();
                                Button::new(("staff-hdr-copy-name", uid as usize))
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::Copy)
                                    .tooltip(self.t(
                                        "Copy staff name (Right-click name for quick menu)",
                                        "Sao chép tên nhân sự (Chuột phải vào tên để mở menu nhanh)",
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_text_with_notice(
                                            copy_name.clone(),
                                            "Copied name",
                                            "Đã sao chép tên",
                                            cx,
                                        );
                                    }))
                            })
                            .child(staff_job_badge(role_label, role_cat, self.dark))
                            .when_some(club_badge, |r, cname| {
                                r.child(
                                    div()
                                        .px_2()
                                        .py(px(1.))
                                        .rounded_sm()
                                        .bg(cx.theme().muted)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().foreground)
                                        .child(cname),
                                )
                            })
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "UID #{uid}{}{ca_pa_meta}",
                                        if is_dual {
                                            format!(
                                                " · {}",
                                                self.t("Player & Staff", "Cầu thủ kiêm Nhân sự")
                                            )
                                        } else {
                                            String::new()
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
                        StaffTab::Season,
                    ]
                    .into_iter()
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
                            let vi = self.language == Language::Vietnamese;
                            let (role_short, _) = staff_role_short(staff, vi);
                            let ca_tag = staff
                                .ability_and_ratings()
                                .map(|a| format!("CA {}", a.current_ability))
                                .unwrap_or_else(|| format!("#{uid}"));
                            Self::entity_list_row(
                                ("live-staff-row", uid as usize),
                                staff.name().to_owned(),
                                format!("{role_short} · {ca_tag}"),
                                self.live.staff_selected == Some(uid),
                                cx,
                            )
                            .on_mouse_down(
                                gpui::MouseButton::Right,
                                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.open_entity_context_menu(
                                        context_menu::ContextMenuTarget::Staff(uid),
                                        ev,
                                        cx,
                                    );
                                }),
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
