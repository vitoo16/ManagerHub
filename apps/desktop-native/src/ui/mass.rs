//! Dedicated bounded mass editor and applied-draft review, backed by the existing session.
use super::{AppView, DraftEntity, Request, display_value, property};
use crate::{
    draft_ui::{Group, InputError, MassInput, MassMode, group},
    workspace::DRAFT_PAGE_SIZE,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
    },
    *,
};
use managerhub_domain::drafts::{MAX_TRANSACTION_FIELDS, registry};
use managerhub_save_session::{BatchRequest, DraftFields, DraftPage};
use std::collections::BTreeSet;

pub(super) struct MassForm {
    mode: MassMode,
    all: bool,
    search: Entity<InputState>,
    club: Entity<InputState>,
    age: Entity<InputState>,
    ca: Entity<InputState>,
    morale: Entity<InputState>,
    value: Entity<InputState>,
    group: Option<Group>,
    field: Option<&'static str>,
    _subscriptions: Vec<Subscription>,
}

impl MassForm {
    pub(super) fn new(mode: MassMode, window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx));
        let club = cx.new(|cx| InputState::new(window, cx));
        let age = cx.new(|cx| InputState::new(window, cx));
        let ca = cx.new(|cx| InputState::new(window, cx));
        let morale = cx.new(|cx| InputState::new(window, cx));
        let value = cx.new(|cx| InputState::new(window, cx));
        let subscriptions = [&search, &club, &age, &ca, &morale, &value]
            .into_iter()
            .map(|state| {
                cx.subscribe(state, |this, _, event, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.clear_preview();
                        cx.notify();
                    }
                })
            })
            .collect();
        Self {
            mode,
            all: false,
            search,
            club,
            age,
            ca,
            morale,
            value,
            group: None,
            field: None,
            _subscriptions: subscriptions,
        }
    }
    fn request(&self, cx: &App) -> Result<BatchRequest, InputError> {
        MassInput {
            mode: self.mode,
            all: self.all,
            search: &self.search.read(cx).value(),
            club: &self.club.read(cx).value(),
            age: &self.age.read(cx).value(),
            ca: &self.ca.read(cx).value(),
            morale: &self.morale.read(cx).value(),
            field: self.field,
            value: &self.value.read(cx).value(),
        }
        .request()
    }
}

fn choice(button: Button, selected: bool) -> Button {
    if selected {
        button.primary()
    } else {
        button.outline()
    }
}

fn labeled_input(
    label: impl Into<SharedString>,
    input: &Entity<InputState>,
    disabled: bool,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().child(label.into()))
        .child(Input::new(input).disabled(disabled))
}

impl AppView {
    pub(super) fn open_mass(
        &mut self,
        mode: MassMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy || !self.editor() {
            return;
        }
        self.clear_inspection();
        self.squad = None;
        self.scout.visible = false;
        self.planning = None;
        self.matchday = None;
        self.draft_page = None;
        self.mass = Some(MassForm::new(mode, window, cx));
        self.error = None;
        cx.notify();
    }

    pub(super) fn mass_panel(&self, form: &MassForm, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = form.mode.kind();
        let fields = registry(kind);
        let groups: BTreeSet<_> = fields
            .iter()
            .filter(|(_, spec)| spec.mass_editable())
            .map(|(field, _)| group(kind, field))
            .collect();
        let active_group = form.group.or_else(|| groups.first().copied());
        let ready = form.request(cx);
        let mut config = div().id("mass-config").flex_1().min_w_0().min_h_0().overflow_y_scroll()
            .p_4().flex().flex_col().gap_3()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(self.t("Mass Edit", "Chỉnh sửa hàng loạt")))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Choose a scope and fields. Review the exact changes before applying to the session draft.",
                "Chọn phạm vi và trường. Xem trước thay đổi chính xác rồi mới áp dụng vào bản nháp của phiên.",
            )))
            .child(div().flex().flex_wrap().gap_1().children([
                (MassMode::Quick, self.t("Quick CA / morale", "CA / tinh thần")),
                (MassMode::Player, self.t("Players", "Cầu thủ")),
                (MassMode::Staff, self.t("Staff", "Nhân sự")),
                (MassMode::Club, self.t("Clubs", "CLB")),
            ].into_iter().enumerate().map(|(i,(mode,label))| choice(
                Button::new(("mass-mode",i)).small().label(label).disabled(self.busy)
                    .on_click(cx.listener(move |this,_,window,cx| this.open_mass(mode,window,cx))),
                form.mode == mode
            ))))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("1 · Target scope", "1 · Phạm vi")))
            .child(div().flex().flex_wrap().gap_1()
                .child(choice(Button::new("mass-filtered").label(self.t("Filtered records", "Bản ghi theo bộ lọc"))
                    .disabled(self.busy).on_click(cx.listener(|this,_,_,cx| {
                        if let Some(form) = this.mass.as_mut() { form.all=false; }
                        this.clear_preview(); cx.notify();
                    })), !form.all))
                .child(choice(Button::new("mass-all").label(self.t("All records of this type", "Tất cả bản ghi loại này"))
                    .disabled(self.busy).on_click(cx.listener(|this,_,_,cx| {
                        if let Some(form) = this.mass.as_mut() { form.all=true; }
                        this.clear_preview(); cx.notify();
                    })), form.all)))
            .child(labeled_input(self.t("Search name / UID / club / nation", "Tìm tên / UID / CLB / quốc gia"), &form.search, self.busy || form.all));
        if kind != DraftEntity::Club {
            config = config.child(labeled_input(
                self.t("Club UID (optional)", "UID CLB (tùy chọn)"),
                &form.club,
                self.busy || form.all,
            ));
            if let Some(club) = self
                .selection
                .as_ref()
                .and_then(|s| s.context.managed_club.as_ref())
            {
                let uid = club.uid;
                config = config.child(
                    Button::new("mass-managed")
                        .small()
                        .outline()
                        .label(format!(
                            "{} · #{uid}",
                            self.t("Use managed club", "Dùng CLB đang quản lý")
                        ))
                        .disabled(self.busy || form.all)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(form) = &this.mass {
                                form.club.update(cx, |input, cx| {
                                    input.set_value(uid.to_string(), window, cx)
                                });
                            }
                            this.clear_preview();
                            cx.notify();
                        })),
                );
            }
        }
        if kind == DraftEntity::Player {
            config = config.child(labeled_input(
                self.t(
                    "Maximum age (14–99, optional)",
                    "Tuổi tối đa (14–99, tùy chọn)",
                ),
                &form.age,
                self.busy,
            ));
        }
        config = config.child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(self.t("2 · Proposed fields", "2 · Trường cần sửa")),
        );
        if form.mode == MassMode::Quick {
            config = config
                .child(labeled_input(
                    self.t("Actual CA (1–200, optional)", "CA thực (1–200, tùy chọn)"),
                    &form.ca,
                    self.busy,
                ))
                .child(labeled_input(
                    self.t("Morale (1–20, optional)", "Tinh thần (1–20, tùy chọn)"),
                    &form.morale,
                    self.busy,
                ));
        } else {
            config = config
                .child(div().flex().flex_wrap().gap_1().children(
                    groups.into_iter().enumerate().map(|(i, g)| {
                        choice(
                            Button::new(("mass-group", i))
                                .small()
                                .label(g.label(self.vi()))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(form) = this.mass.as_mut() {
                                        form.group = Some(g);
                                        form.field = None;
                                    }
                                    this.clear_preview();
                                    cx.notify();
                                })),
                            active_group == Some(g),
                        )
                    }),
                ))
                .child(
                    div().flex().flex_wrap().gap_1().children(
                        fields
                            .iter()
                            .filter(|(f, spec)| {
                                spec.mass_editable() && Some(group(kind, f)) == active_group
                            })
                            .enumerate()
                            .map(|(i, (field, _))| {
                                let field = field.as_str();
                                choice(
                                    Button::new(("mass-field", i))
                                        .small()
                                        .label(self.field_label(kind, field))
                                        .disabled(self.busy)
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            if let Some(form) = this.mass.as_mut() {
                                                form.field = Some(field);
                                                form.value.update(cx, |input, cx| {
                                                    input.set_value("", window, cx)
                                                });
                                            }
                                            this.clear_preview();
                                            cx.notify();
                                        })),
                                    form.field == Some(field),
                                )
                            }),
                    ),
                );
            if let Some(field) = form.field
                && let Some([min, max]) = fields[field].range()
            {
                config = config.child(labeled_input(
                    format!(
                        "{} · {} ({min}…{max})",
                        self.t("New value", "Giá trị mới"),
                        self.field_label(kind, field)
                    ),
                    &form.value,
                    self.busy,
                ));
            }
        }
        let hint = match &ready {
            Ok(_) => self.t(
                "Ready to preview the selected scope.",
                "Sẵn sàng xem trước phạm vi đã chọn.",
            ),
            Err(InputError::Scope) => self.t(
                "Enter a search or club UID, or explicitly select all records.",
                "Nhập tìm kiếm hoặc UID CLB, hoặc chọn rõ tất cả bản ghi.",
            ),
            Err(InputError::Search) => self.t("Search is too long.", "Từ khóa quá dài."),
            Err(InputError::Club) => self.t("Enter a valid club UID.", "Nhập UID CLB hợp lệ."),
            Err(InputError::Age) => self.t(
                "Enter a whole age between 14 and 99.",
                "Nhập tuổi nguyên từ 14 đến 99.",
            ),
            Err(InputError::Field) => self.t(
                "Select an editable field.",
                "Chọn trường được phép sửa hàng loạt.",
            ),
            Err(InputError::Value) => self.t(
                "Enter at least one valid whole number within its limits.",
                "Nhập ít nhất một số nguyên hợp lệ trong phạm vi.",
            ),
        };
        config = config
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(hint),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{} · {MAX_TRANSACTION_FIELDS}",
                        self.t(
                            "Maximum changed fields per transaction",
                            "Số trường thay đổi tối đa mỗi giao dịch"
                        )
                    )),
            )
            .child(
                Button::new("mass-preview")
                    .primary()
                    .label(self.t("Preview mass edit", "Xem trước sửa hàng loạt"))
                    .disabled(self.busy || ready.is_err())
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let (Some(id), Some(form)) = (this.id(), this.mass.as_ref())
                            && let Ok(batch) = form.request(cx)
                        {
                            this.start(Request::Mass { id, batch }, cx);
                        }
                    })),
            );
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .child(config)
            .child(
                div()
                    .id("mass-review")
                    .w_96()
                    .flex_none()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .border_l_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("3 · Review", "3 · Xem trước")),
                    )
                    .child(if self.preview.is_none() && self.batch_counts.is_none() {
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "No preview yet. The original save remains unchanged.",
                                "Chưa có xem trước. Tệp save gốc không thay đổi.",
                            ))
                            .into_any_element()
                    } else {
                        self.preview_panel(cx).into_any_element()
                    }),
            )
    }

    pub(super) fn open_draft_review(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.busy || !self.editor() {
            return;
        }
        if let Some(id) = self.id() {
            self.start(Request::DraftPage { id, offset }, cx);
        }
    }
    pub(super) fn draft_review(
        &self,
        page: &DraftPage,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let end = (page.offset + page.changes.len()).min(page.total);
        let start = if page.total == 0 { 0 } else { page.offset + 1 };
        div().flex_1().min_w_0().min_h_0().p_4().flex().flex_col().gap_3()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(self.t("Applied draft changes", "Thay đổi trong bản nháp")))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Original value → current staged value. Undo or redo from the shared session history; no file is written.",
                "Giá trị gốc → giá trị bản nháp hiện tại. Hoàn tác/làm lại từ lịch sử chung; không ghi tệp.")))
            .child(div().flex_1().min_h_0().id("draft-changes").overflow_y_scroll().flex().flex_col()
                .when(page.total==0, |d| d.child(self.t("No staged changes.", "Chưa có thay đổi bản nháp.")))
                .children(page.changes.iter().map(|change| property(
                    format!("{} #{} · {}", self.draft_kind_label(change.key.kind),change.key.uid,self.field_label(change.key.kind,change.key.field)),
                    format!("{} → {}",display_value(&change.original),display_value(&change.value)),cx
                ))))
            .child(div().flex().items_center().gap_2()
                .child(Button::new("draft-page-prev").label(self.t("Previous","Trang trước"))
                    .disabled(self.busy || page.offset==0).on_click(cx.listener(move |this,_,_,cx| this.open_draft_review(start.saturating_sub(1+DRAFT_PAGE_SIZE),cx))))
                .child(div().flex_1().child(format!("{start}–{end} / {}",page.total)))
                .child(Button::new("draft-page-next").label(self.t("Next","Trang sau"))
                    .disabled(self.busy || end>=page.total).on_click(cx.listener(move |this,_,_,cx| this.open_draft_review(end,cx)))))
    }
}

impl AppView {
    pub(super) fn draft_fields_panel(
        &self,
        fields: &DraftFields,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        const PAGE: usize = 12;
        let groups: BTreeSet<_> = fields
            .fields
            .iter()
            .map(|f| group(fields.kind, f.key.field))
            .collect();
        let active_group = self.field_group.or_else(|| groups.first().copied());
        let indices: Vec<_> = fields
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| Some(group(fields.kind, f.key.field)) == active_group)
            .map(|(i, _)| i)
            .collect();
        let end = (self.field_offset + PAGE).min(indices.len());
        let start = self.field_offset.min(end);
        let mut panel =
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Staged edits only. The original file is not modified.",
                            "Chỉ chỉnh bản nháp. Tệp gốc không bị sửa.",
                        )),
                )
                .child(div().flex().flex_wrap().gap_1().children(
                    groups.into_iter().enumerate().map(|(i, g)| {
                        choice(
                            Button::new(("draft-group", i))
                                .small()
                                .label(g.label(self.vi()))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.field_group = Some(g);
                                    this.field_offset = 0;
                                    this.field = None;
                                    this.clear_preview();
                                    cx.notify();
                                })),
                            active_group == Some(g),
                        )
                    }),
                ))
                .children(indices[start..end].iter().map(|&index| {
                    let field = &fields.fields[index];
                    choice(
                        Button::new(("draft-field", index))
                            .small()
                            .label(format!(
                                "{} · {}",
                                self.field_label(field.key.kind, field.key.field),
                                display_value(&field.value)
                            ))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.field = Some(index);
                                this.clear_preview();
                                if let Some(f) = this
                                    .inspection
                                    .as_ref()
                                    .and_then(|v| v.drafts.as_ref())
                                    .and_then(|v| v.fields.get(index))
                                {
                                    let value = display_value(&f.value);
                                    this.input
                                        .update(cx, |input, cx| input.set_value(value, window, cx));
                                }
                                cx.notify();
                            })),
                        self.field == Some(index),
                    )
                }))
                .when(indices.len() > PAGE, |panel| {
                    panel.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("field-prev")
                                    .small()
                                    .label(self.t("Previous", "Trước"))
                                    .disabled(self.busy || start == 0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.field_offset = this.field_offset.saturating_sub(PAGE);
                                        cx.notify();
                                    })),
                            )
                            .child(div().flex_1().text_sm().child(format!(
                                "{}–{end} / {}",
                                start + 1,
                                indices.len()
                            )))
                            .child(
                                Button::new("field-next")
                                    .small()
                                    .label(self.t("Next", "Sau"))
                                    .disabled(self.busy || end >= indices.len())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.field_offset += PAGE;
                                        cx.notify();
                                    })),
                            ),
                    )
                });
        if let Some(field) = self.field.and_then(|i| fields.fields.get(i)) {
            let label = self.field_label(field.key.kind, field.key.field);
            let hint = field
                .key
                .spec()
                .range()
                .map_or_else(|| "YYYY-MM-DD".into(), |[min, max]| format!("{min}…{max}"));
            panel = panel
                .child(labeled_input(
                    format!("{label} ({hint})"),
                    &self.input,
                    self.busy,
                ))
                .child(property(
                    self.t("Original value", "Giá trị gốc").into(),
                    display_value(&field.original),
                    cx,
                ))
                .child(
                    Button::new("preview")
                        .label(self.t("Preview change", "Xem trước thay đổi"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| this.preview_field(cx))),
                );
        }
        panel.child(self.preview_panel(cx))
    }
}
