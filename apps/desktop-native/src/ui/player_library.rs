//! Imported game-export rosters are explicitly provisional and separate from the active career.
use super::{AppView, Request, file_dialog::FileDialog, property};
use crate::workspace::{PlayerLibraryAction as Action, PlayerLibraryView};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
    },
    prelude::FluentBuilder,
    *,
};
use managerhub_save_session::DraftEntity;

pub(super) struct PlayerLibraryControls {
    pub(super) view: Option<Box<PlayerLibraryView>>,
    search: Entity<InputState>,
    confirming: Option<String>,
    finish_partial: bool,
    _subscription: Subscription,
}
impl PlayerLibraryControls {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe(&search, |this, _, event, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.browse_export_roster(0, cx);
            }
        });
        Self {
            view: None,
            search,
            confirming: None,
            finish_partial: false,
            _subscription: subscription,
        }
    }
}

impl AppView {
    pub(super) fn accept_player_library(&mut self, view: Box<PlayerLibraryView>) {
        if view.exported {
            self.notice = Some(
                self.t("Player archive saved.", "Đã lưu kho xuất cầu thủ.")
                    .into(),
            );
        }
        self.player_library.confirming = None;
        self.player_library.finish_partial = false;
        self.player_library.view = Some(view);
    }
    fn player_library_action(&mut self, action: Action, cx: &mut Context<Self>) {
        self.start(Request::PlayerLibrary(action), cx);
    }
    fn browse_export_roster(&mut self, offset: usize, cx: &mut Context<Self>) {
        let Some(page) = self
            .player_library
            .view
            .as_ref()
            .and_then(|v| v.page.as_ref())
        else {
            return;
        };
        self.player_library_action(
            Action::Browse {
                id: page.summary.id.clone(),
                query: self.player_library.search.read(cx).value().to_string(),
                offset,
            },
            cx,
        );
    }
    fn page_export_roster(&mut self, offset: usize, cx: &mut Context<Self>) {
        let Some(page) = self
            .player_library
            .view
            .as_ref()
            .and_then(|v| v.page.as_ref())
        else {
            return;
        };
        self.player_library_action(
            Action::Browse {
                id: page.summary.id.clone(),
                query: page.query.clone(),
                offset,
            },
            cx,
        );
    }
    fn player_archive_picker(
        &mut self,
        export: Option<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dialog = if export.is_some() {
            FileDialog::Save("ManagerHub-player-export-archive-v1.json".into())
        } else {
            FileDialog::Open(self.t(
                "Choose player export archive (.json)",
                "Chọn kho xuất cầu thủ (.json)",
            ))
        };
        let stale = self.t("Library changed; retry.", "Thư viện đã thay đổi; thử lại.");
        self.choose_file(
            dialog,
            move |this, path| {
                if this.player_library.view.is_none() {
                    return Err(stale);
                }
                Ok(Request::PlayerLibrary(match export {
                    Some((id, expected)) => Action::Export { id, expected, path },
                    None => Action::ReviewImport { path },
                }))
            },
            window,
            cx,
        );
    }
    fn player_export_file_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = FileDialog::Open(self.t(
            "Choose player export (.csv, .tsv, .html, .htm)",
            "Chọn file xuất cầu thủ (.csv, .tsv, .html, .htm)",
        ));
        let stale = self.t("Library changed; retry.", "Thư viện đã thay đổi; thử lại.");
        self.choose_file(
            dialog,
            move |this, path| {
                if this.player_library.view.is_none() {
                    return Err(stale);
                }
                Ok(Request::PlayerLibrary(Action::ReviewFile { path }))
            },
            window,
            cx,
        );
    }
    fn player_import_warning(&self, warning: &str) -> String {
        let known = match warning {
            "No recognized attribute columns. Player names are imported but role analysis is unavailable." =>
                Some(self.t("No recognized attribute columns. Player names are imported but role analysis is unavailable.", "Không nhận diện cột thuộc tính. Vẫn nhập tên, nhưng chưa phân tích vai trò được.")),
            "No position column. Position familiarity cannot be assessed." =>
                Some(self.t("No position column. Position familiarity cannot be assessed.", "Không có cột vị trí; chưa thể đánh giá độ quen vị trí.")),
            "CA/PA-like export columns were not accepted as verified hidden game values." =>
                Some(self.t("CA/PA-like export columns were not accepted as verified hidden game values.", "Các cột giống CA/PA không được chấp nhận là giá trị ẩn đã xác thực.")),
            _ => None,
        };
        if let Some(known) = known {
            return known.into();
        }
        for (suffix, translated) in [
            (
                " rows without a player name were skipped.",
                self.t(
                    "rows without a player name were skipped.",
                    "dòng thiếu tên cầu thủ được bỏ qua.",
                ),
            ),
            (
                " unavailable or unrecognized attribute cells were left unknown.",
                self.t(
                    "unavailable or unrecognized attribute cells were left unknown.",
                    "ô thuộc tính thiếu hoặc không hợp lệ được giữ ở trạng thái chưa biết.",
                ),
            ),
        ] {
            if let Some(count) = warning.strip_suffix(suffix)
                && !count.is_empty()
                && count.bytes().all(|b| b.is_ascii_digit())
            {
                return format!("{count} {translated}");
            }
        }
        warning.to_owned()
    }

    pub(super) fn player_library_panel(
        &self,
        view: &PlayerLibraryView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut panel=div().id("player-library-scroll").flex_1().min_h_0().min_w_0().overflow_y_scroll().flex().flex_col().gap_3().p_4()
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().text_xl().font_weight(FontWeight::SEMIBOLD).child(self.t("Player Export Library","Thư viện xuất cầu thủ")))
                .child(Button::new("player-library-back").small().label(self.t("Save Library","Thư viện save")).disabled(self.busy).on_click(cx.listener(|this,_,_,cx|this.player_library_action(Action::Close,cx)))))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Optional game-export data · provisional · no actual CA/PA · does not replace the decoded .fm career.", "Dữ liệu xuất game tùy chọn · tham khảo · không CA/PA thực · không thay thế career .fm đã giải mã.")));
        if let Some(page) = &view.page {
            return panel.child(self.player_roster_panel(view, page, cx));
        }
        let snapshot = view.snapshot.as_ref();
        let expected = snapshot.map(|s| s.token.clone());
        let pending = snapshot.is_some_and(|s| !s.pending.is_empty());
        let disabled = self.busy || pending || view.review.is_some();
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("player-library-refresh")
                        .small()
                        .label(self.t("Refresh", "Tải lại"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.player_library_action(Action::Read, cx)
                        })),
                )
                .child(
                    Button::new("player-library-import")
                        .small()
                        .primary()
                        .label(self.t("Review archive import…", "Xem trước nhập kho…"))
                        .disabled(disabled)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.player_archive_picker(None, window, cx)
                        })),
                )
                .child(
                    Button::new("player-library-source-import")
                        .small()
                        .label(self.t("Review CSV/HTML…", "Xem trước CSV/HTML…"))
                        .disabled(disabled)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.player_export_file_picker(window, cx)
                        })),
                )
                .child(format!("{} / 20", snapshot.map_or(0, |s| s.items.len()))),
        );
        if let Some(preview) = &view.review {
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
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(
                            self.t("Import preview · add-only", "Xem trước nhập · chỉ thêm"),
                        ))
                        .child(preview.summary.file_name.clone())
                        .child(format!(
                            "{} {} · {} {}",
                            preview.summary.player_count,
                            self.t("players", "cầu thủ"),
                            preview.summary.attribute_count,
                            self.t("columns", "cột")
                        ))
                        .child(if preview.duplicate {
                            self.t(
                                "Identical roster already exists.",
                                "Roster trùng khớp đã tồn tại.",
                            )
                        } else {
                            self.t(
                                "New roster · no existing record will be replaced.",
                                "Roster mới · không thay thế bản ghi cũ.",
                            )
                        })
                        .children(preview.warnings.iter().map(|warning| {
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.player_import_warning(warning))
                        }))
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    Button::new("player-library-confirm-import")
                                        .small()
                                        .primary()
                                        .label(self.t("Confirm import", "Xác nhận nhập"))
                                        .disabled(self.busy || preview.duplicate)
                                        .on_click(cx.listener({
                                            let expected = expected.clone();
                                            move |this, _, _, cx| {
                                                this.player_library_action(
                                                    Action::ConfirmImport {
                                                        expected: expected.clone(),
                                                    },
                                                    cx,
                                                )
                                            }
                                        })),
                                )
                                .child(
                                    Button::new("player-library-cancel-import")
                                        .small()
                                        .label(self.t("Cancel", "Hủy"))
                                        .disabled(self.busy)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.player_library_action(Action::CancelImport, cx)
                                        })),
                                ),
                        ),
                );
        }
        if let Some(snapshot) = snapshot {
            if pending {
                panel=panel.child(div().p_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius).flex().flex_col().gap_2()
                    .child(self.t("Earlier browser migration pending; existing records are preserved. Finish in the previous desktop app or confirm keeping only copied rosters.","Di chuyển từ trình duyệt chưa xong; bản ghi cũ được giữ nguyên. Hoàn tất trong app cũ hoặc xác nhận chỉ giữ roster đã sao chép."))
                    .children(snapshot.pending.iter().map(|s|div().text_sm().child(format!("{} · {}",s.file_name,s.player_count))))
                    .child(Button::new("player-library-partial").small().label(if self.player_library.finish_partial{self.t("Confirm keep copied only","Xác nhận giữ mục đã sao chép")}else{self.t("Keep copied only…","Chỉ giữ mục đã sao chép…")}).disabled(self.busy).on_click(cx.listener({let expected=snapshot.token.clone();move|this,_,_,cx|{
                        if this.player_library.finish_partial{this.player_library_action(Action::FinishPartial{expected:expected.clone()},cx);}else{this.player_library.finish_partial=true;cx.notify();}
                    }})))
                    .when(self.player_library.finish_partial,|row|row.child(Button::new("player-library-cancel-partial").small().label(self.t("Cancel","Hủy")).on_click(cx.listener(|this,_,_,cx|{this.player_library.finish_partial=false;cx.notify();})))));
            }
            for (i, s) in snapshot.items.iter().enumerate() {
                let confirming = self.player_library.confirming.as_ref() == Some(&s.id);
                panel = panel.child(
                    div()
                        .p_3()
                        .border_1()
                        .border_color(cx.theme().border)
                        .rounded(cx.theme().radius)
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .truncate()
                                        .child(s.file_name.clone()),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "{} {} · {} {} · {}",
                                            s.player_count,
                                            self.t("players", "cầu thủ"),
                                            s.attribute_count,
                                            self.t("columns", "cột"),
                                            s.saved_at
                                        )),
                                ),
                        )
                        .child(
                            Button::new(("player-library-open", i))
                                .small()
                                .label(self.t("Open roster", "Mở roster"))
                                .disabled(disabled)
                                .on_click(cx.listener({
                                    let id = s.id.clone();
                                    let expected = snapshot.token.clone();
                                    move |this, _, window, cx| {
                                        this.player_library
                                            .search
                                            .update(cx, |s, cx| s.set_value("", window, cx));
                                        this.player_library_action(
                                            Action::Open {
                                                id: id.clone(),
                                                expected: expected.clone(),
                                            },
                                            cx,
                                        );
                                    }
                                })),
                        )
                        .child(
                            Button::new(("player-library-export", i))
                                .small()
                                .label(self.t("Export", "Xuất"))
                                .disabled(disabled)
                                .on_click(cx.listener({
                                    let id = s.id.clone();
                                    let expected = snapshot.token.clone();
                                    move |this, _, window, cx| {
                                        this.player_archive_picker(
                                            Some((id.clone(), expected.clone())),
                                            window,
                                            cx,
                                        )
                                    }
                                })),
                        )
                        .child(
                            Button::new(("player-library-remove", i))
                                .small()
                                .danger()
                                .label(if confirming {
                                    self.t("Confirm remove", "Xác nhận xóa")
                                } else {
                                    self.t("Remove…", "Xóa…")
                                })
                                .disabled(disabled)
                                .on_click(cx.listener({
                                    let id = s.id.clone();
                                    let expected = snapshot.token.clone();
                                    move |this, _, _, cx| {
                                        if this.player_library.confirming.as_ref() == Some(&id) {
                                            this.player_library_action(
                                                Action::Remove {
                                                    id: id.clone(),
                                                    expected: expected.clone(),
                                                },
                                                cx,
                                            );
                                        } else {
                                            this.player_library.confirming = Some(id.clone());
                                            cx.notify();
                                        }
                                    }
                                })),
                        )
                        .when(confirming, |row| {
                            row.child(
                                Button::new(("player-library-keep", i))
                                    .small()
                                    .label(self.t("Keep", "Giữ"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.player_library.confirming = None;
                                        cx.notify();
                                    })),
                            )
                        }),
                );
            }
        }
        panel
    }
    fn player_roster_panel(
        &self,
        view: &PlayerLibraryView,
        page: &managerhub_save_session::player_library::RosterPage,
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
                        Button::new("close-export-roster")
                            .small()
                            .label(self.t("Close roster", "Đóng roster"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player_library_action(Action::CloseRoster, cx)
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
                            .child(Input::new(&self.player_library.search)),
                    )
                    .child(
                        Button::new("search-export-roster")
                            .small()
                            .label(self.t("Search name / club / ID", "Tìm tên / CLB / ID"))
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|this, _, _, cx| this.browse_export_roster(0, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("export-roster-prev")
                            .small()
                            .label(self.t("Previous", "Trước"))
                            .disabled(self.busy || page.offset == 0)
                            .on_click(cx.listener({
                                let offset = page.offset.saturating_sub(50);
                                move |this, _, _, cx| this.page_export_roster(offset, cx)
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
                        Button::new("export-roster-next")
                            .small()
                            .label(self.t("Next", "Tiếp"))
                            .disabled(self.busy || page.offset + 50 >= page.total)
                            .on_click(cx.listener({
                                let offset = page.offset + 50;
                                move |this, _, _, cx| this.page_export_roster(offset, cx)
                            })),
                    ),
            );
        if let Some(detail) = &view.detail {
            panel = panel.child(
                div()
                    .p_3()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(detail.row.name.clone()),
                    )
                    .child(property(
                        self.t("Position / age", "Vị trí / tuổi").into(),
                        format!(
                            "{} · {}",
                            detail.row.position.as_deref().unwrap_or("—"),
                            detail.row.age.map_or("—".into(), |n| n.to_string())
                        ),
                        cx,
                    ))
                    .child(property(
                        self.t("Club / nationality", "CLB / quốc tịch").into(),
                        format!(
                            "{} · {}",
                            detail.row.club.as_deref().unwrap_or("—"),
                            detail.row.nationality.as_deref().unwrap_or("—")
                        ),
                        cx,
                    ))
                    .child(div().flex().flex_wrap().gap_2().children(
                        detail.attributes.iter().map(|(key, n)| {
                            let label =
                                self.field_label(DraftEntity::Player, &format!("attributes.{key}"));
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
                                            super::attribute_tier(i64::from(*n), false)
                                                .map(|tier| {
                                                    rgb(if self.dark {
                                                        super::DARK_TIERS[tier]
                                                    } else {
                                                        super::LIGHT_TIERS[tier]
                                                    })
                                                    .into()
                                                })
                                                .unwrap_or(cx.theme().foreground),
                                        )
                                        .child(n.to_string()),
                                )
                        }),
                    )),
            );
        }
        for (i, row) in page.rows.iter().enumerate() {
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .py_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().flex_1().min_w_0().truncate().child(row.name.clone()))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "{} · {} · {}",
                                row.position.as_deref().unwrap_or("—"),
                                row.age.map_or("—".into(), |n| n.to_string()),
                                row.club.as_deref().unwrap_or("—")
                            )),
                    )
                    .child(
                        Button::new(("export-roster-detail", i))
                            .small()
                            .label(self.t("Details", "Chi tiết"))
                            .disabled(self.busy)
                            .on_click(cx.listener({
                                let id = page.summary.id.clone();
                                let player = row.id.clone();
                                move |this, _, _, cx| {
                                    this.player_library_action(
                                        Action::Inspect {
                                            id: id.clone(),
                                            player: player.clone(),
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
