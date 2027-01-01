use crate::draft_ui::{self, Group, MassMode};
use crate::profile::{DetailRows, ProfileSection};
use crate::workspace::{
    Inspection, PAGE_SIZE, Request, Response, Workspace, attribute_tier, display_value,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Icon, IconName, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
        table::{Column, DataTable, TableDelegate, TableEvent, TableState},
    },
    *,
};
use managerhub_domain::drafts::{DraftError, DraftValue};
use managerhub_fm_save::{EntityIdentity, IdentitySort};
use managerhub_save_session::preferences::{Locale, Preferences, Theme as PreferenceTheme};
use managerhub_save_session::{
    BatchCounts, DraftAction, DraftEntity, DraftInput, DraftPage, DraftPreview, EntityKind,
    IdentityQuery, ReadMode, Selection, SessionError, SessionSquad,
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

mod about_modal;
mod appearance_backup;
mod artifact_archive;
mod assets_pack;
mod brand;
mod club_planning;
mod development;
mod diagnostics_export;
mod file_dialog;
mod historical_library;
mod inspection_library;
mod license_modal;
mod live;
mod live_stats;
mod mass;
mod matchday;
mod player_library;
mod presets;
mod recovery;
mod reports;
mod save_backup;
mod scout;
mod session_dispatch;
mod shell;
mod squad;
mod updater;
mod workbench_archive;

const KINDS: [EntityKind; 7] = [
    EntityKind::Player,
    EntityKind::Staff,
    EntityKind::Club,
    EntityKind::Team,
    EntityKind::Stadium,
    EntityKind::Nation,
    EntityKind::Competition,
];

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Language {
    #[default]
    English,
    Vietnamese,
}
impl Language {
    fn text(self, en: &'static str, vi: &'static str) -> &'static str {
        match self {
            Self::English => en,
            Self::Vietnamese => vi,
        }
    }
    fn kind(self, kind: EntityKind) -> &'static str {
        match kind {
            EntityKind::Player => self.text("Players", "Cầu thủ"),
            EntityKind::Staff => self.text("Staff", "Nhân sự"),
            EntityKind::Club => self.text("Clubs", "Câu lạc bộ"),
            EntityKind::Team => self.text("Teams", "Đội bóng"),
            EntityKind::Stadium => self.text("Stadiums", "Sân vận động"),
            EntityKind::Nation => self.text("Nations", "Quốc gia"),
            EntityKind::Competition => self.text("Competitions", "Giải đấu"),
        }
    }
    fn error(self, error: SessionError) -> String {
        let text = match error {
            SessionError::Cancelled => self.text("Operation cancelled.", "Đã hủy thao tác."),
            SessionError::PendingDrafts => self.text(
                "Resolve pending drafts before closing or opening another save.",
                "Xử lý bản nháp trước khi đóng hoặc mở save khác.",
            ),
            SessionError::InvalidPath => self.text(
                "Choose a supported local .fm file.",
                "Chọn tệp .fm cục bộ được hỗ trợ.",
            ),
            SessionError::EditorRequired => {
                self.text("Editor mode is required.", "Cần chế độ Editor.")
            }
            SessionError::SourceChanged | SessionError::SourceMismatch => self.text(
                "The source changed. Reopen the selected save.",
                "Tệp gốc đã thay đổi. Hãy mở lại save.",
            ),
            SessionError::StaleSelection | SessionError::StalePreview => self.text(
                "The session changed. Refresh the selection.",
                "Phiên đã thay đổi. Hãy chọn lại bản ghi.",
            ),
            SessionError::StorageConflict => self.text(
                "Saved library changed. Refresh before editing.",
                "Thư viện đã thay đổi. Hãy tải lại trước khi chỉnh sửa.",
            ),
            SessionError::StorageLimit => self.text(
                "Storage limit reached. Remove an unwanted record first.",
                "Đã đạt giới hạn lưu trữ. Xóa một mục không cần thiết trước.",
            ),
            SessionError::InvalidQuery => self.text(
                "No matching data or invalid query.",
                "Không có dữ liệu phù hợp hoặc truy vấn không hợp lệ.",
            ),
            SessionError::Draft(DraftError::Limit) => self.text(
                "Draft capacity or transaction limit reached. Narrow the scope or resolve existing drafts.",
                "Vượt giới hạn bản nháp hoặc giao dịch. Thu hẹp phạm vi hoặc xử lý bản nháp hiện có.",
            ),
            SessionError::Draft(_) => self.text(
                "Draft rejected by field validation.",
                "Bản nháp không hợp lệ theo quy tắc trường.",
            ),
            SessionError::Decode(_) => self.text(
                "Save could not be decoded safely.",
                "Không thể giải mã save an toàn.",
            ),
            _ => self.text(
                "Operation could not be completed.",
                "Không thể hoàn tất thao tác.",
            ),
        };
        format!("{text} ({error:?})")
    }
}

struct RosterTable {
    rows: Vec<EntityIdentity>,
    language: Language,
}
impl TableDelegate for RosterTable {
    fn columns_count(&self, _: &App) -> usize {
        3
    }
    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }
    fn column(&self, col: usize, _: &App) -> Column {
        match col {
            0 => Column::new("uid", "UID").width(px(116.)),
            1 => Column::new("name", self.language.text("Name", "Tên")).width(px(280.)),
            _ => Column::new("club", self.language.text("Club UID", "UID CLB")).width(px(120.)),
        }
    }
    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(record) = self.rows.get(row) else {
            return div();
        };
        let text = match col {
            0 => record.uid.to_string(),
            1 => record.name.clone().unwrap_or_else(|| "—".into()),
            _ => record
                .club_uid
                .map(|value| value.to_string())
                .unwrap_or_else(|| "—".into()),
        };
        div().truncate().child(text)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Profile(ProfileSection),
    Roles,
    Ability,
    Draft,
    Presets,
}

struct AppView {
    workspace: Arc<Mutex<Workspace>>,
    selection: Option<Box<Selection>>,
    live_admission: Option<managerhub_fm_live::Admission>,
    live_request: bool,
    live: live::LiveControls,
    table: Entity<TableState<RosterTable>>,
    search: Entity<InputState>,
    input: Entity<InputState>,
    language: Language,
    dark: bool,
    studio_settings: crate::studio_settings::StudioSettings,
    assets_pack: assets_pack::AssetsPackState,
    about_open: bool,
    studio: about_modal::StudioCenterState,
    preferences: Option<Option<Preferences>>,
    preference_request: bool,
    appearance_request: bool,
    appearance: appearance_backup::AppearanceControls,
    recovery: Arc<managerhub_save_session::recovery_inventory::RecoveryInventory>,
    inspection_library: inspection_library::LibraryControls,
    player_library: player_library::PlayerLibraryControls,
    historical_library: historical_library::HistoricalControls,
    kind: EntityKind,
    sort: IdentitySort,
    query: IdentityQuery,
    offset: usize,
    total: usize,
    squad: Option<Box<SessionSquad>>,
    squad_controls: squad::SquadControls,
    scout: scout::ScoutView,
    planning: Option<club_planning::PlanningView>,
    matchday: Option<matchday::MatchdayView>,
    mass: Option<mass::MassForm>,
    development: Option<development::DevelopmentView>,
    draft_page: Option<DraftPage>,
    busy: bool,
    cancel: Option<Arc<AtomicBool>>,
    error: Option<String>,
    notice: Option<String>,
    inspection: Option<Box<Inspection>>,
    details: DetailRows,
    restore_uid: Option<i32>,
    cancellable: bool,
    section: Section,
    field: Option<usize>,
    field_offset: usize,
    field_group: Option<Group>,
    preview: Option<DraftPreview>,
    batch_counts: Option<BatchCounts>,
    preview_preset: Option<String>,
    preview_offset: usize,
    confirm_discard: bool,
    _subscriptions: Vec<Subscription>,
}

impl Drop for AppView {
    fn drop(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.store(true, Ordering::Release);
        }
        self.live.cancel_watch();
    }
}

fn is_live_undo_shortcut(key: &gpui::Keystroke) -> bool {
    key.modifiers == gpui::Modifiers::control() && key.key.eq_ignore_ascii_case("z")
}

fn is_live_check_shortcut(key: &gpui::Keystroke) -> bool {
    key.modifiers == gpui::Modifiers::control() && key.key.eq_ignore_ascii_case("s")
}

fn is_live_select_all_shortcut(key: &gpui::Keystroke) -> bool {
    key.modifiers == gpui::Modifiers::control() && key.key.eq_ignore_ascii_case("a")
}

fn workspace_tab_direction(keystroke: &gpui::Keystroke) -> Option<bool> {
    let modifiers = keystroke.modifiers;
    (keystroke.key == "tab"
        && !modifiers.control
        && !modifiers.alt
        && !modifiers.platform
        && !modifiers.function)
        .then_some(modifiers.shift)
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact = compact_workbench(window.viewport_size());
        self.live.localize_search(self.language, window, cx);
        self.sync_live_queries(cx);
        self.sync_personal_squad_cache(cx);
        self.ensure_scout_index(cx);
        let (quick_overlay, audit_overlay, presets_overlay, tab_menu_overlay, entity_menu_overlay) =
            match &self.live_admission {
                Some(managerhub_fm_live::Admission::Observed(obs))
                    if self.selection.is_none() && !obs.ticket().expired() =>
                {
                    (
                        self.live_quick_search_overlay(obs, cx),
                        self.live_audit_log_overlay(obs, cx),
                        self.live_custom_presets_overlay(obs, cx),
                        self.live_tab_context_menu_overlay(obs, window, cx),
                        self.live_entity_context_menu_overlay(obs, window, cx),
                    )
                }
                _ => (None, None, None, None, None),
            };
        div()
            .id("managerhub-workspace")
            .relative()
            .tab_group()
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                let ks = &event.keystroke;
                if ks.modifiers == gpui::Modifiers::control()
                    && ks.key.eq_ignore_ascii_case("k")
                    && matches!(
                        this.live_admission,
                        Some(managerhub_fm_live::Admission::Observed(_))
                    )
                    && this.selection.is_none()
                {
                    this.live.toggle_quick_search(window, cx);
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                if ks.modifiers == gpui::Modifiers::none()
                    && ks.key.eq_ignore_ascii_case("escape")
                    && (this.about_open || this.live.has_open_overlay())
                {
                    this.about_open = false;
                    this.live.close_all_overlays();
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                if let Some(reverse) = workspace_tab_direction(ks) {
                    if reverse {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .size_full()
            .font_family("Be Vietnam Pro")
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                gpui_kit::component::TitleBar::new().child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(brand::brand_crest(16.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child("ManagerHub"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(
                                    self.t("Tactical & Live Studio", "Studio Chiến Thuật & Live"),
                                ),
                        ),
                ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(self.toolbar(compact, cx))
                    .when(self.appearance.open, |root| {
                        root.child(self.appearance_panel(cx))
                    })
                    .child(if let Some(view) = &self.historical_library.view {
                        self.historical_library_panel(view, cx).into_any_element()
                    } else if let Some(view) = &self.player_library.view {
                        self.player_library_panel(view, cx).into_any_element()
                    } else if let Some(view) = &self.inspection_library.view {
                        self.inspections_panel(view, cx).into_any_element()
                    } else if self.selection.is_none() {
                        self.live_panel(compact, cx).into_any_element()
                    } else {
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .child(self.sidebar(compact, cx))
                            .child(if let Some(view) = &self.matchday {
                                self.matchday_panel(view, cx).into_any_element()
                            } else if let Some(view) = &self.planning {
                                self.club_planning_panel(view, cx).into_any_element()
                            } else if self.scout.visible {
                                self.scout_panel(cx).into_any_element()
                            } else if let Some(view) = &self.development {
                                self.development_panel(view, cx).into_any_element()
                            } else if let Some(form) = &self.mass {
                                self.mass_panel(form, cx).into_any_element()
                            } else if let Some(page) = &self.draft_page {
                                self.draft_review(page, cx).into_any_element()
                            } else if let Some(squad) = &self.squad {
                                self.squad_planner(squad, cx).into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_1()
                                    .min_w_0()
                                    .min_h_0()
                                    .child(self.roster(cx))
                                    .when(!compact || self.inspection.is_some(), |panel| {
                                        panel.child(self.inspector(compact, cx))
                                    })
                                    .into_any_element()
                            })
                            .into_any_element()
                    })
                    .child(self.status(cx))
                    .when_some(audit_overlay, |root, overlay| root.child(overlay))
                    .when_some(presets_overlay, |root, overlay| root.child(overlay))
                    .when_some(quick_overlay, |root, overlay| root.child(overlay))
                    .when_some(tab_menu_overlay, |root, overlay| root.child(overlay))
                    .when_some(entity_menu_overlay, |root, overlay| root.child(overlay))
                    .when_some(self.live_game_switcher_modal(cx), |root, overlay| {
                        root.child(overlay)
                    })
                    .when_some(self.about_modal_overlay(cx), |root, overlay| {
                        root.child(overlay)
                    }),
            )
    }
}

fn compact_workbench(viewport: Size<Pixels>) -> bool {
    viewport.width < px(1050.) || viewport.height < px(620.)
}

const DARK_TIERS: [u32; 7] = [
    0x8993A0, 0xB2BAC5, 0xC29B6A, 0xD9B34C, 0xF6DC63, 0x55CE8A, 0xFF9D42,
];
const LIGHT_TIERS: [u32; 7] = [
    0x46525e, 0x606a74, 0x805522, 0x79600c, 0x6e5800, 0x17683b, 0xa64406,
];
fn property(label: String, value: String, cx: &App) -> impl IntoElement {
    colored_property(label, value, None, cx)
}
fn colored_property(
    label: String,
    value: String,
    color: Option<Hsla>,
    cx: &App,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .px_2()
        .py(px(6.))
        .rounded_sm()
        .border_b_1()
        .border_color(cx.theme().border.opacity(0.65))
        .hover(|s| s.bg(cx.theme().accent.opacity(0.65)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_right()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(color.unwrap_or(cx.theme().foreground))
                .child(value),
        )
}

pub(crate) fn run() {
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(|cx| {
        gpui_kit::init(cx);
        let fonts: Vec<std::borrow::Cow<'static, [u8]>> = vec![
            include_bytes!("../assets/fonts/BeVietnamPro-Regular.ttf").as_slice().into(),
            include_bytes!("../assets/fonts/BeVietnamPro-Medium.ttf").as_slice().into(),
            include_bytes!("../assets/fonts/BeVietnamPro-SemiBold.ttf").as_slice().into(),
            include_bytes!("../assets/fonts/BeVietnamPro-Bold.ttf").as_slice().into(),
        ];
        if let Err(error) = cx.text_system().add_fonts(fonts) { eprintln!("Cannot register native UI fonts: {error}"); }
        let initial_studio = crate::studio_settings::load_studio_settings();
        crate::theme::apply_preset(initial_studio.theme_preset, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() { cx.quit(); }
        }).detach();
        let titlebar_opts = gpui_kit::component::TitleBar::title_bar_options();
        if let Err(error) = gpui_kit::open_window(WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1440.), px(860.)), cx))),
            window_min_size: Some(size(px(700.), px(480.))),
            titlebar: Some(TitlebarOptions {
                title: Some("ManagerHub".into()),
                ..titlebar_opts
            }),
            app_owns_titlebar_drag: true,
            ..Default::default()
        }, cx, |window, cx| {
            let view = cx.new(|cx| AppView::new(window, cx));
            view.update(cx, |this, cx| {
                this.start(Request::ReadPreferences, cx);
                this.refresh_recovery(cx);
                this.scan_running_games(cx);
                this.scan_graphics_packs_async(cx);
            });
            let weak = view.downgrade();
            window.on_window_should_close(cx, move |_, cx| weak.update(cx, |this, cx| {
                if this.pending() || this.busy { this.error = Some(this.t("Finish the current operation and resolve drafts before exiting.", "Hoàn tất thao tác và xử lý bản nháp trước khi thoát.").into()); cx.notify(); false } else {true}
            }).unwrap_or(true));
            view
        }) { eprintln!("ManagerHub could not open its native window: {error}"); cx.quit(); }
    });
}

#[cfg(test)]
mod layout_tests {
    use super::{compact_workbench, gpui, px, size};

    #[test]
    fn live_undo_only_accepts_plain_ctrl_z() {
        for key in ["ctrl-z", "ctrl-s", "ctrl-shift-z", "ctrl-alt-z", "z"] {
            let stroke = gpui::Keystroke::parse(key).unwrap();
            assert_eq!(super::is_live_undo_shortcut(&stroke), key == "ctrl-z");
            assert!(
                !(super::is_live_undo_shortcut(&stroke) && super::is_live_check_shortcut(&stroke))
            );
        }
    }

    #[test]
    fn live_check_requires_plain_ctrl_s() {
        let matches = |key: &'static str| {
            super::is_live_check_shortcut(&gpui::Keystroke::parse(key).unwrap())
        };
        assert!(matches("ctrl-s"));
        for other in ["s", "ctrl-shift-s", "ctrl-alt-s", "ctrl-o"] {
            assert!(!matches(other));
        }
    }

    #[test]
    fn live_select_all_requires_plain_ctrl_a() {
        let matches = |key: &'static str| {
            super::is_live_select_all_shortcut(&gpui::Keystroke::parse(key).unwrap())
        };
        assert!(matches("ctrl-a"));
        for other in ["a", "ctrl-shift-a", "ctrl-alt-a", "ctrl-s", "ctrl-z"] {
            assert!(!matches(other));
        }
    }

    #[test]
    fn workspace_focus_uses_tab_and_shift_tab_without_hijacking_other_keys() {
        for (key, expected) in [
            ("tab", Some(false)),
            ("shift-tab", Some(true)),
            ("ctrl-tab", None),
            ("alt-tab", None),
            ("escape", None),
            ("enter", None),
        ] {
            assert_eq!(
                super::workspace_tab_direction(&gpui::Keystroke::parse(key).unwrap()),
                expected,
                "{key}"
            );
        }
    }

    #[test]
    fn workbench_selects_one_pane_on_narrow_or_short_displays() {
        for (width, height) in [(700., 480.), (960., 540.), (1097., 610.), (1049., 850.)] {
            assert!(compact_workbench(size(px(width), px(height))));
        }
        assert!(!compact_workbench(size(px(1440.), px(860.))));
        assert!(!compact_workbench(size(px(1050.), px(620.))));
    }
}
