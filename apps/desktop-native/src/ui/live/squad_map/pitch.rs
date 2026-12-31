//! Hardware-accelerated GPU Interactive Football Pitch Map (`gpui::canvas` + `PathBuilder`).
//!
//! Draws a crisp, authentic football pitch (alternating mowed turf stripes, touchlines,
//! halfway line, circular center circle + spot, top & bottom penalty boxes, 6-yard boxes,
//! penalty spots, penalty arcs, and corner arcs) with 11 clickable tactical player pins
//! showing Position Disc, Depth Count Bubble, Starter Name + CA, and Rotation preview.

use super::{short_surname, status_accent, status_badge_text};
use crate::ui::AppView;
use gpui_kit::StyledImage;
use gpui_kit::component::ActiveTheme;
use gpui_kit::gpui::{
    Context, Div, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, PathBuilder,
    Pixels, SharedString, Stateful, StatefulInteractiveElement, Styled, canvas, div, point, px,
    rgb,
};
use managerhub_domain::tactical_depth::{
    DepthStatus, PitchRow, SlotDepthReport, TacticalDepthReport,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

fn paint_rect_fill(
    window: &mut gpui_kit::gpui::Window,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: Hsla,
) {
    let pts = [
        point(px(x), px(y)),
        point(px(x + w), px(y)),
        point(px(x + w), px(y + h)),
        point(px(x), px(y + h)),
    ];
    let mut pb = PathBuilder::fill();
    pb.add_polygon(&pts, true);
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn paint_rect_stroke(
    window: &mut gpui_kit::gpui::Window,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    stroke: f32,
    color: Hsla,
) {
    let pts = [
        point(px(x), px(y)),
        point(px(x + w), px(y)),
        point(px(x + w), px(y + h)),
        point(px(x), px(y + h)),
    ];
    let mut pb = PathBuilder::stroke(px(stroke));
    pb.add_polygon(&pts, true);
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn paint_arc_stroke(
    window: &mut gpui_kit::gpui::Window,
    center: (f32, f32),
    radius: f32,
    angles: (f32, f32),
    segments: usize,
    stroke: f32,
    color: Hsla,
) {
    if segments == 0 {
        return;
    }
    let (cx, cy) = center;
    let (start_angle, end_angle) = angles;
    let mut pb = PathBuilder::stroke(px(stroke));
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let a = start_angle + (end_angle - start_angle) * t;
        let pt = point(px(cx + radius * a.cos()), px(cy + radius * a.sin()));
        if i == 0 {
            pb.move_to(pt);
        } else {
            pb.line_to(pt);
        }
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn paint_dot(window: &mut gpui_kit::gpui::Window, cx: f32, cy: f32, radius: f32, color: Hsla) {
    let mut pts = Vec::with_capacity(12);
    for i in 0..12 {
        let a = (i as f32 / 12.0) * TAU;
        pts.push(point(px(cx + radius * a.cos()), px(cy + radius * a.sin())));
    }
    let mut pb = PathBuilder::fill();
    pb.add_polygon(&pts, true);
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn football_pitch_canvas(dark: bool) -> impl IntoElement {
    let grass_a: Hsla = rgb(if dark { 0x0e3422 } else { 0x155736 }).into();
    let grass_b: Hsla = rgb(if dark { 0x123e28 } else { 0x19643f }).into();
    let chalk: Hsla = rgb(0xffffff).opacity(if dark { 0.28 } else { 0.38 }).into();

    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();
            let bw: f32 = bounds.size.width.into();
            let bh: f32 = bounds.size.height.into();
            if bw < 60.0 || bh < 60.0 {
                return;
            }

            // 1. Alternating mowed grass turf stripes (8 bands)
            let stripes = 8usize;
            let stripe_h = bh / stripes as f32;
            for i in 0..stripes {
                let col = if i % 2 == 0 { grass_a } else { grass_b };
                paint_rect_fill(
                    window,
                    ox,
                    oy + i as f32 * stripe_h,
                    bw,
                    stripe_h + 0.5,
                    col,
                );
            }

            // 2. Outer touchlines & goal lines
            let pad = 12.0;
            let fx = ox + pad;
            let fy = oy + pad;
            let fw = (bw - pad * 2.0).max(20.0);
            let fh = (bh - pad * 2.0).max(20.0);
            let mid_x = fx + fw * 0.5;
            let mid_y = fy + fh * 0.5;
            paint_rect_stroke(window, fx, fy, fw, fh, 1.5, chalk);

            // 3. Halfway line + Center Circle + Kick-off spot
            let mut half = PathBuilder::stroke(px(1.5));
            half.move_to(point(px(fx), px(mid_y)));
            half.line_to(point(px(fx + fw), px(mid_y)));
            if let Ok(path) = half.build() {
                window.paint_path(path, chalk);
            }
            let center_r = (fw.min(fh) * 0.14).clamp(28.0, 56.0);
            paint_arc_stroke(window, (mid_x, mid_y), center_r, (0.0, TAU), 40, 1.5, chalk);
            paint_dot(window, mid_x, mid_y, 3.0, chalk);

            // 4. Penalty areas, 6-yard boxes, penalty spots, and penalty arcs (top & bottom)
            let pen_w = fw * 0.56;
            let pen_h = fh * 0.155;
            let six_w = fw * 0.26;
            let six_h = fh * 0.058;
            let spot_offset = fh * 0.11;
            let arc_r = center_r * 0.78;

            // Top (Attacking end)
            paint_rect_stroke(window, mid_x - pen_w * 0.5, fy, pen_w, pen_h, 1.5, chalk);
            paint_rect_stroke(window, mid_x - six_w * 0.5, fy, six_w, six_h, 1.25, chalk);
            paint_dot(window, mid_x, fy + spot_offset, 2.5, chalk);
            paint_arc_stroke(
                window,
                (mid_x, fy + spot_offset),
                arc_r,
                (0.56, PI - 0.56),
                18,
                1.35,
                chalk,
            );

            // Bottom (Own GK end)
            paint_rect_stroke(
                window,
                mid_x - pen_w * 0.5,
                fy + fh - pen_h,
                pen_w,
                pen_h,
                1.5,
                chalk,
            );
            paint_rect_stroke(
                window,
                mid_x - six_w * 0.5,
                fy + fh - six_h,
                six_w,
                six_h,
                1.25,
                chalk,
            );
            paint_dot(window, mid_x, fy + fh - spot_offset, 2.5, chalk);
            paint_arc_stroke(
                window,
                (mid_x, fy + fh - spot_offset),
                arc_r,
                (PI + 0.56, TAU - 0.56),
                18,
                1.35,
                chalk,
            );

            // 5. Four corner arcs
            let cr = 10.0;
            paint_arc_stroke(window, (fx, fy), cr, (0.0, FRAC_PI_2), 8, 1.25, chalk);
            paint_arc_stroke(window, (fx + fw, fy), cr, (FRAC_PI_2, PI), 8, 1.25, chalk);
            paint_arc_stroke(
                window,
                (fx + fw, fy + fh),
                cr,
                (PI, PI + FRAC_PI_2),
                8,
                1.25,
                chalk,
            );
            paint_arc_stroke(
                window,
                (fx, fy + fh),
                cr,
                (PI + FRAC_PI_2, TAU),
                8,
                1.25,
                chalk,
            );
        },
    )
    .size_full()
}

impl AppView {
    pub(super) fn render_tactical_pitch(
        &self,
        club_uid: u32,
        report: &TacticalDepthReport,
        active_slot_id: &str,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut rows_overlay = div()
            .relative()
            .w_full()
            .min_h(px(470.))
            .px_3()
            .py_3()
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(6.));

        for row in PitchRow::ALL {
            let mut row_slots: Vec<&SlotDepthReport> =
                report.slots.iter().filter(|s| s.spec.row == row).collect();
            if row_slots.is_empty() {
                continue;
            }
            row_slots.sort_by_key(|s| s.spec.col_order);

            let pin_w = match row_slots.len() {
                5 => px(92.),
                4 => px(108.),
                3 => px(130.),
                2 => px(152.),
                _ => px(164.),
            };

            let mut band = div()
                .w_full()
                .flex()
                .items_center()
                .justify_around()
                .gap(px(6.));

            for slot in row_slots {
                band = band.child(self.render_pitch_player_pin(
                    club_uid,
                    slot,
                    slot.spec.slot_id == active_slot_id,
                    pin_w,
                    is_editor,
                    cx,
                ));
            }
            rows_overlay = rows_overlay.child(band);
        }

        let legend_item = |status: DepthStatus, this: &AppView| {
            let acc = status_accent(status, this.dark);
            let (icon, label) = status_badge_text(status, this.vi());
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .w(px(16.))
                        .h(px(16.))
                        .rounded_full()
                        .bg(acc.opacity(0.22))
                        .border_1()
                        .border_color(acc)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(9.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(acc)
                        .child(icon),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(label),
                )
        };

        let pitch_surface = div()
            .relative()
            .w_full()
            .rounded(px(14.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(0x22c55e).opacity(if self.dark { 0.35 } else { 0.45 }))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(football_pitch_canvas(self.dark)),
            )
            .child(rows_overlay);

        div()
            .flex_1()
            .min_w(px(470.))
            .max_w(px(620.))
            .flex()
            .flex_col()
            .gap_2()
            .child(pitch_surface)
            .child(
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(cx.theme().muted.opacity(0.5))
                    .border_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(legend_item(DepthStatus::Optimal, self))
                    .child(legend_item(DepthStatus::Shortage, self))
                    .child(legend_item(DepthStatus::QualityGap, self))
                    .child(legend_item(DepthStatus::Surplus, self)),
            )
    }

    fn render_pitch_player_pin(
        &self,
        club_uid: u32,
        slot: &SlotDepthReport,
        selected: bool,
        pin_w: Pixels,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let accent = status_accent(slot.status, true);
        let (icon, _) = status_badge_text(slot.status, self.vi());
        let slot_id = slot.spec.slot_id;
        let is_pinned = slot.starter.as_ref().is_some_and(|st| st.is_pinned_starter);

        let starter_name = slot.starter.as_ref().map_or_else(
            || self.t("Empty", "Trống").to_owned(),
            |st| short_surname(&st.name),
        );
        let starter_metric = slot.starter.as_ref().map_or_else(
            || "—".to_owned(),
            |st| {
                if is_editor {
                    st.ca
                        .map_or_else(|| format!("F{}", st.familiarity), |c| c.to_string())
                } else {
                    format!("F{}", st.familiarity)
                }
            },
        );

        let rotation_line = if let Some(rot) = &slot.rotation {
            let extra = slot.candidates.len().saturating_sub(2);
            let name = short_surname(&rot.name);
            if extra > 0 {
                format!("↻ {name} +{extra}")
            } else {
                format!("↻ {name}")
            }
        } else {
            self.t("No backup", "Thiếu dự bị").to_owned()
        };
        let rot_color: Hsla = if slot.rotation.is_some() {
            rgb(0xd1fae5).opacity(0.82).into()
        } else {
            rgb(0xfda4af).into()
        };

        // Jersey Position Disc (or starter Facepack portrait when installed) + Floating Headcount Badge
        let starter_face = slot
            .starter
            .as_ref()
            .and_then(|st| self.assets_pack.index.faces.get(&st.uid))
            .cloned();
        let disc_inner = if let Some(face_path) = starter_face {
            div()
                .w(px(32.))
                .h(px(32.))
                .rounded_full()
                .overflow_hidden()
                .bg(Hsla::from(rgb(0x07150e)))
                .border_2()
                .border_color(if selected {
                    rgb(0xffffff).into()
                } else {
                    accent
                })
                .shadow_sm()
                .child(
                    gpui_kit::gpui::img(face_path)
                        .size_full()
                        .rounded_full()
                        .object_fit(gpui_kit::gpui::ObjectFit::Cover),
                )
        } else {
            div()
                .w(px(30.))
                .h(px(30.))
                .rounded_full()
                .bg(if selected {
                    accent
                } else {
                    Hsla::from(rgb(0x07150e)).opacity(0.90)
                })
                .border_2()
                .border_color(if selected {
                    rgb(0xffffff).into()
                } else {
                    accent
                })
                .shadow_sm()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(10.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(if selected { 0x04130c } else { 0xf8fafc }))
                        .child(slot.spec.short_label),
                )
        };
        let jersey_disc = div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .child(disc_inner)
            // Floating Depth Count Bubble (e.g. "✓2", "✕1", "+4")
            .child(
                div()
                    .px(px(4.))
                    .py(px(0.5))
                    .ml(px(-7.))
                    .mt(px(-19.))
                    .rounded_full()
                    .bg(accent)
                    .border_1()
                    .border_color(rgb(0x06150e))
                    .text_size(px(9.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0x04130c))
                    .child(format!("{icon}{}", slot.first_team_count)),
            );

        // Sleek Translucent Name Plate directly under Jersey Disc
        let name_plate = div()
            .w_full()
            .px(px(5.))
            .py(px(2.))
            .rounded(px(6.))
            .bg(Hsla::from(rgb(if selected { 0x091a28 } else { 0x07130d })).opacity(0.88))
            .border_1()
            .border_color(if selected {
                rgb(0xffffff).into()
            } else {
                accent.opacity(0.65)
            })
            .flex()
            .flex_col()
            .items_center()
            .gap(px(1.))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(3.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xf8fafc))
                            .child(if is_pinned {
                                format!("● {starter_name}")
                            } else {
                                starter_name
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px(px(4.))
                            .rounded(px(4.))
                            .bg(accent.opacity(0.22))
                            .text_size(px(9.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(accent)
                            .child(starter_metric),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_size(px(9.5))
                    .text_color(rot_color)
                    .child(rotation_line),
            );

        div()
            .id(SharedString::from(format!(
                "pitch-pin-{club_uid}-{slot_id}"
            )))
            .w(pin_w)
            .cursor_pointer()
            .hover(|s| s.opacity(0.95))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.live
                    .squad_map
                    .selected_slots
                    .insert(club_uid, slot_id.to_owned());
                cx.notify();
            }))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(3.))
            .child(jersey_disc)
            .child(name_plate)
    }
}
