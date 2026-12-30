//! Staff & Coaching Audit sub-tab: 9-department live FM2013 coaching/scouting/medical
//! star audit with weak-department alerts and 1-click live Staff Editor links.

use super::super::*;
use super::analysis::ClubAssistantReport;

impl AppView {
    pub(super) fn render_assistant_staff(
        &self,
        report: &ClubAssistantReport,
        cx: &mut Context<Self>,
    ) -> Div {
        let sky = crate::theme::sky_accent(self.dark);
        let amber = crate::theme::amber_accent(self.dark);
        let mut dept_grid = div().flex().flex_col().gap_2();
        for (row_idx, chunk) in report.staff_departments.chunks(3).enumerate() {
            let mut row = div().flex().flex_wrap().gap_2();
            for (col_idx, dept) in chunk.iter().enumerate() {
                let dept_idx = row_idx * 3 + col_idx;
                let ratio = f32::from(dept.peak_rating.min(20)) / 20.0;
                let bar_color: Hsla = if dept.peak_rating >= 16 {
                    cx.theme().primary
                } else if dept.peak_rating >= 13 {
                    sky
                } else {
                    amber
                };
                let stars = format!("{:.1} ★", f32::from(dept.stars_x10) / 10.0);
                let spec_uid = dept.specialist_uid;

                row = row.child(
                    div()
                        .flex_1()
                        .min_w(px(260.))
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(if dept.weak {
                            amber.opacity(0.45)
                        } else {
                            cx.theme().border
                        })
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(self.t(dept.label_en, dept.label_vi)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(bar_color)
                                        .child(format!("{}/20 · {stars}", dept.peak_rating)),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(6.))
                                .rounded_full()
                                .bg(cx.theme().muted)
                                .overflow_hidden()
                                .child(div().h_full().w(relative(ratio)).bg(bar_color)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(dept.specialist_name.clone().unwrap_or_else(|| {
                                            self.t("No staff", "Chưa có nhân sự").to_owned()
                                        })),
                                )
                                .when_some(spec_uid, |r, uid| {
                                    r.child(
                                        Button::new(("asst-dept-edit", dept_idx))
                                            .xsmall()
                                            .ghost()
                                            .label(if dept.weak {
                                                self.t("Boost / Edit", "Nâng / Sửa")
                                            } else {
                                                self.t("Edit", "Sửa")
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.live.open_staff(uid);
                                                cx.notify();
                                            })),
                                    )
                                }),
                        ),
                );
            }
            dept_grid = dept_grid.child(row);
        }

        let mut staff_table = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .pb_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!(
                                "{} ({})",
                                self.t(
                                    "Club Coaching & Backroom Staff",
                                    "Ban huấn luyện & Nhân sự CLB"
                                ),
                                report.club_staff.len()
                            )),
                    )
                    .child(
                        Button::new("asst-browse-all-staff")
                            .xsmall()
                            .outline()
                            .label(self.t("Browse All Staff ↗", "Duyệt toàn bộ Nhân sự ↗"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.object = LiveObject::Staff;
                                cx.notify();
                            })),
                    ),
            );

        if report.club_staff.is_empty() {
            staff_table = staff_table.child(
                div()
                    .py_2()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No staff with non-playing ratings linked to this club.",
                        "Chưa có nhân sự nào có chỉ số huấn luyện gắn với CLB này.",
                    )),
            );
        } else {
            for s in &report.club_staff {
                let uid = s.uid;
                staff_table = staff_table.child(
                    div()
                        .py(px(4.))
                        .border_t_1()
                        .border_color(cx.theme().border.opacity(0.5))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(160.))
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(if s.is_human {
                                    format!("{} ({})", s.name, self.t("You", "Bạn"))
                                } else {
                                    s.name.clone()
                                }),
                        )
                        .child(
                            div()
                                .w(px(190.))
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{}: {}/20",
                                    self.t(s.best_dept_en, s.best_dept_vi),
                                    s.best_score
                                )),
                        )
                        .child(div().w(px(85.)).child(format!(
                            "CA {}/{}",
                            s.ca.map_or_else(|| "—".into(), |c| c.to_string()),
                            s.pa.map_or_else(|| "—".into(), |p| p.to_string())
                        )))
                        .child(
                            Button::new(("asst-staff-edit", uid as usize))
                                .xsmall()
                                .outline()
                                .label(self.t("Edit Staff", "Sửa nhân sự"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_staff(uid);
                                    cx.notify();
                                })),
                        ),
                );
            }
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(dept_grid)
            .child(staff_table)
    }
}
