//! Offline Save Roster table and Inspector detail pane.
use super::super::*;

impl AppView {
    pub(in crate::ui) fn roster(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.total;
        let start = if total == 0 { 0 } else { self.offset + 1 };
        let end = (self.offset + PAGE_SIZE).min(total);
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.language.kind(self.kind)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{start}–{end} / {total}")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(
                        Input::new(&self.search).disabled(self.busy || self.selection.is_none()),
                    ))
                    .child(
                        Button::new("search")
                            .label(self.t("Search", "Tìm kiếm"))
                            .disabled(self.selection.is_none() || self.busy)
                            .on_click(cx.listener(|this, _, _, cx| this.search(cx))),
                    )
                    .child(
                        Button::new("sort")
                            .label(match self.sort {
                                IdentitySort::UidAsc => "UID ↑",
                                IdentitySort::UidDesc => "UID ↓",
                                IdentitySort::NameAsc => "A–Z",
                                IdentitySort::NameDesc => "Z–A",
                            })
                            .disabled(self.selection.is_none() || self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sort = match this.sort {
                                    IdentitySort::UidAsc => IdentitySort::UidDesc,
                                    IdentitySort::UidDesc => IdentitySort::NameAsc,
                                    IdentitySort::NameAsc => IdentitySort::NameDesc,
                                    IdentitySort::NameDesc => IdentitySort::UidAsc,
                                };
                                this.search(cx);
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .child(DataTable::new(&self.table)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("prev")
                            .label(self.t("Previous", "Trang trước"))
                            .disabled(self.offset == 0 || self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.browse(this.offset.saturating_sub(PAGE_SIZE), cx)
                            })),
                    )
                    .child(
                        Button::new("next")
                            .label(self.t("Next", "Trang sau"))
                            .disabled(end >= total || self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.browse(this.offset + PAGE_SIZE, cx)
                            })),
                    )
                    .child(
                        Button::new("inspect")
                            .primary()
                            .label(self.t("Inspect selected", "Xem bản ghi"))
                            .disabled(
                                self.busy
                                    || self.selection.is_none()
                                    || self.table.read(cx).selected_row().is_none(),
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.inspect(cx))),
                    ),
            )
    }
    pub(in crate::ui) fn inspector(
        &self,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let mut panel = div()
            .w_96()
            .when(compact, |panel| panel.w(px(310.)).min_w_0())
            .flex_none()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .border_l_1()
            .border_color(theme.border);
        let Some(inspection) = self.inspection.as_ref() else {
            return panel
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("Record details", "Chi tiết bản ghi")),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(self.t(
                            "Select a row, then inspect it.",
                            "Chọn một dòng rồi xem chi tiết.",
                        )),
                );
        };
        let name = self.details.name.clone();
        panel = panel
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "UID {} · {}",
                        self.details.uid,
                        if self.editor() { "Editor" } else { "Realism" }
                    )),
            );
        if self.kind == EntityKind::Club
            && let Ok(uid) = self.details.uid.parse::<i32>()
        {
            let managed = self
                .selection
                .as_ref()
                .and_then(|s| s.context.managed_club.as_ref())
                .is_some_and(|club| club.uid == uid);
            panel = panel.child(
                Button::new("managed-club")
                    .label(if managed {
                        self.t("Clear managed club", "Bỏ CLB quản lý")
                    } else {
                        self.t("Set managed club", "Chọn CLB quản lý")
                    })
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(id) = this.id() {
                            this.start(
                                Request::ManagedClub {
                                    id,
                                    uid: (!managed).then_some(uid),
                                },
                                cx,
                            );
                        }
                    })),
            );
        }
        if inspection.roles.is_some() {
            panel = panel.child(
                Button::new("scout-add-player")
                    .outline()
                    .label(self.t(
                        "Add to scouting shortlist",
                        "Thêm vào danh sách tuyển trạch",
                    ))
                    .disabled(self.busy || self.scout.at_limit())
                    .on_click(cx.listener(|this, _, _, cx| this.add_scout_player(cx))),
            );
        }
        if inspection.roles.is_some() {
            panel = panel.child(
                Button::new("development-open")
                    .label(self.t("Player Development", "Phát triển cầu thủ"))
                    .outline()
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.open_development(window, cx))),
            );
        }
        let mut sections = ProfileSection::ORDER
            .map(|group| {
                let label = match group {
                    ProfileSection::Overview => self.t("Info", "Thông tin"),
                    ProfileSection::Attributes if self.kind == EntityKind::Staff => {
                        self.t("Coaching", "Huấn luyện")
                    }
                    ProfileSection::Attributes => self.t("Attributes", "Chỉ số"),
                    ProfileSection::Positions => self.t("Positions", "Vị trí"),
                    ProfileSection::Contract => self.t("Contract", "Hợp đồng"),
                    ProfileSection::International => self.t("International", "Đội tuyển"),
                    ProfileSection::Roster => self.t("Roster counts", "Số nhân sự"),
                    ProfileSection::Finance => self.t("Finance", "Tài chính"),
                    ProfileSection::Facilities => self.t("Facilities", "Cơ sở vật chất"),
                    ProfileSection::Capacity => self.t("Capacity", "Sức chứa"),
                    ProfileSection::Location => self.t("Location", "Vị trí địa lý"),
                    ProfileSection::Restricted => self.t("Editor data", "Dữ liệu Editor"),
                };
                (Section::Profile(group), label)
            })
            .to_vec();
        sections.extend([
            (Section::Roles, self.t("Roles", "Vai trò")),
            (Section::Ability, self.t("Ability", "Năng lực")),
            (Section::Draft, self.t("Draft", "Bản nháp")),
            (Section::Presets, self.t("Presets", "Thiết lập sẵn")),
        ]);
        panel = panel.child(
            div().flex().flex_wrap().gap_1().children(
                sections
                    .into_iter()
                    .enumerate()
                    .filter(|(_, (section, _))| match section {
                        Section::Roles => inspection.roles.is_some(),
                        Section::Ability => inspection.ability.is_some(),
                        Section::Draft => inspection.drafts.is_some(),
                        Section::Presets => inspection.drafts.as_ref().is_some_and(|fields| {
                            matches!(fields.kind, DraftEntity::Player | DraftEntity::Club)
                        }),
                        Section::Profile(ProfileSection::Overview) => true,
                        Section::Profile(group) => !self.details.rows(*group).is_empty(),
                    })
                    .map(|(index, (section, label))| {
                        let b = Button::new(("section", index))
                            .small()
                            .label(label)
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.section != section {
                                    this.clear_preview();
                                }
                                this.section = section;
                                cx.notify();
                            }));
                        if self.section == section {
                            b.primary()
                        } else {
                            b.ghost()
                        }
                    }),
            ),
        );
        let mut content = div()
            .id("detail-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2();
        match self.section {
            Section::Profile(group) => {
                let rows = self.details.rows(group);
                let vietnamese = matches!(self.language, Language::Vietnamese);
                if group == ProfileSection::International {
                    content =
                        content.child(div().text_sm().text_color(theme.muted_foreground).child(
                            self.t(
                                "International career totals; not club-season statistics.",
                                "Tổng thành tích đội tuyển; không phải thống kê mùa giải CLB.",
                            ),
                        ));
                }
                content = content.children(rows.iter().map(|row| {
                    let color = row.tier.map(|tier| {
                        rgb(if self.dark {
                            DARK_TIERS[tier]
                        } else {
                            LIGHT_TIERS[tier]
                        })
                        .into()
                    });
                    colored_property(row.label(vietnamese), row.value(vietnamese), color, cx)
                }));
            }
            Section::Roles => {
                if let Some(roles) = &inspection.roles {
                    content =
                        content
                            .child(div().text_sm().text_color(theme.muted_foreground).child(
                                self.t(
                                    "Derived role-fit · coverage",
                                    "Độ phù hợp ước tính · độ phủ",
                                ),
                            ))
                            .children(roles.roles.iter().map(|role| {
                                property(
                                    role.title.to_owned(),
                                    format!(
                                        "{} · {:.0}%",
                                        role.score
                                            .map(|score| score.to_string())
                                            .unwrap_or_else(|| "—".into()),
                                        role.coverage * 100.0
                                    ),
                                    cx,
                                )
                            }));
                }
            }
            Section::Ability => {
                if let Some(ability) = &inspection.ability {
                    content = content.child(div().text_sm().text_color(theme.muted_foreground).child(self.t("Editor only · Advisory RCA, never auto-matched or certified for writing.", "Chỉ Editor · RCA tham khảo, không tự cân bằng hay được chứng nhận ghi.")));
                    for (label, snapshot) in [
                        (self.t("Source", "Nguồn"), Some(&ability.source)),
                        (
                            self.t("Applied draft", "Bản nháp đã áp dụng"),
                            ability.draft.as_ref(),
                        ),
                    ] {
                        if let Some(snapshot) = snapshot {
                            let local_value = |v: Option<u16>| {
                                v.map(|n| n.to_string()).unwrap_or_else(|| "—".into())
                            };
                            let values = [
                                ("CA", local_value(snapshot.ca)),
                                ("PA", local_value(snapshot.pa)),
                                (
                                    self.t("Remaining potential", "Tiềm năng còn lại"),
                                    snapshot
                                        .remaining_potential
                                        .map(|n| n.to_string())
                                        .unwrap_or_else(|| "—".into()),
                                ),
                                (
                                    self.t("Advisory RCA", "RCA tham khảo"),
                                    local_value(snapshot.advisory_rca),
                                ),
                                (
                                    self.t("Position", "Vị trí"),
                                    snapshot
                                        .rca_diagnostics
                                        .selected_position
                                        .unwrap_or("—")
                                        .into(),
                                ),
                                (
                                    self.t("Weight coverage", "Độ phủ trọng số"),
                                    format!(
                                        "{:.0}%",
                                        snapshot.rca_diagnostics.observed_weight_coverage * 100.0
                                    ),
                                ),
                                (
                                    self.t("Diagnostic status", "Trạng thái phân tích"),
                                    snapshot.rca_diagnostics.status.into(),
                                ),
                            ];
                            content = content
                                .child(
                                    div()
                                        .mt_2()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(label),
                                )
                                .children(
                                    values.into_iter().map(|(k, v)| property(k.into(), v, cx)),
                                );
                        }
                    }
                }
            }
            Section::Presets => {
                if let Some(fields) = &inspection.drafts {
                    content = content.child(self.preset_panel(fields.kind, fields.uid, cx));
                }
            }
            Section::Draft => {
                if let Some(fields) = &inspection.drafts {
                    content = content.child(self.draft_fields_panel(fields, cx));
                }
            }
        }
        panel.child(content)
    }
}
