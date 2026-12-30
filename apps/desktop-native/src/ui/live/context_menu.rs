//! Unified right-click Context Menu (`EntityContextMenu`) for Players, Staff, Clubs, and Stadiums.
//!
//! Provides instant 1-click clipboard actions (Copy Name, Copy UID, Copy Summary), quick
//! navigation (Open in New Tab, Open Club, Quick Compare ⇄, Shortlist ★), and live Editor
//! quick actions (Player: Heal 100%, Freeze Fitness, Peak CA=PA, Two-Footed, Model Pro;
//! Staff: Full 20 for Current Role, Peak CA=PA, Model Pro, Renew +3Y, All 18 → 20/20).

use super::*;
use crate::ui::live::squad_ops::{
    build_staff_model_pro_patches, build_staff_peak_patches, compute_extended_expiry_i32,
};
use crate::ui::live::staff::presets_tab::{
    infer_staff_preset_role, stage_staff_all_20, stage_staff_role_full_20,
};
use gpui::{ClipboardItem, MouseButton, MouseDownEvent};
use managerhub_fm_live::writer::entity_writer::{EntityField, EntityTarget, StaffField};
use std::num::NonZeroU32;

/// Target entity for the floating right-click context menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui::live) enum ContextMenuTarget {
    Player(u32),
    Staff(u32),
    Club(u32),
    Stadium(u32),
}

impl AppView {
    /// Open the unified right-click context menu at the cursor position.
    pub(super) fn open_entity_context_menu(
        &mut self,
        target: ContextMenuTarget,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        self.live.close_all_overlays();
        self.live.entity_context_menu = Some((
            target,
            f32::from(event.position.x),
            f32::from(event.position.y),
        ));
        cx.notify();
    }

    /// Copy text to system clipboard and show a crisp confirmation notice.
    pub(super) fn copy_text_with_notice(
        &mut self,
        text: String,
        label_en: &'static str,
        label_vi: &'static str,
        cx: &mut Context<Self>,
    ) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        self.live.apply_notice = Some(format!("✓ {}: {text}", self.t(label_en, label_vi)));
        cx.notify();
    }

    /// Reusable 1-click Copy Name icon button (`📋`) safe inside clickable rows/headers.
    pub(super) fn copy_name_button(
        &self,
        id: impl Into<ElementId>,
        name: String,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(id)
            .xsmall()
            .ghost()
            .label("📋")
            .tooltip(self.t("Copy name", "Sao chép tên"))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.copy_text_with_notice(name.clone(), "Copied name", "Đã sao chép tên", cx);
            }))
    }

    /// Floating right-click context menu overlay for any Player, Staff, Club, or Stadium.
    pub(in crate::ui) fn live_entity_context_menu_overlay(
        &self,
        observation: &Observation,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (target, raw_x, raw_y) = self.live.entity_context_menu.clone()?;
        let roster = observation.roster();
        let is_editor = roster.mode() == ObservationMode::EditorPreview;

        let (badge, badge_col, name, uid, club_link, summary) = match target {
            ContextMenuTarget::Player(uid) => {
                let p = roster.player(uid)?;
                let name = p.name().to_owned();
                let club = p
                    .club()
                    .map(|c| (c.club().uid(), c.club().name().to_owned()));
                let ab = p
                    .editor_values()
                    .and_then(|e| e.ability())
                    .map(|a| format!(" · CA {}/{}", a.current_ability, a.potential_ability))
                    .unwrap_or_default();
                let club_txt = club
                    .as_ref()
                    .map(|(_, n)| format!(" · {n}"))
                    .unwrap_or_default();
                (
                    self.t("P", "CT"),
                    Hsla::from(rgb(0x10B981)),
                    name.clone(),
                    uid,
                    club,
                    format!("{name} (UID #{uid}{club_txt}{ab})"),
                )
            }
            ContextMenuTarget::Staff(uid) => {
                let s = roster.staff(uid)?;
                let name = s.name().to_owned();
                let club = s
                    .club()
                    .map(|c| (c.club().uid(), c.club().name().to_owned()));
                let ab = s
                    .ability_and_ratings()
                    .map(|a| format!(" · CA {}/{}", a.current_ability, a.potential_ability))
                    .unwrap_or_default();
                let club_txt = club
                    .as_ref()
                    .map(|(_, n)| format!(" · {n}"))
                    .unwrap_or_default();
                (
                    self.t("S", "NS"),
                    Hsla::from(rgb(0x38BDF8)),
                    name.clone(),
                    uid,
                    club,
                    format!("{name} (UID #{uid}{club_txt}{ab})"),
                )
            }
            ContextMenuTarget::Club(uid) => {
                let c = roster.clubs().club(uid)?;
                let name = c.club().name().to_owned();
                (
                    self.t("C", "CLB"),
                    Hsla::from(rgb(0xF59E0B)),
                    name.clone(),
                    uid,
                    None,
                    format!("{name} (UID #{uid})"),
                )
            }
            ContextMenuTarget::Stadium(uid) => {
                let s = roster.stadium(uid)?;
                let name = s.name().to_owned();
                (
                    self.t("ST", "SVĐ"),
                    Hsla::from(rgb(0xA78BFA)),
                    name.clone(),
                    uid,
                    None,
                    format!("{name} (UID #{uid})"),
                )
            }
        };

        let vp = window.viewport_size();
        let vw = f32::from(vp.width);
        let vh = f32::from(vp.height);
        let menu_w = 264.0_f32;
        let menu_h = match target {
            ContextMenuTarget::Player(_) | ContextMenuTarget::Staff(_) if is_editor => 390.0_f32,
            _ => 220.0_f32,
        };
        let left = raw_x.clamp(8.0, (vw - menu_w - 8.0).max(8.0));
        let top = raw_y.clamp(8.0, (vh - menu_h - 8.0).max(8.0));

        type MenuAction = Box<dyn Fn(&mut AppView, &mut Context<AppView>)>;
        let item = |id: &'static str,
                    icon: IconName,
                    label: String,
                    enabled: bool,
                    accent: bool,
                    on_click: MenuAction,
                    cx: &mut Context<Self>| {
            let fg = if !enabled {
                cx.theme().muted_foreground.opacity(0.42)
            } else if accent {
                cx.theme().primary
            } else {
                cx.theme().foreground
            };
            div()
                .id(id)
                .px_2()
                .py(px(6.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .font_weight(if accent {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(fg)
                .when(enabled, |el| {
                    el.cursor_pointer()
                        .hover(|s| s.bg(cx.theme().accent))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.live.entity_context_menu = None;
                            on_click(this, cx);
                            cx.notify();
                        }))
                })
                .child(Icon::new(icon).size(px(13.)).text_color(fg))
                .child(div().flex_1().truncate().child(label))
        };

        let sep = |cx: &App| {
            div()
                .my(px(2.))
                .h(px(1.))
                .bg(cx.theme().border.opacity(0.65))
        };

        let name_copy = name.clone();
        let summary_copy = summary.clone();
        let uid_str = uid.to_string();

        let mut menu = div()
            .id("entity-context-menu-panel")
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(menu_w))
            .p(px(6.))
            .rounded(px(10.))
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(2.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_mouse_down(MouseButton::Right, |_, _, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .px_2()
                    .py(px(5.))
                    .mb(px(2.))
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.75))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex_none()
                                    .px(px(5.))
                                    .py(px(1.))
                                    .rounded(px(4.))
                                    .bg(badge_col.opacity(0.18))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(badge_col)
                                    .child(badge),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("#{uid}")),
                    ),
            )
            // --- Clipboard quick actions ---
            .child(item(
                "ctx-copy-name",
                IconName::Copy,
                self.t("Copy Name", "Sao chép tên").to_owned(),
                true,
                false,
                Box::new(move |this, cx| {
                    this.copy_text_with_notice(
                        name_copy.clone(),
                        "Copied name",
                        "Đã sao chép tên",
                        cx,
                    );
                }),
                cx,
            ))
            .child(item(
                "ctx-copy-uid",
                IconName::Copy,
                format!("{} (#{uid})", self.t("Copy UID", "Sao chép UID")),
                true,
                false,
                Box::new(move |this, cx| {
                    this.copy_text_with_notice(
                        uid_str.clone(),
                        "Copied UID",
                        "Đã sao chép UID",
                        cx,
                    );
                }),
                cx,
            ))
            .child(item(
                "ctx-copy-summary",
                IconName::Copy,
                self.t("Copy Summary (Name · Club · CA)", "Sao chép tóm tắt")
                    .to_owned(),
                true,
                false,
                Box::new(move |this, cx| {
                    this.copy_text_with_notice(
                        summary_copy.clone(),
                        "Copied summary",
                        "Đã sao chép tóm tắt",
                        cx,
                    );
                }),
                cx,
            ))
            .child(sep(cx));

        // --- Navigation & Quick Actions by entity kind ---
        match target {
            ContextMenuTarget::Player(p_uid) => {
                let shortlisted = self.live.scout_table.is_shortlisted(p_uid);
                let frozen = self.live.freeze.is_fitness_frozen(p_uid);
                menu = menu
                    .child(item(
                        "ctx-p-open",
                        IconName::ArrowRight,
                        self.t("Open Profile (New Tab)", "Mở hồ sơ (Tab mới)")
                            .to_owned(),
                        !self.busy,
                        false,
                        Box::new(move |this, _| {
                            this.live.open_player(p_uid);
                        }),
                        cx,
                    ))
                    .child(item(
                        "ctx-p-compare",
                        IconName::ArrowRight,
                        self.t("Quick Compare (Radar ⇄)", "So sánh nhanh (Radar ⇄)")
                            .to_owned(),
                        !self.busy,
                        false,
                        Box::new(move |this, cx| {
                            this.quick_compare_player(p_uid, cx);
                        }),
                        cx,
                    ))
                    .child(item(
                        "ctx-p-shortlist",
                        IconName::Star,
                        if shortlisted {
                            self.t("Remove from Shortlist", "Bỏ khỏi Mục tiêu (★)")
                        } else {
                            self.t("Add to Shortlist (★)", "Thêm vào Mục tiêu (★)")
                        }
                        .to_owned(),
                        true,
                        shortlisted,
                        Box::new(move |this, _| {
                            this.live.scout_table.toggle_shortlist(p_uid);
                        }),
                        cx,
                    ));
                if let Some((c_uid, c_name)) = club_link {
                    menu = menu.child(item(
                        "ctx-p-club",
                        IconName::ArrowRight,
                        format!("{} {c_name} ↗", self.t("Open Club:", "Mở CLB:")),
                        !self.busy,
                        false,
                        Box::new(move |this, _| {
                            this.live.open_club(c_uid);
                        }),
                        cx,
                    ));
                }
                if is_editor {
                    menu = menu
                        .child(sep(cx))
                        .child(item(
                            "ctx-p-heal",
                            IconName::Heart,
                            self.t("Heal & Inspire 100% (Live)", "Hồi 100% Thể lực & Tinh thần")
                                .to_owned(),
                            !self.busy,
                            true,
                            Box::new(move |this, cx| {
                                this.heal_single_player_live(p_uid, cx);
                            }),
                            cx,
                        ))
                        .child(item(
                            "ctx-p-freeze",
                            IconName::Check,
                            if frozen {
                                self.t("Unfreeze Fitness 100%", "Bỏ khóa Thể lực 100%")
                            } else {
                                self.t("Freeze Fitness 100%", "Khóa Thể lực 100%")
                            }
                            .to_owned(),
                            !self.busy,
                            false,
                            Box::new(move |this, cx| {
                                this.toggle_freeze_player_fitness(p_uid, cx);
                            }),
                            cx,
                        ))
                        .child(item(
                            "ctx-p-two-footed",
                            IconName::Star,
                            self.t("Stage Two-Footed 20/20", "Nạp Thuận 2 chân 20/20")
                                .to_owned(),
                            !self.busy,
                            false,
                            Box::new(move |this, _| {
                                if let Some(Admission::Observed(obs)) = &this.live_admission
                                    && let Some(p) = obs.roster().player(p_uid)
                                {
                                    let edits = presets::PlayerQuickPreset::TwoFooted
                                        .build_edits(obs.roster(), p);
                                    this.live.open_player(p_uid);
                                    this.live.apply_player_quick_preset(p_uid, &edits);
                                }
                            }),
                            cx,
                        ));
                }
            }
            ContextMenuTarget::Staff(s_uid) => {
                menu = menu.child(item(
                    "ctx-s-open",
                    IconName::ArrowRight,
                    self.t("Open Staff Profile (New Tab)", "Mở hồ sơ nhân sự (Tab mới)")
                        .to_owned(),
                    !self.busy,
                    false,
                    Box::new(move |this, _| {
                        this.live.open_staff(s_uid);
                    }),
                    cx,
                ));
                if let Some((c_uid, c_name)) = club_link {
                    menu = menu.child(item(
                        "ctx-s-club",
                        IconName::ArrowRight,
                        format!("{} {c_name} ↗", self.t("Open Club:", "Mở CLB:")),
                        !self.busy,
                        false,
                        Box::new(move |this, _| {
                            this.live.open_club(c_uid);
                        }),
                        cx,
                    ));
                }
                if is_editor
                    && let Some(staff) = roster.staff(s_uid)
                    && let Some(t) = NonZeroU32::new(s_uid).map(EntityTarget::Staff)
                {
                    let vi = self.vi();
                    let sa_opt = staff.ability_and_ratings();
                    let pers_opt = staff.personality();
                    let roles_opt = staff.roles();
                    let first_expiry = staff.contracts().and_then(|c| {
                        let ContractObservation::Observed(rows) = c else {
                            return None;
                        };
                        rows.first()
                            .and_then(|r| r.expiry_date())
                            .filter(|d| !contract_date_is_unset(*d))
                    });
                    menu = menu.child(sep(cx));
                    if let Some(sa) = sa_opt {
                        let role = infer_staff_preset_role(staff, &sa);
                        let role_lbl = role.label(vi);
                        menu = menu
                            .child(item(
                                "ctx-s-full20-role",
                                IconName::Star,
                                format!("Full 20 ({role_lbl})"),
                                !self.busy,
                                true,
                                Box::new(move |this, _| {
                                    this.live.open_staff(s_uid);
                                    this.live.staff_preset_role = role;
                                    stage_staff_role_full_20(
                                        &mut this.live.entity_editor,
                                        t,
                                        role,
                                        &sa,
                                        pers_opt.as_ref(),
                                        roles_opt.as_ref(),
                                    );
                                }),
                                cx,
                            ))
                            .child(item(
                                "ctx-s-peak",
                                IconName::Check,
                                self.t("Stage Peak CA = PA", "Nạp Đạt đỉnh CA = PA")
                                    .to_owned(),
                                !self.busy
                                    && sa.potential_ability > 0
                                    && sa.current_ability < sa.potential_ability,
                                false,
                                Box::new(move |this, _| {
                                    this.live.open_staff(s_uid);
                                    for p in build_staff_peak_patches(&sa) {
                                        this.live.entity_editor.stage(
                                            t,
                                            p.field(),
                                            p.expected_old(),
                                            p.proposed_new(),
                                        );
                                    }
                                }),
                                cx,
                            ))
                            .child(item(
                                "ctx-s-all20",
                                IconName::Check,
                                self.t("Stage All 18 → 20/20", "Nạp Tất cả 18 → 20/20")
                                    .to_owned(),
                                !self.busy,
                                false,
                                Box::new(move |this, _| {
                                    this.live.open_staff(s_uid);
                                    stage_staff_all_20(&mut this.live.entity_editor, t, &sa);
                                }),
                                cx,
                            ));
                    }
                    if let Some(pers) = pers_opt {
                        menu = menu.child(item(
                            "ctx-s-pro",
                            IconName::Check,
                            self.t("Stage Model Professional", "Nạp Chuyên nghiệp mẫu mực")
                                .to_owned(),
                            !self.busy,
                            false,
                            Box::new(move |this, _| {
                                this.live.open_staff(s_uid);
                                for p in build_staff_model_pro_patches(&pers) {
                                    this.live.entity_editor.stage(
                                        t,
                                        p.field(),
                                        p.expected_old(),
                                        p.proposed_new(),
                                    );
                                }
                            }),
                            cx,
                        ));
                    }
                    if let Some((old_v, new_v)) =
                        first_expiry.and_then(|d| compute_extended_expiry_i32(d, 3))
                    {
                        menu = menu.child(item(
                            "ctx-s-renew",
                            IconName::Check,
                            self.t("Stage Renew +3Y", "Nạp Gia hạn HĐ +3 năm")
                                .to_owned(),
                            !self.busy,
                            false,
                            Box::new(move |this, _| {
                                this.live.open_staff(s_uid);
                                this.live.entity_editor.stage(
                                    t,
                                    EntityField::Staff(StaffField::ContractExpiryDate),
                                    old_v,
                                    new_v,
                                );
                            }),
                            cx,
                        ));
                    }
                }
            }
            ContextMenuTarget::Club(c_uid) => {
                menu = menu.child(item(
                    "ctx-c-open",
                    IconName::ArrowRight,
                    self.t("Open Club (New Tab)", "Mở CLB (Tab mới)").to_owned(),
                    !self.busy,
                    false,
                    Box::new(move |this, _| {
                        this.live.open_club(c_uid);
                    }),
                    cx,
                ));
            }
            ContextMenuTarget::Stadium(st_uid) => {
                menu = menu.child(item(
                    "ctx-st-open",
                    IconName::ArrowRight,
                    self.t("Open Stadium (New Tab)", "Mở Sân VĐ (Tab mới)")
                        .to_owned(),
                    !self.busy,
                    false,
                    Box::new(move |this, _| {
                        this.live.open_stadium(st_uid);
                    }),
                    cx,
                ));
            }
        }

        Some(
            div()
                .id("entity-context-menu-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.live.entity_context_menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.live.entity_context_menu = None;
                        cx.notify();
                    }),
                )
                .child(menu)
                .into_any_element(),
        )
    }
}
