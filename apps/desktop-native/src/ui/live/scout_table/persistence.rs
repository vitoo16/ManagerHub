//! Local-first persistent storage for Scout Table `★ Shortlist` and user `Saved Search Filters`.
//!
//! Stored atomically at `%LOCALAPPDATA%\ManagerHub\scout-library.json` (`.tmp` + rename) so
//! starred targets and complex 49-attribute / 51-PPM filter definitions survive app restarts
//! and FM2013 live session refreshes cleanly.

use super::filters::{AttributeRule, ContractHorizon, PosMatchMode};
use super::{FootFilter, ScoutPosFilter, ScoutSort, ScoutTableState};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const SCHEMA_V1: u32 = 1;
const MAX_SHORTLIST_UIDS: usize = 500;
const MAX_SAVED_FILTERS: usize = 30;
const MAX_STORE_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct SavedScoutFilter {
    pub name: String,
    #[serde(default)]
    pub pos_filter: ScoutPosFilter,
    #[serde(default)]
    pub selected_pos_mask: u16,
    #[serde(default)]
    pub pos_mode: PosMatchMode,
    #[serde(default)]
    pub foot_filter: FootFilter,
    #[serde(default)]
    pub min_age: Option<u8>,
    #[serde(default)]
    pub max_age: Option<u8>,
    #[serde(default)]
    pub min_ca: Option<i16>,
    #[serde(default)]
    pub max_ca: Option<i16>,
    #[serde(default)]
    pub min_pa: Option<i16>,
    #[serde(default)]
    pub max_pa: Option<i16>,
    #[serde(default)]
    pub min_fit: Option<u8>,
    #[serde(default)]
    pub min_value_gbp: Option<i32>,
    #[serde(default)]
    pub max_value_gbp: Option<i32>,
    #[serde(default)]
    pub max_wage_gbp: Option<i32>,
    #[serde(default)]
    pub contract_horizon: ContractHorizon,
    #[serde(default)]
    pub squad_status_filter: Option<u8>,
    #[serde(default)]
    pub attr_rules: Vec<AttributeRule>,
    #[serde(default)]
    pub required_ppm_mask: u64,
    #[serde(default)]
    pub excluded_ppm_mask: u64,
    #[serde(default)]
    pub pro_only: bool,
    #[serde(default)]
    pub sort: ScoutSort,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct ScoutLibraryStore {
    #[serde(default = "default_schema")]
    pub schema: u32,
    #[serde(default)]
    pub shortlist_uids: Vec<u32>,
    #[serde(default)]
    pub saved_filters: Vec<SavedScoutFilter>,
}

fn default_schema() -> u32 {
    SCHEMA_V1
}

impl Default for ScoutLibraryStore {
    fn default() -> Self {
        Self {
            schema: SCHEMA_V1,
            shortlist_uids: Vec::new(),
            saved_filters: Vec::new(),
        }
    }
}

fn default_library_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|dir| dir.join("ManagerHub").join("scout-library.json"))
}

pub(super) fn load_scout_library() -> ScoutLibraryStore {
    let Some(path) = default_library_path() else {
        return ScoutLibraryStore::default();
    };
    load_scout_library_from(&path)
}

pub(super) fn save_scout_library(
    shortlist: &BTreeSet<u32>,
    saved_filters: &[SavedScoutFilter],
) -> Result<(), String> {
    let path = default_library_path().ok_or_else(|| "Local app data dir unavailable".to_owned())?;
    let store = ScoutLibraryStore {
        schema: SCHEMA_V1,
        shortlist_uids: shortlist.iter().copied().take(MAX_SHORTLIST_UIDS).collect(),
        saved_filters: saved_filters
            .iter()
            .take(MAX_SAVED_FILTERS)
            .cloned()
            .collect(),
    };
    save_scout_library_to(&path, &store)
}

pub(super) fn load_scout_library_from(path: &Path) -> ScoutLibraryStore {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return ScoutLibraryStore::default();
    };
    if raw.len() > MAX_STORE_BYTES {
        return ScoutLibraryStore::default();
    }
    let mut store: ScoutLibraryStore = serde_json::from_str(&raw).unwrap_or_default();
    store.shortlist_uids.truncate(MAX_SHORTLIST_UIDS);
    store.saved_filters.truncate(MAX_SAVED_FILTERS);
    store
}

pub(super) fn save_scout_library_to(path: &Path, store: &ScoutLibraryStore) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

impl ScoutTableState {
    pub(super) fn snapshot_filter(&self, name: String) -> SavedScoutFilter {
        SavedScoutFilter {
            name,
            pos_filter: self.pos_filter,
            selected_pos_mask: self.selected_pos_mask,
            pos_mode: self.pos_mode,
            foot_filter: self.foot_filter,
            min_age: self.min_age,
            max_age: self.max_age,
            min_ca: self.min_ca,
            max_ca: self.max_ca,
            min_pa: self.min_pa,
            max_pa: self.max_pa,
            min_fit: self.min_fit,
            min_value_gbp: self.min_value_gbp,
            max_value_gbp: self.max_value_gbp,
            max_wage_gbp: self.max_wage_gbp,
            contract_horizon: self.contract_horizon,
            squad_status_filter: self.squad_status_filter,
            attr_rules: self.attr_rules.clone(),
            required_ppm_mask: self.required_ppm_mask,
            excluded_ppm_mask: self.excluded_ppm_mask,
            pro_only: self.pro_only,
            sort: self.sort,
        }
    }

    pub(super) fn apply_saved_filter(&mut self, filter: &SavedScoutFilter) {
        self.clear_filters();
        self.pos_filter = filter.pos_filter;
        self.selected_pos_mask = filter.selected_pos_mask;
        self.pos_mode = filter.pos_mode;
        self.foot_filter = filter.foot_filter;
        self.min_age = filter.min_age;
        self.max_age = filter.max_age;
        self.min_ca = filter.min_ca;
        self.max_ca = filter.max_ca;
        self.min_pa = filter.min_pa;
        self.max_pa = filter.max_pa;
        self.min_fit = filter.min_fit;
        self.min_value_gbp = filter.min_value_gbp;
        self.max_value_gbp = filter.max_value_gbp;
        self.max_wage_gbp = filter.max_wage_gbp;
        self.contract_horizon = filter.contract_horizon;
        self.squad_status_filter = filter.squad_status_filter;
        self.attr_rules = filter.attr_rules.clone();
        self.required_ppm_mask = filter.required_ppm_mask;
        self.excluded_ppm_mask = filter.excluded_ppm_mask;
        self.pro_only = filter.pro_only;
        self.sort = filter.sort;
        self.offset = 0;
    }

    pub(super) fn save_current_filter(&mut self, raw_name: &str) -> Result<(), &'static str> {
        let trimmed = raw_name.trim();
        if trimmed.is_empty() {
            return Err("Enter a name for this filter preset.");
        }
        let name: String = trimmed.chars().take(40).collect();
        let entry = self.snapshot_filter(name.clone());
        if let Some(existing) = self
            .saved_filters
            .iter_mut()
            .find(|f| f.name.eq_ignore_ascii_case(&name))
        {
            *existing = entry;
        } else {
            if self.saved_filters.len() >= MAX_SAVED_FILTERS {
                return Err("Saved filter limit reached (30). Delete one first.");
            }
            self.saved_filters.push(entry);
        }
        let _ = save_scout_library(&self.shortlist_uids, &self.saved_filters);
        Ok(())
    }

    pub(super) fn delete_saved_filter(&mut self, idx: usize) {
        if idx < self.saved_filters.len() {
            self.saved_filters.remove(idx);
            let _ = save_scout_library(&self.shortlist_uids, &self.saved_filters);
        }
    }
}

impl crate::ui::AppView {
    /// Renders persistent user-defined Saved Search Filter chips and the inline Save Filter control.
    pub(super) fn render_saved_filters_bar(
        &self,
        cx: &mut gpui_kit::gpui::Context<Self>,
    ) -> gpui_kit::gpui::Div {
        use super::super::{
            ActiveTheme, Button, ButtonVariants, FontWeight, Input, ParentElement, Sizable, Styled,
            div, px,
        };

        let st = &self.live.scout_table;
        let saved = st.saved_filters.clone();

        let mut left = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("Saved Filters:", "Bộ lọc đã lưu:")),
            );

        if saved.is_empty() {
            left = left.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground.opacity(0.75))
                    .child(self.t(
                        "Save any custom filter combo for 1-click reuse across restarts.",
                        "Lưu mọi bộ lọc tùy chỉnh để dùng lại 1 chạm sau khi khởi động lại.",
                    )),
            );
        } else {
            for (i, filter) in saved.into_iter().enumerate() {
                let label = filter.name.clone();
                let apply_filter = filter.clone();
                left = left.child(
                    div()
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .bg(cx.theme().muted.opacity(0.55))
                        .border_1()
                        .border_color(cx.theme().border.opacity(0.75))
                        .child(
                            Button::new(("scout-saved-apply", i))
                                .xsmall()
                                .ghost()
                                .label(label)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.live.scout_table.apply_saved_filter(&apply_filter);
                                    this.live.scout_table.sync_inputs_from_fields(window, cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new(("scout-saved-del", i))
                                .xsmall()
                                .ghost()
                                .label("×")
                                .tooltip(self.t("Delete saved filter", "Xóa bộ lọc đã lưu"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.scout_table.delete_saved_filter(i);
                                    cx.notify();
                                })),
                        ),
                );
            }
        }

        div()
            .px_2()
            .py(px(5.))
            .rounded(px(8.))
            .bg(cx.theme().sidebar.opacity(0.7))
            .border_1()
            .border_color(cx.theme().border.opacity(0.6))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(left)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .w(px(158.))
                            .child(Input::new(&st.save_filter_input).xsmall().cleanable(true)),
                    )
                    .child(
                        Button::new("scout-save-filter-btn")
                            .xsmall()
                            .outline()
                            .label(self.t("Save Filter", "Lưu bộ lọc"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let raw = this
                                    .live
                                    .scout_table
                                    .save_filter_input
                                    .read(cx)
                                    .value()
                                    .to_string();
                                match this.live.scout_table.save_current_filter(&raw) {
                                    Ok(()) => {
                                        let saved_name = raw.trim().to_owned();
                                        this.live
                                            .scout_table
                                            .save_filter_input
                                            .update(cx, |input, cx| {
                                                input.set_value("", window, cx)
                                            });
                                        this.live.apply_notice = Some(format!(
                                            "✓ {} \"{saved_name}\".",
                                            this.t("Saved scout filter", "Đã lưu bộ lọc tìm kiếm")
                                        ));
                                    }
                                    Err(msg) => {
                                        this.live.apply_notice = Some(msg.to_owned());
                                    }
                                }
                                cx.notify();
                            })),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AttributeRule, ContractHorizon, FootFilter, PosMatchMode, SavedScoutFilter,
        ScoutLibraryStore, ScoutPosFilter, ScoutSort, load_scout_library_from,
        save_scout_library_to,
    };

    #[test]
    fn scout_library_roundtrips_shortlist_and_filters_atomically() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scout-library.json");
        assert_eq!(load_scout_library_from(&path), ScoutLibraryStore::default());

        let store = ScoutLibraryStore {
            schema: 1,
            shortlist_uids: vec![66, 1145, 5108390],
            saved_filters: vec![SavedScoutFilter {
                name: "U22 DLP Bargains".into(),
                pos_filter: ScoutPosFilter::Mid,
                selected_pos_mask: 1 << 9,
                pos_mode: PosMatchMode::Natural,
                foot_filter: FootFilter::Both,
                min_age: Some(17),
                max_age: Some(22),
                min_ca: Some(115),
                max_ca: None,
                min_pa: Some(155),
                max_pa: None,
                min_fit: Some(70),
                min_value_gbp: None,
                max_value_gbp: Some(5_000_000),
                max_wage_gbp: Some(25_000),
                contract_horizon: ContractHorizon::Expiring12m,
                squad_status_filter: None,
                attr_rules: vec![AttributeRule {
                    attr_idx: 10,
                    min: 14,
                    max: 20,
                }],
                required_ppm_mask: 1 << 12,
                excluded_ppm_mask: 1 << 35,
                pro_only: true,
                sort: ScoutSort::BargainDesc,
            }],
        };

        save_scout_library_to(&path, &store).unwrap();
        assert_eq!(load_scout_library_from(&path), store);

        std::fs::write(&path, "corrupted-json").unwrap();
        assert_eq!(load_scout_library_from(&path), ScoutLibraryStore::default());
    }
}
