//! Club Doctor — Holistic Squad Health Audit (`0..=100` Grade Ring `S..C`) and
//! 4-category actionable triage panel integrated into `Assistant → Action Briefing`.
//!
//! Strictly derived from observed live FM2013 / FM2026 Editor values:
//! 1. Medical & Bans (Injuries, Suspensions, Fatigue <80%, High Jadedness)
//! 2. Wages & Contracts (Expiring <=12m, Overpaid Wage Outliers vs Club Median/CA)
//! 3. Dressing Room ("Bad Apples": Professionalism <=8, Controversy >=15, Temperament <=7, Morale <=8)
//! 4. Aging & Succession (Starters aged 31+ lacking a U23 heir).

use super::super::*;
use super::analysis::{AgingStarterAlert, ClubAssistantReport};
use super::fmt_money_compact;
use crate::ui::assets_pack::kpi_ring_badge;
use chrono::{Months, NaiveDate};
use managerhub_fm_live::{CandidatePlayer, ContractObservation, RosterObservation};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum DoctorCategory {
    #[default]
    All,
    MedicalAndBans,
    WagesAndContracts,
    DressingRoom,
    AgingSuccession,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum DoctorSeverity {
    Critical,
    Warning,
    Info,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum DoctorAction {
    HealPlayer(u32),
    RemoveBans(u32),
    RenewContract(u32),
    SetModelPro(u32),
    FindSuccessor(u32),
    OpenPlayer(u32),
}

#[derive(Clone, Debug)]
pub(super) struct DoctorAlert {
    pub(super) category: DoctorCategory,
    pub(super) severity: DoctorSeverity,
    pub(super) player_uid: u32,
    pub(super) player_name: String,
    pub(super) pos: String,
    pub(super) detail_en: String,
    pub(super) detail_vi: String,
    pub(super) action: DoctorAction,
}

#[derive(Clone, Debug, Default)]
pub(super) struct ClubDoctorReport {
    pub(super) health_score: u8,
    pub(super) grade: &'static str,
    pub(super) medical_count: usize,
    pub(super) contract_count: usize,
    pub(super) dressing_room_count: usize,
    pub(super) succession_count: usize,
    pub(super) alerts: Vec<DoctorAlert>,
}

pub(super) fn health_grade(score: u8) -> &'static str {
    if score >= 92 {
        "S"
    } else if score >= 85 {
        "A+"
    } else if score >= 75 {
        "A"
    } else if score >= 62 {
        "B"
    } else {
        "C"
    }
}

/// Computes the 0..=100 Club Doctor health score from category alert counts.
pub(super) fn compute_health_score(
    critical_count: usize,
    warning_count: usize,
    info_count: usize,
) -> (u8, &'static str) {
    let penalty = (critical_count.min(10) * 6) + (warning_count.min(12) * 3) + info_count.min(8);
    let score = 100usize.saturating_sub(penalty).clamp(15, 100) as u8;
    (score, health_grade(score))
}

/// Builds a transparent 4-category Club Doctor audit from projected club players.
pub(super) fn build_club_doctor_report(
    roster: &RosterObservation,
    players: &[CandidatePlayer],
    aging_starters: &[AgingStarterAlert],
    game_date: NaiveDate,
) -> ClubDoctorReport {
    let expiry_cutoff = game_date
        .checked_add_months(Months::new(12))
        .unwrap_or(game_date);

    // Compute club median wage and average CA for honest overpaid outlier detection.
    let mut wages: Vec<i32> = Vec::new();
    let mut ca_sum = 0i64;
    let mut ca_cnt = 0i64;
    for p in players {
        if let Some(ev) = p.editor_values() {
            if let Some(ab) = ev.ability()
                && ab.current_ability > 0
            {
                ca_sum += i64::from(ab.current_ability);
                ca_cnt += 1;
            }
            if let ContractObservation::Observed(rows) = ev.contracts()
                && let Some(w) = rows.first().and_then(|c| c.weekly_wage_gbp())
                && w > 0
            {
                wages.push(w);
            }
        }
    }
    wages.sort_unstable();
    let median_wage = if wages.is_empty() {
        0
    } else {
        wages[wages.len() / 2]
    };
    let avg_ca = if ca_cnt > 0 {
        (ca_sum / ca_cnt) as i16
    } else {
        0
    };

    let mut alerts = Vec::<DoctorAlert>::new();

    for p in players {
        let Some(ev) = p.editor_values() else {
            continue;
        };
        let uid = p.uid();
        let name = p.name().to_owned();
        let pos = roster
            .familiarity_for(p)
            .and_then(|it| it.max_by_key(|(_, v)| *v))
            .map(|(d, _)| d.native_code().to_owned())
            .unwrap_or_else(|| "—".to_owned());
        let ca = ev.ability().map(|a| a.current_ability).unwrap_or(0);
        let age = ev.calendar_age(game_date).unwrap_or(0);

        // 1. Medical & Bans
        if let Some(d) = ev.dynamic() {
            let cond = d.condition_percent().round().clamp(0.0, 100.0) as u8;
            if d.injury_count > 0 {
                let inj_desc = ev
                    .active_injuries()
                    .iter()
                    .find(|i| !i.is_recovered())
                    .map(|i| {
                        format!(
                            "{} ({}–{}d)",
                            i.name,
                            i.minimum_days.max(0),
                            i.extra_days.max(i.minimum_days).max(0)
                        )
                    })
                    .unwrap_or_else(|| format!("x{}", d.injury_count));
                alerts.push(DoctorAlert {
                    category: DoctorCategory::MedicalAndBans,
                    severity: DoctorSeverity::Critical,
                    player_uid: uid,
                    player_name: name.clone(),
                    pos: pos.clone(),
                    detail_en: format!("Injured ({inj_desc}) · Cond {cond}%"),
                    detail_vi: format!("Đang chấn thương ({inj_desc}) · TL {cond}%"),
                    action: DoctorAction::HealPlayer(uid),
                });
            }
            if d.ban_count > 0 {
                alerts.push(DoctorAlert {
                    category: DoctorCategory::MedicalAndBans,
                    severity: DoctorSeverity::Critical,
                    player_uid: uid,
                    player_name: name.clone(),
                    pos: pos.clone(),
                    detail_en: format!("Suspended ({} active ban)", d.ban_count),
                    detail_vi: format!("Đang bị treo giò ({} án phạt)", d.ban_count),
                    action: DoctorAction::RemoveBans(uid),
                });
            }
            if d.injury_count == 0 && (cond < 80 || d.jadedness >= 300) {
                alerts.push(DoctorAlert {
                    category: DoctorCategory::MedicalAndBans,
                    severity: DoctorSeverity::Warning,
                    player_uid: uid,
                    player_name: name.clone(),
                    pos: pos.clone(),
                    detail_en: format!("Fatigued · Cond {cond}% · Jadedness {}", d.jadedness),
                    detail_vi: format!("Quá tải · Thể lực {cond}% · Mệt mỏi {}", d.jadedness),
                    action: DoctorAction::HealPlayer(uid),
                });
            }
            if d.morale <= 8 {
                alerts.push(DoctorAlert {
                    category: DoctorCategory::DressingRoom,
                    severity: DoctorSeverity::Warning,
                    player_uid: uid,
                    player_name: name.clone(),
                    pos: pos.clone(),
                    detail_en: format!("Very low morale ({}/20)", d.morale),
                    detail_vi: format!("Tinh thần rất thấp ({}/20)", d.morale),
                    action: DoctorAction::HealPlayer(uid),
                });
            }
        }

        // 2. Wages & Contracts
        if let ContractObservation::Observed(rows) = ev.contracts()
            && let Some(c) = rows.first()
        {
            let wage = c.weekly_wage_gbp().unwrap_or(0);
            if let Some(exp) = c.expiry_date().filter(|d| !contract_date_is_unset(*d))
                && exp <= expiry_cutoff
                && ca >= avg_ca.saturating_sub(15)
            {
                alerts.push(DoctorAlert {
                    category: DoctorCategory::WagesAndContracts,
                    severity: DoctorSeverity::Critical,
                    player_uid: uid,
                    player_name: name.clone(),
                    pos: pos.clone(),
                    detail_en: format!(
                        "Contract expires {exp} · CA {ca} · {}/wk",
                        fmt_money_compact(Some(wage))
                    ),
                    detail_vi: format!(
                        "Hết HĐ {exp} · CA {ca} · {}/tuần",
                        fmt_money_compact(Some(wage))
                    ),
                    action: DoctorAction::RenewContract(uid),
                });
            } else if median_wage >= 5_000
                && wage >= median_wage * 2 + median_wage / 2
                && ca > 0
                && ca < avg_ca
            {
                alerts.push(DoctorAlert {
                    category: DoctorCategory::WagesAndContracts,
                    severity: DoctorSeverity::Warning,
                    player_uid: uid,
                    player_name: name.clone(),
                    pos: pos.clone(),
                    detail_en: format!(
                        "Overpaid vs CA ({}/wk · CA {ca} < avg {avg_ca} · {age}y)",
                        fmt_money_compact(Some(wage))
                    ),
                    detail_vi: format!(
                        "Lương lệch năng lực ({}/tuần · CA {ca} < TB {avg_ca} · {age}t)",
                        fmt_money_compact(Some(wage))
                    ),
                    action: DoctorAction::OpenPlayer(uid),
                });
            }
        }

        // 3. Dressing Room ("Bad Apples" — toxic mentoring influence)
        if let Some(pers) = ev.personality() {
            let mut flags_en = Vec::new();
            let mut flags_vi = Vec::new();
            if pers.professionalism <= 8 {
                flags_en.push(format!("Pro {}", pers.professionalism));
                flags_vi.push(format!("Chuyên nghiệp {}", pers.professionalism));
            }
            if pers.controversy >= 15 {
                flags_en.push(format!("Controversy {}", pers.controversy));
                flags_vi.push(format!("Gây tranh cãi {}", pers.controversy));
            }
            if pers.temperament <= 7 {
                flags_en.push(format!("Temp {}", pers.temperament));
                flags_vi.push(format!("Bình tĩnh {}", pers.temperament));
            }
            if !flags_en.is_empty() && ca >= avg_ca.saturating_sub(15) {
                let sev = if flags_en.len() >= 2 || pers.professionalism <= 6 {
                    DoctorSeverity::Critical
                } else {
                    DoctorSeverity::Warning
                };
                alerts.push(DoctorAlert {
                    category: DoctorCategory::DressingRoom,
                    severity: sev,
                    player_uid: uid,
                    player_name: name.clone(),
                    pos: pos.clone(),
                    detail_en: format!(
                        "Bad Apple risk ({}) — avoid youth mentoring",
                        flags_en.join(" · ")
                    ),
                    detail_vi: format!(
                        "Nguy cơ \"Táo thối\" ({}) — tránh cho kèm cầu thủ trẻ",
                        flags_vi.join(" · ")
                    ),
                    action: DoctorAction::SetModelPro(uid),
                });
            }
        }
    }

    // 4. Aging & Succession (Starters 31+ lacking U23 heir)
    for ag in aging_starters {
        if ag.successor.is_none() {
            alerts.push(DoctorAlert {
                category: DoctorCategory::AgingSuccession,
                severity: if ag.starter_age >= 33 {
                    DoctorSeverity::Warning
                } else {
                    DoctorSeverity::Info
                },
                player_uid: ag.starter_uid,
                player_name: ag.starter_name.clone(),
                pos: ag.position.clone(),
                detail_en: format!(
                    "Aging starter ({}y) with no U23 heir in squad",
                    ag.starter_age
                ),
                detail_vi: format!(
                    "Trụ cột lớn tuổi ({}t) chưa có cầu thủ U23 kế cận",
                    ag.starter_age
                ),
                action: DoctorAction::FindSuccessor(ag.starter_uid),
            });
        }
    }

    alerts.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then_with(|| (a.category as u8).cmp(&(b.category as u8)))
            .then_with(|| a.player_name.cmp(&b.player_name))
    });

    let medical_count = alerts
        .iter()
        .filter(|a| a.category == DoctorCategory::MedicalAndBans)
        .count();
    let contract_count = alerts
        .iter()
        .filter(|a| a.category == DoctorCategory::WagesAndContracts)
        .count();
    let dressing_room_count = alerts
        .iter()
        .filter(|a| a.category == DoctorCategory::DressingRoom)
        .count();
    let succession_count = alerts
        .iter()
        .filter(|a| a.category == DoctorCategory::AgingSuccession)
        .count();

    let crit = alerts
        .iter()
        .filter(|a| a.severity == DoctorSeverity::Critical)
        .count();
    let warn = alerts
        .iter()
        .filter(|a| a.severity == DoctorSeverity::Warning)
        .count();
    let info = alerts
        .iter()
        .filter(|a| a.severity == DoctorSeverity::Info)
        .count();
    let (health_score, grade) = compute_health_score(crit, warn, info);

    ClubDoctorReport {
        health_score,
        grade,
        medical_count,
        contract_count,
        dressing_room_count,
        succession_count,
        alerts,
    }
}

impl AppView {
    pub(super) fn render_club_doctor_panel(
        &self,
        report: &ClubAssistantReport,
        cx: &mut Context<Self>,
    ) -> Div {
        let doc = &report.doctor;
        let club_uid = report.club_uid;
        let active_cat = self.live.assistant.doctor_filter;
        let emerald = crate::theme::emerald_accent(self.dark);
        let sky = crate::theme::sky_accent(self.dark);
        let amber = crate::theme::amber_accent(self.dark);
        let rose = crate::theme::rose_accent(self.dark);

        let ring_col = if doc.health_score >= 85 {
            emerald
        } else if doc.health_score >= 70 {
            sky
        } else if doc.health_score >= 55 {
            amber
        } else {
            rose
        };

        let cat_btn =
            |id: &'static str, cat: DoctorCategory, label: String, cx: &mut Context<Self>| {
                let active = active_cat == cat;
                let btn = Button::new(id).xsmall().label(label).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.live.assistant.doctor_filter = cat;
                        cx.notify();
                    },
                ));
                if active { btn.primary() } else { btn.outline() }
            };

        let visible: Vec<&DoctorAlert> = doc
            .alerts
            .iter()
            .filter(|a| active_cat == DoctorCategory::All || a.category == active_cat)
            .take(18)
            .collect();

        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .pb_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(kpi_ring_badge(
                        format!("{}", doc.health_score),
                        self.t("Health", "Sức khỏe"),
                        f32::from(doc.health_score) / 100.0,
                        ring_col,
                        self.dark,
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_sm().font_weight(FontWeight::BOLD).child(
                                        self.t(
                                            "CLUB DOCTOR · SQUAD HEALTH DIAGNOSTIC",
                                            "BÁC SĨ CLB · CHẨN ĐOÁN SỨC KHỎE ĐỘI BÓNG",
                                        ),
                                    ))
                                    .child(
                                        div()
                                            .px_2()
                                            .py(px(1.))
                                            .rounded(px(5.))
                                            .bg(ring_col.opacity(if self.dark {
                                                0.22
                                            } else {
                                                0.14
                                            }))
                                            .border_1()
                                            .border_color(ring_col.opacity(0.55))
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(ring_col)
                                            .child(format!(
                                                "{} {}",
                                                self.t("Grade", "Hạng"),
                                                doc.grade
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_1()
                                    .child(cat_btn(
                                        "doc-cat-all",
                                        DoctorCategory::All,
                                        format!(
                                            "{} ({})",
                                            self.t("All", "Tất cả"),
                                            doc.alerts.len()
                                        ),
                                        cx,
                                    ))
                                    .child(cat_btn(
                                        "doc-cat-med",
                                        DoctorCategory::MedicalAndBans,
                                        format!(
                                            "{} ({})",
                                            self.t("Medical & Bans", "Y tế & Án phạt"),
                                            doc.medical_count
                                        ),
                                        cx,
                                    ))
                                    .child(cat_btn(
                                        "doc-cat-con",
                                        DoctorCategory::WagesAndContracts,
                                        format!(
                                            "{} ({})",
                                            self.t("Wages & Contracts", "Lương & HĐ"),
                                            doc.contract_count
                                        ),
                                        cx,
                                    ))
                                    .child(cat_btn(
                                        "doc-cat-room",
                                        DoctorCategory::DressingRoom,
                                        format!(
                                            "{} ({})",
                                            self.t("Dressing Room", "Phòng thay đồ"),
                                            doc.dressing_room_count
                                        ),
                                        cx,
                                    ))
                                    .child(cat_btn(
                                        "doc-cat-age",
                                        DoctorCategory::AgingSuccession,
                                        format!(
                                            "{} ({})",
                                            self.t("Succession", "Kế cận 31+"),
                                            doc.succession_count
                                        ),
                                        cx,
                                    )),
                            ),
                    ),
            )
            .child(
                Button::new("doc-heal-whole-squad")
                    .xsmall()
                    .primary()
                    .icon(IconName::Heart)
                    .disabled(self.busy)
                    .label(self.t("Heal Whole Squad", "Hồi 100% cả đội"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.heal_and_inspire_whole_squad(club_uid, cx);
                    })),
            );

        let mut panel = div()
            .p_3()
            .rounded(px(10.))
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2()
            .child(header);

        if visible.is_empty() {
            return panel.child(
                div()
                    .py_3()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(emerald)
                    .child(self.t(
                        "✓ Clean bill of health! No active risks in this category.",
                        "✓ Đội bóng hoàn toàn khỏe mạnh! Không có cảnh báo nào ở mục này.",
                    )),
            );
        }

        let vi = self.vi();
        let mut rows = div().flex().flex_col().gap(px(4.));
        for (idx, a) in visible.into_iter().enumerate() {
            let sev_col = match a.severity {
                DoctorSeverity::Critical => rose,
                DoctorSeverity::Warning => amber,
                DoctorSeverity::Info => sky,
            };
            let uid = a.player_uid;
            let action = a.action;
            let action_lbl = match action {
                DoctorAction::HealPlayer(_) => self.t("Heal 100%", "Hồi 100%"),
                DoctorAction::RemoveBans(_) => self.t("Remove Bans", "Xóa treo giò"),
                DoctorAction::RenewContract(_) => self.t("Renew +3Y", "Gia hạn +3Y"),
                DoctorAction::SetModelPro(_) => self.t("Set Model Pro", "Đặt Mẫu mực"),
                DoctorAction::FindSuccessor(_) => self.t("Find Successor", "Tìm truyền nhân"),
                DoctorAction::OpenPlayer(_) => self.t("Open Profile", "Mở hồ sơ"),
            };

            rows = rows.child(
                div()
                    .id(("doc-alert-row", idx))
                    .px_2()
                    .py(px(5.))
                    .rounded(px(6.))
                    .bg(if idx % 2 == 1 {
                        cx.theme().muted.opacity(0.28)
                    } else {
                        Hsla::transparent_black()
                    })
                    .hover(|s| s.bg(cx.theme().accent.opacity(0.35)))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(260.))
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().w(px(7.)).h(px(7.)).rounded_full().bg(sev_col))
                            .child(self.person_avatar(uid, &a.player_name, 22.0, cx))
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(a.pos.clone()),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(a.player_name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if vi { &a.detail_vi } else { &a.detail_en }.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new(("doc-act", idx))
                                    .xsmall()
                                    .outline()
                                    .disabled(self.busy)
                                    .label(action_lbl)
                                    .on_click(cx.listener(move |this, _, _, cx| match action {
                                        DoctorAction::HealPlayer(u) => {
                                            this.heal_single_player_live(u, cx);
                                        }
                                        DoctorAction::RemoveBans(u) => {
                                            this.remove_player_bans_live(u, cx);
                                        }
                                        DoctorAction::RenewContract(u) => {
                                            this.renew_players_contracts_live(vec![u], 3, cx);
                                        }
                                        DoctorAction::SetModelPro(u) => {
                                            if let Some(Admission::Observed(obs)) =
                                                &this.live_admission
                                                && let Some(p) = obs.roster().player(u)
                                            {
                                                let edits =
                                                    presets::PlayerQuickPreset::ModelProfessional
                                                        .build_edits(obs.roster(), p);
                                                let n =
                                                    this.live.apply_player_quick_preset(u, &edits);
                                                this.live.apply_notice = Some(format!(
                                                    "UID {u} · {} ({n}) · {}",
                                                    this.t(
                                                        "Model Professional staged",
                                                        "Đã nạp nháp Mẫu mực"
                                                    ),
                                                    this.t(
                                                        "Press Ctrl+S to apply.",
                                                        "Nhấn Ctrl+S để ghi."
                                                    )
                                                ));
                                            }
                                            this.live.open_player(u);
                                            cx.notify();
                                        }
                                        DoctorAction::FindSuccessor(u) => {
                                            this.live.scout_table.similar_panel_uid = Some(u);
                                            this.live.open_player(u);
                                            this.ensure_scout_index(cx);
                                            cx.notify();
                                        }
                                        DoctorAction::OpenPlayer(u) => {
                                            this.live.open_player(u);
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new(("doc-open", idx))
                                    .xsmall()
                                    .ghost()
                                    .label("↗")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.open_player(uid);
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }
        panel = panel.child(rows);
        panel
    }
}

#[cfg(test)]
mod tests {
    use super::compute_health_score;

    #[test]
    fn club_doctor_health_grading_penalizes_critical_and_warning_alerts() {
        let (clean, g_clean) = compute_health_score(0, 0, 0);
        assert_eq!((clean, g_clean), (100, "S"));

        let (mild, g_mild) = compute_health_score(1, 2, 1);
        assert_eq!((mild, g_mild), (87, "A+"));

        let (crisis, g_crisis) = compute_health_score(6, 4, 0);
        assert_eq!(g_crisis, "C");
        assert!(crisis < 60);
    }
}
