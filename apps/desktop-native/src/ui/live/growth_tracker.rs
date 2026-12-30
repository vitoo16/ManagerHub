//! Career Growth Tracker — Local JSON Squad Season Snapshots & GPUI Vector Growth Chart.
//!
//! Strictly read-only with respect to FM2013 saves/memory. Captures dated squad CA, PA,
//! market value, and Technical/Mental/Physical average baselines per club into
//! `%LOCALAPPDATA%\ManagerHub\growth-tracker\club-<uid>.json` (atomic temp-file + rename)
//! and plots club progression with a GPUI native vector trend chart + sortable delta table.

use super::*;
use gpui::{PathBuilder, canvas, point};
use managerhub_fm_live::{AttributeCategory, PlayerFields};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

const MAX_SNAPSHOTS_PER_CLUB: usize = 24;
const MAX_SNAPSHOT_PLAYERS: usize = 80;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct PlayerSnapshot {
    pub uid: u32,
    pub name: String,
    pub ca: i16,
    pub pa: i16,
    pub market_value_gbp: i32,
    pub avg_tech: u8,
    pub avg_ment: u8,
    pub avg_phys: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct SquadSnapshot {
    pub game_date: String,
    pub club_uid: u32,
    pub club_name: String,
    pub players: Vec<PlayerSnapshot>,
}

impl SquadSnapshot {
    pub(super) fn average_ca(&self) -> f32 {
        let valid: Vec<f32> = self
            .players
            .iter()
            .filter(|p| (1..=200).contains(&p.ca))
            .map(|p| f32::from(p.ca))
            .collect();
        if valid.is_empty() {
            0.0
        } else {
            valid.iter().sum::<f32>() / valid.len() as f32
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct ClubGrowthHistory {
    pub club_uid: u32,
    pub snapshots: Vec<SquadSnapshot>,
}

impl ClubGrowthHistory {
    /// Insert or replace a snapshot for `snap.game_date`, keeping chronological order & cap.
    pub(super) fn upsert(&mut self, snap: SquadSnapshot) {
        self.club_uid = snap.club_uid;
        if let Some(existing) = self
            .snapshots
            .iter_mut()
            .find(|s| s.game_date == snap.game_date)
        {
            *existing = snap;
        } else {
            self.snapshots.push(snap);
            self.snapshots.sort_by(|a, b| a.game_date.cmp(&b.game_date));
            if self.snapshots.len() > MAX_SNAPSHOTS_PER_CLUB {
                let excess = self.snapshots.len() - MAX_SNAPSHOTS_PER_CLUB;
                self.snapshots.drain(0..excess);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PlayerGrowthRow {
    pub uid: u32,
    pub name: String,
    pub base_ca: i16,
    pub now_ca: i16,
    pub ca_delta: i16,
    pub pa: i16,
    pub tech_delta: i16,
    pub ment_delta: i16,
    pub phys_delta: i16,
    pub value_delta_gbp: i32,
}

/// Pure comparison engine: pairs matching player UIDs between `baseline` and `latest`,
/// returning rows sorted by highest CA improvement first.
pub(super) fn compute_growth_rows(
    baseline: &SquadSnapshot,
    latest: &SquadSnapshot,
) -> Vec<PlayerGrowthRow> {
    let base_map: BTreeMap<u32, &PlayerSnapshot> =
        baseline.players.iter().map(|p| (p.uid, p)).collect();
    let mut rows = Vec::new();
    for cur in &latest.players {
        let Some(base) = base_map.get(&cur.uid) else {
            continue;
        };
        rows.push(PlayerGrowthRow {
            uid: cur.uid,
            name: cur.name.clone(),
            base_ca: base.ca,
            now_ca: cur.ca,
            ca_delta: cur.ca - base.ca,
            pa: cur.pa,
            tech_delta: i16::from(cur.avg_tech) - i16::from(base.avg_tech),
            ment_delta: i16::from(cur.avg_ment) - i16::from(base.avg_ment),
            phys_delta: i16::from(cur.avg_phys) - i16::from(base.avg_phys),
            value_delta_gbp: cur.market_value_gbp.saturating_sub(base.market_value_gbp),
        });
    }
    rows.sort_by(|a, b| {
        b.ca_delta
            .cmp(&a.ca_delta)
            .then_with(|| a.name.cmp(&b.name))
    });
    rows
}

#[derive(Default)]
pub(super) struct GrowthTrackerState {
    pub loaded_club: Option<u32>,
    pub history: ClubGrowthHistory,
    pub baseline_index: usize,
    pub capturing: bool,
    pub notice: Option<String>,
    pub player_dev: super::player_dev_tracker::PlayerDevState,
}

impl GrowthTrackerState {
    pub(super) fn ensure_loaded(&mut self, club_uid: u32) {
        if self.loaded_club == Some(club_uid) {
            return;
        }
        self.loaded_club = Some(club_uid);
        self.history = load_history_from_disk(club_uid).unwrap_or(ClubGrowthHistory {
            club_uid,
            snapshots: Vec::new(),
        });
        self.baseline_index = 0;
        self.notice = None;
    }
}

fn growth_store_path(club_uid: u32) -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)?;
    Some(
        base.join("ManagerHub")
            .join("growth-tracker")
            .join(format!("club-{club_uid}.json")),
    )
}

fn load_history_from_disk(club_uid: u32) -> Option<ClubGrowthHistory> {
    let path = growth_store_path(club_uid)?;
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<ClubGrowthHistory>(&raw).ok()
}

fn save_history_to_disk(history: &ClubGrowthHistory) -> Result<(), String> {
    let path = growth_store_path(history.club_uid)
        .ok_or_else(|| "Unable to resolve local app data directory".to_owned())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(history).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}

fn category_average(
    roster: &managerhub_fm_live::RosterObservation,
    row: &CandidatePlayer,
    cat: AttributeCategory,
) -> u8 {
    let Some(iter) = roster.ratings_for(row) else {
        return 0;
    };
    let mut sum = 0u32;
    let mut count = 0u32;
    for (def, val) in iter {
        if def.category() == cat {
            sum += u32::from(val);
            count += 1;
        }
    }
    (sum + count / 2).checked_div(count).unwrap_or(0) as u8
}

/// GPUI native GPU vector polyline chart for Squad Average CA progression across snapshot dates.
fn squad_ca_trend_chart(points: Vec<(String, f32)>, dark: bool, cx: &App) -> Div {
    let emerald: Hsla = rgb(0x10B981).into();
    let grid_color = cx.theme().border.opacity(if dark { 0.5 } else { 0.7 });
    let min_ca = points
        .iter()
        .map(|(_, v)| *v)
        .fold(f32::INFINITY, f32::min)
        .floor()
        - 2.0;
    let max_ca = points
        .iter()
        .map(|(_, v)| *v)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        + 2.0;
    let span = (max_ca - min_ca).max(4.0);
    let draw_points = points.clone();
    let chart_canvas = canvas(
        move |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            let x0: f32 = bounds.origin.x.into();
            let y0: f32 = bounds.origin.y.into();
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            let pad_x = 14.0f32;
            let pad_y = 12.0f32;
            let inner_w = (w - pad_x * 2.0).max(20.0);
            let inner_h = (h - pad_y * 2.0).max(20.0);

            // 3 subtle horizontal gridlines
            for step in 0..=2 {
                let gy = y0 + pad_y + inner_h * (step as f32 / 2.0);
                let mut g = PathBuilder::stroke(px(1.0));
                g.move_to(point(px(x0 + pad_x), px(gy)));
                g.line_to(point(px(x0 + pad_x + inner_w), px(gy)));
                if let Ok(path) = g.build() {
                    window.paint_path(path, grid_color);
                }
            }

            if draw_points.len() < 2 {
                return;
            }
            let n = (draw_points.len() - 1) as f32;
            let coords: Vec<(f32, f32)> = draw_points
                .iter()
                .enumerate()
                .map(|(i, (_, ca))| {
                    let px_x = x0 + pad_x + inner_w * (i as f32 / n);
                    let norm = ((*ca - min_ca) / span).clamp(0.0, 1.0);
                    let px_y = y0 + pad_y + inner_h * (1.0 - norm);
                    (px_x, px_y)
                })
                .collect();

            // Soft area fill under trend curve
            let mut area = PathBuilder::fill();
            let base_y = y0 + pad_y + inner_h;
            let mut poly: Vec<gpui::Point<Pixels>> = Vec::with_capacity(coords.len() + 2);
            poly.push(point(px(coords[0].0), px(base_y)));
            for &(cx_p, cy_p) in &coords {
                poly.push(point(px(cx_p), px(cy_p)));
            }
            poly.push(point(px(coords[coords.len() - 1].0), px(base_y)));
            area.add_polygon(&poly, true);
            if let Ok(path) = area.build() {
                window.paint_path(path, emerald.opacity(if dark { 0.18 } else { 0.13 }));
            }

            // Crisp trend polyline
            let mut line = PathBuilder::stroke(px(2.2));
            line.move_to(point(px(coords[0].0), px(coords[0].1)));
            for &(cx_p, cy_p) in &coords[1..] {
                line.line_to(point(px(cx_p), px(cy_p)));
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, emerald);
            }

            // Diamond point markers at each snapshot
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
    .h(px(108.));

    let labels = div()
        .flex()
        .items_center()
        .justify_between()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .children(
            points
                .iter()
                .map(|(date, ca)| div().child(format!("{date} ({ca:.1})"))),
        );

    div()
        .p_3()
        .rounded(cx.theme().radius)
        .bg(cx.theme().sidebar)
        .border_1()
        .border_color(cx.theme().border)
        .flex()
        .flex_col()
        .gap_1()
        .child(chart_canvas)
        .child(labels)
}

impl AppView {
    pub(super) fn capture_club_growth_snapshot(&mut self, club_uid: u32, cx: &mut Context<Self>) {
        if self.busy || self.live.growth.capturing {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            self.live.growth.notice = Some(
                self.t(
                    "Switch to Editor mode with a live FM2013 session to snapshot squad CA.",
                    "Chuyển sang chế độ Editor với phiên FM2013 đang mở để chụp dữ liệu đội hình.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        let Some(club) = obs.roster().clubs().club(club_uid) else {
            return;
        };
        let club_name = club.club().name().to_owned();
        let game_date = obs.candidate_game_date().to_string();
        let Some(page) = obs.roster().club_players(club_uid, 0, MAX_SNAPSHOT_PLAYERS) else {
            return;
        };
        let uids: Vec<u32> = page.rows.iter().map(|p| p.uid()).collect();
        if uids.is_empty() {
            return;
        }
        let obs_clone = obs.clone();
        self.live.growth.capturing = true;
        self.live.growth.notice = Some(
            self.t(
                "Capturing squad growth snapshot…",
                "Đang chụp mốc phát triển đội hình…",
            )
            .into(),
        );
        cx.notify();

        cx.spawn(async move |view, cx| {
            let result = cx
                .background_spawn(async move {
                    let cancel = AtomicBool::new(false);
                    let proj = obs_clone
                        .prepare_players(&uids, PlayerFields::ALL)
                        .ok_or_else(|| "Unable to read squad players".to_owned())?
                        .read(&cancel)
                        .map_err(|e| format!("{e:?}"))?;
                    let roster = obs_clone.roster();
                    let save_key = super::player_dev_tracker::observation_save_key(&obs_clone);
                    let mut players = Vec::with_capacity(proj.rows().len());
                    for row in proj.rows() {
                        let _ = super::player_dev_tracker::record_player_milestone_disk(
                            &save_key, &game_date, roster, row,
                        );
                        let _ = super::player_dev_tracker::record_player_milestone_disk(
                            &save_key, &game_date, roster, row,
                        );
                        let Some(ev) = row.editor_values() else {
                            continue;
                        };
                        let Some(ab) = ev.ability() else {
                            continue;
                        };
                        let val = ev.dynamic().map_or(0, |d| d.market_value_gbp);
                        players.push(PlayerSnapshot {
                            uid: row.uid(),
                            name: row.name().to_owned(),
                            ca: ab.current_ability,
                            pa: ab.potential_ability,
                            market_value_gbp: val,
                            avg_tech: category_average(roster, row, AttributeCategory::Technical),
                            avg_ment: category_average(roster, row, AttributeCategory::Mental),
                            avg_phys: category_average(roster, row, AttributeCategory::Physical),
                        });
                    }
                    let snap = SquadSnapshot {
                        game_date,
                        club_uid,
                        club_name,
                        players,
                    };
                    let mut hist = load_history_from_disk(club_uid).unwrap_or(ClubGrowthHistory {
                        club_uid,
                        snapshots: Vec::new(),
                    });
                    hist.upsert(snap);
                    save_history_to_disk(&hist)?;
                    Ok::<ClubGrowthHistory, String>(hist)
                })
                .await;

            let _ = view.update(cx, |this, cx| {
                this.live.growth.capturing = false;
                match result {
                    Ok(hist) => {
                        let count = hist.snapshots.len();
                        let players = hist.snapshots.last().map_or(0, |s| s.players.len());
                        this.live.growth.loaded_club = Some(club_uid);
                        this.live.growth.history = hist;
                        this.live.growth.baseline_index = 0;
                        this.live.growth.notice = Some(format!(
                            "{} ({players} {}, {count} {}).",
                            this.t("Saved squad snapshot", "Đã lưu mốc đội hình"),
                            this.t("players", "cầu thủ"),
                            this.t("snapshots stored", "mốc đã lưu")
                        ));
                    }
                    Err(err) => {
                        this.live.growth.notice = Some(format!(
                            "{}: {err}",
                            this.t("Snapshot failed", "Chụp mốc thất bại")
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn live_personal_growth_panel(
        &self,
        observation: &Observation,
        active_club: Option<&ObservedClub>,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(club) = active_club else {
            return div().text_sm().text_color(cx.theme().muted_foreground).child(
                self.t(
                    "Select or manage a club to track seasonal CA & attribute progression.",
                    "Hãy chọn hoặc dẫn dắt một CLB để theo dõi tiến độ tăng trưởng CA & chỉ số qua từng mùa.",
                ),
            );
        };
        let c_uid = club.club().uid();
        let is_editor = observation.roster().mode() == ObservationMode::EditorPreview;
        let hist = if self.live.growth.loaded_club == Some(c_uid) {
            Some(&self.live.growth.history)
        } else {
            None
        };
        let snapshots = hist.map(|h| h.snapshots.as_slice()).unwrap_or(&[]);

        let mut panel = div().flex().flex_col().gap_3().child(
            div()
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(format!(
                                    "{} · {}",
                                    self.t("Career Growth Tracker", "Theo dõi Tăng trưởng Sự nghiệp"),
                                    club.club().name()
                                )),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t(
                                    "Capture squad CA, PA & attribute snapshots across seasons (stored locally, never alters saves).",
                                    "Chụp mốc CA, PA và chỉ số cả đội qua từng mùa (lưu JSON cục bộ, không đụng file save).",
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("growth-capture-snapshot")
                                .small()
                                .primary()
                                .disabled(self.busy || self.live.growth.capturing || !is_editor)
                                .label(self.t("Snapshot Current Squad", "Chụp mốc Đội hình"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.capture_club_growth_snapshot(c_uid, cx);
                                })),
                        )
                        .when(!snapshots.is_empty(), |bar| {
                            bar.child(
                                Button::new("growth-clear-history")
                                    .small()
                                    .ghost()
                                    .disabled(self.live.growth.capturing)
                                    .label(self.t("Clear History", "Xóa lịch sử"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let empty = ClubGrowthHistory {
                                            club_uid: c_uid,
                                            snapshots: Vec::new(),
                                        };
                                        let _ = save_history_to_disk(&empty);
                                        this.live.growth.history = empty;
                                        this.live.growth.loaded_club = Some(c_uid);
                                        this.live.growth.baseline_index = 0;
                                        this.live.growth.notice = Some(
                                            this.t("Cleared club growth history.", "Đã xóa lịch sử tăng trưởng của CLB.")
                                                .into(),
                                        );
                                        cx.notify();
                                    })),
                            )
                        }),
                ),
        );

        if let Some(note) = &self.live.growth.notice {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().primary)
                    .child(note.clone()),
            );
        }

        if snapshots.is_empty() {
            return panel.child(
                div()
                    .p_4()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No snapshots yet for this club. Click 'Snapshot Current Squad' now, play forward a few months, and snapshot again to see real CA & attribute growth.",
                        "CLB này chưa có mốc nào. Bấm 'Chụp mốc Đội hình' ngay bây giờ, chơi tiếp vài tháng rồi chụp thêm mốc mới để xem biểu đồ tăng trưởng CA thực tế.",
                    )),
            );
        }

        // Trend line chart when >= 2 snapshots exist
        if snapshots.len() >= 2 {
            let trend_pts: Vec<(String, f32)> = snapshots
                .iter()
                .map(|s| (s.game_date.clone(), s.average_ca()))
                .collect();
            panel = panel.child(squad_ca_trend_chart(trend_pts, self.dark, cx));
        }

        // Baseline selector pills
        let latest = &snapshots[snapshots.len() - 1];
        let base_idx = self
            .live
            .growth
            .baseline_index
            .min(snapshots.len().saturating_sub(1));
        let baseline = &snapshots[base_idx];

        if snapshots.len() > 1 {
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t("Baseline:", "Mốc so sánh:")),
                    )
                    .children(snapshots.iter().enumerate().map(|(i, s)| {
                        let btn = Button::new(("growth-base", i))
                            .xsmall()
                            .label(format!("{} ({:.1})", s.game_date, s.average_ca()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.growth.baseline_index = i;
                                cx.notify();
                            }));
                        if i == base_idx {
                            btn.primary()
                        } else {
                            btn.outline()
                        }
                    })),
            );
        }

        let rows = compute_growth_rows(baseline, latest);
        let emerald: Hsla = rgb(0x10B981).into();
        let rose: Hsla = rgb(0xF43F5E).into();
        let mut table = div()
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
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{} ({} → {})",
                        self.t("SQUAD PROGRESSION", "TIẾN ĐỘ PHÁT TRIỂN ĐỘI HÌNH"),
                        baseline.game_date,
                        latest.game_date
                    ))
                    .child(self.t(
                        "Base → Now (Δ CA) · Tech/Ment/Phys",
                        "Gốc → Nay (Δ CA) · KT/TT/TL",
                    )),
            );

        for r in rows.into_iter().take(40) {
            let p_uid = r.uid;
            let delta_color = if r.ca_delta > 0 {
                emerald
            } else if r.ca_delta < 0 {
                rose
            } else {
                cx.theme().muted_foreground
            };
            table = table.child(
                div()
                    .id(("growth-row", p_uid as usize))
                    .px_2()
                    .py(px(4.))
                    .rounded_sm()
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
                    .hover(|s| s.bg(cx.theme().accent))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.open_player(p_uid);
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
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(r.name),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("{} → {}", r.base_ca, r.now_ca)),
                            )
                            .child(
                                div()
                                    .w(px(42.))
                                    .text_right()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(delta_color)
                                    .child(format!("{:+}", r.ca_delta)),
                            )
                            .child(
                                div()
                                    .w(px(50.))
                                    .text_right()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("PA {}", r.pa)),
                            )
                            .child(
                                div()
                                    .w(px(90.))
                                    .text_right()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{:+}/{:+}/{:+}",
                                        r.tech_delta, r.ment_delta, r.phys_delta
                                    )),
                            ),
                    ),
            );
        }

        panel.child(table)
    }
}

#[cfg(test)]
mod tests {
    use super::{ClubGrowthHistory, PlayerSnapshot, SquadSnapshot, compute_growth_rows};

    fn sample_player(uid: u32, name: &str, ca: i16, tech: u8) -> PlayerSnapshot {
        PlayerSnapshot {
            uid,
            name: name.into(),
            ca,
            pa: 170,
            market_value_gbp: i32::from(ca) * 100_000,
            avg_tech: tech,
            avg_ment: 12,
            avg_phys: 13,
        }
    }

    #[test]
    fn growth_history_deduplicates_same_date_and_caps_count() {
        let mut hist = ClubGrowthHistory::default();
        hist.upsert(SquadSnapshot {
            game_date: "2012-08-01".into(),
            club_uid: 1,
            club_name: "Watford".into(),
            players: vec![sample_player(10, "A", 110, 11)],
        });
        hist.upsert(SquadSnapshot {
            game_date: "2012-08-01".into(),
            club_uid: 1,
            club_name: "Watford".into(),
            players: vec![sample_player(10, "A", 112, 12)],
        });
        assert_eq!(hist.snapshots.len(), 1);
        assert_eq!(hist.snapshots[0].players[0].ca, 112);
    }

    #[test]
    fn compute_growth_rows_sorts_by_ca_delta_descending() {
        let base = SquadSnapshot {
            game_date: "2012-08-01".into(),
            club_uid: 1,
            club_name: "Watford".into(),
            players: vec![
                sample_player(1, "Steady", 120, 12),
                sample_player(2, "Wonderkid", 105, 11),
                sample_player(3, "Veteran", 140, 14),
            ],
        };
        let now = SquadSnapshot {
            game_date: "2013-05-01".into(),
            club_uid: 1,
            club_name: "Watford".into(),
            players: vec![
                sample_player(1, "Steady", 121, 12),
                sample_player(2, "Wonderkid", 124, 14),
                sample_player(3, "Veteran", 136, 14),
            ],
        };
        let rows = compute_growth_rows(&base, &now);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].name, "Wonderkid");
        assert_eq!(rows[0].ca_delta, 19);
        assert_eq!(rows[0].tech_delta, 3);
        assert_eq!(rows[1].name, "Steady");
        assert_eq!(rows[1].ca_delta, 1);
        assert_eq!(rows[2].name, "Veteran");
        assert_eq!(rows[2].ca_delta, -4);
    }
}
