//! The dashboard and full player list consume the same cancellable index query.
use super::*;
use managerhub_fm_live::PlayerOrder;

impl AppView {
    pub(super) fn player_search_bar(&self, cx: &mut Context<Self>) -> Div {
        let by_name = self.live.queries.order == PlayerOrder::Name;
        let dual = self.live.queries.dual_only;
        let clear = !self.live.search.read(cx).value().is_empty() || dual || by_name;
        let sort = Button::new("player-order")
            .xsmall()
            .label(if by_name {
                self.t("Name A–Z", "Tên A–Z")
            } else {
                "UID ↑"
            })
            .disabled(self.busy)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.live.queries.reset_search();
                this.live.queries.order = if by_name {
                    PlayerOrder::Uid
                } else {
                    PlayerOrder::Name
                };
                this.live.offset = 0;
                cx.notify();
            }));
        let filter = Button::new("player-dual")
            .xsmall()
            .label(self.t("Player & staff only", "Kiêm nhân sự"))
            .disabled(self.busy)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.live.queries.reset_search();
                this.live.queries.dual_only = !dual;
                this.live.offset = 0;
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(Input::new(&self.live.search).disabled(self.busy))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(sort.outline())
                    .child(if dual {
                        filter.primary()
                    } else {
                        filter.ghost()
                    })
                    .when(clear, |bar| {
                        bar.child(
                            Button::new("player-search-clear")
                                .xsmall()
                                .ghost()
                                .label(self.t("Reset", "Đặt lại"))
                                .disabled(self.busy)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.live.queries.reset_search();
                                    this.live.queries.order = PlayerOrder::Uid;
                                    this.live.queries.dual_only = false;
                                    this.live.offset = 0;
                                    this.live
                                        .search
                                        .update(cx, |input, cx| input.set_value("", window, cx));
                                    cx.notify();
                                })),
                        )
                    }),
            )
    }

    pub(super) fn player_search_status(&self, cx: &mut Context<Self>) -> Div {
        let value = self.live.search.read(cx).value();
        let query = value.trim();
        let note = div().text_sm().text_color(cx.theme().muted_foreground);
        if query.len() > 512 {
            note.child(self.t(
                "Shorten your search to 512 bytes.",
                "Rút ngắn nội dung tìm kiếm xuống tối đa 512 byte.",
            ))
        } else if queries::invalid_uid_query(query) {
            note.child(self.t(
                "Enter a numeric UID, e.g. uid:5108390.",
                "Nhập UID bằng số, ví dụ uid:5108390.",
            ))
        } else if self.live.queries.searching() {
            note.child(self.t("Searching players…", "Đang tìm cầu thủ…"))
        } else {
            note.flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(self.t("Search unavailable.", "Chưa lấy được kết quả."))
                .child(
                    Button::new("player-search-retry")
                        .small()
                        .outline()
                        .label(self.t("Retry", "Thử lại"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.queries.reset_search();
                            cx.notify();
                        })),
                )
        }
    }

    pub(super) fn player_result(
        &self,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let uid = player.uid();
        let drafts = self.live.player_draft_count(uid);
        let mut meta = match player.club() {
            Some(link) => format!("{} · #{uid}", link.club().name()),
            None => format!("#{uid}"),
        };
        if drafts > 0 {
            meta.push_str(&format!(" · *{drafts}"));
        }
        let mut name = player.name().to_owned();
        if player.kind() == CandidateKind::PlayerStaff {
            name.push_str(self.t(" · Staff", " · NS"));
        }
        Self::entity_list_row(
            ("live-player", uid as usize),
            name,
            meta,
            self.live.selected == Some(uid),
            cx,
        )
        .flex_none()
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.open_entity_context_menu(context_menu::ContextMenuTarget::Player(uid), ev, cx);
            }),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if !this.busy {
                this.live.open_player(uid);
                cx.notify();
            }
        }))
    }

    pub(super) fn dashboard_finder(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(px(16.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Find a player", "Tìm cầu thủ")),
            )
            .child(self.player_search_bar(cx));
        let searching = !self.live.search.read(cx).value().trim().is_empty()
            || self.live.queries.dual_only
            || self.live.queries.order == PlayerOrder::Name;
        if searching {
            let Some(page) = self.live.queries.player_page(roster, 0, 4) else {
                return panel.child(self.player_search_status(cx));
            };
            if page.total == 0 {
                return panel.child(self.no_player_matches());
            }
            let count = page.total;
            panel = panel.children(page.rows.into_iter().map(|p| self.player_result(p, cx)));
            if count > 4 {
                panel = panel.child(
                    Button::new("dashboard-all-players")
                        .small()
                        .outline()
                        .label(format!(
                            "{} ({count})",
                            self.t("All matches", "Xem tất cả kết quả")
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.object = LiveObject::Player;
                            this.live.compact_detail = false;
                            this.live.offset = 0;
                            cx.notify();
                        })),
                );
            }
        } else {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Press Enter to open a single match. Use uid:5108390 for an exact lookup.",
                        "Nhấn Enter khi chỉ có một kết quả. Nhập uid:5108390 để tìm chính xác.",
                    )),
            );
        }
        panel
    }

    pub(super) fn no_player_matches(&self) -> &'static str {
        if self.live.queries.dual_only {
            self.t(
                "No matches. Try turning off the staff filter.",
                "Không có kết quả. Thử tắt bộ lọc kiêm nhân sự.",
            )
        } else {
            self.t(
                "No matches in the current index.",
                "Không tìm thấy trong danh sách hiện tại.",
            )
        }
    }
}

const DRAFT_PAGE_SIZE: usize = 5;

impl AppView {
    pub(super) fn dashboard_drafts(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let mut drafts = std::collections::BTreeMap::<u32, (usize, bool)>::new();
        for (uid, key) in self
            .live
            .draft_edits
            .keys()
            .chain(self.live.draft_text_edits.keys())
        {
            let entry = drafts.entry(*uid).or_default();
            entry.0 += 1;
            entry.1 |= key.starts_with("staff:");
        }
        let total = drafts.len();
        let last = total.saturating_sub(1) / DRAFT_PAGE_SIZE * DRAFT_PAGE_SIZE;
        let start = self.live.draft_offset.min(last);
        let end = (start + DRAFT_PAGE_SIZE).min(total);
        let mut panel = div().flex().flex_col().gap_1().p_3().rounded(px(16.))
            .border_1().border_color(cx.theme().border).bg(cx.theme().sidebar)
            .child(div().flex().flex_wrap().items_center().gap_2()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{} · {}", self.t("Local drafts", "Bản nháp trên máy"), self.live.total_draft_count(),
                )))
                .when(total > DRAFT_PAGE_SIZE, |row| row
                    .child(format!("{}–{end} / {total}", start + 1))
                    .child(Button::new("drafts-prev").xsmall().ghost()
                        .label(self.t("Previous", "Trước")).disabled(start == 0)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.draft_offset = start.saturating_sub(DRAFT_PAGE_SIZE);
                            cx.notify();
                        })))
                    .child(Button::new("drafts-next").xsmall().ghost()
                        .label(self.t("Next", "Sau")).disabled(end >= total)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.draft_offset = end;
                            cx.notify();
                        })))
                ))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "These changes are not in FM. Disconnecting or changing career clears them.",
                "Các thay đổi chưa ghi vào FM. Ngắt kết nối hoặc chuyển career sẽ xóa bản nháp.",
            )));
        for (uid, (fields, staff_edit)) in drafts.into_iter().skip(start).take(DRAFT_PAGE_SIZE) {
            let player = roster.player(uid);
            let staff = roster.staff(uid);
            let is_staff = staff.is_some() && (staff_edit || player.is_none());
            let name = if is_staff {
                staff.map(|s| s.name().to_owned())
            } else {
                player.map(|p| p.name().to_owned())
            };
            let Some(name) = name else {
                panel = panel.child(format!(
                    "UID {uid} · {}",
                    self.t("Unavailable", "Không có dữ liệu")
                ));
                continue;
            };
            let kind = if is_staff {
                self.t("Staff", "Nhân sự")
            } else {
                self.t("Player", "Cầu thủ")
            };
            panel = panel.child(
                Self::entity_list_row(
                    ("draft-profile", uid as usize),
                    format!("{name} · {kind}"),
                    format!("UID {uid} · {fields} {}", self.t("edits", "thay đổi")),
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.busy {
                        return;
                    }
                    if is_staff {
                        this.live.open_staff(uid);
                        this.live.staff_tab = StaffTab::Coaching;
                    } else {
                        this.live.open_player(uid);
                        this.live.tab = LiveTab::Overview;
                    }
                    cx.notify();
                })),
            );
        }
        panel
    }
}
