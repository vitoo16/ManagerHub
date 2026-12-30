//! Interactive Green Football Pitch Canvas rendering all 11 tactical formation slots
//! with Starter, Rotation, Headcount, and Depth Health badges.

use super::{short_surname, status_accent, status_badge_text};
use crate::ui::AppView;
use gpui_kit::component::ActiveTheme;
use gpui_kit::gpui::{
    Context, Div, FontWeight, Hsla, InteractiveElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use gpui_kit::prelude::FluentBuilder;
use managerhub_domain::tactical_depth::{
    DepthStatus, PitchRow, SlotDepthReport, TacticalDepthReport,
};

impl AppView {
    pub(super) fn render_tactical_pitch(
        &self,
        club_uid: u32,
        report: &TacticalDepthReport,
        active_slot_id: &str,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let pitch_bg: Hsla = rgb(if self.dark { 0x0e2f1f } else { 0x165535 }).into();
        let stripe_bg: Hsla = rgb(if self.dark { 0x113825 } else { 0x1a613d }).into();
        let chalk: Hsla = rgb(0xffffff).opacity(0.22).into();

        // Group formation slots by PitchRow (Attack top -> Goalkeeper bottom), sorted left-to-right.
        let mut pitch_bands = div()
            .w_full()
            .p_3()
            .rounded(px(12.))
            .bg(pitch_bg)
            .border_1()
            .border_color(chalk)
            .flex()
            .flex_col()
            .gap(px(10.));

        let mut visible_band_idx = 0usize;
        for row in PitchRow::ALL {
            let mut row_slots: Vec<&SlotDepthReport> =
                report.slots.iter().filter(|s| s.spec.row == row).collect();
            if row_slots.is_empty() {
                continue;
            }
            row_slots.sort_by_key(|s| s.spec.col_order);

            let is_striped = visible_band_idx % 2 == 1;
            let show_halfway =
                matches!(row, PitchRow::Midfield | PitchRow::DefensiveMid) && visible_band_idx == 2;
            let show_box_top = row == PitchRow::Attack;
            let show_box_bottom = row == PitchRow::Goalkeeper;
            visible_band_idx += 1;

            let card_w = match row_slots.len() {
                5 => px(92.),
                4 => px(108.),
                3 => px(132.),
                2 => px(160.),
                _ => px(176.),
            };

            let mut band = div()
                .w_full()
                .px_2()
                .py(px(8.))
                .rounded(px(8.))
                .when(is_striped, |b| b.bg(stripe_bg.opacity(0.55)))
                .when(show_halfway, |b| b.border_b_1().border_color(chalk))
                .when(show_box_top, |b| {
                    b.border_1().border_color(chalk.opacity(0.75))
                })
                .when(show_box_bottom, |b| {
                    b.border_1().border_color(chalk.opacity(0.75))
                })
                .flex()
                .items_center()
                .justify_around()
                .gap(px(6.));

            for slot in row_slots {
                band = band.child(self.render_pitch_slot_card(
                    club_uid,
                    slot,
                    slot.spec.slot_id == active_slot_id,
                    card_w,
                    is_editor,
                    cx,
                ));
            }
            pitch_bands = pitch_bands.child(band);
        }

        let legend_item = |status: DepthStatus, cx: &AppView| {
            let acc = status_accent(status, cx.dark);
            let (icon, label) = status_badge_text(status, cx.vi());
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .px(px(5.))
                        .py(px(1.))
                        .rounded_full()
                        .bg(acc.opacity(0.20))
                        .text_size(px(10.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(acc)
                        .child(icon),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(0xd1fae5).opacity(0.85))
                        .child(label),
                )
        };

        div()
            .flex_1()
            .min_w(px(460.))
            .max_w(px(610.))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                pitch_bands.child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(chalk)
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(legend_item(DepthStatus::Optimal, self))
                        .child(legend_item(DepthStatus::Shortage, self))
                        .child(legend_item(DepthStatus::QualityGap, self))
                        .child(legend_item(DepthStatus::Surplus, self)),
                ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Click any position card on the pitch to inspect full depth ranking, rotation cover, and recruitment criteria.",
                        "Bấm vào bất kỳ vị trí nào trên sân để xem xếp hạng năng lực, người xoay tua và đề xuất thừa/thiếu chi tiết.",
                    )),
            )
    }

    fn render_pitch_slot_card(
        &self,
        club_uid: u32,
        slot: &SlotDepthReport,
        selected: bool,
        card_w: gpui_kit::gpui::Pixels,
        is_editor: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::gpui::Stateful<Div> {
        let accent = status_accent(slot.status, true); // always dark emerald pitch backdrop -> use high-luminance dark accents!
        let (icon, _) = status_badge_text(slot.status, self.vi());
        let slot_id = slot.spec.slot_id;
        let card_bg: Hsla = if selected {
            Hsla::from(rgb(0x0b1622)).opacity(0.95)
        } else {
            Hsla::from(rgb(0x08130e)).opacity(0.86)
        };
        let border_col: Hsla = if selected {
            rgb(0xffffff).into()
        } else {
            accent.opacity(0.72)
        };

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
        let is_pinned = slot.starter.as_ref().is_some_and(|st| st.is_pinned_starter);

        let rotation_line = if let Some(rot) = &slot.rotation {
            let extra = slot.candidates.len().saturating_sub(2);
            let name = short_surname(&rot.name);
            if extra > 0 {
                format!("↻ {name} +{extra}")
            } else {
                format!("↻ {name}")
            }
        } else {
            self.t("No backup", "Chưa có dự bị").to_owned()
        };
        let rot_color: Hsla = if slot.rotation.is_some() {
            rgb(0x94b8a4).into()
        } else {
            crate::theme::rose_accent(true)
        };

        let count_pill = format!("{icon} {}/{}", slot.first_team_count, slot.ideal_min);

        div()
            .id(SharedString::from(format!(
                "pitch-slot-{club_uid}-{slot_id}"
            )))
            .w(card_w)
            .px(px(7.))
            .py(px(6.))
            .rounded(px(9.))
            .cursor_pointer()
            .bg(card_bg)
            .border_1()
            .border_color(border_col)
            .when(selected, |el| el.shadow_sm())
            .hover(|s| {
                s.border_color(rgb(0xffffff))
                    .bg(Hsla::from(rgb(0x0f1f18)).opacity(0.96))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.live
                    .squad_map
                    .selected_slots
                    .insert(club_uid, slot_id.to_owned());
                cx.notify();
            }))
            .flex()
            .flex_col()
            .gap(px(3.))
            // Row 1: Position code + Depth count badge
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if selected {
                                rgb(0xffffff).into()
                            } else {
                                accent
                            })
                            .child(if is_pinned {
                                format!("{} ●", slot.spec.short_label)
                            } else {
                                slot.spec.short_label.to_owned()
                            }),
                    )
                    .child(
                        div()
                            .px(px(4.))
                            .py(px(0.5))
                            .rounded_full()
                            .bg(accent.opacity(0.22))
                            .text_size(px(9.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(accent)
                            .child(count_pill),
                    ),
            )
            // Row 2: Starter name + CA badge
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
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xf8fafc))
                            .child(starter_name),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px(px(4.))
                            .py(px(0.5))
                            .rounded(px(4.))
                            .bg(Hsla::from(rgb(0xffffff)).opacity(0.12))
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xe2e8f0))
                            .child(starter_metric),
                    ),
            )
            // Row 3: Rotation preview
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_size(px(10.))
                    .text_color(rot_color)
                    .child(rotation_line),
            )
    }
}
