//! Historical observations are separate from the decoded career and provisional.
use super::{AppView, Request, file_dialog::FileDialog, property};
use crate::workspace::{HistoricalAction as Action, HistoricalView};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
    },
    prelude::FluentBuilder,
    *,
};
use managerhub_save_session::{
    DraftEntity,
    historical_library::{HistoricalDifference, HistoricalObservation, HistoryPage, Mode},
};

pub(super) struct HistoricalControls {
    pub(super) view: Option<Box<HistoricalView>>,
    search: Entity<InputState>,
    confirming: Option<String>,
    finish_partial: bool,
    compare_positions: bool,
    _subscription: Subscription,
}
impl HistoricalControls {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe(&search, |this, _, event, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.browse_history(0, true, cx);
            }
        });
        Self {
            view: None,
            search,
            confirming: None,
            finish_partial: false,
            compare_positions: false,
            _subscription: subscription,
        }
    }
}
impl AppView {
    pub(super) fn accept_historical_library(&mut self, view: Box<HistoricalView>) {
        if view.exported {
            self.notice = Some(
                self.t("Historical archive saved.", "Đã lưu kho lịch sử.")
                    .into(),
            );
        }
        self.historical_library.confirming = None;
        self.historical_library.finish_partial = false;
        if view
            .comparison
            .as_ref()
            .is_none_or(|pair| pair.result.is_none())
        {
            self.historical_library.compare_positions = false;
        }
        self.historical_library.view = Some(view);
    }
    fn history_action(&mut self, action: Action, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if matches!(&action, Action::ConfirmImport { .. } | Action::CancelImport)
            && let Some(view) = self.historical_library.view.as_mut()
        {
            view.review = None;
        }
        self.start(Request::HistoricalLibrary(action), cx);
    }
    fn browse_history(&mut self, offset: usize, search: bool, cx: &mut Context<Self>) {
        let Some(page) = self
            .historical_library
            .view
            .as_ref()
            .and_then(|v| v.page.as_ref())
        else {
            return;
        };
        self.history_action(
            Action::Browse {
                id: page.summary.id.clone(),
                query: if search {
                    self.historical_library.search.read(cx).value().to_string()
                } else {
                    page.query.clone()
                },
                offset,
            },
            cx,
        );
    }
    fn history_picker(
        &mut self,
        mode: Mode,
        export: Option<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dialog = if export.is_some() {
            FileDialog::Save(format!(
                "ManagerHub-history-{}.json",
                if mode == Mode::Editor {
                    "editor"
                } else {
                    "realism"
                }
            ))
        } else {
            FileDialog::Open(self.t(
                "Choose historical archive (.json)",
                "Chọn kho lịch sử (.json)",
            ))
        };
        let stale = self.t("Library changed; retry.", "Thư viện đã thay đổi; thử lại.");
        self.choose_file(
            dialog,
            move |this, path| {
                if !this
                    .historical_library
                    .view
                    .as_ref()
                    .is_some_and(|v| v.mode == mode)
                {
                    return Err(stale);
                }
                Ok(Request::HistoricalLibrary(match export {
                    Some((id, expected)) => Action::Export { id, expected, path },
                    None => Action::ReviewImport { mode, path },
                }))
            },
            window,
            cx,
        );
    }
    pub(super) fn historical_library_panel(
        &self,
        view: &HistoricalView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mode = view.mode;
        let s = &view.snapshot;
        let pending = !s.pending.is_empty();
        let disabled = self.busy || view.review.is_some() || pending || !s.initialized;
        let mut panel = div().id("historical-scroll").flex_1().min_h_0().min_w_0().overflow_y_scroll().flex().flex_col().gap_3().p_4()
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().text_xl().font_weight(FontWeight::SEMIBOLD).child(self.t("Historical Snapshots", "Ảnh chụp lịch sử")))
                .child(Button::new("history-back").small().label(self.t("Save Library", "Thư viện save")).disabled(self.busy).on_click(cx.listener(|this,_,_,cx|this.history_action(Action::Close,cx)))))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Offline FM2013 snapshots · reference ratings only (no hidden CA/PA) · separate from your active career.", "Bản chụp FM2013 ngoại tuyến · chỉ số tham khảo (không chứa CA/PA ẩn) · tách biệt với career đang chơi.")))
            .child(div().flex().items_center().gap_2()
                .children([Mode::Realism, Mode::Editor].into_iter().enumerate().map(|(i,m)| Button::new(("history-mode",i)).small()
                    .label(if m==Mode::Realism {"Realism"} else {"Editor"})
                    .when(mode == m, |b| b.primary())
                    .disabled(self.busy || (m == Mode::Editor && self.selection.is_some() && !self.editor()))
                    .on_click(cx.listener(move|this,_,_,cx|this.history_action(Action::Read(m),cx)))))
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(if mode == Mode::Realism {self.t("Private observations remain hidden", "Ẩn quan sát riêng tư")} else {self.t("Private historical observations", "Quan sát lịch sử riêng tư")})));
        if view.comparison.is_some() {
            return panel.child(self.history_comparison(view, cx));
        }
        if let Some(page) = &view.page {
            return panel.child(self.history_page(view, page, cx));
        }
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("history-refresh")
                        .small()
                        .label(self.t("Refresh", "Tải lại"))
                        .disabled(self.busy)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.history_action(Action::Read(mode), cx)
                        })),
                )
                .child(
                    Button::new("history-import")
                        .small()
                        .primary()
                        .label(self.t("Review archive import…", "Xem trước nhập kho…"))
                        .disabled(disabled)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.history_picker(mode, None, window, cx)
                        })),
                )
                .child(format!("{} / 10", s.items.len())),
        );
        if !s.initialized {
            panel = panel.child(div().flex().flex_col().gap_2().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
                .child(self.t("Initialize this mode with an empty local library. Existing browser data is not touched; export a portable archive from the previous app first if needed.", "Khởi tạo thư viện cục bộ trống cho chế độ này. Không thay đổi dữ liệu trình duyệt; nếu cần, hãy xuất kho từ app cũ trước."))
                .child(Button::new("history-init").small().label(self.t("Initialize empty local mode","Khởi tạo chế độ cục bộ trống")).disabled(self.busy).on_click(cx.listener({let expected=s.token.clone();move|this,_,_,cx|this.history_action(Action::Initialize{expected:expected.clone()},cx)}))));
        }
        if pending {
            panel = panel.child(div().flex().flex_col().gap_2().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
                .child(self.t("Earlier browser migration pending. Finish in the previous app or explicitly keep only the copied snapshots. Browser records will not be deleted.", "Di chuyển từ trình duyệt chưa xong. Hoàn tất ở app cũ hoặc xác nhận chỉ giữ ảnh chụp đã sao chép. Bản ghi trình duyệt không bị xóa."))
                .children(s.pending.iter().map(|r|div().text_sm().child(format!("{} · {}",r.file_name,r.player_count))))
                .child(Button::new("history-partial").small().label(if self.historical_library.finish_partial {self.t("Confirm keep copied only","Xác nhận chỉ giữ bản đã sao chép")}else{self.t("Keep copied only…","Chỉ giữ bản đã sao chép…")}).disabled(self.busy).on_click(cx.listener({let expected=s.token.clone();move|this,_,_,cx|{
                    if this.historical_library.finish_partial { this.history_action(Action::FinishPartial{expected:expected.clone()},cx); }else{this.historical_library.finish_partial=true;cx.notify();}
                }})))
                .when(self.historical_library.finish_partial,|row|row.child(Button::new("history-cancel-partial").small().label(self.t("Cancel","Hủy")).disabled(self.busy).on_click(cx.listener(|this,_,_,cx|{this.historical_library.finish_partial=false;cx.notify();})))));
        }
        if let Some(r) = &view.review {
            panel=panel.child(div().flex().flex_col().gap_2().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Import preview · add-only","Xem trước nhập · chỉ thêm")))
                .child(r.file_name.clone()).child(format!("{} · {} · {} · {} {}",r.edition,r.build,r.captured_at,r.player_count,self.t("players","cầu thủ")))
                .child(if mode==Mode::Editor{self.t("Exact Realism companion verified. Private observations will only be in Editor.","Đã xác thực bản Realism tương ứng. Quan sát riêng tư chỉ có trong Editor.")}else{self.t("Validated redacted Realism projection.","Đã xác thực bản Realism ẩn dữ liệu riêng tư.")})
                .child(div().flex().gap_2()
                    .child(Button::new("history-confirm").small().primary().label(self.t("Confirm import","Xác nhận nhập")).disabled(self.busy).on_click(cx.listener({let expected=s.token.clone();move|this,_,_,cx|this.history_action(Action::ConfirmImport{expected:expected.clone()},cx)})))
                    .child(Button::new("history-cancel").small().label(self.t("Cancel","Hủy")).disabled(self.busy).on_click(cx.listener(|this,_,_,cx|this.history_action(Action::CancelImport,cx))))));
        }
        for (i, r) in s.items.iter().enumerate() {
            let confirming = self.historical_library.confirming.as_ref() == Some(&r.id);
            panel=panel.child(div().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius).flex().flex_col().gap_2()
                .child(div().flex().items_center().gap_2()
                    .child(div().flex_1().min_w_0().flex().flex_col().gap_1()
                        .child(div().font_weight(FontWeight::SEMIBOLD).truncate().child(r.file_name.clone()))
                        .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!("{} · {} · {} · {} {}",r.career_label,r.captured_at,r.status,r.player_count,self.t("players","cầu thủ")))))
                    .child(Button::new(("history-open",i)).small().label(self.t("Open","Mở")).disabled(disabled).on_click(cx.listener({let id=r.id.clone();let expected=s.token.clone();move|this,_,window,cx|{
                        this.historical_library.search.update(cx,|s,cx|s.set_value("",window,cx));
                        this.history_action(Action::Open{id:id.clone(),expected:expected.clone()},cx);
                    }})))
                    .child(Button::new(("history-export",i)).small().label(self.t("Export","Xuất")).disabled(disabled).on_click(cx.listener({let id=r.id.clone();let expected=s.token.clone();move|this,_,window,cx|this.history_picker(mode,Some((id.clone(),expected.clone())),window,cx)})))
                    .child(Button::new(("history-remove",i)).small().danger().label(if confirming{self.t("Confirm remove pair","Xác nhận xóa cặp")}else{self.t("Remove…","Xóa…")}).disabled(disabled).on_click(cx.listener({let id=r.id.clone();let expected=s.token.clone();move|this,_,_,cx|{
                        if this.historical_library.confirming.as_ref()==Some(&id){this.history_action(Action::Remove{id:id.clone(),expected:expected.clone()},cx);}else{this.historical_library.confirming=Some(id.clone());cx.notify();}
                    }})))
                    .when(confirming,|row|row.child(Button::new(("history-keep",i)).small().label(self.t("Keep","Giữ")).disabled(self.busy).on_click(cx.listener(|this,_,_,cx|{this.historical_library.confirming=None;cx.notify();})))))
                .when(confirming,|row|row.child(div().text_sm().child(self.t("This removes the saved Realism and Editor projections of this snapshot (if present). Original files remain unchanged.","Thao tác xóa cả bản Realism và Editor của ảnh chụp này (nếu có). File gốc không thay đổi.")))));
        }
        panel
    }
    fn observation_identity(
        &self,
        label: &'static str,
        observation: &HistoricalObservation,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let summary = observation.summary();
        let player = &observation.player().row;
        div()
            .flex()
            .flex_col()
            .gap_1()
            .min_w_0()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                "{} · #{}",
                player.name.as_deref().unwrap_or("—"),
                player.native_id
            )))
            .child(div().text_sm().child(format!(
                "{} · {}",
                player.kind,
                player.club.as_deref().unwrap_or("—")
            )))
            .child(div().text_sm().child(summary.file_name.clone()))
            .child(div().text_sm().child(format!(
                "{} · {}",
                summary.career_label, summary.captured_at
            )))
    }
    fn comparison_row(
        &self,
        field: &HistoricalDifference,
        attribute: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let label = if attribute {
            self.field_label(DraftEntity::Player, &format!("attributes.{}", field.key))
        } else {
            field.label.clone()
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().flex_1().min_w_0().child(label))
            .child(
                div()
                    .w(px(70.))
                    .text_center()
                    .child(field.first.map_or("—".into(), |n| n.to_string())),
            )
            .child(
                div()
                    .w(px(70.))
                    .text_center()
                    .child(field.second.map_or("—".into(), |n| n.to_string())),
            )
            .child(
                div()
                    .w(px(70.))
                    .text_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(field.difference.map_or("—".into(), |n| {
                        if n > 0 {
                            format!("+{n}")
                        } else {
                            n.to_string()
                        }
                    })),
            )
    }
    fn history_comparison(
        &self,
        view: &HistoricalView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pair = view.comparison.as_ref().expect("comparison view");
        let mut panel = div().flex().flex_col().gap_3()
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().text_lg().font_weight(FontWeight::SEMIBOLD).child(self.t("Compare observations", "So sánh quan sát")))
                .child(Button::new("history-compare-cancel").small().label(self.t("End comparison", "Kết thúc so sánh")).disabled(self.busy).on_click(cx.listener(|this,_,_,cx|this.history_action(Action::CancelComparison,cx)))))
            .child(div().text_sm().child(self.t("Select both records explicitly. Identity, career relationship, chronological order and development are unverified. Differences are second minus first; missing or redacted fields are not zero.", "Tự chọn cả hai bản ghi. Chưa xác minh danh tính, liên hệ career, thứ tự thời gian hay sự phát triển. Chênh lệch là bản thứ hai trừ bản đầu; trường thiếu hoặc bị ẩn không phải số 0.")))
            .child(div().flex().flex_wrap().gap_3().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
                .child(div().flex_1().min_w(px(180.)).child(self.observation_identity(self.t("First observation","Quan sát thứ nhất"), &pair.first, cx)))
                .when_some(pair.second.as_ref(), |el, second| el.child(div().flex_1().min_w(px(180.)).child(self.observation_identity(self.t("Second observation","Quan sát thứ hai"), second, cx)))));
        if let Some(second) = &pair.second {
            if pair.first.summary().career_label != second.summary().career_label {
                panel = panel.child(div().text_sm().child(self.t(
                    "Note: these two snapshots belong to different career labels.",
                    "Lưu ý: hai bản chụp này thuộc hai nhãn career khác nhau.",
                )));
            }
            if let Some(result) = &pair.result {
                let fields = if self.historical_library.compare_positions {
                    &result.positions
                } else {
                    &result.attributes
                };
                panel = panel
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .children([false, true].into_iter().enumerate().map(
                                |(i, positions)| {
                                    Button::new(("history-compare-group", i))
                                        .small()
                                        .label(if positions {
                                            self.t("Positions", "Vị trí")
                                        } else {
                                            self.t("Attributes", "Thuộc tính")
                                        })
                                        .when(
                                            self.historical_library.compare_positions == positions,
                                            |b| b.primary(),
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.historical_library.compare_positions = positions;
                                            cx.notify();
                                        }))
                                },
                            ))
                            .child(div().text_sm().child(format!(
                                "{} / {} {}",
                                fields.iter().filter(|f| f.difference.is_some()).count(),
                                fields.len(),
                                self.t("comparable", "so sánh được")
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(div().flex_1().child(self.t("Field", "Trường")))
                            .child(
                                div()
                                    .w(px(70.))
                                    .text_center()
                                    .child(self.t("First", "Thứ nhất")),
                            )
                            .child(
                                div()
                                    .w(px(70.))
                                    .text_center()
                                    .child(self.t("Second", "Thứ hai")),
                            )
                            .child(div().w(px(70.)).text_center().child("Δ")),
                    )
                    .children(fields.iter().map(|f| {
                        self.comparison_row(f, !self.historical_library.compare_positions, cx)
                    }));
            } else {
                let first = (
                    pair.first.summary().id.clone(),
                    pair.first.player().row.native_id,
                );
                let second = (second.summary().id.clone(), second.player().row.native_id);
                let expected = view.snapshot.token.clone();
                panel = panel.child(
                    Button::new("history-compare-confirm")
                        .primary()
                        .label(self.t(
                            "Confirm explicitly selected pair",
                            "Xác nhận cặp đã tự chọn",
                        ))
                        .disabled(self.busy)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.history_action(
                                Action::ConfirmComparison {
                                    first: first.clone(),
                                    second: second.clone(),
                                    expected: expected.clone(),
                                },
                                cx,
                            )
                        })),
                );
            }
        }
        if let Some(page) = &view.page {
            return panel.child(self.history_page(view, page, cx));
        }
        let candidates = view
            .snapshot
            .items
            .iter()
            .filter(|s| pair.first.compatible(s))
            .collect::<Vec<_>>();
        panel = panel.child(self.t(
            "Choose a distinct second snapshot in the same mode.",
            "Chọn ảnh chụp thứ hai khác nguồn trong cùng chế độ.",
        ));
        if candidates.is_empty() {
            panel = panel.child(self.t(
                "No compatible second snapshot. End comparison to import another archive.",
                "Không có ảnh chụp thứ hai phù hợp. Kết thúc so sánh để nhập kho khác.",
            ));
        }
        for (i, r) in candidates.into_iter().enumerate() {
            let id = r.id.clone();
            let expected = view.snapshot.token.clone();
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .p_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(r.file_name.clone())
                            .child(div().text_sm().child(format!(
                                "{} · {} · {}",
                                r.career_label, r.captured_at, r.player_count
                            ))),
                    )
                    .child(
                        Button::new(("history-compare-pick", i))
                            .small()
                            .label(self.t("Select snapshot", "Chọn ảnh chụp"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.history_action(
                                    Action::PickComparison {
                                        id: id.clone(),
                                        expected: expected.clone(),
                                    },
                                    cx,
                                )
                            })),
                    ),
            );
        }
        panel
    }
    fn history_page(
        &self,
        view: &HistoricalView,
        page: &HistoryPage,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(page.summary.file_name.clone()),
                    )
                    .child(
                        Button::new("history-close-snapshot")
                            .small()
                            .label(if view.comparison.is_some() {
                                self.t("Change second snapshot", "Đổi ảnh chụp thứ hai")
                            } else {
                                self.t("Close snapshot", "Đóng ảnh chụp")
                            })
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.history_action(Action::CloseSnapshot, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.historical_library.search)),
                    )
                    .child(
                        Button::new("history-search")
                            .small()
                            .label(self.t("Search name / club / ID", "Tìm tên / CLB / ID"))
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|this, _, _, cx| this.browse_history(0, true, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("history-prev")
                            .small()
                            .label(self.t("Previous", "Trước"))
                            .disabled(self.busy || page.offset == 0)
                            .on_click(cx.listener({
                                let offset = page.offset.saturating_sub(50);
                                move |this, _, _, cx| this.browse_history(offset, false, cx)
                            })),
                    )
                    .child(format!(
                        "{} / {} · {} {}",
                        page.offset / 50 + 1,
                        page.total.div_ceil(50).max(1),
                        page.total,
                        self.t("matches", "kết quả")
                    ))
                    .child(
                        Button::new("history-next")
                            .small()
                            .label(self.t("Next", "Tiếp"))
                            .disabled(self.busy || page.offset + 50 >= page.total)
                            .on_click(cx.listener({
                                let offset = page.offset + 50;
                                move |this, _, _, cx| this.browse_history(offset, false, cx)
                            })),
                    ),
            );
        if let Some(detail) = &view.detail
            && view.comparison.is_none()
        {
            panel =
                panel.child(
                    div()
                        .p_3()
                        .border_1()
                        .border_color(cx.theme().border)
                        .rounded(cx.theme().radius)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                            "{} · #{}",
                            detail.row.name.as_deref().unwrap_or("—"),
                            detail.row.native_id
                        )))
                        .child(property(
                            self.t("Club / nation / age", "CLB / quốc gia / tuổi")
                                .into(),
                            format!(
                                "{} · {} · {}",
                                detail.row.club.as_deref().unwrap_or("—"),
                                detail.nation.as_deref().unwrap_or("—"),
                                detail.age.map_or("—".into(), |n| n.to_string())
                            ),
                            cx,
                        ))
                        .child(
                            Button::new("history-compare-start")
                                .small()
                                .label(self.t("Compare observations…", "So sánh quan sát…"))
                                .disabled(self.busy)
                                .on_click(cx.listener({
                                    let id = page.summary.id.clone();
                                    let uid = detail.row.native_id;
                                    let expected = view.snapshot.token.clone();
                                    move |this, _, _, cx| {
                                        this.history_action(
                                            Action::BeginComparison {
                                                id: id.clone(),
                                                uid,
                                                expected: expected.clone(),
                                            },
                                            cx,
                                        )
                                    }
                                })),
                        )
                        .child(div().text_sm().child(self.t(
                            "Observed attributes · missing or redacted = —",
                            "Thuộc tính quan sát · thiếu hoặc bị ẩn = —",
                        )))
                        .child(div().flex().flex_wrap().gap_2().children(
                            detail.attributes.iter().map(|(key, n)| {
                                let label = self
                                    .field_label(DraftEntity::Player, &format!("attributes.{key}"));
                                div()
                                    .w(px(180.))
                                    .p_1()
                                    .flex()
                                    .justify_between()
                                    .child(label)
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(
                                                n.and_then(|n| {
                                                    super::attribute_tier(i64::from(n), false)
                                                })
                                                .map(|tier| {
                                                    rgb(if self.dark {
                                                        super::DARK_TIERS[tier]
                                                    } else {
                                                        super::LIGHT_TIERS[tier]
                                                    })
                                                    .into()
                                                })
                                                .unwrap_or(cx.theme().muted_foreground),
                                            )
                                            .child(n.map_or("—".into(), |v| v.to_string())),
                                    )
                            }),
                        ))
                        .child(div().text_sm().child(
                            self.t("Observed position familiarity", "Quan sát độ quen vị trí"),
                        ))
                        .child(div().flex().flex_wrap().gap_2().children(
                            detail.positions.iter().map(|(k, n)| {
                                div()
                                    .w(px(180.))
                                    .p_1()
                                    .flex()
                                    .justify_between()
                                    .child(k.clone())
                                    .child(n.map_or("—".into(), |v| v.to_string()))
                            }),
                        )),
                );
        }
        for (i, r) in page.rows.iter().enumerate() {
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .py_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().flex_1().min_w_0().truncate().child(format!(
                        "{} · #{}",
                        r.name.as_deref().unwrap_or("—"),
                        r.native_id
                    )))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{} · {}", r.kind, r.club.as_deref().unwrap_or("—"))),
                    )
                    .child(
                        Button::new(("history-details", i))
                            .small()
                            .label(if view.comparison.is_some() {
                                self.t("Select player", "Chọn cầu thủ")
                            } else {
                                self.t("Details", "Chi tiết")
                            })
                            .disabled(self.busy)
                            .on_click(cx.listener({
                                let id = page.summary.id.clone();
                                let uid = r.native_id;
                                move |this, _, _, cx| {
                                    this.history_action(
                                        Action::Inspect {
                                            id: id.clone(),
                                            uid,
                                        },
                                        cx,
                                    )
                                }
                            })),
                    ),
            );
        }
        panel
    }
}
