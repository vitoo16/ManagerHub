//! Hardware-accelerated GPUI native 8-axis Attribute Radar Chart (Single & Dual Overlay).
//!
//! Uses `gpui::canvas` + `gpui::PathBuilder` directly (zero WebView/JS/SVG overhead) to render
//! 4 octagonal grid rings, 8 radial spokes, translucent data polygon(s), and vertex markers,
//! paired with a crisp bilingual 8-axis numeric legend.

use super::*;
use crate::live_review::model_key;
use gpui::{PathBuilder, canvas, point};
use managerhub_domain::radar::{RadarProfile, compute_radar};
use std::collections::BTreeMap;
use std::f32::consts::TAU;

/// Builds a live `RadarProfile` for `player` respecting any staged draft edits for that player.
pub(super) fn player_radar_profile(
    roster: &managerhub_fm_live::RosterObservation,
    player: &CandidatePlayer,
    live: &LiveControls,
) -> Option<RadarProfile> {
    let uid = player.uid();
    let ratings = roster.ratings(uid)?;
    let map: BTreeMap<&str, u8> = ratings
        .map(|(def, val)| {
            let cur = live
                .draft_value(uid, def.key(), i32::from(val))
                .clamp(1, 20) as u8;
            (model_key(def.key()), cur)
        })
        .collect();
    let is_gk = roster
        .familiarity(uid)
        .and_then(|iter| iter.max_by_key(|(_, v)| *v))
        .is_some_and(|(def, val)| def.native_code() == "GK" && val >= 15);
    compute_radar(is_gk, |k| map.get(k).copied())
}

fn octagon_points(
    center_x: f32,
    center_y: f32,
    radius: f32,
    ratios: [f32; 8],
) -> [gpui::Point<Pixels>; 8] {
    let mut pts = [point(px(center_x), px(center_y)); 8];
    for (i, slot) in pts.iter_mut().enumerate() {
        // Start straight up (-PI/2) and step clockwise by 45 degrees.
        let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * (TAU / 8.0);
        let r = radius * ratios[i].clamp(0.05, 1.0);
        *slot = point(
            px(center_x + r * angle.cos()),
            px(center_y + r * angle.sin()),
        );
    }
    pts
}

fn paint_radar_canvas(
    primary_scores: [f32; 8],
    compare_scores: Option<[f32; 8]>,
    grid_color: Hsla,
    primary_color: Hsla,
    compare_color: Hsla,
    size_px: f32,
) -> impl IntoElement {
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();
            let bw: f32 = bounds.size.width.into();
            let bh: f32 = bounds.size.height.into();
            let cx_f = ox + bw * 0.5;
            let cy_f = oy + bh * 0.5;
            let radius = (bw.min(bh) * 0.5 - 8.0).max(20.0);

            // 1. Four concentric octagonal guide rings (25%, 50%, 75%, 100%)
            for ring in [0.25_f32, 0.50, 0.75, 1.0] {
                let pts = octagon_points(cx_f, cy_f, radius, [ring; 8]);
                let mut pb = PathBuilder::stroke(px(if ring == 1.0 { 1.25 } else { 0.8 }));
                pb.add_polygon(&pts, true);
                if let Ok(path) = pb.build() {
                    window.paint_path(
                        path,
                        grid_color.opacity(if ring == 1.0 { 0.75 } else { 0.45 }),
                    );
                }
            }

            // 2. Eight radial spokes
            let outer = octagon_points(cx_f, cy_f, radius, [1.0; 8]);
            for pt in outer {
                let mut pb = PathBuilder::stroke(px(0.8));
                pb.move_to(point(px(cx_f), px(cy_f)));
                pb.line_to(pt);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, grid_color.opacity(0.45));
                }
            }

            // 3. Optional comparison polygon (Amber) drawn underneath primary polygon
            if let Some(comp) = compare_scores {
                let ratios = comp.map(|v| (v / 20.0).clamp(0.05, 1.0));
                let pts = octagon_points(cx_f, cy_f, radius, ratios);
                let mut fill_pb = PathBuilder::fill();
                fill_pb.add_polygon(&pts, true);
                if let Ok(path) = fill_pb.build() {
                    window.paint_path(path, compare_color.opacity(0.22));
                }
                let mut stroke_pb = PathBuilder::stroke(px(2.0));
                stroke_pb.add_polygon(&pts, true);
                if let Ok(path) = stroke_pb.build() {
                    window.paint_path(path, compare_color.opacity(0.95));
                }
            }

            // 4. Primary player polygon (Emerald)
            let p_ratios = primary_scores.map(|v| (v / 20.0).clamp(0.05, 1.0));
            let p_pts = octagon_points(cx_f, cy_f, radius, p_ratios);
            let mut fill_pb = PathBuilder::fill();
            fill_pb.add_polygon(&p_pts, true);
            if let Ok(path) = fill_pb.build() {
                window.paint_path(path, primary_color.opacity(0.26));
            }
            let mut stroke_pb = PathBuilder::stroke(px(2.0));
            stroke_pb.add_polygon(&p_pts, true);
            if let Ok(path) = stroke_pb.build() {
                window.paint_path(path, primary_color);
            }
        },
    )
    .w(px(size_px))
    .h(px(size_px))
    .flex_none()
}

impl AppView {
    /// Compact 8-axis Attribute Radar card for Player Overview.
    pub(super) fn live_player_radar_card(
        &self,
        roster: &managerhub_fm_live::RosterObservation,
        player: &CandidatePlayer,
        cx: &App,
    ) -> Option<Div> {
        let profile = player_radar_profile(roster, player, &self.live)?;
        let scores = profile.axes.map(|a| a.score as f32);
        let grid_col = cx.theme().border;
        let primary_col = cx.theme().primary;
        let amber: Hsla = rgb(0xf59e0b).into();

        let axis_grid = div()
            .flex_1()
            .min_w(px(140.))
            .flex()
            .flex_col()
            .gap(px(3.))
            .children(profile.axes.into_iter().map(|axis| {
                let label = self.t(axis.en, axis.vi);
                let high = axis.score >= 14.0;
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(div().text_color(cx.theme().muted_foreground).child(label))
                    .child(
                        div()
                            .font_weight(if high {
                                FontWeight::BOLD
                            } else {
                                FontWeight::SEMIBOLD
                            })
                            .text_color(if high {
                                cx.theme().primary
                            } else {
                                cx.theme().foreground
                            })
                            .child(format!("{:.1}", axis.score)),
                    )
            }));

        Some(
            div()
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
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(if profile.is_goalkeeper {
                                    self.t("GOALKEEPER RADAR (0–20)", "BIỂU ĐỒ THỦ MÔN (0–20)")
                                } else {
                                    self.t("ATTRIBUTE RADAR (0–20)", "BIỂU ĐỒ 8 TRỤC (0–20)")
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .child(paint_radar_canvas(
                            scores,
                            None,
                            grid_col,
                            primary_col,
                            amber,
                            154.0,
                        ))
                        .child(axis_grid),
                ),
        )
    }

    /// Dual-player Overlay Radar card for Player Compare (Player A Emerald vs Player B Amber).
    pub(super) fn live_compare_radar_card(
        &self,
        roster: &managerhub_fm_live::RosterObservation,
        player_a: &CandidatePlayer,
        player_b: &CandidatePlayer,
        cx: &App,
    ) -> Option<Div> {
        let prof_a = player_radar_profile(roster, player_a, &self.live)?;
        let prof_b = player_radar_profile(roster, player_b, &self.live)?;
        let scores_a = prof_a.axes.map(|a| a.score as f32);
        let scores_b = prof_b.axes.map(|a| a.score as f32);
        let grid_col = cx.theme().border;
        let primary_col = cx.theme().primary;
        let amber: Hsla = rgb(0xf59e0b).into();

        let legend = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .text_xs()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().w(px(10.)).h(px(10.)).rounded_full().bg(primary_col))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(player_a.name().to_owned()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().w(px(10.)).h(px(10.)).rounded_full().bg(amber))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(player_b.name().to_owned()),
                    ),
            );

        let table = div()
            .flex_1()
            .min_w(px(220.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .children((0..8).map(|i| {
                let ax_a = prof_a.axes[i];
                let ax_b = prof_b.axes[i];
                let delta = ax_a.score - ax_b.score;
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .py(px(2.))
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
                    .text_xs()
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(ax_a.en, ax_a.vi)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(primary_col)
                                    .child(format!("{:.1}", ax_a.score)),
                            )
                            .child(div().text_color(cx.theme().muted_foreground).child("vs"))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(amber)
                                    .child(format!("{:.1}", ax_b.score)),
                            )
                            .child(
                                div()
                                    .w(px(44.))
                                    .text_right()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if delta > 0.05 {
                                        primary_col
                                    } else if delta < -0.05 {
                                        amber
                                    } else {
                                        cx.theme().muted_foreground
                                    })
                                    .child(format!("{delta:+.1}")),
                            ),
                    )
            }));

        Some(
            div()
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().primary.opacity(0.45))
                .flex()
                .flex_col()
                .gap_3()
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
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().primary)
                                .child(
                                    self.t(
                                        "8-AXIS RADAR COMPARISON",
                                        "SO SÁNH BIỂU ĐỒ RADAR 8 TRỤC",
                                    ),
                                ),
                        )
                        .child(legend),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_4()
                        .child(paint_radar_canvas(
                            scores_a,
                            Some(scores_b),
                            grid_col,
                            primary_col,
                            amber,
                            210.0,
                        ))
                        .child(table),
                ),
        )
    }
}
