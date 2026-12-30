//! Interactive Squad Tactical Depth Map (`Clubs → Squad` & `Personal → My Squad`).
//!
//! Renders a split-pane Football Workbench directly inside every Club's Squad view:
//! - Left: Interactive vertical green Tactical Pitch with 11 clickable formation slots,
//!   Starter + Rotation labels, and health/depth badges (`Shortage`, `QualityGap`, `Optimal`, `Surplus`).
//! - Right: Selected-slot Tactical Depth Inspector with transparent criteria checks,
//!   ability-ranked Starter/Rotation/Backup/Surplus roster, interactive Starter pinning,
//!   1-click Starter-vs-Rotation comparison, and 1-click pre-filtered Scout Upgrade launch.

mod inspector;
mod pitch;
mod teams;

pub(in crate::ui::live) use teams::{ClubSquadPartition, SquadTierTab};

use super::*;
use managerhub_domain::tactical_depth::{
    DepthAnalysisOptions, DepthStatus, SquadPlayerInput, TacticalDepthReport, TacticalFormation,
    analyze_tactical_depth,
};
use std::collections::BTreeMap;

/// View toggle inside the unified Squad workspace (`Tactical Depth Map` default vs `Squad List`).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::ui::live) enum SquadViewMode {
    #[default]
    TacticalMap,
    List,
}

/// Interactive per-club state for the Tactical Depth Map & Squad-Tier tabs.
#[derive(Default)]
pub(in crate::ui::live) struct SquadMapState {
    pub(in crate::ui::live) view_mode: SquadViewMode,
    /// Per-club active squad tier tab (`First Team`, `U23/U21/Reserves`, `U18/U19`, `All`).
    pub(in crate::ui::live) selected_tiers: BTreeMap<u32, SquadTierTab>,
    /// Per-club user-chosen formation override (`None` = auto-detected best-fit formation).
    pub(in crate::ui::live) formation_overrides: BTreeMap<u32, TacticalFormation>,
    /// Per-club selected pitch slot ID (`"ST"`, `"DC_L"`, ...).
    pub(in crate::ui::live) selected_slots: BTreeMap<u32, String>,
    /// Per-club interactive pinned starters (`club_uid -> (slot_id -> player_uid)`).
    pub(in crate::ui::live) pinned_starters: BTreeMap<u32, BTreeMap<String, u32>>,
    /// When `true`, only counts `Familiarity >= 15` (Accomplished/Natural); otherwise `>= 10`.
    pub(in crate::ui::live) strict_familiarity: bool,
}

impl SquadMapState {
    pub(in crate::ui::live) fn reset_for_new_session(&mut self) {
        self.selected_tiers.clear();
        self.formation_overrides.clear();
        self.selected_slots.clear();
        self.pinned_starters.clear();
    }

    pub(super) fn pins_for(&self, club_uid: u32) -> BTreeMap<String, u32> {
        self.pinned_starters
            .get(&club_uid)
            .cloned()
            .unwrap_or_default()
    }

    pub(super) fn pin_starter(&mut self, club_uid: u32, slot_id: &str, player_uid: u32) {
        let entry = self.pinned_starters.entry(club_uid).or_default();
        // Ensure a player cannot stay pinned to two different slots at once.
        entry.retain(|_, &mut uid| uid != player_uid);
        entry.insert(slot_id.to_owned(), player_uid);
    }

    pub(super) fn unpin_slot(&mut self, club_uid: u32, slot_id: &str) {
        if let Some(map) = self.pinned_starters.get_mut(&club_uid) {
            map.remove(slot_id);
            if map.is_empty() {
                self.pinned_starters.remove(&club_uid);
            }
        }
    }

    pub(super) fn clear_club_pins(&mut self, club_uid: u32) {
        self.pinned_starters.remove(&club_uid);
    }
}

pub(super) fn status_accent(status: DepthStatus, dark: bool) -> Hsla {
    match status {
        DepthStatus::Shortage => crate::theme::rose_accent(dark),
        DepthStatus::QualityGap => crate::theme::amber_accent(dark),
        DepthStatus::Optimal => crate::theme::emerald_accent(dark),
        DepthStatus::Surplus => crate::theme::sky_accent(dark),
    }
}

pub(super) fn status_badge_text(status: DepthStatus, vi: bool) -> (&'static str, &'static str) {
    match status {
        DepthStatus::Shortage => ("✕", if vi { "Thiếu người" } else { "Shortage" }),
        DepthStatus::QualityGap => (
            "▲",
            if vi {
                "Yếu chất lượng"
            } else {
                "Needs Upgrade"
            },
        ),
        DepthStatus::Optimal => (
            "✓",
            if vi {
                "Đủ tiêu chí"
            } else {
                "Meets Criteria"
            },
        ),
        DepthStatus::Surplus => ("+", if vi { "Thừa người" } else { "Surplus" }),
    }
}

pub(super) fn short_surname(full_name: &str) -> String {
    let trimmed = full_name.trim();
    if trimmed.is_empty() {
        return "—".into();
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() <= 1 {
        return trimmed.to_owned();
    }
    let is_particle = |w: &str| {
        matches!(
            w.to_ascii_lowercase().as_str(),
            "de" | "da"
                | "di"
                | "del"
                | "dos"
                | "das"
                | "van"
                | "von"
                | "der"
                | "den"
                | "el"
                | "al"
                | "la"
                | "le"
                | "st"
                | "san"
                | "mac"
                | "mc"
        )
    };
    let mut start = parts.len() - 1;
    // Include leading football surname particles (e.g. "de Ligt", "van de Ven", "Di María").
    while start > 1 && (is_particle(parts[start - 1]) || parts[start].chars().count() < 3) {
        start -= 1;
    }
    if start == 1 && is_particle(parts[0]) {
        start = 0;
    }
    parts[start..].join(" ")
}

pub(super) fn fmt_value_compact(gbp: Option<i32>) -> String {
    match gbp {
        Some(v) if v >= 1_000_000 => format!("£{:.1}M", f64::from(v) / 1_000_000.0),
        Some(v) if v >= 1_000 => format!("£{}K", v / 1_000),
        Some(v) if v > 0 => format!("£{v}"),
        _ => "—".into(),
    }
}

impl AppView {
    /// Entry point rendered when the unified Squad view is in `TacticalMap` mode (default).
    pub(in crate::ui::live) fn live_squad_tactical_map_panel(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        active_uids: &[u32],
        active_tier: SquadTierTab,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let is_editor = roster.mode() == ObservationMode::EditorPreview;
        let club_uid = club.club().uid();
        let game_date = observation.candidate_game_date();
        let cache_matches_club =
            self.live.squad_cache_key == Some((observation.ticket().generation(), club_uid));

        // Build edition-agnostic inputs from the active squad tier's players (First Team / U23 / U18 / All).
        let players: Vec<SquadPlayerInput> = active_uids
            .iter()
            .filter_map(|&uid| roster.player(uid))
            .map(|base| {
                let rich = if cache_matches_club {
                    self.live.squad_cache.get(&base.uid()).unwrap_or(base)
                } else {
                    base
                };
                let mut familiarity = BTreeMap::new();
                if let Some(iter) = roster.familiarity_for(rich) {
                    for (field, val) in iter {
                        familiarity.insert(field.native_code().to_owned(), val);
                    }
                }
                let ev = rich.editor_values();
                let ability = if is_editor {
                    ev.and_then(|e| e.ability())
                } else {
                    None
                };
                let dyn_info = ev.and_then(|e| e.dynamic());
                let cond_pct =
                    dyn_info.map(|d| (i32::from(d.condition_x100).clamp(0, 10_000) / 100) as u8);
                let best_role = if cache_matches_club {
                    self.live
                        .squad_roles
                        .get(&base.uid())
                        .cloned()
                        .unwrap_or_else(|| "—".into())
                } else {
                    "—".into()
                };
                SquadPlayerInput {
                    uid: base.uid(),
                    name: base.name().to_owned(),
                    age: ev.and_then(|e| e.calendar_age(game_date)).map(|a| a as u8),
                    ca: ability.map(|a| a.current_ability),
                    pa: ability.map(|a| a.potential_ability),
                    condition_pct: cond_pct,
                    market_value_gbp: dyn_info.map(|d| d.market_value_gbp),
                    best_role,
                    familiarity,
                }
            })
            .collect();

        let selected_formation = self
            .live
            .squad_map
            .formation_overrides
            .get(&club_uid)
            .copied();
        let pins = self.live.squad_map.pins_for(club_uid);
        let options = DepthAnalysisOptions {
            min_familiarity: if self.live.squad_map.strict_familiarity {
                15
            } else {
                10
            },
            // Only separate low-CA U20 players when inspecting the combined All Squads view;
            // explicit First Team / U23-U21 / U18 tabs already come cleanly partitioned from FM!
            separate_u20_academy: active_tier == SquadTierTab::All,
        };
        let report = analyze_tactical_depth(&players, selected_formation, &pins, options);

        // Choose active slot: user selection if valid in this formation, else most urgent slot.
        let active_slot_id: String = self
            .live
            .squad_map
            .selected_slots
            .get(&club_uid)
            .filter(|id| report.slots.iter().any(|s| s.spec.slot_id == id.as_str()))
            .cloned()
            .unwrap_or_else(|| {
                report
                    .slots
                    .iter()
                    .find(|s| s.status == DepthStatus::Shortage)
                    .or_else(|| {
                        report
                            .slots
                            .iter()
                            .find(|s| s.status == DepthStatus::QualityGap)
                    })
                    .or_else(|| {
                        report
                            .slots
                            .iter()
                            .find(|s| s.status == DepthStatus::Surplus)
                    })
                    .or_else(|| report.slots.first())
                    .map_or_else(|| "ST".into(), |s| s.spec.slot_id.to_owned())
            });

        let transfer_budget = club
            .details()
            .and_then(|d| d.finance)
            .map(|f| f.remaining_transfer_budget_gbp)
            .filter(|&b| b > 0);

        let toolbar = self.render_squad_map_toolbar(
            club_uid,
            &report,
            pins.len(),
            is_editor,
            self.live.squad_cache_loading && !cache_matches_club,
            cx,
        );
        let pitch_pane =
            self.render_tactical_pitch(club_uid, &report, &active_slot_id, is_editor, cx);
        let inspector_pane = self.render_slot_inspector(
            club_uid,
            &report,
            &active_slot_id,
            transfer_budget,
            is_editor,
            cx,
        );

        div().flex().flex_col().gap_3().child(toolbar).child(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_3()
                .child(pitch_pane)
                .child(inspector_pane),
        )
    }

    fn render_squad_map_toolbar(
        &self,
        club_uid: u32,
        report: &TacticalDepthReport,
        pin_count: usize,
        is_editor: bool,
        loading_cache: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let vi = self.vi();
        let (sub_en, sub_vi) = report.formation.subtitle();
        let rose = status_accent(DepthStatus::Shortage, self.dark);
        let amber = status_accent(DepthStatus::QualityGap, self.dark);
        let emerald = status_accent(DepthStatus::Optimal, self.dark);
        let sky = status_accent(DepthStatus::Surplus, self.dark);

        let jump_pill = |id: &'static str,
                         icon: &'static str,
                         label: &'static str,
                         count: usize,
                         accent: Hsla,
                         target_slot: Option<&'static str>,
                         cx: &mut Context<Self>| {
            let clickable = target_slot.is_some();
            div()
                .id(SharedString::from(format!("sqmap-kpi-{club_uid}-{id}")))
                .flex_none()
                .px_2()
                .py(px(3.))
                .rounded_full()
                .bg(accent.opacity(if count > 0 { 0.16 } else { 0.06 }))
                .border_1()
                .border_color(accent.opacity(if count > 0 { 0.50 } else { 0.20 }))
                .when(clickable, |el| {
                    let slot = target_slot.unwrap_or("ST");
                    el.cursor_pointer()
                        .hover(|s| s.opacity(0.88))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live
                                .squad_map
                                .selected_slots
                                .insert(club_uid, slot.to_owned());
                            cx.notify();
                        }))
                })
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(accent)
                        .child(format!("{icon} {count}")),
                )
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(label),
                )
        };

        let first_slot = |st: DepthStatus| -> Option<&'static str> {
            report
                .slots
                .iter()
                .find(|s| s.status == st)
                .map(|s| s.spec.slot_id)
        };

        let mut formation_pills = div().flex().flex_wrap().items_center().gap_1().child(
            Button::new(("sqmap-form-auto", club_uid as usize))
                .xsmall()
                .label(format!(
                    "★ {} ({})",
                    self.t("Auto", "Tự nhận"),
                    report.auto_detected_formation.code()
                ))
                .map(|btn| {
                    if report.is_auto_detected {
                        btn.primary()
                    } else {
                        btn.outline()
                    }
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.live.squad_map.formation_overrides.remove(&club_uid);
                    cx.notify();
                })),
        );

        for (idx, &form) in TacticalFormation::ALL.iter().enumerate() {
            let active = !report.is_auto_detected && report.formation == form;
            let is_best = report.auto_detected_formation == form;
            let label = if is_best {
                format!("{} ★", form.code())
            } else {
                form.code().to_owned()
            };
            formation_pills = formation_pills.child(
                Button::new(("sqmap-form", (club_uid as usize) * 16 + idx))
                    .xsmall()
                    .label(label)
                    .map(|btn| if active { btn.primary() } else { btn.ghost() })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live
                            .squad_map
                            .formation_overrides
                            .insert(club_uid, form);
                        cx.notify();
                    })),
            );
        }

        let strict = self.live.squad_map.strict_familiarity;
        div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().muted.opacity(0.45))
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
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded(px(6.))
                                    .bg(cx.theme().primary.opacity(0.18))
                                    .border_1()
                                    .border_color(cx.theme().primary.opacity(0.45))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(format!(
                                        "{} · {}",
                                        report.formation.code(),
                                        if vi { sub_vi } else { sub_en }
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if report.is_auto_detected {
                                        self.t(
                                            "Auto-inferred from squad strengths",
                                            "Tự đề xuất theo sở trường đội hình",
                                        )
                                    } else {
                                        self.t(
                                            "Custom tactic preview",
                                            "Đang mô phỏng sơ đồ tùy chọn",
                                        )
                                    }),
                            )
                            .when(is_editor, |row| {
                                row.when_some(report.xi_avg_ca, |r, avg| {
                                    r.child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().foreground)
                                            .child(format!(
                                                "· XI CA {avg} ({}/11 {})",
                                                report.xi_natural_count,
                                                self.t("natural", "thuần")
                                            )),
                                    )
                                })
                            })
                            .when(loading_cache, |r| {
                                r.child(
                                    div().text_xs().text_color(cx.theme().primary).child(
                                        self.t("Syncing squad stats…", "Đang đồng bộ chỉ số…"),
                                    ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(jump_pill(
                                "short",
                                "✕",
                                self.t("Shortage", "Thiếu"),
                                report.shortage_slots,
                                rose,
                                first_slot(DepthStatus::Shortage),
                                cx,
                            ))
                            .child(jump_pill(
                                "qual",
                                "▲",
                                self.t("Upgrade", "Yếu"),
                                report.quality_gap_slots,
                                amber,
                                first_slot(DepthStatus::QualityGap),
                                cx,
                            ))
                            .child(jump_pill(
                                "opt",
                                "✓",
                                self.t("Optimal", "Đủ"),
                                report.optimal_slots,
                                emerald,
                                first_slot(DepthStatus::Optimal),
                                cx,
                            ))
                            .child(jump_pill(
                                "surp",
                                "+",
                                self.t("Surplus", "Thừa"),
                                report.surplus_slots,
                                sky,
                                first_slot(DepthStatus::Surplus),
                                cx,
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(formation_pills)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new(("sqmap-fam-mode", club_uid as usize))
                                    .xsmall()
                                    .outline()
                                    .label(if strict {
                                        self.t("Fam ≥ 15 (Strict)", "Quen ≥ 15 (Thuần)")
                                    } else {
                                        self.t("Fam ≥ 10 (Include Cover)", "Quen ≥ 10 (Gồm vá)")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.squad_map.strict_familiarity =
                                            !this.live.squad_map.strict_familiarity;
                                        cx.notify();
                                    })),
                            )
                            .when(pin_count > 0, |row| {
                                row.child(
                                    Button::new(("sqmap-reset-pins", club_uid as usize))
                                        .xsmall()
                                        .ghost()
                                        .label(format!(
                                            "↺ {} ({pin_count})",
                                            self.t("Reset XI", "Bỏ ghim XI")
                                        ))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.squad_map.clear_club_pins(club_uid);
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            )
    }
}
