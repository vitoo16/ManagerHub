//! Per-Player Development Tracker — Local JSON Milestone Snapshots, GPUI Vector CA/PA Chart,
//! and 2-Milestone Attribute Delta Diff (`Gained` vs `Declined`).
//!
//! Strictly read-only toward FM2013 & FM2026 saves. Persists atomic JSON files under
//! `%LOCALAPPDATA%\ManagerHub\player-dev-tracker\<save>-p<uid>.json`.

use super::*;
use crate::ui::live::scout_table::filters::{ATTR_FILTER_CATALOG, attr_index_by_key};
use gpui::{PathBuilder, canvas, point};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const MAX_PLAYER_MILESTONES: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct PlayerDevMilestone {
    pub game_date: String,
    pub ca: i16,
    pub pa: i16,
    pub attrs: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct PlayerDevHistory {
    pub save_key: String,
    pub player_uid: u32,
    pub player_name: String,
    pub milestones: Vec<PlayerDevMilestone>,
}

impl PlayerDevHistory {
    pub(super) fn upsert(&mut self, milestone: PlayerDevMilestone) {
        if let Some(existing) = self
            .milestones
            .iter_mut()
            .find(|m| m.game_date == milestone.game_date)
        {
            *existing = milestone;
        } else {
            self.milestones.push(milestone);
            self.milestones
                .sort_by(|a, b| a.game_date.cmp(&b.game_date));
            if self.milestones.len() > MAX_PLAYER_MILESTONES {
                let excess = self.milestones.len() - MAX_PLAYER_MILESTONES;
                self.milestones.drain(0..excess);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PlayerDevDiff {
    pub ca_delta: i16,
    pub gained: Vec<(usize, u8, u8)>,
    pub declined: Vec<(usize, u8, u8)>,
}

/// Computes CA change and sorted Gained / Declined attribute lists between two milestones.
pub(super) fn diff_player_milestones(
    base: &PlayerDevMilestone,
    latest: &PlayerDevMilestone,
) -> PlayerDevDiff {
    let mut gained = Vec::new();
    let mut declined = Vec::new();
    let len = base.attrs.len().min(latest.attrs.len()).min(49);
    for idx in 0..len {
        let a = base.attrs[idx];
        let b = latest.attrs[idx];
        if a == 0 || b == 0 || a == b {
            continue;
        }
        if b > a {
            gained.push((idx, a, b));
        } else {
            declined.push((idx, a, b));
        }
    }
    gained.sort_by(|x, y| {
        (y.2 - y.1)
            .cmp(&(x.2 - x.1))
            .then_with(|| y.2.cmp(&x.2))
            .then_with(|| x.0.cmp(&y.0))
    });
    declined.sort_by(|x, y| (y.1 - y.2).cmp(&(x.1 - x.2)).then_with(|| x.0.cmp(&y.0)));
    PlayerDevDiff {
        ca_delta: latest.ca - base.ca,
        gained,
        declined,
    }
}

#[derive(Default)]
pub(super) struct PlayerDevState {
    pub loaded_key: Option<(String, u32)>,
    pub history: PlayerDevHistory,
    pub baseline_idx: usize,
    pub notice: Option<String>,
}

fn sanitize_save_key(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .take(40)
        .collect();
    let trimmed = clean.trim_matches('-');
    if trimmed.is_empty() {
        "career".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub(super) fn observation_save_key(obs: &Observation) -> String {
    sanitize_save_key(&format!(
        "{}-{}",
        obs.edition().short_name(),
        obs.career_name().unwrap_or("career")
    ))
}

fn player_dev_path(save_key: &str, uid: u32) -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)?;
    Some(
        base.join("ManagerHub")
            .join("player-dev-tracker")
            .join(format!("{}-p{uid}.json", sanitize_save_key(save_key))),
    )
}

fn load_player_history(save_key: &str, uid: u32) -> Option<PlayerDevHistory> {
    let path = player_dev_path(save_key, uid)?;
    load_player_history_from(&path)
}

fn load_player_history_from(path: &Path) -> Option<PlayerDevHistory> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<PlayerDevHistory>(&raw).ok()
}

fn save_player_history_to(path: &Path, history: &PlayerDevHistory) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(history).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

/// Persists one milestone for `player` from a live `RosterObservation` snapshot.
pub(super) fn record_player_milestone_disk(
    save_key: &str,
    game_date: &str,
    roster: &managerhub_fm_live::RosterObservation,
    player: &CandidatePlayer,
) -> Result<PlayerDevHistory, String> {
    let ev = player
        .editor_values()
        .ok_or_else(|| "Editor values not available".to_owned())?;
    let ab = ev
        .ability()
        .ok_or_else(|| "Ability CA/PA not available".to_owned())?;
    let mut attrs = vec![0u8; 49];
    if let Some(ratings) = roster.ratings_for(player) {
        for (def, val) in ratings {
            if let Some(idx) = attr_index_by_key(def.key()) {
                attrs[idx] = val;
            }
        }
    }
    let uid = player.uid();
    let path = player_dev_path(save_key, uid)
        .ok_or_else(|| "Unable to resolve local app data directory".to_owned())?;
    let mut hist = load_player_history_from(&path).unwrap_or_else(|| PlayerDevHistory {
        save_key: save_key.to_owned(),
        player_uid: uid,
        player_name: player.name().to_owned(),
        milestones: Vec::new(),
    });
    hist.player_name = player.name().to_owned();
    hist.upsert(PlayerDevMilestone {
        game_date: game_date.to_owned(),
        ca: ab.current_ability,
        pa: ab.potential_ability,
        attrs,
    });
    save_player_history_to(&path, &hist)?;
    Ok(hist)
}

/// GPU-drawn CA progression polyline + PA reference line across milestones.
fn player_ca_pa_chart(milestones: &[PlayerDevMilestone], dark: bool, cx: &App) -> Div {
    let emerald: Hsla = rgb(0x10B981).into();
    let amber: Hsla = rgb(0xf59e0b).into();
    let grid_col = cx.theme().border.opacity(if dark { 0.5 } else { 0.7 });

    let pts: Vec<(String, f32, f32)> = milestones
        .iter()
        .map(|m| (m.game_date.clone(), f32::from(m.ca), f32::from(m.pa)))
        .collect();
    let min_v = pts
        .iter()
        .map(|(_, ca, _)| *ca)
        .fold(f32::INFINITY, f32::min)
        .floor()
        - 6.0;
    let max_v = pts
        .iter()
        .map(|(_, ca, pa)| ca.max(*pa))
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        + 6.0;
    let span = (max_v - min_v).max(10.0);
    let draw_pts = pts.clone();

    let chart = canvas(
        move |_, _, _| {},
        move |bounds, _, window, _| {
            let x0: f32 = bounds.origin.x.into();
            let y0: f32 = bounds.origin.y.into();
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            let pad_x = 14.0f32;
            let pad_y = 10.0f32;
            let inner_w = (w - pad_x * 2.0).max(20.0);
            let inner_h = (h - pad_y * 2.0).max(20.0);

            for step in 0..=2 {
                let gy = y0 + pad_y + inner_h * (step as f32 / 2.0);
                let mut g = PathBuilder::stroke(px(1.0));
                g.move_to(point(px(x0 + pad_x), px(gy)));
                g.line_to(point(px(x0 + pad_x + inner_w), px(gy)));
                if let Ok(path) = g.build() {
                    window.paint_path(path, grid_col);
                }
            }

            if draw_pts.is_empty() {
                return;
            }
            // PA ceiling reference line (latest PA)
            let latest_pa = draw_pts.last().map_or(0.0, |p| p.2);
            if latest_pa > 0.0 {
                let pa_norm = ((latest_pa - min_v) / span).clamp(0.0, 1.0);
                let pa_y = y0 + pad_y + inner_h * (1.0 - pa_norm);
                let mut pa_line = PathBuilder::stroke(px(1.4));
                pa_line.move_to(point(px(x0 + pad_x), px(pa_y)));
                pa_line.line_to(point(px(x0 + pad_x + inner_w), px(pa_y)));
                if let Ok(path) = pa_line.build() {
                    window.paint_path(path, amber.opacity(0.75));
                }
            }

            let n = (draw_pts.len().saturating_sub(1)).max(1) as f32;
            let coords: Vec<(f32, f32)> = draw_pts
                .iter()
                .enumerate()
                .map(|(i, (_, ca, _))| {
                    let frac = if draw_pts.len() == 1 {
                        0.5
                    } else {
                        i as f32 / n
                    };
                    let px_x = x0 + pad_x + inner_w * frac;
                    let norm = ((*ca - min_v) / span).clamp(0.0, 1.0);
                    let px_y = y0 + pad_y + inner_h * (1.0 - norm);
                    (px_x, px_y)
                })
                .collect();

            if coords.len() >= 2 {
                let mut line = PathBuilder::stroke(px(2.2));
                line.move_to(point(px(coords[0].0), px(coords[0].1)));
                for &(cx_p, cy_p) in &coords[1..] {
                    line.line_to(point(px(cx_p), px(cy_p)));
                }
                if let Ok(path) = line.build() {
                    window.paint_path(path, emerald);
                }
            }

            for &(cx_p, cy_p) in &coords {
                let r = 3.5;
                let mut dot = PathBuilder::fill();
                dot.add_polygon(
                    &[
                        point(px(cx_p), px(cy_p - r)),
                        point(px(cx_p + r), px(cy_p)),
                        point(px(cx_p), px(cy_p + r)),
                        point(px(cx_p - r), px(cy_p)),
                    ],
                    true,
                );
                if let Ok(path) = dot.build() {
                    window.paint_path(path, emerald);
                }
            }
        },
    )
    .w_full()
    .h(px(92.));

    let labels = div()
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(10.5))
        .text_color(cx.theme().muted_foreground)
        .children(
            pts.iter()
                .map(|(d, ca, _)| div().child(format!("{d} ({:.0})", ca))),
        );

    div().flex().flex_col().gap_1().child(chart).child(labels)
}

impl AppView {
    /// Captures a single-player development milestone snapshot immediately into local JSON.
    pub(super) fn capture_single_player_dev_snapshot(
        &mut self,
        p_uid: u32,
        cx: &mut Context<Self>,
    ) {
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }
        let Some(player) = obs.roster().player(p_uid) else {
            return;
        };
        let save_key = observation_save_key(obs);
        let game_date = obs.candidate_game_date().to_string();
        match record_player_milestone_disk(&save_key, &game_date, obs.roster(), player) {
            Ok(hist) => {
                let n = hist.milestones.len();
                self.live.growth.player_dev.loaded_key = Some((save_key, p_uid));
                self.live.growth.player_dev.history = hist;
                self.live.growth.player_dev.baseline_idx = 0;
                self.live.growth.player_dev.notice = Some(format!(
                    "{} {game_date} ({n} {})",
                    self.t("Saved milestone", "Đã chụp mốc"),
                    self.t("total", "mốc đã lưu")
                ));
            }
            Err(err) => {
                self.live.growth.player_dev.notice = Some(err);
            }
        }
        cx.notify();
    }

    /// Renders the per-player Development Tracker card inside `Tactics → Development Simulator`.
    pub(super) fn live_player_dev_tracker_card(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Div {
        let p_uid = player.uid();
        let save_key = observation_save_key(observation);
        let history = if self
            .live
            .growth
            .player_dev
            .loaded_key
            .as_ref()
            .is_some_and(|(k, u)| k == &save_key && *u == p_uid)
        {
            self.live.growth.player_dev.history.clone()
        } else {
            load_player_history(&save_key, p_uid).unwrap_or_else(|| PlayerDevHistory {
                save_key,
                player_uid: p_uid,
                player_name: player.name().to_owned(),
                milestones: Vec::new(),
            })
        };
        let milestones = &history.milestones;
        let vi = self.vi();
        let emerald = crate::theme::emerald_accent(self.dark);
        let rose = crate::theme::rose_accent(self.dark);
        let amber = crate::theme::amber_accent(self.dark);

        let mut card = div()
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
                    .pb_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(self.t(
                                        "PLAYER DEV TRACKER (CA / PA & ATTRIBUTE DIFF)",
                                        "NHẬT KÝ TĂNG TRƯỞNG CẦU THỦ (CA / PA & BIẾN ĐỘNG CHỈ SỐ)",
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{} {}",
                                        milestones.len(),
                                        self.t("snapshots", "mốc")
                                    )),
                            ),
                    )
                    .child(
                        Button::new(("dev-tracker-snap", p_uid as usize))
                            .xsmall()
                            .primary()
                            .disabled(observation.roster().mode() != ObservationMode::EditorPreview)
                            .label(self.t("📸 Capture Snapshot", "📸 Chụp mốc ngay"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.capture_single_player_dev_snapshot(p_uid, cx);
                            })),
                    ),
            );

        if let Some(notice) = &self.live.growth.player_dev.notice {
            card = card.child(div().text_xs().text_color(emerald).child(notice.clone()));
        }

        if milestones.is_empty() {
            return card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No milestones saved for this player yet. Click \"📸 Capture Snapshot\" now (or capture the whole squad from Personal → Growth Tracker) to start tracking CA & attribute progression across seasons.",
                        "Chưa có mốc nào cho cầu thủ này. Bấm \"📸 Chụp mốc ngay\" (hoặc chụp cả đội ở Cá nhân → Tăng trưởng Mùa) để theo dõi đường tăng CA và biến động 49 chỉ số theo thời gian.",
                    )),
            );
        }

        card = card.child(player_ca_pa_chart(milestones, self.dark, cx));

        if milestones.len() >= 2 {
            let base_idx = self
                .live
                .growth
                .player_dev
                .baseline_idx
                .min(milestones.len() - 2);
            let base = &milestones[base_idx];
            let latest = &milestones[milestones.len() - 1];
            let diff = diff_player_milestones(base, latest);

            card = card
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t("Compare baseline:", "Mốc đối chiếu:")),
                                )
                                .children(
                                    milestones[..milestones.len() - 1].iter().enumerate().map(
                                        |(i, m)| {
                                            let active = i == base_idx;
                                            let btn = Button::new(("dev-base-pick", i))
                                                .xsmall()
                                                .label(m.game_date.clone())
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.live.growth.player_dev.baseline_idx = i;
                                                    cx.notify();
                                                }));
                                            if active { btn.primary() } else { btn.ghost() }
                                        },
                                    ),
                                ),
                        )
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_color(if diff.ca_delta > 0 {
                                    emerald
                                } else if diff.ca_delta < 0 {
                                    rose
                                } else {
                                    amber
                                })
                                .child(format!(
                                    "CA {} → {} ({:+}) · PA {}",
                                    base.ca, latest.ca, diff.ca_delta, latest.pa
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(200.))
                                .p_2()
                                .rounded(px(6.))
                                .bg(emerald.opacity(if self.dark { 0.10 } else { 0.06 }))
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(emerald)
                                        .child(format!(
                                            "▲ {} ({})",
                                            self.t("Gained", "Tăng trưởng"),
                                            diff.gained.len()
                                        )),
                                )
                                .when(diff.gained.is_empty(), |box_d| {
                                    box_d.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("—"),
                                    )
                                })
                                .children(diff.gained.into_iter().take(12).map(|(idx, a, b)| {
                                    let def = &ATTR_FILTER_CATALOG[idx];
                                    div()
                                        .flex()
                                        .justify_between()
                                        .text_xs()
                                        .child(if vi { def.vi } else { def.en })
                                        .child(
                                            div()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(emerald)
                                                .child(format!("{a} → {b} (+{})", b - a)),
                                        )
                                })),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(200.))
                                .p_2()
                                .rounded(px(6.))
                                .bg(rose.opacity(if self.dark { 0.10 } else { 0.06 }))
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rose)
                                        .child(format!(
                                            "▼ {} ({})",
                                            self.t("Declined", "Sụt giảm"),
                                            diff.declined.len()
                                        )),
                                )
                                .when(diff.declined.is_empty(), |box_d| {
                                    box_d.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("—"),
                                    )
                                })
                                .children(diff.declined.into_iter().take(12).map(|(idx, a, b)| {
                                    let def = &ATTR_FILTER_CATALOG[idx];
                                    div()
                                        .flex()
                                        .justify_between()
                                        .text_xs()
                                        .child(if vi { def.vi } else { def.en })
                                        .child(
                                            div()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rose)
                                                .child(format!("{a} → {b} (-{})", a - b)),
                                        )
                                })),
                        ),
                );
        } else {
            card = card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "1 milestone recorded. Capture another snapshot later in your save to see gained & declined attribute diffs.",
                        "Đã lưu 1 mốc. Hãy chụp thêm mốc mới sau vài tháng trong game để xem bảng so sánh chỉ số tăng/giảm.",
                    )),
            );
        }

        card
    }
}

#[cfg(test)]
mod tests {
    use super::{
        PlayerDevHistory, PlayerDevMilestone, diff_player_milestones, load_player_history_from,
        save_player_history_to,
    };

    #[test]
    fn player_dev_history_upserts_and_diffs_gained_and_declined_attrs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fm26-p100.json");
        let mut hist = PlayerDevHistory {
            save_key: "fm26-test".into(),
            player_uid: 100,
            player_name: "Wonderkid".into(),
            milestones: Vec::new(),
        };
        let mut a1 = vec![12u8; 49];
        a1[3] = 14; // finishing
        a1[34] = 16; // stamina
        let mut a2 = a1.clone();
        a2[3] = 17; // +3
        a2[34] = 14; // -2

        hist.upsert(PlayerDevMilestone {
            game_date: "2026-08-01".into(),
            ca: 132,
            pa: 175,
            attrs: a1,
        });
        hist.upsert(PlayerDevMilestone {
            game_date: "2027-05-15".into(),
            ca: 148,
            pa: 175,
            attrs: a2,
        });
        save_player_history_to(&path, &hist).unwrap();
        let loaded = load_player_history_from(&path).unwrap();
        assert_eq!(loaded.milestones.len(), 2);

        let diff = diff_player_milestones(&loaded.milestones[0], &loaded.milestones[1]);
        assert_eq!(diff.ca_delta, 16);
        assert_eq!(diff.gained, vec![(3, 14, 17)]);
        assert_eq!(diff.declined, vec![(34, 16, 14)]);
    }
}
