//! Preset selection and bounded draft preview; all planning and validation live in Rust core.
use super::{AppView, DraftEntity, Language, Request, display_value, friendly, property};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};
use managerhub_domain::draft_presets::{PresetTarget, preset, presets};

const PREVIEW_PAGE_SIZE: usize = 12;

fn label(language: Language, id: &str) -> String {
    if matches!(language, Language::Vietnamese) {
        let translated = match id {
            "inspire_morale" => Some("Khích lệ tinh thần"),
            "match_ca_to_pa" => Some("Đưa CA bằng PA"),
            "wonderkid_pa_200" => Some("Thần đồng (PA 200)"),
            "perfect_model_professional" => Some("Cầu thủ chuyên nghiệp mẫu mực"),
            "natural_all_positions" => Some("Độ thuần thục vị trí tối đa"),
            "extend_contract_5y" => Some("Gia hạn hợp đồng 5 năm"),
            "inspire_team" => Some("Khích lệ cả đội"),
            "heal_fitness_morale_team" => Some("Nâng thể lực và tinh thần cả đội"),
            "match_squad_ca_pa" => Some("Đưa CA bằng PA cả đội"),
            "boost_finances_facilities" => Some("Nâng cơ sở vật chất và tài chính"),
            _ => None,
        };
        if let Some(translated) = translated {
            return translated.into();
        }
    }
    preset(id).map_or_else(|| id.into(), |specification| specification.label().into())
}

impl AppView {
    pub(super) fn preset_panel(
        &self,
        kind: DraftEntity,
        uid: i32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut panel = div().flex().flex_col().gap_2().child(
            div().text_sm().text_color(cx.theme().muted_foreground).child(self.t(
                "Choose a preset to preview. Only staged drafts change; the original save remains protected.",
                "Chọn thiết lập để xem trước. Chỉ thay đổi bản nháp, không sửa tệp save gốc.",
            )),
        );
        for (target, heading) in [
            (
                PresetTarget::Player,
                self.t("Selected player", "Cầu thủ đã chọn"),
            ),
            (PresetTarget::Club, self.t("Selected club", "CLB đã chọn")),
            (
                PresetTarget::Squad,
                self.t(
                    "Entire selected club's squad",
                    "Toàn bộ đội hình CLB đã chọn",
                ),
            ),
        ] {
            if !matches!(
                (kind, target),
                (DraftEntity::Player, PresetTarget::Player)
                    | (DraftEntity::Club, PresetTarget::Club | PresetTarget::Squad)
            ) {
                continue;
            }
            panel = panel
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child(format!("{heading} · UID {uid}")),
                )
                .children(
                    presets()
                        .filter(|(_, specification)| specification.target() == target)
                        .map(|(id, _)| {
                            let button = Button::new(id)
                                .small()
                                .label(label(self.language, id))
                                .disabled(self.busy || !self.editor())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(selection) = this.id() {
                                        this.start(
                                            Request::Preset {
                                                id: selection,
                                                kind,
                                                uid,
                                                preset: id.into(),
                                            },
                                            cx,
                                        );
                                    }
                                }));
                            if self.preview_preset.as_deref() == Some(id) {
                                button.primary()
                            } else {
                                button.outline()
                            }
                        }),
                );
        }
        panel.child(self.preview_panel(cx))
    }

    pub(super) fn preview_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut panel = div().flex().flex_col().gap_2();
        if self.preview.is_none() && self.batch_counts.is_none() {
            return panel;
        }
        panel = panel
            .border_t_1()
            .border_color(cx.theme().border)
            .pt_3()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Review draft changes", "Xem trước thay đổi")),
            );
        if let Some(id) = self.preview_preset.as_ref() {
            panel = panel.child(div().text_sm().child(label(self.language, id)));
        }
        if let Some(counts) = self.batch_counts.as_ref() {
            panel = panel
                .child(property(
                    self.t("Matched records", "Bản ghi phù hợp").into(),
                    counts.matched.to_string(),
                    cx,
                ))
                .child(property(
                    self.t("Changed records", "Bản ghi thay đổi").into(),
                    counts.changed.to_string(),
                    cx,
                ))
                .child(property(
                    self.t("Unavailable records", "Bản ghi không khả dụng")
                        .into(),
                    counts.unavailable.to_string(),
                    cx,
                ))
                .child(property(
                    self.t("Unchanged records", "Bản ghi không đổi").into(),
                    counts.unchanged.to_string(),
                    cx,
                ));
        }
        if let Some(preview) = self
            .preview
            .as_ref()
            .filter(|preview| !preview.changes.is_empty())
        {
            let total = preview.changes.len();
            let end = (self.preview_offset + PREVIEW_PAGE_SIZE).min(total);
            let start = self.preview_offset.min(end);
            panel = panel
                .children(preview.changes[start..end].iter().map(|change| {
                    let entity = match change.key.kind {
                        DraftEntity::Player => self.t("Player", "Cầu thủ"),
                        DraftEntity::Staff => self.t("Staff", "Nhân sự"),
                        DraftEntity::Club => self.t("Club", "CLB"),
                        DraftEntity::Stadium => self.t("Stadium", "Sân vận động"),
                    };
                    property(
                        format!(
                            "{entity} #{} · {}",
                            change.key.uid,
                            friendly(change.key.field)
                        ),
                        format!(
                            "{} → {}",
                            display_value(&change.before),
                            display_value(&change.after)
                        ),
                        cx,
                    )
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_1()
                        .child(
                            Button::new("preview-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(self.busy || start == 0)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.preview_offset =
                                        this.preview_offset.saturating_sub(PREVIEW_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .text_sm()
                                .child(format!("{}–{end} / {total}", start + 1)),
                        )
                        .child(
                            Button::new("preview-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(self.busy || end >= total)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.preview_offset += PREVIEW_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    Button::new("apply")
                        .primary()
                        .label(format!(
                            "{} ({total})",
                            self.t("Apply all to draft", "Áp dụng toàn bộ vào nháp")
                        ))
                        .disabled(self.busy || !self.editor())
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let (Some(id), Some(preview)) = (this.id(), this.preview.as_ref()) {
                                this.start(
                                    Request::Apply {
                                        id,
                                        token: preview.token.clone(),
                                    },
                                    cx,
                                );
                            }
                        })),
                );
        } else {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No applicable changes. Nothing to apply.",
                        "Không có thay đổi hợp lệ để áp dụng.",
                    )),
            );
        }
        panel.child(
            Button::new("discard-preview")
                .ghost()
                .label(self.t("Dismiss preview", "Đóng xem trước"))
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.clear_preview();
                    cx.notify();
                })),
        )
    }
}
