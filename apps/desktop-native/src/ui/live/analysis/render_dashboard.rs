//! GPUI rendering for the Live Dashboard — clean Football Database Summary, Quick Search,
//! Pending Edits, and Session Status (zero raw developer diagnostic spam).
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
        let is_editor = roster.mode() == ObservationMode::EditorPreview;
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

        let active_human = roster.human_managers().first();
        let manager_summary = active_human.map_or_else(
            || self.t("Not detected", "Chưa phát hiện").to_owned(),
            |h| match h.club() {
                Some(c) => format!("{} ({})", h.name(), c.club().name()),
                None => h.name().to_owned(),
            },
        );

        div()
            .id("live-dashboard-scroll")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .pb_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.dashboard_finder(observation, cx))
                    .when(is_editor && self.live.total_draft_count() > 0, |panel| {
                        panel.child(self.dashboard_drafts(observation, cx))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_3()
                            .child(kpi_card(
                                cx,
                                self.t("Players", "Cầu thủ"),
                                (d.player.accepted + d.player_staff.accepted).to_string(),
                                format!(
                                    "{} {}",
                                    d.player_staff.accepted,
                                    self.t("player-staff", "kiêm nhân sự")
                                ),
                                true,
                            ))
                            .child(kpi_card(
                                cx,
                                self.t("Clubs", "Câu lạc bộ"),
                                d.clubs_indexed.to_string(),
                                format!("{} {}", d.team.accepted, self.t("teams", "đội bóng")),
                                false,
                            ))
                            .child(kpi_card(
                                cx,
                                self.t("Staff", "Nhân sự"),
                                (d.standalone_staff.accepted + d.player_staff.accepted).to_string(),
                                format!(
                                    "{} {}",
                                    roster.human_managers().len(),
                                    self.t("active manager(s)", "HLV người chơi")
                                ),
                                false,
                            ))
                            .child(kpi_card(
                                cx,
                                self.t("World Database", "Thế giới bóng đá"),
                                format!("{} / {}", d.competition.accepted, d.stadium.accepted),
                                format!(
                                    "{} · {} {}",
                                    self.t("Comps / Stadiums", "Giải đấu / Sân"),
                                    d.nation.accepted,
                                    self.t("nations", "quốc gia")
                                ),
                                false,
                            )),
                    )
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
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(cx.theme().primary)
                                            .child(
                                                self.t("ACTIVE SESSION", "PHIÊN KẾT NỐI FM2013"),
                                            ),
                                    )
                                    .child(property(
                                        self.t("Active Manager", "HLV đang điều khiển").into(),
                                        manager_summary,
                                        cx,
                                    ))
                                    .child(property(
                                        self.t("In-Game Date", "Ngày trong game").into(),
                                        observation.candidate_game_date().to_string(),
                                        cx,
                                    ))
                                    .child(property(
                                        self.t("Game Version", "Phiên bản FM").into(),
                                        format!(
                                            "FM2013 {} (PID {})",
                                            observation.build(),
                                            observation.pid()
                                        ),
                                        cx,
                                    ))
                                    .child(property(
                                        self.t("Mode", "Chế độ").into(),
                                        if is_editor {
                                            format!(
                                                "Live Editor ({} {} · Ctrl+S)",
                                                managerhub_fm_live::writer::VERIFIED_LIVE_FIELD_COUNT,
                                                self.t("verified fields", "trường đã xác minh")
                                            )
                                        } else {
                                            self.t(
                                                "Realism (Public read-only)",
                                                "Công khai (Chỉ đọc)",
                                            )
                                            .to_owned()
                                        },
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
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(cx.theme().primary)
                                            .child(self.t(
                                                "LIVE CAPABILITY STATUS",
                                                "PHẠM VI HỖ TRỢ LIVE",
                                            )),
                                    )
                                    .child(property(
                                        self.t(
                                            "Player Live Editing",
                                            "Chỉnh sửa Cầu thủ trực tiếp",
                                        )
                                        .into(),
                                        self.t(
                                            "Ready (Attributes, Traits, Contracts, Languages, Relations, Bans + Undo)",
                                            "Sẵn sàng (Chỉ số, PPM, Hợp đồng, Ngôn ngữ, Quan hệ, Thẻ phạt + Hoàn tác)",
                                        )
                                        .into(),
                                        cx,
                                    ))
                                    .child(property(
                                        self.t(
                                            "Club, Staff & World Editing",
                                            "Chỉnh sửa CLB, Nhân sự & Thế giới",
                                        )
                                        .into(),
                                        self.t(
                                            "Live Read & Write (Clubs, Staff, Stadiums, Nations & Comps + CAS Undo)",
                                            "Đọc & Ghi Live (CLB, Nhân sự, SVĐ, Quốc gia & Giải đấu + Hoàn tác CAS)",
                                        )
                                        .into(),
                                        cx,
                                    ))
                                    .child(property(
                                        self.t(
                                            "Tactics, Best XI & Scouting",
                                            "Chiến thuật, Best XI & Tuyển trạch",
                                        )
                                        .into(),
                                        self.t(
                                            "Ready (Full analysis)",
                                            "Sẵn sàng (Phân tích đầy đủ)",
                                        )
                                        .into(),
                                        cx,
                                    )),
                            ),
                    ),
            )
    }
}
