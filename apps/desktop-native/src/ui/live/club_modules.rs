//! Source-bound Live Club workflows (MH-07/10/11/13/14/18/22) scoped strictly to an
//! explicitly selected `ObservedClub`'s observed player-linked cohort.
//! Never fabricates managed-club identity, full squad membership, match events, or club balances.
use super::*;
use managerhub_domain::{
    set_piece,
    squad::{Formation, Optimizer, Plan, Solution},
};
use managerhub_fm_live::{ContractObservation, ObservationMode, ObservedClub, RosterObservation};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct ClubSeasonLeaders {
    pub(super) observed_players: usize,
    pub(super) with_stats: usize,
    pub(super) top_scorers: Vec<(String, u16, u16)>,
    pub(super) top_assisters: Vec<(String, u16, u16)>,
    pub(super) top_rated: Vec<(String, f64, u16)>,
}

pub(super) fn club_season_leaders(
    roster: &RosterObservation,
    club: &ObservedClub,
) -> ClubSeasonLeaders {
    let mut with_stats = 0usize;
    let mut scorers = Vec::new();
    let mut assisters = Vec::new();
    let mut rated = Vec::new();
    for &uid in club.player_uids() {
        let Some(p) = roster.player(uid) else {
            continue;
        };
        let Some(stats) = p.season_stats() else {
            continue;
        };
        with_stats += 1;
        if let Some(comp) = stats.competitive {
            let apps = comp.appearances();
            if comp.goals > 0 {
                scorers.push((p.name().to_owned(), comp.goals, apps));
            }
            if comp.assists > 0 {
                assisters.push((p.name().to_owned(), comp.assists, apps));
            }
            if comp.rated_appearances >= 3
                && let Some(avg) = comp.average_rating()
            {
                rated.push((p.name().to_owned(), avg, comp.rated_appearances));
            }
        }
    }
    scorers.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.0.cmp(&b.0))
    });
    assisters.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.0.cmp(&b.0))
    });
    rated.sort_by(|a, b| {
        b.1.total_cmp(&a.1)
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| a.0.cmp(&b.0))
    });
    ClubSeasonLeaders {
        observed_players: club.player_uids().len(),
        with_stats,
        top_scorers: scorers.into_iter().take(5).collect(),
        top_assisters: assisters.into_iter().take(5).collect(),
        top_rated: rated.into_iter().take(5).collect(),
    }
}

pub(super) struct ClubContractSummary {
    pub(super) observed_players: usize,
    pub(super) with_wage: usize,
    pub(super) total_weekly_wage_gbp: i64,
    pub(super) expiring_12m: usize,
    pub(super) expiring_24m: usize,
    pub(super) longer_term: usize,
    pub(super) expiry_unavailable: usize,
    pub(super) soonest_expiring: Vec<(String, chrono::NaiveDate, Option<i32>)>,
}

pub(super) fn club_contract_summary(
    roster: &RosterObservation,
    club: &ObservedClub,
    as_of: chrono::NaiveDate,
) -> Option<ClubContractSummary> {
    if roster.mode() != ObservationMode::EditorPreview {
        return None;
    }
    let mut with_wage = 0usize;
    let mut total_weekly_wage_gbp = 0i64;
    let mut expiring_12m = 0usize;
    let mut expiring_24m = 0usize;
    let mut longer_term = 0usize;
    let mut expiry_unavailable = 0usize;
    let mut soonest = Vec::new();
    for &uid in club.player_uids() {
        let Some(p) = roster.player(uid) else {
            continue;
        };
        let Some(editor) = p.editor_values() else {
            continue;
        };
        let ContractObservation::Observed(rows) = editor.contracts() else {
            expiry_unavailable += 1;
            continue;
        };
        let primary = rows
            .iter()
            .find(|c| c.club().is_some_and(|cl| cl.uid() == club.club().uid()))
            .or_else(|| rows.first());
        let Some(c) = primary else {
            expiry_unavailable += 1;
            continue;
        };
        if let Some(w) = c.weekly_wage_gbp() {
            with_wage += 1;
            total_weekly_wage_gbp += i64::from(w);
        }
        if let Some(exp) = c.expiry_date() {
            let days = (exp - as_of).num_days();
            if days <= 365 {
                expiring_12m += 1;
            } else if days <= 730 {
                expiring_24m += 1;
            } else {
                longer_term += 1;
            }
            soonest.push((p.name().to_owned(), exp, c.weekly_wage_gbp()));
        } else {
            expiry_unavailable += 1;
        }
    }
    soonest.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    Some(ClubContractSummary {
        observed_players: club.player_uids().len(),
        with_wage,
        total_weekly_wage_gbp,
        expiring_12m,
        expiring_24m,
        longer_term,
        expiry_unavailable,
        soonest_expiring: soonest.into_iter().take(8).collect(),
    })
}

pub(super) struct ClubYouthEntry {
    pub(super) name: String,
    pub(super) age: u32,
    pub(super) ca: Option<u16>,
    pub(super) pa: Option<u16>,
    pub(super) remaining: Option<i32>,
    pub(super) advisory_rca: Option<u16>,
}

pub(super) fn club_youth_cohort(
    roster: &RosterObservation,
    club: &ObservedClub,
    as_of: chrono::NaiveDate,
    build: &str,
) -> Option<Vec<ClubYouthEntry>> {
    if roster.mode() != ObservationMode::EditorPreview {
        return None;
    }
    let mut youth = Vec::new();
    for &uid in club.player_uids() {
        let Some(p) = roster.player(uid) else {
            continue;
        };
        let Some(editor) = p.editor_values() else {
            continue;
        };
        let Some(age) = editor.calendar_age(as_of) else {
            continue;
        };
        if age > 21 {
            continue;
        }
        let snap = analysis::inspect_live_ability(roster, p, build);
        youth.push(ClubYouthEntry {
            name: p.name().to_owned(),
            age,
            ca: snap.as_ref().and_then(|s| s.ca),
            pa: snap.as_ref().and_then(|s| s.pa),
            remaining: snap.as_ref().and_then(|s| s.remaining_potential),
            advisory_rca: snap.as_ref().and_then(|s| s.advisory_rca),
        });
    }
    youth.sort_by(|a, b| {
        b.pa.cmp(&a.pa)
            .then_with(|| b.ca.cmp(&a.ca))
            .then_with(|| a.name.cmp(&b.name))
    });
    Some(youth)
}

pub(super) fn club_best_xi(
    roster: &RosterObservation,
    club: &ObservedClub,
    formation: Formation,
) -> Option<Solution> {
    if roster.mode() != ObservationMode::EditorPreview {
        return None;
    }
    let plan = Plan {
        formation,
        locked_slots: BTreeMap::new(),
        excluded_player_ids: Vec::new(),
    };
    let mut opt = Optimizer::new(&plan);
    for &uid in club.player_uids() {
        let Some(p) = roster.player(uid) else {
            continue;
        };
        let Some(ratings) = roster.ratings(uid) else {
            continue;
        };
        let Some(fam) = roster.familiarity(uid) else {
            continue;
        };
        let attrs: BTreeMap<&str, u8> = ratings.map(|(d, v)| (d.key(), v)).collect();
        let positions: BTreeSet<&str> = fam
            .filter(|(_, v)| *v >= 15)
            .map(|(d, _)| d.native_code())
            .collect();
        opt.add(uid.to_string(), p.name(), &positions, |k| {
            attrs.get(k).copied()
        });
    }
    Some(opt.finish())
}

pub(super) type SetPieceRoutineSummary = (&'static str, Vec<(String, String, u8)>);

pub(super) fn club_set_piece_summary(
    roster: &RosterObservation,
    solution: &Solution,
) -> Vec<SetPieceRoutineSummary> {
    if roster.mode() != ObservationMode::EditorPreview || !solution.complete {
        return Vec::new();
    }
    let outfield: Vec<(String, String, BTreeMap<String, u8>)> = solution
        .lineup
        .iter()
        .filter(|a| a.slot.position != "GK")
        .filter_map(|a| {
            let uid = a.player_id.parse::<u32>().ok()?;
            let map: BTreeMap<String, u8> = roster
                .ratings(uid)?
                .map(|(d, v)| (d.key().to_owned(), v))
                .collect();
            Some((a.player_id.clone(), a.name.clone(), map))
        })
        .collect();
    if outfield.len() != 10 {
        return Vec::new();
    }
    let refs: Vec<(&str, &str, _)> = outfield
        .iter()
        .map(|(id, name, map)| {
            (id.as_str(), name.as_str(), move |k: &str| {
                map.get(k).copied()
            })
        })
        .collect();
    let prefs = BTreeMap::new();
    let mut out = Vec::new();
    for (routine_id, routine_label) in set_piece::routine_choices() {
        if let Some(report) = set_piece::plan(routine_id, &prefs, &refs) {
            let picks = report
                .roles
                .iter()
                .filter_map(|rp| {
                    let chosen = rp.assignment_id.as_deref()?;
                    let cand = rp.candidates.iter().find(|c| c.player_id == chosen)?;
                    let title = set_piece::role_title(rp.role_id).unwrap_or(rp.role_id);
                    Some((title.to_owned(), cand.name.clone(), cand.score))
                })
                .collect();
            out.push((routine_label, picks));
        }
    }
    out
}

impl AppView {
    pub(super) fn live_club_season_summary(
        &self,
        roster: &RosterObservation,
        club: &ObservedClub,
        cx: &App,
    ) -> Div {
        let leaders = club_season_leaders(roster, club);
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Observed Club Season Leaders (Public, Linked Cohort Only)",
                "Thống kê dẫn đầu mùa giải CLB (Công khai, chỉ nhóm cầu thủ liên kết)",
            )))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Aggregate current-season competitive totals across observed linked players. Distinct from match-event data.",
                    "Tổng thống kê thi đấu chính thức mùa hiện tại của nhóm cầu thủ liên kết. Không phải dữ liệu từng trận.",
                ),
            ))
            .child(property(
                self.t("Linked players with season stats", "Cầu thủ có thống kê mùa")
                    .into(),
                format!("{} / {}", leaders.with_stats, leaders.observed_players),
                cx,
            ));
        if !leaders.top_scorers.is_empty() {
            panel =
                panel
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Top Scorers", "Ghi bàn hàng đầu")),
                    )
                    .children(leaders.top_scorers.into_iter().map(|(name, g, apps)| {
                        property(name, format!("{g} goals ({apps} apps)"), cx)
                    }));
        }
        if !leaders.top_assisters.is_empty() {
            panel = panel
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Top Assisters", "Kiến tạo hàng đầu")),
                )
                .children(leaders.top_assisters.into_iter().map(|(name, a, apps)| {
                    property(name, format!("{a} assists ({apps} apps)"), cx)
                }));
        }
        if !leaders.top_rated.is_empty() {
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Highest Average Rating (≥ 3 rated apps)",
                    "Điểm trung bình cao nhất (≥ 3 trận có điểm)",
                )))
                .children(leaders.top_rated.into_iter().map(|(name, avg, rcnt)| {
                    property(name, format!("{avg:.2} ({rcnt} rated)"), cx)
                }));
        }
        panel
    }

    pub(super) fn live_club_contracts_and_finance(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        finance_focus: bool,
        cx: &App,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap_2();
        let Some(sum) = club_contract_summary(
            observation.roster(),
            club,
            observation.candidate_game_date(),
        ) else {
            return panel.child(self.t(
                "Observed contract & wage summaries require Editor Preview mode (withheld in Public Realism mode).",
                "Tổng hợp hợp đồng & lương cần chế độ Xem trước Editor (ẩn trong chế độ Realism công khai).",
            ));
        };
        panel = panel
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Scoped strictly to observed linked players in this snapshot. Not total club wage bill, club balance, or transfer budget.",
                    "Chỉ tính trên nhóm cầu thủ liên kết quan sát được. Không phải tổng quỹ lương, số dư hay ngân sách chuyển nhượng CLB.",
                ),
            ))
            .child(property(
                self.t(
                    "Observed weekly wage sum (native GBP)",
                    "Tổng lương tuần quan sát được (GBP gốc)",
                )
                .into(),
                format!(
                    "£{} / wk ({} / {} players)",
                    sum.total_weekly_wage_gbp, sum.with_wage, sum.observed_players
                ),
                cx,
            ))
            .child(property(
                self.t("Expiring ≤ 12m / 12–24m / > 24m / Unavailable", "Hết hạn ≤ 12th / 12–24th / > 24th / Không rõ")
                    .into(),
                format!(
                    "{} / {} / {} / {}",
                    sum.expiring_12m, sum.expiring_24m, sum.longer_term, sum.expiry_unavailable
                ),
                cx,
            ));
        if !finance_focus && !sum.soonest_expiring.is_empty() {
            panel = panel
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Soonest Expiring Observed Contracts",
                    "Hợp đồng sắp hết hạn nhất",
                )))
                .children(sum.soonest_expiring.into_iter().map(|(name, exp, wage)| {
                    let w = wage.map_or("—".into(), |v| format!("£{v}/wk"));
                    property(name, format!("{exp} · {w}"), cx)
                }));
        }
        panel
    }

    pub(super) fn live_club_squad_tab(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let mut panel = div().flex().flex_col().gap_3();
        if roster.mode() != ObservationMode::EditorPreview {
            return panel.child(self.t(
                "Squad XI, Set-Piece, and Youth projections require Editor Preview mode (withheld in Public Realism mode).",
                "Phân tích Đội hình tối ưu, Cố định và Cầu thủ trẻ cần chế độ Xem trước Editor (ẩn trong Realism công khai).",
            ));
        }
        let form = self.live.club_formation;
        panel = panel
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Uses canonical FM2013 squad optimizer & set-piece engine on observed linked players only (not full club squad). Read-only.",
                    "Dùng engine tối ưu đội hình & bóng cố định chuẩn FM2013 trên nhóm cầu thủ liên kết (không phải toàn bộ biên chế CLB). Chỉ đọc.",
                ),
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .children([
                        (Formation::FourThreeThree, "4-3-3"),
                        (Formation::FourTwoThreeOne, "4-2-3-1"),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (f, label))| {
                        let btn = Button::new(("live-club-form", i))
                            .small()
                            .label(label)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.club_formation = f;
                                cx.notify();
                            }));
                        if form == f { btn.primary() } else { btn.ghost() }
                    })),
            );
        if let Some(sol) = club_best_xi(roster, club, form) {
            panel = panel.child(property(
                self.t(
                    "Best XI Status / Avg Role Score",
                    "Trạng thái XI tối ưu / Điểm TB",
                )
                .into(),
                format!(
                    "{} · {}",
                    if sol.complete {
                        self.t("Complete 11/11", "Đủ 11/11")
                    } else {
                        self.t("Incomplete linked cohort", "Chưa đủ 11 vị trí")
                    },
                    sol.average_role_score
                        .map_or("—".into(), |v| format!("{v:.1}/100"))
                ),
                cx,
            ));
            if !sol.lineup.is_empty() {
                panel = panel.children(sol.lineup.iter().map(|a| {
                    property(
                        format!("{} ({})", a.slot.label(), a.slot.position),
                        format!("{} · {}/100", a.name, a.role_score),
                        cx,
                    )
                }));
            }
            let sp = club_set_piece_summary(roster, &sol);
            if !sp.is_empty() {
                panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Set-Piece Specialists (MH-10, Best XI Outfield)",
                    "Chuyên gia bóng cố định (MH-10, 10 cầu thủ XI)",
                )));
                for (routine_label, picks) in sp {
                    let summary = picks
                        .into_iter()
                        .map(|(role, name, score)| format!("{role}: {name} ({score})"))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    panel = panel.child(property(routine_label.into(), summary, cx));
                }
            }
        }
        if let Some(youth) = club_youth_cohort(
            roster,
            club,
            observation.candidate_game_date(),
            observation.build(),
        ) {
            panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Youth Cohort (Age ≤ 21, MH-14)",
                "Nhóm cầu thủ trẻ (Tuổi ≤ 21, MH-14)",
            )));
            if youth.is_empty() {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "No observed linked players aged ≤ 21.",
                            "Không có cầu thủ liên kết nào ≤ 21 tuổi.",
                        )),
                );
            } else {
                panel = panel.children(youth.into_iter().take(10).map(|y| {
                    property(
                        format!("{} (Age {})", y.name, y.age),
                        format!(
                            "CA {} · PA {} · Rem {} · RCA {}",
                            y.ca.map_or("—".into(), |v| v.to_string()),
                            y.pa.map_or("—".into(), |v| v.to_string()),
                            y.remaining.map_or("—".into(), |v| format!("{v:+}")),
                            y.advisory_rca.map_or("—".into(), |v| v.to_string()),
                        ),
                        cx,
                    )
                }));
            }
        }
        panel
    }
}

#[cfg(test)]
mod tests {
    use super::{club_best_xi, club_contract_summary, club_season_leaders, club_youth_cohort};
    use managerhub_domain::squad::Formation;
    use managerhub_fm_live::{
        AbilitySummary, CandidateKind, ObservationMode, ObservedClub, RosterObservation,
        SyntheticPlayerFixture,
    };

    #[test]
    fn club_workflows_enforce_public_isolation_and_run_canonical_engines() {
        let pub_roster = RosterObservation::synthetic_player_fixture(
            ObservationMode::Public,
            vec![SyntheticPlayerFixture {
                uid: 1,
                name: "Player One".into(),
                kind: CandidateKind::Player,
                ratings: vec![("passing", 15)],
                positions: vec![("MC", 20)],
                ability: Some(AbilitySummary {
                    current_ability: 140,
                    potential_ability: 170,
                }),
            }],
        );
        let club = ObservedClub::synthetic_for_tests(100, "Test FC", vec![1]);
        let date = chrono::NaiveDate::from_ymd_opt(2012, 11, 14).unwrap();

        // Public mode withholds Squad XI, Contracts/Wages, and Youth PA/CA
        assert!(club_best_xi(&pub_roster, &club, Formation::FourThreeThree).is_none());
        assert!(club_contract_summary(&pub_roster, &club, date).is_none());
        assert!(club_youth_cohort(&pub_roster, &club, date, "13.3.3f359652").is_none());

        // Public Season Leaders remains available in Public mode (0 with_stats on synthetic)
        let leaders = club_season_leaders(&pub_roster, &club);
        assert_eq!(leaders.observed_players, 1);
        assert_eq!(leaders.with_stats, 0);
    }
}
