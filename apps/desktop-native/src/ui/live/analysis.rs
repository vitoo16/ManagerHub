//! Source-bound Live Editor analysis views (MH-06, MH-09, MH-12, MH-14/MH-25, MH-26).
//! Strictly reuses `managerhub_domain::{rca, roles, development}` with zero duplicate
//! engines, zero native writes, and complete Public/Realism mode isolation.
use super::*;
use managerhub_domain::{
    development::{self, DevelopmentResult, Scenario},
    rca::{self, AbilitySnapshot, RcaPlayerInput},
    roles::{self, RoleTarget},
};
use managerhub_fm_live::{AttributeCategory, RosterObservation};
use std::collections::BTreeMap;

pub(super) struct ConcreteRoleEval {
    pub(super) position: &'static str,
    pub(super) role_title: &'static str,
    pub(super) duty: String,
    pub(super) target: RoleTarget,
    pub(super) fit_score: Option<u8>,
    pub(super) coverage: f64,
    pub(super) familiarity: Option<u8>,
}

pub(super) fn build_rca_input(
    roster: &RosterObservation,
    player: &CandidatePlayer,
) -> Option<RcaPlayerInput> {
    if roster.mode() != ObservationMode::EditorPreview {
        return None;
    }
    let values = player.editor_values()?;
    let ratings = roster.ratings(player.uid())?;
    let familiarity = roster.familiarity(player.uid())?;
    let mut attributes = BTreeMap::new();
    let mut left_foot = None;
    let mut right_foot = None;
    for (def, val) in ratings {
        match def.key() {
            "leftFoot" => left_foot = Some(f64::from(val)),
            "rightFoot" => right_foot = Some(f64::from(val)),
            key => {
                attributes.insert(key.to_owned(), f64::from(val));
            }
        }
    }
    let mut positions = BTreeMap::new();
    for (def, val) in familiarity {
        positions.insert(def.native_code().to_owned(), f64::from(val));
    }
    let (actual_ca, potential_ability) = values
        .ability()
        .map(|a| {
            (
                Some(f64::from(a.current_ability)),
                Some(f64::from(a.potential_ability)),
            )
        })
        .unwrap_or((None, None));
    Some(RcaPlayerInput {
        attributes,
        positions,
        left_foot,
        right_foot,
        actual_ca,
        potential_ability,
    })
}

pub(super) fn inspect_live_ability(
    roster: &RosterObservation,
    player: &CandidatePlayer,
    build: &str,
) -> Option<AbilitySnapshot> {
    let input = build_rca_input(roster, player)?;
    Some(rca::inspect_ability(&input, Some("FM2013"), Some(build)))
}

pub(super) type RankedAttribute<'a> = (&'a str, &'a str, u8);

pub(super) fn strengths_and_weaknesses<'a>(
    roster: &'a RosterObservation,
    player: &CandidatePlayer,
) -> Option<(Vec<RankedAttribute<'a>>, Vec<RankedAttribute<'a>>)> {
    if roster.mode() != ObservationMode::EditorPreview {
        return None;
    }
    let is_gk = roster
        .familiarity(player.uid())?
        .any(|(pos, val)| pos.native_code() == "GK" && val >= 15);
    let mut items: Vec<(&'a str, &'a str, u8)> = roster
        .ratings(player.uid())?
        .filter(|(def, _)| {
            !matches!(def.key(), "leftFoot" | "rightFoot")
                && if is_gk {
                    def.category() != AttributeCategory::Technical
                } else {
                    def.category() != AttributeCategory::Goalkeeping
                }
        })
        .map(|(def, val)| (def.key(), def.source_name(), val))
        .collect();
    if items.is_empty() {
        return None;
    }
    items.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(b.0)));
    let strengths = items.iter().take(3).copied().collect();
    items.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(b.0)));
    let weaknesses = items.iter().take(3).copied().collect();
    Some((strengths, weaknesses))
}

pub(super) fn concrete_role_duties(input: &RcaPlayerInput, build: &str) -> Vec<ConcreteRoleEval> {
    let mut evals = Vec::new();
    for choice in roles::role_choices() {
        for pos in choice.positions {
            let fam = input.positions.get(pos.as_str()).copied().map(|v| v as u8);
            if fam.unwrap_or(0) < 10 {
                continue;
            }
            for duty in choice.duties {
                let Some(target) = RoleTarget::new(pos, choice.id, duty) else {
                    continue;
                };
                let scenario = Scenario {
                    target: target.clone(),
                    benchmark: 15,
                    overrides: BTreeMap::new(),
                    locked: Vec::new(),
                };
                if let Some(res) =
                    development::evaluate(input, Some("FM2013"), Some(build), &scenario, false)
                {
                    evals.push(ConcreteRoleEval {
                        position: pos.as_str(),
                        role_title: choice.title,
                        duty: duty.clone(),
                        target,
                        fit_score: res.before.score,
                        coverage: res.before.coverage,
                        familiarity: res.familiarity,
                    });
                }
            }
        }
    }
    evals.sort_by(|a, b| {
        b.fit_score
            .cmp(&a.fit_score)
            .then_with(|| b.familiarity.cmp(&a.familiarity))
            .then_with(|| a.role_title.cmp(b.role_title))
    });
    evals
}

pub(super) fn simulate_live_development(
    input: &RcaPlayerInput,
    build: &str,
    target: &RoleTarget,
    step: u8,
) -> Option<DevelopmentResult> {
    let baseline = Scenario {
        target: target.clone(),
        benchmark: 16,
        overrides: BTreeMap::new(),
        locked: Vec::new(),
    };
    let initial = development::evaluate(input, Some("FM2013"), Some(build), &baseline, true)?;
    let mut overrides = BTreeMap::new();
    let mut budget = development::MAX_POINTS.min(step.saturating_mul(5));
    for row in &initial.rows {
        if budget == 0 {
            break;
        }
        if let Some(cur) = row.current
            && cur < 20
            && row.gap.unwrap_or(0) > 0
        {
            let gain = step.min(20 - cur).min(budget);
            if gain > 0 {
                overrides.insert(row.key.to_owned(), cur + gain);
                budget -= gain;
            }
        }
    }
    let projected = Scenario {
        target: target.clone(),
        benchmark: 16,
        overrides,
        locked: Vec::new(),
    };
    development::evaluate(input, Some("FM2013"), Some(build), &projected, true)
}

impl AppView {
    pub(super) fn live_player_roles_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let mut panel = div().flex().flex_col().gap_3();
        if let Some(ratings) = roster.ratings(player.uid()) {
            let attr_map: BTreeMap<&str, u8> = ratings.map(|(def, val)| (def.key(), val)).collect();
            let ranked = roles::analyze_roles("FM2013", |key| attr_map.get(key).copied());
            panel = panel
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                    self.t(
                        "Distinguishes weighted attribute-fit (/100) from positional familiarity (0–20). Read-only advisory; Auto Match CA disabled.",
                        "Phân biệt rõ độ phù hợp thuộc tính (/100) với độ quen vị trí (0–20). Chỉ đọc tham khảo; khóa Auto Match CA.",
                    ),
                ))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Concrete Position × Role × Duty (Familiarity ≥ 10)", "Vị trí × Vai trò × Nhiệm vụ cụ thể (Quen thuộc ≥ 10)")),
                );
            if let Some(input) = build_rca_input(roster, player) {
                let concrete = concrete_role_duties(&input, observation.build());
                if concrete.is_empty() {
                    panel = panel.child(div().text_sm().child(self.t(
                        "No position with familiarity ≥ 10 in this snapshot.",
                        "Không có vị trí nào đạt độ quen thuộc ≥ 10 trong bản chụp này.",
                    )));
                } else {
                    panel = panel.children(concrete.into_iter().take(10).map(|item| {
                        let score_str = item
                            .fit_score
                            .map(|s| format!("{s}/100 ({:.0}%)", item.coverage * 100.0))
                            .unwrap_or_else(|| self.missing_live().into());
                        let fam_str = item
                            .familiarity
                            .map(|f| format!("Fam {f}/20"))
                            .unwrap_or_else(|| "Fam —".into());
                        property(
                            format!("{} · {} ({})", item.position, item.role_title, item.duty),
                            format!("{score_str} · {fam_str}"),
                            cx,
                        )
                    }));
                }
            }
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Baseline FM2013 Roles (Attribute Fit)",
                    "Vai trò FM2013 cơ sở (Theo thuộc tính)",
                )))
                .children(ranked.into_iter().take(10).map(|role| {
                    let score_text = role
                        .score
                        .map(|s| format!("{s}/100 ({:.0}%)", role.coverage * 100.0))
                        .unwrap_or_else(|| self.missing_live().into());
                    property(role.title.into(), score_text, cx)
                }));
        } else {
            panel = panel.child(self.t(
                "Role analysis requires exact attributes (withheld in public Realism mode).",
                "Phân tích vai trò cần chỉ số chính xác (được ẩn trong chế độ Realism công khai).",
            ));
        }
        panel
    }

    pub(super) fn live_player_compare_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let mut panel = div().flex().flex_col().gap_3();
        if roster.mode() != ObservationMode::EditorPreview {
            return panel.child(self.t(
                "Attribute comparison is restricted to Editor Preview mode.",
                "So sánh thuộc tính chỉ khả dụng trong chế độ Xem trước Editor.",
            ));
        }
        let uid = player.uid();
        panel = panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("live-pin-compare")
                        .small()
                        .outline()
                        .label(self.t("Pin as comparison baseline", "Ghim làm cầu thủ đối chiếu"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.compare_uid = Some(uid);
                            cx.notify();
                        })),
                )
                .when(self.live.compare_uid.is_some(), |bar| {
                    bar.child(
                        Button::new("live-clear-compare")
                            .small()
                            .ghost()
                            .label(self.t("Clear baseline", "Bỏ ghim"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.compare_uid = None;
                                cx.notify();
                            })),
                    )
                }),
        );
        let Some(other_uid) = self.live.compare_uid else {
            return panel.child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Pin a player from this live observation, then select another player to compare attributes and RCA side-by-side.",
                    "Ghim một cầu thủ từ quan sát trực tiếp này, sau đó chọn cầu thủ khác để so sánh chỉ số và RCA.",
                ),
            ));
        };
        if other_uid == uid {
            return panel.child(div().text_sm().child(self.t(
                "This player is pinned as the baseline. Select another player to view deltas.",
                "Cầu thủ này đang được ghim làm mốc. Hãy chọn cầu thủ khác để xem chênh lệch.",
            )));
        }
        let Some(other) = roster.player(other_uid) else {
            return panel.child(self.t(
                "Pinned baseline is no longer in this observation.",
                "Cầu thủ ghim không còn trong lượt quan sát này.",
            ));
        };
        let a_snap = inspect_live_ability(roster, player, observation.build());
        let b_snap = inspect_live_ability(roster, other, observation.build());
        panel = panel
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                "{} vs {}",
                player.name(),
                other.name()
            )))
            .child(property(
                "CA / PA".into(),
                format!(
                    "{} / {}  vs  {} / {}",
                    a_snap
                        .as_ref()
                        .and_then(|s| s.ca)
                        .map_or("—".into(), |v| v.to_string()),
                    a_snap
                        .as_ref()
                        .and_then(|s| s.pa)
                        .map_or("—".into(), |v| v.to_string()),
                    b_snap
                        .as_ref()
                        .and_then(|s| s.ca)
                        .map_or("—".into(), |v| v.to_string()),
                    b_snap
                        .as_ref()
                        .and_then(|s| s.pa)
                        .map_or("—".into(), |v| v.to_string()),
                ),
                cx,
            ))
            .child(property(
                self.t("Advisory RCA", "RCA tham khảo").into(),
                format!(
                    "{}  vs  {}",
                    a_snap
                        .as_ref()
                        .and_then(|s| s.advisory_rca)
                        .map_or("—".into(), |v| v.to_string()),
                    b_snap
                        .as_ref()
                        .and_then(|s| s.advisory_rca)
                        .map_or("—".into(), |v| v.to_string()),
                ),
                cx,
            ));
        if let (Some(r_a), Some(r_b)) = (roster.ratings(uid), roster.ratings(other_uid)) {
            let mut diffs: Vec<(String, u8, u8, i16)> = r_a
                .zip(r_b)
                .map(|((def, va), (_, vb))| {
                    let delta = i16::from(va) - i16::from(vb);
                    (
                        self.live_attribute_label(def.key(), def.source_name()),
                        va,
                        vb,
                        delta,
                    )
                })
                .filter(|(_, _, _, d)| *d != 0)
                .collect();
            diffs.sort_by(|x, y| y.3.abs().cmp(&x.3.abs()).then_with(|| x.0.cmp(&y.0)));
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Largest attribute differences",
                    "Chênh lệch chỉ số lớn nhất",
                )))
                .children(diffs.into_iter().take(15).map(|(label, va, vb, delta)| {
                    property(label, format!("{va} vs {vb} ({delta:+})"), cx)
                }));
        }
        panel
    }

    pub(super) fn live_player_development_tab(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let mut panel = div().flex().flex_col().gap_3();
        let Some(input) = build_rca_input(roster, player) else {
            return panel.child(self.t(
                "Development simulation requires Editor Preview mode (withheld in Realism mode).",
                "Mô phỏng phát triển cần chế độ Xem trước Editor (ẩn trong chế độ Realism).",
            ));
        };
        let concrete = concrete_role_duties(&input, observation.build());
        let Some(best) = concrete.first() else {
            return panel.child(self.t(
                "No eligible role target (familiarity ≥ 10) found for this player.",
                "Không tìm thấy vai trò mục tiêu phù hợp (độ quen thuộc ≥ 10) cho cầu thủ này.",
            ));
        };
        let step = self.live.dev_step;
        panel = panel
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Read-only hypothetical what-if using canonical FM2013 development engine. No game writes.",
                    "Giả lập phát triển chỉ đọc bằng engine FM2013 chuẩn. Không ghi vào game.",
                ),
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .children([1u8, 2u8, 3u8].into_iter().map(|s| {
                        let btn = Button::new(("live-dev-step", s as usize))
                            .small()
                            .label(format!("+{s} step"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.dev_step = s;
                                cx.notify();
                            }));
                        if step == s { btn.primary() } else { btn.ghost() }
                    })),
            );
        if let Some(res) =
            simulate_live_development(&input, observation.build(), &best.target, step)
        {
            panel = panel
                .child(property(
                    self.t("Target role / duty", "Vai trò / nhiệm vụ mục tiêu")
                        .into(),
                    format!("{} · {} ({})", best.position, best.role_title, best.duty),
                    cx,
                ))
                .child(property(
                    self.t(
                        "Role Fit (Before → After)",
                        "Độ phù hợp vai trò (Trước → Sau)",
                    )
                    .into(),
                    format!(
                        "{} → {}",
                        res.before.score.map_or("—".into(), |v| format!("{v}/100")),
                        res.after.score.map_or("—".into(), |v| format!("{v}/100")),
                    ),
                    cx,
                ))
                .child(property(
                    self.t("Feasibility", "Độ khả thi").into(),
                    res.feasibility.into(),
                    cx,
                ));
            if let Some(adv) = &res.editor {
                panel = panel.child(property(
                    self.t(
                        "Advisory RCA (Before → After)",
                        "RCA tham khảo (Trước → Sau)",
                    )
                    .into(),
                    format!(
                        "{} → {} ({}){}",
                        adv.advisory_rca_before
                            .map_or("—".into(), |v| v.to_string()),
                        adv.advisory_rca_after.map_or("—".into(), |v| v.to_string()),
                        adv.advisory_rca_delta
                            .map_or("—".into(), |d| format!("{d:+}")),
                        if adv.advisory_exceeds_pa {
                            " · > PA"
                        } else {
                            ""
                        }
                    ),
                    cx,
                ));
            }
            panel = panel
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Priority attributes", "Thuộc tính ưu tiên phát triển")),
                )
                .children(res.rows.iter().take(10).map(|row| {
                    let cur = row.current.map_or("—".into(), |v| v.to_string());
                    let prop = row.proposed.map_or("—".into(), |v| v.to_string());
                    let chg = row.change.map_or(String::new(), |c| format!(" (+{c})"));
                    property(
                        self.live_attribute_label(row.key, row.key),
                        format!("{cur} → {prop}{chg} · w{}", row.weight),
                        cx,
                    )
                }));
        }
        panel
    }

    pub(super) fn live_dashboard(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let d = roster.diagnostics();
        let mode_str = if roster.mode() == ObservationMode::EditorPreview {
            self.t(
                "Editor Preview (exact read-only)",
                "Xem trước Editor (chỉ đọc chính xác)",
            )
        } else {
            self.t(
                "Public Realism (restricted fields withheld)",
                "Realism công khai (ẩn trường bị hạn chế)",
            )
        };
        let fam_row = |label: &'static str, f: managerhub_fm_live::FamilyDiagnostics| {
            property(
                label.into(),
                format!(
                    "{} accepted / {} seen · {} dup · {} rej{}",
                    f.accepted,
                    f.encountered,
                    f.duplicates,
                    f.rejected,
                    if f.limit_reached { " · LIMIT" } else { "" }
                ),
                cx,
            )
        };
        div()
            .id("live-dashboard-scroll")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t(
                        "Live Snapshot & Graph Coverage Dashboard (MH-26)",
                        "Bảng điều khiển Bản chụp & Độ phủ Đồ thị Trực tiếp (MH-26)",
                    )),
            )
            .child(property(
                "PID / Build / Date".into(),
                format!(
                    "PID {} · {} · {}",
                    observation.pid(),
                    observation.build(),
                    observation.candidate_game_date()
                ),
                cx,
            ))
            .child(property(
                self.t("Read mode", "Chế độ đọc").into(),
                mode_str.into(),
                cx,
            ))
            .child(property(
                self.t("Native writes", "Ghi trực tiếp native").into(),
                self.t("Disabled (L5 blocked)", "Đã khóa (L5 bị chặn)")
                    .into(),
                cx,
            ))
            .child(property(
                self.t(
                    "Unique Persons (no PlayerStaff double-count)",
                    "Tổng nhân sự duy nhất (không trùng PlayerStaff)",
                )
                .into(),
                d.unique_persons().to_string(),
                cx,
            ))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Per-Family Scan Diagnostics",
                "Chẩn đoán quét theo từng họ đối tượng",
            )))
            .child(fam_row("Player", d.player))
            .child(fam_row("PlayerStaff (Dual)", d.player_staff))
            .child(fam_row("Standalone Staff", d.standalone_staff))
            .child(fam_row("Team", d.team))
            .child(fam_row("Stadium", d.stadium))
            .child(fam_row("Nation", d.nation))
            .child(fam_row("Competition", d.competition))
            .child(property(
                "Linked Clubs".into(),
                format!(
                    "{} indexed · {} conflicted · {} unknown player links · {} conflicted links",
                    d.clubs_indexed,
                    d.clubs_conflicted,
                    d.player_links_unknown,
                    d.player_links_conflicted
                ),
                cx,
            ))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Relationship Integrity", "Tính toàn vẹn liên kết")),
            )
            .child(property(
                self.t(
                    "Unresolved Player / Staff club links",
                    "Liên kết CLB chưa rõ (Cầu thủ / Nhân sự)",
                )
                .into(),
                format!(
                    "{} / {}",
                    d.unresolved_player_clubs, d.unresolved_staff_clubs
                ),
                cx,
            ))
            .child(property(
                self.t(
                    "Unresolved Competition nations (international) / missing targets",
                    "Giải đấu không có quốc gia / thiếu mục tiêu",
                )
                .into(),
                format!(
                    "{} / {}",
                    d.unresolved_comp_nations, d.comp_nation_targets_missing
                ),
                cx,
            ))
            .child(property(
                self.t(
                    "Teams whose Club UID is outside player-linked ClubIndex",
                    "Đội có Club UID ngoài tập ClubIndex liên kết cầu thủ",
                )
                .into(),
                d.team_club_targets_missing.to_string(),
                cx,
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::{concrete_role_duties, simulate_live_development};
    use managerhub_domain::rca::{self, RcaPlayerInput};
    use std::collections::BTreeMap;

    fn sample_outfield_input(ca: f64, pa: f64) -> RcaPlayerInput {
        let keys = [
            "corners",
            "crossing",
            "dribbling",
            "finishing",
            "firstTouch",
            "freekicks",
            "heading",
            "longShots",
            "longthrows",
            "marking",
            "passing",
            "penaltyTaking",
            "tackling",
            "technique",
            "aggression",
            "anticipation",
            "bravery",
            "composure",
            "concentration",
            "creativity",
            "decisions",
            "determination",
            "flair",
            "influence",
            "offTheBall",
            "positioning",
            "teamwork",
            "workrate",
            "acceleration",
            "agility",
            "balance",
            "jumping",
            "naturalFitness",
            "pace",
            "stamina",
            "strength",
        ];
        let mut attributes = BTreeMap::new();
        for k in keys {
            attributes.insert(k.to_owned(), 14.0);
        }
        let mut positions = BTreeMap::new();
        positions.insert("MC".to_owned(), 20.0);
        positions.insert("AMC".to_owned(), 15.0);
        positions.insert("GK".to_owned(), 1.0);
        RcaPlayerInput {
            attributes,
            positions,
            left_foot: Some(12.0),
            right_foot: Some(20.0),
            actual_ca: Some(ca),
            potential_ability: Some(pa),
        }
    }

    fn sample_gk_input() -> RcaPlayerInput {
        let keys = [
            "aerialAbility",
            "commandOfArea",
            "communication",
            "eccentricity",
            "handling",
            "kicking",
            "oneOnOnes",
            "reflexes",
            "rushingOut",
            "tendencyToPunch",
            "throwing",
            "aggression",
            "anticipation",
            "bravery",
            "composure",
            "concentration",
            "creativity",
            "decisions",
            "determination",
            "flair",
            "influence",
            "offTheBall",
            "positioning",
            "teamwork",
            "workrate",
            "acceleration",
            "agility",
            "balance",
            "jumping",
            "naturalFitness",
            "pace",
            "stamina",
            "strength",
            "firstTouch",
            "passing",
            "freekicks",
            "penaltyTaking",
        ];
        let mut attributes = BTreeMap::new();
        for k in keys {
            attributes.insert(k.to_owned(), 15.0);
        }
        let mut positions = BTreeMap::new();
        positions.insert("GK".to_owned(), 20.0);
        RcaPlayerInput {
            attributes,
            positions,
            left_foot: Some(8.0),
            right_foot: Some(20.0),
            actual_ca: Some(150.0),
            potential_ability: Some(165.0),
        }
    }

    #[test]
    fn rca_adapter_covers_outfield_gk_dynamic_pa_insufficient_coverage_and_auto_match_disabled() {
        // 1. Outfield natural/accomplished + fixed PA
        let outfield = sample_outfield_input(140.0, 175.0);
        let snap = rca::inspect_ability(&outfield, Some("FM2013"), Some("13.3.3f359652"));
        assert!(!snap.auto_match_available);
        assert_eq!(snap.ca, Some(140));
        assert_eq!(snap.pa, Some(175));
        assert_eq!(snap.remaining_potential, Some(35));
        assert!(snap.advisory_rca.is_some());
        assert_eq!(snap.rca_diagnostics.selected_position, Some("MC"));

        // 2. Goalkeeper archetype separation
        let gk = sample_gk_input();
        let gk_snap = rca::inspect_ability(&gk, Some("FM2013"), Some("13.3.3f359652"));
        assert_eq!(gk_snap.rca_diagnostics.selected_position, Some("GK"));
        assert!(gk_snap.advisory_rca.is_some());
        assert!(!gk_snap.auto_match_available);

        // 3. Dynamic negative PA (-9) and zero PA produce None remaining_potential
        for pa in [-9.0, 0.0] {
            let dyn_input = sample_outfield_input(120.0, pa);
            let dyn_snap = rca::inspect_ability(&dyn_input, Some("FM2013"), Some("13.3.3f359652"));
            assert_eq!(dyn_snap.pa, None);
            assert_eq!(dyn_snap.remaining_potential, None);
            assert!(dyn_snap.advisory_rca.is_some());
        }

        // 4. CA > PA preserves negative remaining_potential
        let over = sample_outfield_input(165.0, 155.0);
        let over_snap = rca::inspect_ability(&over, Some("FM2013"), Some("13.3.3f359652"));
        assert_eq!(over_snap.remaining_potential, Some(-10));

        // 5. Missing attributes / insufficient coverage -> no fabricated advisory RCA
        let sparse = RcaPlayerInput {
            positions: BTreeMap::from([("MC".to_owned(), 20.0)]),
            ..Default::default()
        };
        let sparse_snap = rca::inspect_ability(&sparse, Some("FM2013"), Some("13.3.3f359652"));
        assert_eq!(sparse_snap.advisory_rca, None);
    }

    #[test]
    fn concrete_role_duties_and_live_development_reuse_canonical_domain_engine() {
        let input = sample_outfield_input(140.0, 175.0);
        let evals = concrete_role_duties(&input, "13.3.3f359652");
        assert!(!evals.is_empty());
        assert!(evals.iter().all(|e| e.familiarity.unwrap_or(0) >= 10));
        let sim = simulate_live_development(&input, "13.3.3f359652", &evals[0].target, 2).unwrap();
        assert!(sim.after.score >= sim.before.score);
        let adv = sim.editor.unwrap();
        assert!(adv.advisory_rca_after >= adv.advisory_rca_before);
    }
}
