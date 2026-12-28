//! Custom User JSON Preset Manager (`%LOCALAPPDATA%\ManagerHub\presets\user-presets.json`).
//!
//! Lets power users save their staged player drafts as reusable JSON presets, apply any
//! preset to any player (staging strictly verified `LiveField` diffs into local draft for
//! `Ctrl+S` review & CAS apply), share presets via JSON clipboard Export/Import, and load
//! curated football archetype templates.

use super::*;
use managerhub_fm_live::writer::LiveField;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MAX_USER_PRESETS: usize = 50;
const PRESET_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct UserPlayerPreset {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub fields: BTreeMap<String, i32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct PresetStore {
    pub version: u32,
    pub presets: Vec<UserPlayerPreset>,
}

impl Default for PresetStore {
    fn default() -> Self {
        Self {
            version: PRESET_SCHEMA_VERSION,
            presets: Vec::new(),
        }
    }
}

const KNOWN_ATTRIBUTE_KEYS: &[&str] = &[
    "corners",
    "crossing",
    "dribbling",
    "finishing",
    "firstTouch",
    "freekicks",
    "heading",
    "longShots",
    "longthrows",
    "marking",
    "passing",
    "penaltyTaking",
    "tackling",
    "technique",
    "aggression",
    "anticipation",
    "bravery",
    "composure",
    "concentration",
    "creativity",
    "decisions",
    "determination",
    "flair",
    "influence",
    "offTheBall",
    "positioning",
    "teamwork",
    "workrate",
    "acceleration",
    "agility",
    "balance",
    "jumping",
    "naturalFitness",
    "pace",
    "stamina",
    "strength",
    "aerialAbility",
    "commandOfArea",
    "communication",
    "eccentricity",
    "handling",
    "kicking",
    "oneOnOnes",
    "reflexes",
    "rushingOut",
    "tendencyToPunch",
    "throwing",
    "leftFoot",
    "rightFoot",
];

/// Validate a preset's fields strictly against `LiveField::from_draft_key` and legal FM2013 bounds.
pub(super) fn validate_preset(preset: &UserPlayerPreset) -> Result<(), String> {
    if preset.name.trim().is_empty() || preset.name.len() > 80 {
        return Err("Preset name must be 1..=80 characters.".into());
    }
    if preset.fields.is_empty() || preset.fields.len() > 80 {
        return Err("Preset must contain 1..=80 valid fields.".into());
    }
    for (key, &val) in &preset.fields {
        let field = LiveField::from_draft_key(key)
            .map_err(|_| format!("Unsupported live field key: {key}"))?;
        match &field {
            LiveField::Attribute(attr) if !KNOWN_ATTRIBUTE_KEYS.contains(&attr.as_str()) => {
                return Err(format!("Unknown FM2013 attribute key: {attr}"));
            }
            LiveField::Position(code)
                if !crate::live_review::ALL_POSITIONS.contains(&code.as_str()) =>
            {
                return Err(format!("Unknown FM2013 position code: {code}"));
            }
            _ => {}
        }
        let range = field.valid_range();
        if !range.contains(&val) {
            return Err(format!(
                "Field '{key}' value {val} outside legal range {}..={}.",
                range.start(),
                range.end()
            ));
        }
    }
    Ok(())
}

fn preset_store_path() -> Option<PathBuf> {
    let base = dirs::data_local_dir()?;
    Some(
        base.join("ManagerHub")
            .join("presets")
            .join("user-presets.json"),
    )
}

pub(super) fn load_preset_store_from(path: &Path) -> PresetStore {
    let Ok(text) = std::fs::read_to_string(path) else {
        return PresetStore::default();
    };
    let Ok(mut store) = serde_json::from_str::<PresetStore>(&text) else {
        return PresetStore::default();
    };
    store.presets.retain(|p| validate_preset(p).is_ok());
    store.presets.truncate(MAX_USER_PRESETS);
    store
}

pub(super) fn save_preset_store_to(path: &Path, store: &PresetStore) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

fn starter_presets() -> Vec<UserPlayerPreset> {
    vec![
        UserPlayerPreset {
            id: "starter-complete-forward".into(),
            name: "Complete Forward 17+".into(),
            description:
                "Finishing, Off The Ball, Composure, Pace, Acceleration & First Touch → 17".into(),
            fields: BTreeMap::from([
                ("finishing".into(), 17),
                ("offTheBall".into(), 17),
                ("composure".into(), 17),
                ("firstTouch".into(), 17),
                ("technique".into(), 17),
                ("pace".into(), 17),
                ("acceleration".into(), 17),
                ("anticipation".into(), 17),
            ]),
        },
        UserPlayerPreset {
            id: "starter-deep-playmaker".into(),
            name: "Deep-Lying Playmaker 17+".into(),
            description: "Passing, Creativity, Decisions, First Touch, Technique & Teamwork → 17"
                .into(),
            fields: BTreeMap::from([
                ("passing".into(), 17),
                ("creativity".into(), 17),
                ("decisions".into(), 17),
                ("firstTouch".into(), 17),
                ("technique".into(), 17),
                ("composure".into(), 17),
                ("teamwork".into(), 17),
                ("positioning".into(), 16),
            ]),
        },
        UserPlayerPreset {
            id: "starter-ball-playing-dc".into(),
            name: "Ball-Playing Defender 17+".into(),
            description: "Marking, Tackling, Positioning, Heading, Concentration & Strength → 17"
                .into(),
            fields: BTreeMap::from([
                ("marking".into(), 17),
                ("tackling".into(), 17),
                ("positioning".into(), 17),
                ("heading".into(), 17),
                ("concentration".into(), 17),
                ("anticipation".into(), 17),
                ("strength".into(), 17),
                ("passing".into(), 15),
            ]),
        },
    ]
}

/// Compute verified `(field_key, base_value, target_value)` diffs when applying a preset to a player.
pub(super) fn diff_preset_against_player(
    roster: &managerhub_fm_live::RosterObservation,
    player: &CandidatePlayer,
    preset: &UserPlayerPreset,
) -> Vec<(String, i32, i32)> {
    let Some(input) = analysis::build_rca_input(roster, player) else {
        return Vec::new();
    };
    let editor = player.editor_values();
    let mut edits = Vec::new();
    for (key, &target) in &preset.fields {
        let Some(base) = crate::live_review::observed_extended(&input, editor, key) else {
            continue;
        };
        if base != target {
            edits.push((key.clone(), base, target));
        }
    }
    edits
}

pub(in crate::ui) struct CustomPresetState {
    pub(in crate::ui) open: bool,
    loaded: bool,
    store: PresetStore,
    pub(super) name_input: Entity<InputState>,
    pub(super) import_input: Entity<InputState>,
    notice: Option<String>,
}

impl CustomPresetState {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        Self {
            open: false,
            loaded: false,
            store: PresetStore::default(),
            name_input: cx.new(|cx| InputState::new(window, cx)),
            import_input: cx.new(|cx| InputState::new(window, cx)),
            notice: None,
        }
    }

    pub(super) fn ensure_loaded(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Some(path) = preset_store_path() {
            self.store = load_preset_store_from(&path);
        }
    }

    pub(in crate::ui) fn open_panel(&mut self) {
        self.ensure_loaded();
        self.open = true;
        self.notice = None;
    }

    pub(in crate::ui) fn close(&mut self) {
        self.open = false;
    }

    fn persist(&mut self) -> Result<(), String> {
        let Some(path) = preset_store_path() else {
            return Err("Local app data folder unavailable.".into());
        };
        save_preset_store_to(&path, &self.store)
    }

    fn upsert(&mut self, preset: UserPlayerPreset) -> Result<(), String> {
        validate_preset(&preset)?;
        if let Some(existing) = self
            .store
            .presets
            .iter_mut()
            .find(|p| p.id == preset.id || p.name.eq_ignore_ascii_case(&preset.name))
        {
            *existing = preset;
        } else {
            if self.store.presets.len() >= MAX_USER_PRESETS {
                return Err(format!(
                    "Maximum {MAX_USER_PRESETS} custom presets reached."
                ));
            }
            self.store.presets.push(preset);
        }
        self.persist()
    }

    fn remove(&mut self, id: &str) -> Result<(), String> {
        self.store.presets.retain(|p| p.id != id);
        self.persist()
    }
}

impl AppView {
    /// Floating Custom JSON Preset Manager modal overlay for live players.
    pub(in crate::ui) fn live_custom_presets_overlay(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        if !self.live.custom_presets.open {
            return None;
        }
        let roster = observation.roster();
        let selected_uid = self.live.selected;
        let selected_player = selected_uid.and_then(|u| roster.player(u));
        let staged_draft_count = selected_uid.map_or(0, |u| self.live.player_draft_count(u));
        let presets = self.live.custom_presets.store.presets.clone();
        let notice = self.live.custom_presets.notice.clone();

        let preset_rows: Vec<Div> = presets
            .into_iter()
            .enumerate()
            .map(|(idx, preset)| {
                let id_del = preset.id.clone();
                let preset_apply = preset.clone();
                let preset_json = serde_json::to_string_pretty(&preset).unwrap_or_default();
                let field_preview: String = preset
                    .fields
                    .iter()
                    .take(5)
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let suffix = if preset.fields.len() > 5 {
                    format!(" +{}", preset.fields.len() - 5)
                } else {
                    String::new()
                };
                div()
                    .p_3()
                    .rounded(px(8.))
                    .bg(cx.theme().muted.opacity(0.45))
                    .border_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(preset.name.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        Button::new(("preset-apply", idx))
                                            .xsmall()
                                            .primary()
                                            .disabled(selected_uid.is_none())
                                            .label(self.t("Apply to Draft", "Nạp vào nháp"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(Admission::Observed(obs)) =
                                                    &this.live_admission
                                                    && let Some(uid) = this.live.selected
                                                    && let Some(p) = obs.roster().player(uid)
                                                {
                                                    let edits = diff_preset_against_player(
                                                        obs.roster(),
                                                        p,
                                                        &preset_apply,
                                                    );
                                                    let changed = this
                                                        .live
                                                        .apply_player_quick_preset(uid, &edits);
                                                    this.live.custom_presets.close();
                                                    this.live.apply_notice = Some(format!(
                                                        "UID {uid} · '{}' ({changed} {}) · {}",
                                                        preset_apply.name,
                                                        this.t("fields staged", "trường đã nạp"),
                                                        this.t(
                                                            "Press Ctrl+S to verify & apply.",
                                                            "Nhấn Ctrl+S để kiểm tra & ghi vào FM."
                                                        )
                                                    ));
                                                }
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new(("preset-copy-json", idx))
                                            .xsmall()
                                            .outline()
                                            .label(self.t("Copy JSON", "Chép JSON"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.write_to_clipboard(
                                                    gpui::ClipboardItem::new_string(
                                                        preset_json.clone(),
                                                    ),
                                                );
                                                this.live.custom_presets.notice = Some(
                                                    this.t(
                                                        "Preset JSON copied to clipboard.",
                                                        "Đã chép JSON preset vào bộ nhớ tạm.",
                                                    )
                                                    .into(),
                                                );
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new(("preset-delete", idx))
                                            .xsmall()
                                            .ghost()
                                            .icon(IconName::Close)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Err(err) =
                                                    this.live.custom_presets.remove(&id_del)
                                                {
                                                    this.live.custom_presets.notice = Some(err);
                                                }
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .when(!preset.description.is_empty(), |card| {
                        card.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(preset.description.clone()),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().primary)
                            .child(format!("{field_preview}{suffix}")),
                    )
            })
            .collect();

        Some(
            div()
                .id("custom-presets-backdrop")
                .absolute()
                .inset_0()
                .bg(Hsla::black().opacity(0.45))
                .flex()
                .justify_center()
                .items_start()
                .pt(px(56.))
                .px_4()
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                    if event.keystroke.key == "escape" {
                        this.live.custom_presets.close();
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .w_full()
                        .max_w(px(640.))
                        .max_h(px(620.))
                        .rounded(px(12.))
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(cx.theme().primary.opacity(0.6))
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .child(
                            div()
                                .p_3()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::BOLD)
                                                .child(self.t(
                                                    "Custom JSON Presets",
                                                    "Quản lý Preset JSON cá nhân",
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(
                                                    selected_player
                                                        .map(|p| {
                                                            format!(
                                                                "{}: {} (#{})",
                                                                self.t("Active player", "Cầu thủ đang mở"),
                                                                p.name(),
                                                                p.uid()
                                                            )
                                                        })
                                                        .unwrap_or_else(|| {
                                                            self.t(
                                                                "Select a player to apply presets.",
                                                                "Chọn một cầu thủ để áp dụng preset.",
                                                            )
                                                            .into()
                                                        }),
                                                ),
                                        ),
                                )
                                .child(
                                    Button::new("custom-presets-close")
                                        .xsmall()
                                        .ghost()
                                        .icon(IconName::Close)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.live.custom_presets.close();
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .p_3()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(180.))
                                                .child(Input::new(&self.live.custom_presets.name_input).small()),
                                        )
                                        .child(
                                            Button::new("preset-save-from-draft")
                                                .small()
                                                .primary()
                                                .disabled(staged_draft_count == 0)
                                                .label(format!(
                                                    "{} ({staged_draft_count})",
                                                    self.t("Save Draft as Preset", "Lưu nháp thành Preset")
                                                ))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    let Some(uid) = this.live.selected else {
                                                        return;
                                                    };
                                                    let name = this
                                                        .live
                                                        .custom_presets
                                                        .name_input
                                                        .read(cx)
                                                        .value()
                                                        .trim()
                                                        .to_owned();
                                                    let fields: BTreeMap<String, i32> = this
                                                        .live
                                                        .draft_edits
                                                        .iter()
                                                        .filter(|((u, _), _)| *u == uid)
                                                        .map(|((_, k), &v)| (k.clone(), v))
                                                        .collect();
                                                    let preset = UserPlayerPreset {
                                                        id: format!(
                                                            "user-{}",
                                                            chrono::Utc::now().timestamp_millis()
                                                        ),
                                                        name,
                                                        description: format!(
                                                            "{} custom fields",
                                                            fields.len()
                                                        ),
                                                        fields,
                                                    };
                                                    match this.live.custom_presets.upsert(preset) {
                                                        Ok(()) => {
                                                            this.live.custom_presets.name_input.update(
                                                                cx,
                                                                |s, cx| s.set_value("", window, cx),
                                                            );
                                                            this.live.custom_presets.notice = Some(
                                                                this.t(
                                                                    "Saved custom preset.",
                                                                    "Đã lưu preset cá nhân.",
                                                                )
                                                                .into(),
                                                            );
                                                        }
                                                        Err(err) => {
                                                            this.live.custom_presets.notice =
                                                                Some(err);
                                                        }
                                                    }
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("preset-load-starters")
                                                .small()
                                                .outline()
                                                .label(self.t("+ Starter Pack", "+ Bộ mẫu sẵn"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    for starter in starter_presets() {
                                                        let _ =
                                                            this.live.custom_presets.upsert(starter);
                                                    }
                                                    this.live.custom_presets.notice = Some(
                                                        this.t(
                                                            "Loaded 3 starter football presets.",
                                                            "Đã nạp 3 bộ mẫu cầu thủ chuẩn.",
                                                        )
                                                        .into(),
                                                    );
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex_1()
                                                .child(Input::new(&self.live.custom_presets.import_input).small()),
                                        )
                                        .child(
                                            Button::new("preset-import-json")
                                                .small()
                                                .outline()
                                                .label(self.t("Import JSON", "Nhập JSON"))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    let raw = this
                                                        .live
                                                        .custom_presets
                                                        .import_input
                                                        .read(cx)
                                                        .value()
                                                        .trim()
                                                        .to_owned();
                                                    match serde_json::from_str::<UserPlayerPreset>(&raw) {
                                                        Ok(preset) => {
                                                            match this.live.custom_presets.upsert(preset) {
                                                                Ok(()) => {
                                                                    this.live
                                                                        .custom_presets
                                                                        .import_input
                                                                        .update(cx, |s, cx| {
                                                                            s.set_value("", window, cx)
                                                                        });
                                                                    this.live.custom_presets.notice = Some(
                                                                        this.t(
                                                                            "Imported JSON preset successfully.",
                                                                            "Đã nhập preset JSON thành công.",
                                                                        )
                                                                        .into(),
                                                                    );
                                                                }
                                                                Err(err) => {
                                                                    this.live.custom_presets.notice =
                                                                        Some(err);
                                                                }
                                                            }
                                                        }
                                                        Err(err) => {
                                                            this.live.custom_presets.notice =
                                                                Some(format!("Invalid JSON: {err}"));
                                                        }
                                                    }
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .when_some(notice, |box_el, msg| {
                                    box_el.child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(cx.theme().primary)
                                            .child(msg),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .id("custom-presets-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .p_3()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .when(preset_rows.is_empty(), |box_el| {
                                    box_el.child(
                                        div()
                                            .p_4()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(self.t(
                                                "No custom presets saved yet. Edit fields in a player draft and click 'Save Draft as Preset', or click '+ Starter Pack'.",
                                                "Chưa có preset cá nhân nào. Hãy chỉnh vài chỉ số trong bản nháp rồi bấm 'Lưu nháp thành Preset', hoặc bấm '+ Bộ mẫu sẵn'.",
                                            )),
                                    )
                                })
                                .children(preset_rows),
                        ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        PresetStore, UserPlayerPreset, load_preset_store_from, save_preset_store_to,
        starter_presets, validate_preset,
    };
    use std::collections::BTreeMap;

    #[test]
    fn validates_and_roundtrips_json_preset_store_atomically() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("presets.json");
        let store = PresetStore {
            version: 1,
            presets: starter_presets(),
        };
        for p in &store.presets {
            validate_preset(p).expect("starter preset valid");
        }
        save_preset_store_to(&path, &store).expect("save store");
        let loaded = load_preset_store_from(&path);
        assert_eq!(loaded, store);
    }

    #[test]
    fn rejects_invalid_keys_and_out_of_range_values() {
        let bad_key = UserPlayerPreset {
            id: "x".into(),
            name: "Bad".into(),
            description: String::new(),
            fields: BTreeMap::from([("not_a_real_field".into(), 15)]),
        };
        assert!(validate_preset(&bad_key).is_err());

        let bad_val = UserPlayerPreset {
            id: "y".into(),
            name: "Over".into(),
            description: String::new(),
            fields: BTreeMap::from([("finishing".into(), 99)]),
        };
        assert!(validate_preset(&bad_val).is_err());
    }
}
