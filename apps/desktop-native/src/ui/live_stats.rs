//! Live statistics layout controls. Never materializes placeholder season rows.
use super::*;
use managerhub_save_session::live_stats::{
    self as catalogue, ColumnsDraft, Layouts, MAX_COLUMNS, StatKind,
};

pub(super) struct StatsControls {
    pub(super) search: Entity<InputState>,
    pub(super) request: bool,
    stored: Option<Option<Layouts>>,
    failed: bool,
    edit: Option<ColumnsDraft>,
}

impl StatsControls {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        Self {
            search: cx.new(|cx| InputState::new(window, cx).placeholder("Metric / Chỉ số")),
            request: false,
            stored: None,
            failed: false,
            edit: None,
        }
    }
    pub(super) fn cancel(&mut self) {
        self.edit = None;
    }
    pub(super) fn failed(&mut self) {
        self.stored = None;
        self.failed = true;
        self.cancel();
    }
    pub(super) fn accept(&mut self, value: Option<Layouts>) {
        self.stored = Some(value);
        self.failed = false;
        self.cancel();
    }
    pub(super) fn effective(&self) -> Layouts {
        self.stored
            .as_ref()
            .and_then(|v| v.as_ref())
            .cloned()
            .unwrap_or_default()
    }
}

impl AppView {
    pub(super) fn ensure_live_layouts(&mut self, cx: &mut Context<Self>) {
        if !self.busy && self.live.stats.stored.is_none() && !self.live.stats.failed {
            self.start(Request::ReadLiveStatsLayouts, cx);
        }
    }

    fn apply_live_layout(&mut self, kind: StatKind, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(expected) = self.live.stats.stored.clone() else {
            return;
        };
        let Some(draft) = self.live.stats.edit.as_ref().filter(|d| d.kind() == kind) else {
            return;
        };
        let Ok(value) = draft.clone().apply(self.live.stats.effective()) else {
            return;
        };
        self.start(Request::WriteLiveStatsLayouts { expected, value }, cx);
    }

    fn live_stats_preview(&self, kind: StatKind, columns: &[catalogue::Metric], cx: &App) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .border_1()
            .border_color(cx.theme().border)
            .rounded_md()
            .child(
                div()
                    .id("live-stat-header-preview")
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .children(
                        columns
                            .iter()
                            .filter_map(|metric| catalogue::spec(kind, *metric))
                            .map(|spec| {
                                div()
                                    .flex_1()
                                    .min_w(px(108.))
                                    .p_2()
                                    .border_r_1()
                                    .border_b_1()
                                    .border_color(cx.theme().border)
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_sm()
                                            .child(spec.label(self.vi())),
                                    )
                                    .when(!spec.unit(self.vi()).is_empty(), |e| {
                                        e.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(spec.unit(self.vi())),
                                        )
                                    })
                            }),
                    ),
            )
            .child(
                div()
                    .p_3()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Club, staff & stadium match tables are not yet decoded from FM2013 live memory — preview shows configured columns only.",
                        "Bảng thống kê trận theo mùa cho CLB, Nhân sự & Sân vận động chưa được giải mã từ bộ nhớ FM2013 — chỉ xem trước tiêu đề cột.",
                    )),
            )
    }

    pub(super) fn live_season_stats(&self, kind: StatKind, cx: &mut Context<Self>) -> Div {
        let state = &self.live.stats;
        let effective = state.effective();
        let draft = state.edit.as_ref().filter(|d| d.kind() == kind);
        let columns = match draft {
            Some(d) => d.columns(),
            None => effective.columns(kind),
        };
        let mut panel = div().flex().flex_col().gap_3()
            .child(div().flex().flex_wrap().items_center().justify_between().gap_2()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Season statistics", "Thống kê mùa giải")))
                .child(Button::new("live-stats-customize").small().outline()
                    .label(self.t("Customize columns", "Tùy chỉnh chỉ số"))
                    .disabled(self.busy || state.stored.is_none() || draft.is_some())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if !this.busy && this.live.stats.stored.is_some() && this.live.stats.edit.is_none() {
                            this.live.stats.edit = Some(ColumnsDraft::new(&this.live.stats.effective(), kind));
                            this.live.stats.search.update(cx, |input, cx| input.set_value("", window, cx));
                            cx.notify();
                        }
                    }))))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Club, staff, and stadium season tables are not yet decoded from FM2013 live memory (zero estimated numbers). Player season statistics (Apps, Goals, Assists, Avg Rating) are live inside each player's Season Stats tab. Customize your preferred columns below.",
                "Bảng thống kê mùa giải cho CLB, Nhân sự và Sân vận động chưa được giải mã từ bộ nhớ FM2013 (không ước lượng số liệu). Thống kê mùa của cầu thủ (Số trận, Bàn thắng, Kiến tạo, Điểm TB) đã hoạt động trực tiếp trong tab Thống kê mùa của từng cầu thủ. Bạn có thể cấu hình sẵn cột hiển thị bên dưới.")));
        if state.stored.is_none() {
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(div().text_sm().child(if state.request {
                        self.t("Loading saved columns…", "Đang tải cột đã lưu…")
                    } else if state.failed {
                        self.t(
                            "Saved layout unavailable; preview uses defaults.",
                            "Không đọc được bố cục đã lưu; đang xem cột mặc định.",
                        )
                    } else {
                        self.t(
                            "Default preview; layouts not loaded.",
                            "Xem trước mặc định; chưa tải bố cục.",
                        )
                    }))
                    .child(
                        Button::new("live-stats-reload")
                            .small()
                            .label(self.t("Reload layouts", "Tải lại bố cục"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.start(Request::ReadLiveStatsLayouts, cx)
                            })),
                    ),
            );
        }
        if let Some(stored) = &state.stored {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(if draft.is_some() {
                        self.t("Unsaved preview", "Xem trước chưa lưu")
                    } else if stored.is_some() {
                        self.t("Saved layout", "Bố cục đã lưu")
                    } else {
                        self.t("Default layout", "Bố cục mặc định")
                    }),
            );
        }
        if kind != StatKind::Player {
            panel = panel.child(self.live_stats_preview(kind, columns, cx));
        }
        if kind == StatKind::Club {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Fixtures & match history are not decoded in this FM2013 live reader.",
                        "Lịch thi đấu & lịch sử trận chưa được giải mã ở bản đọc FM2013 này.",
                    )),
            );
        }
        if let Some(draft) = draft {
            let query = state.search.read(cx).value().to_string();
            let known_query = query.len() <= 512;
            let maxed = draft.columns().len() >= MAX_COLUMNS;
            let count = draft.columns().len();
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded_md()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                        "{} · {count}/{MAX_COLUMNS}",
                        self.t(
                            "Selected columns, display order",
                            "Cột đã chọn, theo thứ tự hiển thị"
                        )
                    )))
                    .children(draft.columns().iter().copied().enumerate().filter_map(
                        |(i, metric)| {
                            let spec = catalogue::spec(kind, metric)?;
                            Some(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(div().flex_1().min_w(px(140.)).text_sm().child(format!(
                                        "{}. {}",
                                        i + 1,
                                        spec.label(self.vi())
                                    )))
                                    .child(
                                        div()
                                            .flex()
                                            .gap_1()
                                            .child(
                                                Button::new(("stat-earlier", metric as usize))
                                                    .small()
                                                    .ghost()
                                                    .label(self.t("Earlier", "Lên"))
                                                    .disabled(self.busy || i == 0)
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            if !this.busy
                                                                && let Some(d) = this
                                                                    .live
                                                                    .stats
                                                                    .edit
                                                                    .as_mut()
                                                                    .filter(|d| d.kind() == kind)
                                                            {
                                                                d.move_column(metric, true);
                                                                cx.notify();
                                                            }
                                                        },
                                                    )),
                                            )
                                            .child(
                                                Button::new(("stat-later", metric as usize))
                                                    .small()
                                                    .ghost()
                                                    .label(self.t("Later", "Xuống"))
                                                    .disabled(self.busy || i + 1 == count)
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            if !this.busy
                                                                && let Some(d) = this
                                                                    .live
                                                                    .stats
                                                                    .edit
                                                                    .as_mut()
                                                                    .filter(|d| d.kind() == kind)
                                                            {
                                                                d.move_column(metric, false);
                                                                cx.notify();
                                                            }
                                                        },
                                                    )),
                                            )
                                            .child(
                                                Button::new(("stat-remove", metric as usize))
                                                    .small()
                                                    .ghost()
                                                    .label(self.t("Remove", "Bỏ"))
                                                    .disabled(self.busy || count == 1)
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            if !this.busy
                                                                && let Some(d) = this
                                                                    .live
                                                                    .stats
                                                                    .edit
                                                                    .as_mut()
                                                                    .filter(|d| d.kind() == kind)
                                                            {
                                                                d.remove(metric);
                                                                cx.notify();
                                                            }
                                                        },
                                                    )),
                                            ),
                                    ),
                            )
                        },
                    ))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("Add columns", "Thêm cột")),
                    )
                    .child(Input::new(&state.search).disabled(self.busy))
                    .when(!known_query, |e| {
                        e.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."))
                    })
                    .children(
                        catalogue::catalogue(kind)
                            .filter(|spec| {
                                known_query
                                    && !draft.columns().contains(&spec.metric)
                                    && spec.matches(&query)
                            })
                            .map(|spec| {
                                let metric = spec.metric;
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_sm()
                                            .child(format!(
                                                "{} · {}",
                                                spec.category.label(self.vi()),
                                                spec.label(self.vi())
                                            ))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(self.t(
                                                        "Pending live decode",
                                                        "Chưa có dữ liệu live",
                                                    )),
                                            ),
                                    )
                                    .child(
                                        Button::new(("stat-add", metric as usize))
                                            .small()
                                            .outline()
                                            .label(self.t("Add", "Thêm"))
                                            .disabled(self.busy || maxed)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if !this.busy
                                                    && let Some(d) = this
                                                        .live
                                                        .stats
                                                        .edit
                                                        .as_mut()
                                                        .filter(|d| d.kind() == kind)
                                                {
                                                    d.add(metric);
                                                    cx.notify();
                                                }
                                            })),
                                    )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("stat-reset")
                                    .small()
                                    .label(self.t("Reset defaults", "Về mặc định"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.busy
                                            && let Some(d) = this
                                                .live
                                                .stats
                                                .edit
                                                .as_mut()
                                                .filter(|d| d.kind() == kind)
                                        {
                                            d.reset();
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new("stat-apply")
                                    .small()
                                    .primary()
                                    .label(self.t("Save layout", "Lưu bố cục"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.apply_live_layout(kind, cx)
                                    })),
                            )
                            .child(
                                Button::new("stat-cancel")
                                    .small()
                                    .ghost()
                                    .label(self.t("Cancel", "Hủy"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.stats.cancel();
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }
        panel
    }
}
