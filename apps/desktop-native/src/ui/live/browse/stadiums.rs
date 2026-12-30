//! Live Stadium list and Stadium detail browser.
use super::super::*;

impl AppView {
    pub(super) fn live_stadiums(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let search = self.live.stadium_search.read(cx).value().to_string();
        let mut list = div()
            .min_h_0()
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
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Stadiums", "Sân vận động")),
            )
            .child(Input::new(&self.live.stadium_search).disabled(self.busy));
        if let Some(page) =
            roster.browse_stadiums(&search, self.live.stadium_offset, LIVE_PAGE_SIZE)
        {
            let total = page.total;
            let offset = page.offset;
            list = list
                .child(div().text_sm().child(format!(
                    "{}–{} / {total}",
                    if total == 0 { 0 } else { offset + 1 },
                    (offset + LIVE_PAGE_SIZE).min(total)
                )))
                .child(
                    div()
                        .id("live-stadium-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|stadium| {
                            let uid = stadium.uid();
                            let cap_sub = stadium
                                .details()
                                .filter(|d| d.capacity > 0)
                                .map(|d| {
                                    format!("{} {} · #{uid}", d.capacity, self.t("cap", "chỗ"))
                                })
                                .unwrap_or_else(|| format!("#{uid}"));
                            Self::entity_list_row(
                                ("live-stadium", uid as usize),
                                stadium.name().to_owned(),
                                cap_sub,
                                self.live.stadium_selected == Some(uid),
                                cx,
                            )
                            .on_mouse_down(
                                gpui::MouseButton::Right,
                                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.open_entity_context_menu(
                                        super::super::context_menu::ContextMenuTarget::Stadium(uid),
                                        ev,
                                        cx,
                                    );
                                }),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.open_stadium(uid);
                                    cx.notify();
                                },
                            ))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("live-stadium-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.stadium_offset =
                                        offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-stadium-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.stadium_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .stadium_selected
            .and_then(|uid| roster.stadium(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select a stadium to view details.",
                            "Chọn một sân vận động để xem thông tin.",
                        ))
                        .into_any_element()
                },
                |stadium| {
                    div()
                        .id(("stadium-profile", stadium.uid() as usize))
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child({
                                    let s_uid = stadium.uid();
                                    let s_name = stadium.name().to_owned();
                                    profiles::identity_surface(cx)
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_xl()
                                                        .font_weight(FontWeight::BOLD)
                                                        .cursor_context_menu()
                                                        .on_mouse_down(
                                                            gpui::MouseButton::Right,
                                                            cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                                                cx.stop_propagation();
                                                                this.open_entity_context_menu(
                                                                    super::super::context_menu::ContextMenuTarget::Stadium(s_uid),
                                                                    ev,
                                                                    cx,
                                                                );
                                                            }),
                                                        )
                                                        .child(s_name.clone()),
                                                )
                                                .child(self.copy_name_button(
                                                    ("stad-hdr-copy-nm", s_uid as usize),
                                                    s_name,
                                                    cx,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(format!("UID #{s_uid}")),
                                        )
                                })
                                .child(self.live_stadium_editor(roster, stadium, cx)),
                        )
                        .into_any_element()
                },
            );
        self.live_split(list, detail, compact, cx)
    }
}
