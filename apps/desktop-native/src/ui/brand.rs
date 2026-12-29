//! Hardware-accelerated GPU Vector Brand Mark ("Tactical Radar Crest") for ManagerHub.
//!
//! Painted directly with `gpui::canvas` + `gpui::PathBuilder` so the crest stays razor-sharp
//! at 100%, 125%, 150%, and 200% Windows DPI without raster scaling blur.

use gpui::{PathBuilder, canvas, point};
use gpui_kit::{component::ActiveTheme, *};
use std::f32::consts::TAU;

fn shield_polygon(ox: f32, oy: f32, s: f32, w: f32, h: f32) -> Vec<gpui::Point<Pixels>> {
    let cx = ox + 128.0 * s;
    let cy = oy + 128.0 * s;
    let mut pts = vec![
        point(px(cx), px(cy - h * 0.50)),
        point(px(cx + w * 0.48), px(cy - h * 0.36)),
        point(px(cx + w * 0.48), px(cy - h * 0.01)),
    ];
    let p0 = (cx + w * 0.48, cy - h * 0.01);
    let p1 = (cx + w * 0.48, cy + h * 0.25);
    let p2 = (cx + w * 0.25, cy + h * 0.41);
    let p3 = (cx, cy + h * 0.50);
    for i in 1..=12 {
        let t = i as f32 / 12.0;
        let u = 1.0 - t;
        let x =
            u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
        let y =
            u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
        pts.push(point(px(x), px(y)));
    }
    let q0 = (cx, cy + h * 0.50);
    let q1 = (cx - w * 0.25, cy + h * 0.41);
    let q2 = (cx - w * 0.48, cy + h * 0.25);
    let q3 = (cx - w * 0.48, cy - h * 0.01);
    for i in 1..=12 {
        let t = i as f32 / 12.0;
        let u = 1.0 - t;
        let x =
            u * u * u * q0.0 + 3.0 * u * u * t * q1.0 + 3.0 * u * t * t * q2.0 + t * t * t * q3.0;
        let y =
            u * u * u * q0.1 + 3.0 * u * u * t * q1.1 + 3.0 * u * t * t * q2.1 + t * t * t * q3.1;
        pts.push(point(px(x), px(y)));
    }
    pts.push(point(px(cx - w * 0.48), px(cy - h * 0.36)));
    pts
}

fn circle_polygon(cx: f32, cy: f32, r: f32, segs: usize) -> Vec<gpui::Point<Pixels>> {
    (0..segs)
        .map(|i| {
            let a = (i as f32) * TAU / (segs as f32);
            point(px(cx + r * a.cos()), px(cy + r * a.sin()))
        })
        .collect()
}

/// Renders the ManagerHub Tactical Radar Crest at the requested square pixel size.
pub(in crate::ui) fn brand_crest(size_px: f32) -> impl IntoElement {
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();
            let bw: f32 = bounds.size.width.into();
            let bh: f32 = bounds.size.height.into();
            let side = bw.min(bh);
            let s = side / 256.0;
            let dx = ox + (bw - side) * 0.5;
            let dy = oy + (bh - side) * 0.5;
            let pt = |x: f32, y: f32| point(px(dx + x * s), px(dy + y * s));

            // 1. Outer emerald-gold shield border silhouette
            let outer = shield_polygon(dx, dy, s, 196.0 * s, 232.0 * s);
            let mut pb = PathBuilder::fill();
            pb.add_polygon(&outer, true);
            if let Ok(path) = pb.build() {
                window.paint_path(path, Hsla::from(rgb(0x10b981)));
            }

            // Championship-gold lower-right bevel highlight stroke on outer crest
            let mut rim = PathBuilder::stroke(px((4.0 * s).max(1.0)));
            rim.add_polygon(&outer, true);
            if let Ok(path) = rim.build() {
                window.paint_path(path, Hsla::from(rgb(0xeab308)).opacity(0.65));
            }

            // 2. Inner deep carbon-obsidian shield body
            let inner = shield_polygon(dx, dy, s, 170.0 * s, 206.0 * s);
            let mut pb = PathBuilder::fill();
            pb.add_polygon(&inner, true);
            if let Ok(path) = pb.build() {
                window.paint_path(path, Hsla::from(rgb(0x0f141e)));
            }

            // 3. Championship-Gold tactical radar circle
            let ring_pts = circle_polygon(dx + 128.0 * s, dy + 134.0 * s, 35.0 * s, 28);
            let mut pb = PathBuilder::stroke(px((7.0 * s).max(1.2)));
            pb.add_polygon(&ring_pts, true);
            if let Ok(path) = pb.build() {
                window.paint_path(path, Hsla::from(rgb(0xeab308)));
            }

            // 4. Sculptural Signal-Emerald "M" Monogram
            let emerald = Hsla::from(rgb(0x34d399));
            let emerald_deep = Hsla::from(rgb(0x10b981));
            for (poly, col) in [
                (
                    vec![
                        pt(74.0, 106.0),
                        pt(94.0, 124.0),
                        pt(94.0, 180.0),
                        pt(74.0, 168.0),
                    ],
                    emerald_deep,
                ),
                (
                    vec![
                        pt(182.0, 106.0),
                        pt(162.0, 124.0),
                        pt(162.0, 180.0),
                        pt(182.0, 168.0),
                    ],
                    emerald_deep,
                ),
                (
                    vec![
                        pt(74.0, 76.0),
                        pt(97.0, 76.0),
                        pt(128.0, 114.0),
                        pt(159.0, 76.0),
                        pt(182.0, 76.0),
                        pt(182.0, 96.0),
                        pt(128.0, 154.0),
                        pt(74.0, 96.0),
                    ],
                    emerald,
                ),
            ] {
                let mut pb = PathBuilder::fill();
                pb.add_polygon(&poly, true);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, col);
                }
            }

            // 5. Obsidian center cutout + glowing Championship Gold kick-off node
            let cut_pts = circle_polygon(dx + 128.0 * s, dy + 131.0 * s, 14.5 * s, 20);
            let mut pb = PathBuilder::fill();
            pb.add_polygon(&cut_pts, true);
            if let Ok(path) = pb.build() {
                window.paint_path(path, Hsla::from(rgb(0x0d1118)));
            }

            let dot_pts = circle_polygon(dx + 128.0 * s, dy + 131.0 * s, 8.0 * s, 16);
            let mut pb = PathBuilder::fill();
            pb.add_polygon(&dot_pts, true);
            if let Ok(path) = pb.build() {
                window.paint_path(path, Hsla::from(rgb(0xf59e0b)));
            }
        },
    )
    .w(px(size_px))
    .h(px(size_px))
    .flex_none()
}

/// Topbar Brand Lockup: crisp GPU Tactical Crest + Wordmark + live status indicator.
pub(in crate::ui) fn brand_topbar_lockup(is_live_connected: bool, cx: &App) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(7.))
        .child(brand_crest(24.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().foreground)
                        .child("ManagerHub"),
                )
                .child(
                    div()
                        .w(px(6.))
                        .h(px(6.))
                        .rounded_full()
                        .bg(if is_live_connected {
                            cx.theme().primary
                        } else {
                            rgb(0xeab308).into()
                        }),
                ),
        )
}
