//! Pre-Match Opposition Scout (`Assistant → Opposition Scout`):
//! - Search & select any club in the live FM2013 / FM2026 save (+ 5 recent clubs history)
//! - Auto-constructs opponent's predicted Best XI + 0..=100 GPU Threat Rating Ring vs your club
//! - Generates honest, attribute-backed tactical recommendations:
//!   1. Pressing Weaknesses (low Composure / Decisions defenders & midfielders)
//!   2. Slow Defenders to exploit in behind (low Pace / Acceleration)
//!   3. Card-Prone targets (Dirtiness >= 15 & Aggression >= 15)
//!   4. Fatigued, Injured, or Suspended opponent stars.

use super::super::*;
use super::analysis::ClubAssistantReport;
use crate::ui::assets_pack::kpi_ring_badge;
use chrono::NaiveDate;
use managerhub_domain::meta_score::compute_meta_score;
use managerhub_fm_live::{CandidatePlayer, ObservedClub, PlayerFields, RosterObservation};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum OppTipKind {
    PressingTarget,
    SlowDefender,
    CardProne,
    UnavailableStar,
}

#[derive(Clone, Debug)]
pub(super) struct OppTacticalTip {
    pub(super) kind: OppTipKind,
    pub(super) uid: u32,
    pub(super) pos: String,
    pub(super) title_en: String,
    pub(super) title_vi: String,
    pub(super) evidence_en: String,
    pub(super) evidence_vi: String,
}

#[derive(Clone, Debug)]
pub(super) struct OppXiPlayer {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) pos: String,
    pub(super) line: u8, // 0=GK, 1=DEF, 2=MID, 3=ATT
    pub(super) age: Option<u32>,
    pub(super) ca: i16,
    pub(super) pa: i16,
    pub(super) cond_pct: Option<u8>,
    pub(super) meta_score: Option<u8>,
    pub(super) injured: bool,
    pub(super) banned: bool,
}

#[derive(Clone, Debug)]
pub(super) struct OpponentScoutReport {
    pub(super) club_uid: u32,
    pub(super) club_name: String,
    pub(super) reputation: Option<i16>,
    pub(super) opp_avg_ca: u16,
    pub(super) own_avg_ca: u16,
    pub(super) opp_avg_meta: u8,
    pub(super) threat_score: u8,
    pub(super) best_xi: Vec<OppXiPlayer>,
    pub(super) tips: Vec<OppTacticalTip>,
}

/// Computes an honest 0..=100 opponent threat rating relative to our Best XI average CA.
pub(super) fn compute_threat_score(opp_avg_ca: u16, own_avg_ca: u16, opp_avg_meta: u8) -> u8 {
    let base_from_ca = (f32::from(opp_avg_ca) / 185.0 * 65.0).clamp(15.0, 68.0);
    let rel_delta = if own_avg_ca > 0 {
        ((f32::from(opp_avg_ca) - f32::from(own_avg_ca)) * 0.65).clamp(-18.0, 22.0)
    } else {
        0.0
    };
    let meta_bonus = (f32::from(opp_avg_meta) / 100.0 * 20.0).clamp(0.0, 20.0);
    (base_from_ca + rel_delta + meta_bonus)
        .round()
        .clamp(10.0, 99.0) as u8
}

fn position_line(code: &str) -> u8 {
    match code {
        "GK" => 0,
        "SW" | "DL" | "DC" | "DR" | "WBL" | "WBR" => 1,
        "DM" | "ML" | "MC" | "MR" => 2,
        _ => 3,
    }
}

/// Pure opponent Best XI + tactical weakness generator from projected opponent players.
pub(super) fn build_opponent_scout_report(
    roster: &RosterObservation,
    opp_club: &ObservedClub,
    players: &[CandidatePlayer],
    own_avg_ca: u16,
    game_date: NaiveDate,
) -> OpponentScoutReport {
    struct Cand<'a> {
        player: &'a CandidatePlayer,
        best_pos: String,
        line: u8,
        age: Option<u32>,
        ca: i16,
        pa: i16,
        cond_pct: Option<u8>,
        meta_score: Option<u8>,
        injured: bool,
        banned: bool,
        attrs: BTreeMap<String, u8>,
        dirtiness: u8,
    }

    let mut pool: Vec<Cand<'_>> = players
        .iter()
        .filter_map(|p| {
            let ev = p.editor_values()?;
            let ab = ev.ability()?;
            let best_pos = roster
                .familiarity_for(p)
                .and_then(|it| it.max_by_key(|(_, v)| *v))
                .map(|(d, _)| d.native_code().to_owned())
                .unwrap_or_else(|| "MC".to_owned());
            let line = position_line(&best_pos);
            let mut attrs = BTreeMap::new();
            if let Some(ratings) = roster.ratings_for(p) {
                for (def, val) in ratings {
                    attrs.insert(def.key().to_owned(), val);
                }
            }
            let meta = compute_meta_score(best_pos == "GK", Some(ab.current_ability), |k| {
                attrs.get(k).copied()
            })
            .map(|m| m.score);
            let dyn_info = ev.dynamic();
            let cond_pct = dyn_info.map(|d| d.condition_percent().round().clamp(0.0, 100.0) as u8);
            let injured = dyn_info.is_some_and(|d| d.injury_count > 0);
            let banned = dyn_info.is_some_and(|d| d.ban_count > 0);
            let dirtiness = ev.hidden().map_or(0, |h| h.dirtiness);
            Some(Cand {
                player: p,
                best_pos,
                line,
                age: ev.calendar_age(game_date),
                ca: ab.current_ability,
                pa: ab.potential_ability,
                cond_pct,
                meta_score: meta,
                injured,
                banned,
                attrs,
                dirtiness,
            })
        })
        .collect();

    pool.sort_by(|a, b| {
        let avail_a = !a.injured && !a.banned;
        let avail_b = !b.injured && !b.banned;
        avail_b
            .cmp(&avail_a)
            .then_with(|| b.ca.cmp(&a.ca))
            .then_with(|| b.pa.cmp(&a.pa))
    });

    // Pick balanced predicted Best XI: 1 GK, 4 DEF, 3 MID, 3 ATT (fill remainder by highest CA).
    let quotas = [(0u8, 1usize), (1, 4), (2, 3), (3, 3)];
    let mut chosen_idx = Vec::<usize>::with_capacity(11);
    let mut used = BTreeSet::<usize>::new();
    for (line, need) in quotas {
        let mut taken = 0usize;
        for (i, c) in pool.iter().enumerate() {
            if taken >= need {
                break;
            }
            if c.line == line && used.insert(i) {
                chosen_idx.push(i);
                taken += 1;
            }
        }
    }
    for i in 0..pool.len() {
        if chosen_idx.len() >= 11 {
            break;
        }
        if used.insert(i) {
            chosen_idx.push(i);
        }
    }

    let mut best_xi: Vec<OppXiPlayer> = chosen_idx
        .iter()
        .map(|&i| {
            let c = &pool[i];
            OppXiPlayer {
                uid: c.player.uid(),
                name: c.player.name().to_owned(),
                pos: c.best_pos.clone(),
                line: c.line,
                age: c.age,
                ca: c.ca,
                pa: c.pa,
                cond_pct: c.cond_pct,
                meta_score: c.meta_score,
                injured: c.injured,
                banned: c.banned,
            }
        })
        .collect();
    best_xi.sort_by(|a, b| a.line.cmp(&b.line).then_with(|| b.ca.cmp(&a.ca)));

    let xi_ca_sum: i64 = best_xi.iter().map(|p| i64::from(p.ca)).sum();
    let opp_avg_ca = if best_xi.is_empty() {
        0
    } else {
        (xi_ca_sum / best_xi.len() as i64).clamp(0, 200) as u16
    };
    let meta_vals: Vec<u8> = best_xi.iter().filter_map(|p| p.meta_score).collect();
    let opp_avg_meta = if meta_vals.is_empty() {
        0
    } else {
        (meta_vals.iter().map(|&v| u32::from(v)).sum::<u32>() / meta_vals.len() as u32) as u8
    };
    let threat_score = compute_threat_score(opp_avg_ca, own_avg_ca, opp_avg_meta);

    // Generate real-attribute tactical tips from predicted XI + injured/banned key stars.
    let mut tips = Vec::<OppTacticalTip>::new();
    for &i in &chosen_idx {
        let c = &pool[i];
        let uid = c.player.uid();
        let nm = c.player.name().to_owned();
        let pos = c.best_pos.clone();
        let comp = c.attrs.get("composure").copied().unwrap_or(0);
        let dec = c.attrs.get("decisions").copied().unwrap_or(0);
        let pace = c.attrs.get("pace").copied().unwrap_or(0);
        let acc = c.attrs.get("acceleration").copied().unwrap_or(0);
        let agg = c.attrs.get("aggression").copied().unwrap_or(0);

        if (c.line == 1 || c.line == 2)
            && comp > 0
            && dec > 0
            && (comp <= 11 || dec <= 11 || (u16::from(comp) + u16::from(dec)) <= 23)
        {
            tips.push(OppTacticalTip {
                kind: OppTipKind::PressingTarget,
                uid,
                pos: pos.clone(),
                title_en: format!("Trigger Press on {nm}"),
                title_vi: format!("Ép Pressing thẳng vào {nm}"),
                evidence_en: format!("Composure {comp} · Decisions {dec} — prone to turnovers"),
                evidence_vi: format!(
                    "Bình tĩnh {comp} · Quyết định {dec} — dễ mất bóng khi bị áp sát"
                ),
            });
        }
        if c.line == 1 && pace > 0 && acc > 0 && (pace <= 11 || acc <= 11) {
            tips.push(OppTacticalTip {
                kind: OppTipKind::SlowDefender,
                uid,
                pos: pos.clone(),
                title_en: format!("Exploit space behind {nm}"),
                title_vi: format!("Khoét tốc độ sau lưng {nm}"),
                evidence_en: format!(
                    "Pace {pace} · Acceleration {acc} — vulnerable to through balls"
                ),
                evidence_vi: format!("Tốc độ {pace} · Tăng tốc {acc} — dễ bị chọc khe vượt mặt"),
            });
        }
        if c.dirtiness >= 15 && agg >= 14 {
            tips.push(OppTacticalTip {
                kind: OppTipKind::CardProne,
                uid,
                pos: pos.clone(),
                title_en: format!("Dribble at {nm} (Card Risk)"),
                title_vi: format!("Đột phá kéo thẻ {nm}"),
                evidence_en: format!(
                    "Dirtiness {} · Aggression {agg} — high foul/booking risk",
                    c.dirtiness
                ),
                evidence_vi: format!(
                    "Chơi xấu {} · Quyết liệt {agg} — rất dễ phạm lỗi & ăn thẻ",
                    c.dirtiness
                ),
            });
        }
    }

    // Key opponent stars who are injured, suspended, or fatigued (<82%)
    let mut top_stars: Vec<&Cand<'_>> = pool.iter().collect();
    top_stars.sort_by_key(|a| std::cmp::Reverse(a.ca));
    for c in top_stars.into_iter().take(15) {
        if c.injured || c.banned || c.cond_pct.is_some_and(|p| p < 82) {
            let status_en = if c.injured {
                "Injured"
            } else if c.banned {
                "Suspended"
            } else {
                "Fatigued"
            };
            let status_vi = if c.injured {
                "Chấn thương"
            } else if c.banned {
                "Treo giò"
            } else {
                "Đang mệt"
            };
            tips.push(OppTacticalTip {
                kind: OppTipKind::UnavailableStar,
                uid: c.player.uid(),
                pos: c.best_pos.clone(),
                title_en: format!("Key player {status_en}: {}", c.player.name()),
                title_vi: format!("Trụ cột {status_vi}: {}", c.player.name()),
                evidence_en: format!(
                    "CA {} · Cond {}%",
                    c.ca,
                    c.cond_pct.map_or_else(|| "—".into(), |v| v.to_string())
                ),
                evidence_vi: format!(
                    "CA {} · Thể lực {}%",
                    c.ca,
                    c.cond_pct.map_or_else(|| "—".into(), |v| v.to_string())
                ),
            });
        }
    }
    tips.truncate(16);

    OpponentScoutReport {
        club_uid: opp_club.club().uid(),
        club_name: opp_club.club().name().to_owned(),
        reputation: opp_club.details().and_then(|d| d.reputation),
        opp_avg_ca,
        own_avg_ca,
        opp_avg_meta,
        threat_score,
        best_xi,
        tips,
    }
}

impl AppView {
    /// Selects an opponent club, records it in recent history (max 5), and loads its live dossier.
    pub(super) fn select_opponent_club(
        &mut self,
        opp_club_uid: u32,
        own_avg_ca: u16,
        cx: &mut Context<Self>,
    ) {
        self.live.assistant.opp_club_uid = Some(opp_club_uid);
        let recents = &mut self.live.assistant.opp_recent_clubs;
        recents.retain(|&u| u != opp_club_uid);
        recents.insert(0, opp_club_uid);
        recents.truncate(5);

        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }
        let Some(club) = obs.roster().clubs().club(opp_club_uid) else {
            return;
        };
        let uids: Vec<u32> = club.player_uids().to_vec();
        let obs_clone = (**obs).clone();
        let game_date = obs_clone.candidate_game_date();
        self.live.assistant.opp_loading = true;
        self.live.assistant.opp_report = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let cancel = Arc::new(AtomicBool::new(false));
            let report = cx
                .background_spawn(async move {
                    let mut rows = Vec::with_capacity(uids.len());
                    for chunk in uids.chunks(256) {
                        if let Some(plan) = obs_clone.prepare_players(chunk, PlayerFields::ALL)
                            && let Ok(proj) = plan.read(&cancel)
                        {
                            rows.extend(proj.rows().iter().cloned());
                        }
                    }
                    let club_ref = obs_clone.roster().clubs().club(opp_club_uid)?;
                    Some(build_opponent_scout_report(
                        obs_clone.roster(),
                        club_ref,
                        &rows,
                        own_avg_ca,
                        game_date,
                    ))
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                if this.live.assistant.opp_club_uid == Some(opp_club_uid) {
                    this.live.assistant.opp_loading = false;
                    this.live.assistant.opp_report = report;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn render_assistant_opposition(
        &self,
        observation: &Observation,
        own_report: &ClubAssistantReport,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let own_uid = own_report.club_uid;
        let own_avg_ca = own_report.avg_xi_ca;
        let query = self
            .live
            .assistant
            .opp_search
            .read(cx)
            .value()
            .trim()
            .to_owned();

        // Matching opponent clubs (search results OR top-reputation rivals when search is empty).
        let picker_clubs: Vec<&ObservedClub> = if !query.is_empty() {
            roster
                .clubs()
                .browse(&query, 0, 12)
                .map(|p| {
                    p.rows
                        .into_iter()
                        .filter(|c| c.club().uid() != own_uid && !c.player_uids().is_empty())
                        .take(8)
                        .collect()
                })
                .unwrap_or_default()
        } else {
            let mut top: Vec<&ObservedClub> = roster
                .clubs()
                .rows()
                .iter()
                .filter(|c| c.club().uid() != own_uid && c.observed_links() >= 15)
                .collect();
            top.sort_by(|a, b| {
                let ra = a.details().and_then(|d| d.reputation).unwrap_or(0);
                let rb = b.details().and_then(|d| d.reputation).unwrap_or(0);
                rb.cmp(&ra)
                    .then_with(|| b.observed_links().cmp(&a.observed_links()))
            });
            top.truncate(8);
            top
        };

        let selected_uid = self.live.assistant.opp_club_uid;
        let picker_card =
            div()
                .p_3()
                .rounded(px(10.))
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
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(self.t(
                                    "SELECT OPPONENT CLUB TO SCOUT",
                                    "CHỌN CLB ĐỐI THỦ ĐỂ SOI TRƯỚC TRẬN",
                                )),
                        )
                        .child(
                            div()
                                .w(px(260.))
                                .child(Input::new(&self.live.assistant.opp_search).xsmall()),
                        ),
                )
                .when(!self.live.assistant.opp_recent_clubs.is_empty(), |card| {
                    card.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Recent:", "Gần đây:")),
                            )
                            .children(self.live.assistant.opp_recent_clubs.iter().filter_map(
                                |&u| {
                                    let c = roster.clubs().club(u)?;
                                    let active = selected_uid == Some(u);
                                    let btn = Button::new(("opp-recent", u as usize))
                                        .xsmall()
                                        .label(c.club().name().to_owned())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.select_opponent_club(u, own_avg_ca, cx);
                                        }));
                                    Some(if active { btn.primary() } else { btn.outline() })
                                },
                            )),
                    )
                })
                .child(div().flex().flex_wrap().items_center().gap_1().children(
                    picker_clubs.into_iter().map(|c| {
                        let u = c.club().uid();
                        let active = selected_uid == Some(u);
                        div()
                            .id(("opp-pick-chip", u as usize))
                            .cursor_pointer()
                            .px_2()
                            .py(px(3.))
                            .rounded(px(6.))
                            .bg(if active {
                                cx.theme().primary.opacity(0.18)
                            } else {
                                cx.theme().muted.opacity(0.55)
                            })
                            .border_1()
                            .border_color(if active {
                                cx.theme().primary
                            } else {
                                cx.theme().border
                            })
                            .hover(|s| s.border_color(cx.theme().primary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_opponent_club(u, own_avg_ca, cx);
                            }))
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_xs()
                            .child(self.club_logo(u, c.club().name(), 16.0, cx))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(c.club().name().to_owned()),
                            )
                    }),
                ));

        let mut root = div().flex().flex_col().gap_3().child(picker_card);

        if self.live.assistant.opp_loading {
            return root.child(
                div()
                    .p_4()
                    .rounded(px(10.))
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .text_color(cx.theme().primary)
                    .child(self.t(
                        "Scouting opponent Best XI, pace weaknesses, pressing traps & discipline…",
                        "Đang phân tích Best XI đối thủ, điểm yếu tốc độ, bẫy pressing & thẻ phạt…",
                    )),
            );
        }

        let Some(opp) = &self.live.assistant.opp_report else {
            return root.child(
                div()
                    .p_4()
                    .rounded(px(10.))
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Pick any club above to generate a live Pre-Match Opposition Dossier (Best XI, Threat Index & Attribute-Backed Exploits).",
                        "Chọn bất kỳ CLB nào ở trên để tạo Hồ sơ Soi đối thủ trực tiếp (Đội hình Best XI dự kiến, Chỉ số đe dọa & Điểm yếu chiến thuật).",
                    )),
            );
        };

        let emerald = crate::theme::emerald_accent(self.dark);
        let sky = crate::theme::sky_accent(self.dark);
        let amber = crate::theme::amber_accent(self.dark);
        let rose = crate::theme::rose_accent(self.dark);
        let threat_col = if opp.threat_score >= 80 {
            rose
        } else if opp.threat_score >= 65 {
            amber
        } else if opp.threat_score >= 50 {
            sky
        } else {
            emerald
        };
        let threat_lbl = if opp.threat_score >= 80 {
            self.t("Extreme Threat", "Cực kỳ nguy hiểm")
        } else if opp.threat_score >= 65 {
            self.t("Tough Matchup", "Đối thủ mạnh")
        } else if opp.threat_score >= 50 {
            self.t("Balanced Contest", "Cân bằng")
        } else {
            self.t("Favorable Matchup", "Cửa trên / Dễ đá")
        };

        let ca_diff = i32::from(opp.opp_avg_ca) - i32::from(opp.own_avg_ca);
        let summary = div()
            .p_3()
            .rounded(px(10.))
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(self.club_logo(opp.club_uid, &opp.club_name, 44.0, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(FontWeight::BOLD)
                                            .child(opp.club_name.clone()),
                                    )
                                    .child(
                                        div()
                                            .px_2()
                                            .py(px(1.))
                                            .rounded(px(5.))
                                            .bg(threat_col.opacity(0.18))
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(threat_col)
                                            .child(threat_lbl),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{} {} ({ca_diff:+} vs {}) · Meta {} · Rep {}",
                                        self.t("Predicted XI Avg CA", "CA TB Đội hình mạnh nhất"),
                                        opp.opp_avg_ca,
                                        self.t("Us", "Ta"),
                                        opp.opp_avg_meta,
                                        opp.reputation
                                            .map_or_else(|| "—".into(), |r| r.to_string()),
                                    )),
                            ),
                    ),
            )
            .child(kpi_ring_badge(
                format!("{}", opp.threat_score),
                self.t("Threat", "Đe dọa"),
                f32::from(opp.threat_score) / 100.0,
                threat_col,
                self.dark,
                cx,
            ));

        // Left: Predicted Best XI
        let mut xi_card = div()
            .flex_1()
            .min_w(px(330.))
            .p_3()
            .rounded(px(10.))
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .pb_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().primary)
                    .child(self.t("PREDICTED OPPONENT BEST XI", "ĐỘI HÌNH BEST XI DỰ KIẾN")),
            );
        for p in &opp.best_xi {
            let uid = p.uid;
            let line_col: Hsla = match p.line {
                0 => rgb(0xf59e0b).into(),
                1 => rgb(0x38bdf8).into(),
                2 => emerald,
                _ => rose,
            };
            xi_card = xi_card.child(
                div()
                    .id(("opp-xi-row", uid as usize))
                    .px_2()
                    .py(px(4.))
                    .rounded(px(5.))
                    .hover(|s| s.bg(cx.theme().accent.opacity(0.35)))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.open_player(uid);
                        cx.notify();
                    }))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(32.))
                                    .flex_none()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(line_col)
                                    .child(p.pos.clone()),
                            )
                            .child(self.person_avatar(uid, &p.name, 22.0, cx))
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(p.name.clone()),
                            )
                            .when_some(p.age, |r, a| {
                                r.child(
                                    div()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("{a}{}", self.t("y", "t"))),
                                )
                            })
                            .when(p.injured || p.banned, |r| {
                                r.child(
                                    div()
                                        .px(px(4.))
                                        .rounded_sm()
                                        .bg(rose.opacity(0.18))
                                        .text_size(px(10.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rose)
                                        .child(if p.injured { "INJ" } else { "BAN" }),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("CA {}/{}", p.ca, p.pa))
                            .when_some(p.meta_score, |r, m| {
                                r.child(div().text_color(amber).child(format!("M{m}")))
                            })
                            .when_some(p.cond_pct, |r, c| r.child(format!("{c}%"))),
                    ),
            );
        }

        // Right: Attribute-Backed Tactical Tips
        let vi = self.vi();
        let mut tips_card = div()
            .flex_1()
            .min_w(px(340.))
            .p_3()
            .rounded(px(10.))
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .pb_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().primary)
                    .child(self.t(
                        "TACTICAL EXPLOITS & MATCHDAY INTEL",
                        "KHUYẾN NGHỊ CHIẾN THUẬT & ĐIỂM YẾU THẬT",
                    )),
            );
        if opp.tips.is_empty() {
            tips_card = tips_card.child(
                div()
                    .py_3()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No glaring physical, pressing, or discipline flaws detected in their predicted XI.",
                        "Không phát hiện lỗ hổng thể lực, pressing hay kỷ luật rõ rệt trong đội hình chính đối thủ.",
                    )),
            );
        } else {
            for (idx, tip) in opp.tips.iter().enumerate() {
                let uid = tip.uid;
                let (tag_en, tag_vi, col) = match tip.kind {
                    OppTipKind::PressingTarget => ("PRESS", "PRESSING", sky),
                    OppTipKind::SlowDefender => ("PACE", "KHOÉT TỐC ĐỘ", emerald),
                    OppTipKind::CardProne => ("CARD RISK", "KÉO THẺ", amber),
                    OppTipKind::UnavailableStar => ("ABSENT/TIRED", "VẮNG / MỆT", rose),
                };
                tips_card = tips_card.child(
                    div()
                        .id(("opp-tip", idx))
                        .px_2()
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(col.opacity(if self.dark { 0.10 } else { 0.07 }))
                        .border_1()
                        .border_color(col.opacity(0.35))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.open_player(uid);
                            cx.notify();
                        }))
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .px(px(5.))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(col.opacity(0.22))
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(col)
                                        .child(if vi { tag_vi } else { tag_en }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(cx.theme().foreground)
                                        .child(
                                            if vi { &tip.title_vi } else { &tip.title_en }.clone(),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "[{}] {}",
                                    tip.pos,
                                    if vi {
                                        &tip.evidence_vi
                                    } else {
                                        &tip.evidence_en
                                    }
                                )),
                        ),
                );
            }
        }

        root = root.child(summary).child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_3()
                .child(xi_card)
                .child(tips_card),
        );
        root
    }
}

#[cfg(test)]
mod tests {
    use super::compute_threat_score;

    #[test]
    fn threat_score_scales_with_relative_ca_and_meta_strength() {
        let giant = compute_threat_score(168, 138, 82);
        let underdog = compute_threat_score(118, 155, 58);
        assert!(giant >= 82, "expected extreme threat >= 82, got {giant}");
        assert!(
            underdog <= 50,
            "expected favorable matchup <= 50, got {underdog}"
        );
    }
}
