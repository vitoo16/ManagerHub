//! GPUI rendering for the Live Dashboard overview and index diagnostics.
use super::super::*;

impl AppView {
    pub(in crate::ui::live) fn live_dashboard(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let d = roster.diagnostics();
        let stop = match roster.stop() {
            ScanStop::SelectedMappingsExhausted => {
                self.t("Selected mappings exhausted", "Đã quét hết vùng được chọn")
            }
            ScanStop::ByteLimit => self.t("Byte limit", "Giới hạn dung lượng"),
            ScanStop::TimeLimit => self.t("Time limit", "Giới hạn thời gian"),
            ScanStop::RecordLimit => self.t("Record limit", "Giới hạn số bản ghi"),
            ScanStop::MatchLimit => self.t("Match limit", "Giới hạn dấu hiệu"),
            ScanStop::QueryFailed => self.t("Memory query stopped", "Truy vấn bộ nhớ bị dừng"),
        };
        let mode_str = if roster.mode() == ObservationMode::EditorPreview {
            self.t("Editor preview", "Xem trước Editor")
        } else {
            self.t("Public data only", "Chỉ dữ liệu công khai")
        };
        let kpi_card = |cx: &App, label: &'static str, value: String, sub: String, accent: bool| {
            div()
                .flex_1()
                .min_w(px(150.))
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(if accent {
                    cx.theme().primary.opacity(0.55)
                } else {
                    cx.theme().border
                })
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if accent {
                            cx.theme().primary
                        } else {
                            cx.theme().foreground
                        })
                        .child(value),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(sub),
                )
        };
        let col_head = |label: &'static str, width: f32| {
            div()
                .flex_none()
                .w(px(width))
                .text_right()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .child(label)
        };
        let col_num = |val: String, width: f32, bold: bool| {
            div()
                .flex_none()
                .w(px(width))
                .text_right()
                .text_sm()
                .font_weight(if bold {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .child(val)
        };
        let families = [
            (self.t("Player", "Cầu thủ"), d.player),
            (
                self.t("PlayerStaff (Dual)", "Cầu thủ kiêm Nhân sự"),
                d.player_staff,
            ),
            (
                self.t("Standalone Staff", "Nhân sự độc lập"),
                d.standalone_staff,
            ),
            (self.t("Team", "Đội bóng"), d.team),
            (self.t("Stadium", "Sân vận động"), d.stadium),
            (self.t("Nation", "Quốc gia"), d.nation),
            (self.t("Competition", "Giải đấu"), d.competition),
        ];
        let mut diag_table = div()
            .flex()
            .flex_col()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar)
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .bg(cx.theme().muted)
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t("Category", "Nhóm dữ liệu")),
                    )
                    .child(col_head(self.t("Accepted", "Chấp nhận"), 86.))
                    .child(col_head(self.t("Seen", "Đã thấy"), 86.))
                    .child(col_head(self.t("Duplicates", "Trùng"), 76.))
                    .child(col_head(self.t("Rejected", "Bị loại"), 76.)),
            );
        for (idx, (label, f)) in families.into_iter().enumerate() {
            let row_bg = if idx % 2 == 1 {
                cx.theme().muted.opacity(0.45)
            } else {
                Hsla::transparent_black()
            };
            let acc = if f.limit_reached {
                format!("{} (MAX)", f.accepted)
            } else {
                f.accepted.to_string()
            };
            diag_table = diag_table.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.55))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(label),
                    )
                    .child(col_num(acc, 86., true))
                    .child(col_num(f.encountered.to_string(), 86., false))
                    .child(col_num(f.duplicates.to_string(), 76., false))
                    .child(col_num(f.rejected.to_string(), 76., false)),
            );
        }
        div()
            .id("live-dashboard-scroll")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .pb_3()
            .child(div().flex().flex_col().gap_3()
            .child(self.dashboard_finder(observation, cx))
            .when(roster.mode() == ObservationMode::EditorPreview && self.live.total_draft_count() > 0,
                |panel| panel.child(self.dashboard_drafts(observation, cx)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(kpi_card(cx,
                        self.t("People", "Cầu thủ và nhân sự"),
                        d.unique_persons().to_string(),
                        format!(
                            "{} {} · {} {}",
                            d.player.accepted, self.t("players", "cầu thủ"), d.player_staff.accepted, self.t("dual roles", "kiêm nhân sự")
                        ),
                        true,
                    ))
                    .child(kpi_card(cx,
                        self.t("Linked Clubs", "CLB liên kết"),
                        d.clubs_indexed.to_string(),
                        format!(
                            "{} {}",
                            d.clubs_conflicted,
                            self.t("conflicts", "mâu thuẫn")
                        ),
                        false,
                    ))
                    .child(kpi_card(cx,
                        self.t("Teams", "Đội bóng"),
                        d.team.accepted.to_string(),
                        format!(
                            "{} {}",
                            d.competition.accepted,
                            self.t("competitions", "giải đấu")
                        ),
                        false,
                    ))
                    .child(kpi_card(cx,
                        self.t("Stadiums", "Sân vận động"),
                        d.stadium.accepted.to_string(),
                        format!("{} {}", d.nation.accepted, self.t("nations", "quốc gia")),
                        false,
                    )),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                "Index coverage by category",
                "Phạm vi dữ liệu theo nhóm",
            )))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!(
                "{:.1} MiB · {stop} · {} {} · {} {} · {} {} · {} {}",
                roster.attempted_bytes() as f64 / 1_048_576.,
                roster.matches(), self.t("matches", "dấu hiệu"),
                roster.rejected(), self.t("rejected", "bị loại"),
                roster.duplicate_records(), self.t("duplicates", "bản ghi trùng"),
                roster.read_faults(), self.t("read errors", "lỗi đọc"),
            )))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Checks every 5 seconds. The snapshot expires in 2 minutes. Reloads with the same save marker can be missed.",
                "Kiểm tra mỗi 5 giây. Dữ liệu hết hạn sau 2 phút. Có thể bỏ sót lần tải lại nếu dấu hiệu nhận diện save giữ nguyên.",
            )))
            .child(div().text_sm().child(format!(
                "{} {} · {} {} · {} {} · {} {}",
                d.standalone_staff.accepted + d.player_staff.accepted, self.t("staff", "nhân sự"),
                roster.teams().len(), self.t("teams", "đội bóng"),
                roster.stadiums().len(), self.t("stadiums", "sân vận động"),
                roster.competitions().len(), self.t("competitions", "giải đấu"),
            )))
            .child(diag_table)
            .child(
                div()
                    .flex()
                    .when(!compact, |row| row.items_start())
                    .when(compact, |row| row.flex_col())
                    .gap_3()
                    .child(
                        div()
                            .when(!compact, |card| card.flex_1())
                            .min_w_0()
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
                                    .pb_1()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.t("Live Session", "Phiên trực tiếp")),
                            )
                            .child(property(
                                self.t("PID / Build / Date", "PID / Phiên bản / Ngày").into(),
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
                                if roster.mode() == ObservationMode::EditorPreview {
                                    self.t(
                                        "Reviewed Ctrl+S apply (FM Save Game persists)",
                                        "Xác nhận Ctrl+S (FM tự lưu qua Save Game)",
                                    )
                                } else {
                                    self.t("Disabled in Public mode", "Đã khóa ở chế độ Công khai")
                                }
                                .into(),
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .when(!compact, |card| card.flex_1())
                            .min_w_0()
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
                                    .pb_1()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(
                                        self.t("Relationship Integrity", "Tính toàn vẹn liên kết"),
                                    ),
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
                                    "Unresolved Comp nations / missing targets",
                                    "Giải đấu không quốc gia / thiếu mục tiêu",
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
                                    "Teams outside player-linked ClubIndex",
                                    "Đội ngoài tập CLB liên kết cầu thủ",
                                )
                                .into(),
                                d.team_club_targets_missing.to_string(),
                                cx,
                            )),
                    ),
            ))
    }
}
