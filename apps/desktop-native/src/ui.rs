use crate::draft_ui::{self, Group, MassMode};
use crate::profile::{DetailRows, ProfileSection};
use crate::workspace::{
    Inspection, PAGE_SIZE, Request, Response, Workspace, attribute_tier, display_value,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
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

mod appearance_backup;
mod artifact_archive;
mod club_planning;
mod development;
mod file_dialog;
mod historical_library;
mod inspection_library;
mod live;
mod live_stats;
mod mass;
mod matchday;
mod player_library;
mod presets;
mod recovery;
mod reports;
mod scout;
mod squad;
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

impl AppView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Name / UID"));
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Value / Giá trị"));
        let live = live::LiveControls::new(window, cx);
        // Attribute steppers do not hold focus. Observe only this window's unbound
        // Ctrl+S and Ctrl+Z while the live workspace is visible, even with no focused child.
        let owner = window.window_handle().window_id();
        let live_shortcut = cx.observe_keystrokes(move |this, event, window, cx| {
            if event.action.is_none()
                && window.window_handle().window_id() == owner
                && (is_live_check_shortcut(&event.keystroke)
                    || is_live_undo_shortcut(&event.keystroke))
                && this.selection.is_none()
                && this.historical_library.view.is_none()
                && this.player_library.view.is_none()
                && this.inspection_library.view.is_none()
                && !this.appearance.open
            {
                if is_live_undo_shortcut(&event.keystroke) {
                    this.undo_live_draft(cx);
                } else {
                    this.check_live_apply(cx);
                }
            }
        });
        let live_search_subscription = cx.subscribe(&live.search, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.live.reset_player();
                cx.notify();
            } else if matches!(event, InputEvent::PressEnter { .. }) {
                this.open_unique_player(cx);
            }
        });
        let live_club_search_subscription =
            cx.subscribe(&live.club_search, |this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.live.reset_club();
                    cx.notify();
                }
            });
        let live_staff_search_subscription =
            cx.subscribe(&live.staff_search, |this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.live.reset_staff();
                    cx.notify();
                }
            });
        let live_stadium_search_subscription =
            cx.subscribe(&live.stadium_search, |this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.live.reset_stadium();
                    cx.notify();
                }
            });
        let live_nation_search_subscription =
            cx.subscribe(&live.nation_search, |this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.live.reset_nation();
                    cx.notify();
                }
            });
        let live_comp_search_subscription =
            cx.subscribe(&live.comp_search, |this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.live.reset_comp();
                    cx.notify();
                }
            });
        let live_team_search_subscription =
            cx.subscribe(&live.team_search, |this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.live.reset_team();
                    cx.notify();
                }
            });
        let live_stats_search_subscription = cx.subscribe(&live.stats.search, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let table = cx.new(|cx| {
            TableState::new(
                RosterTable {
                    rows: Vec::new(),
                    language: Language::English,
                },
                window,
                cx,
            )
            .row_selectable(true)
            .cell_selectable(false)
        });
        let subscription = cx.subscribe_in(&search, window, |this, _, event, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.search(cx);
            }
        });
        let selection_subscription = cx.subscribe(&table, |this, _, event, cx| {
            if matches!(event, TableEvent::DoubleClickedRow(_)) {
                this.inspect(cx);
            }
            cx.notify();
        });
        let input_subscription = cx.subscribe(&input, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.clear_preview();
                cx.notify();
            }
        });
        Self {
            workspace: Arc::new(Mutex::new(Workspace::default())),
            selection: None,
            live_admission: None,
            live_request: false,
            live,
            table,
            search,
            input,
            language: Language::English,
            dark: true,
            preferences: None,
            preference_request: false,
            appearance_request: false,
            appearance: Default::default(),
            recovery: Default::default(),
            inspection_library: Default::default(),
            player_library: player_library::PlayerLibraryControls::new(window, cx),
            historical_library: historical_library::HistoricalControls::new(window, cx),
            kind: EntityKind::Player,
            sort: IdentitySort::UidAsc,
            query: IdentityQuery::default(),
            offset: 0,
            total: 0,
            squad: None,
            squad_controls: squad::SquadControls::new(window, cx),
            scout: scout::ScoutView::default(),
            planning: None,
            matchday: None,
            mass: None,
            development: None,
            draft_page: None,
            busy: false,
            cancel: None,
            error: None,
            notice: None,
            inspection: None,
            details: DetailRows::default(),
            restore_uid: None,
            cancellable: false,
            section: Section::Profile(ProfileSection::Overview),
            field: None,
            field_offset: 0,
            field_group: None,
            preview: None,
            batch_counts: None,
            preview_preset: None,
            preview_offset: 0,
            confirm_discard: false,
            _subscriptions: vec![
                subscription,
                selection_subscription,
                input_subscription,
                live_shortcut,
                live_search_subscription,
                live_club_search_subscription,
                live_staff_search_subscription,
                live_stadium_search_subscription,
                live_nation_search_subscription,
                live_comp_search_subscription,
                live_team_search_subscription,
                live_stats_search_subscription,
            ],
        }
    }

    fn change_preferences(&mut self, toggle_theme: bool, cx: &mut Context<Self>) {
        let Some(expected) = self.preferences else {
            return;
        };
        let mut value = expected.unwrap_or(managerhub_save_session::preferences::DEFAULT);
        if toggle_theme {
            value.theme = if value.theme == PreferenceTheme::Dark {
                PreferenceTheme::Light
            } else {
                PreferenceTheme::Dark
            };
        } else {
            value.locale = if value.locale == Locale::En {
                Locale::Vi
            } else {
                Locale::En
            };
        }
        self.start(Request::WritePreferences { expected, value }, cx);
    }
    fn accept_preferences(&mut self, value: Option<Preferences>, cx: &mut Context<Self>) {
        self.preferences = Some(value);
        self.dark = value.is_none_or(|v| v.theme == PreferenceTheme::Dark);
        self.language = if value.is_some_and(|v| v.locale == Locale::Vi) {
            Language::Vietnamese
        } else {
            Language::English
        };
        crate::theme::apply(self.dark, cx);
        self.table.update(cx, |table, cx| {
            table.delegate_mut().language = self.language;
            table.refresh(cx);
        });
    }
    fn t(&self, en: &'static str, vi: &'static str) -> &'static str {
        self.language.text(en, vi)
    }
    fn vi(&self) -> bool {
        matches!(self.language, Language::Vietnamese)
    }
    fn field_label(&self, kind: DraftEntity, field: &str) -> String {
        draft_ui::field_label(kind, field, self.vi())
    }
    fn draft_kind_label(&self, kind: DraftEntity) -> &'static str {
        match kind {
            DraftEntity::Player => self.t("Player", "Cầu thủ"),
            DraftEntity::Staff => self.t("Staff", "Nhân sự"),
            DraftEntity::Club => self.t("Club", "CLB"),
            DraftEntity::Stadium => self.t("Stadium", "Sân vận động"),
        }
    }
    fn id(&self) -> Option<String> {
        self.selection.as_ref().map(|value| value.id.clone())
    }
    fn editor(&self) -> bool {
        self.selection
            .as_ref()
            .is_some_and(|value| value.context.mode == ReadMode::Editor)
    }
    fn pending(&self) -> bool {
        self.selection
            .as_ref()
            .is_some_and(|value| value.draft_pending)
    }
    fn clear_preview(&mut self) {
        self.preview = None;
        self.batch_counts = None;
        self.preview_preset = None;
        self.preview_offset = 0;
    }
    fn clear_inspection(&mut self) {
        self.development = None;
        self.inspection = None;
        self.details = DetailRows::default();
        self.section = Section::Profile(ProfileSection::Overview);
        self.field = None;
        self.field_offset = 0;
        self.field_group = None;
        self.clear_preview();
    }

    fn open(&mut self, language_db: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy
            || (!language_db && self.pending())
            || (language_db && self.selection.is_none())
        {
            return;
        }
        self.busy = true;
        self.error = None;
        self.notice = None;
        cx.notify();
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                if language_db {
                    self.t(
                        "Attach FM2013 language database (.dat)",
                        "Gắn cơ sở dữ liệu ngôn ngữ FM2013 (.dat)",
                    )
                } else {
                    self.t("Open Football Manager save", "Mở save Football Manager")
                }
                .into(),
            ),
        });
        cx.spawn_in(window, async move |view, cx| {
            let result = receiver.await;
            _ = view.update_in(cx, |this, _, cx| {
                this.busy = false;
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            if language_db {
                                if let Some(id) = this.id() {
                                    this.start(Request::AttachLanguage { id, path }, cx);
                                }
                            } else {
                                this.start(Request::Open(path), cx);
                            }
                        }
                    }
                    Ok(Ok(None)) => {}
                    _ => {
                        this.error = Some(
                            this.t("File picker failed.", "Không thể mở hộp chọn tệp.")
                                .into(),
                        )
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn start(&mut self, request: Request, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if matches!(
            &request,
            Request::HistoricalLibrary(crate::workspace::HistoricalAction::Read(_))
        ) || !matches!(
            &request,
            Request::HistoricalLibrary(_)
                | Request::ReadPreferences
                | Request::WritePreferences { .. }
                | Request::ReadLiveStatsLayouts
                | Request::WriteLiveStatsLayouts { .. }
                | Request::AppearanceBackup(_)
        ) {
            self.historical_library.view = None;
        }
        self.live_request = matches!(
            &request,
            Request::DiscoverLive(_) | Request::ObserveLive(_) | Request::RefreshLive(_)
        );
        if self.live_request || matches!(&request, Request::Open(_) | Request::ForgetLive) {
            self.live_admission = None;
            self.live.invalidate();
        }
        self.preference_request = matches!(
            &request,
            Request::ReadPreferences | Request::WritePreferences { .. }
        );
        self.live.stats.request = matches!(
            &request,
            Request::ReadLiveStatsLayouts | Request::WriteLiveStatsLayouts { .. }
        );
        self.appearance_request = matches!(&request, Request::AppearanceBackup(_));
        if self.preference_request {
            self.appearance.review = None;
        }
        if !self.preference_request
            && !self.appearance_request
            && !self.live.stats.request
            && !matches!(
                &request,
                Request::Inspections(_) | Request::PlayerLibrary(_) | Request::HistoricalLibrary(_)
            )
        {
            self.clear_preview();
        }
        let workspace = self.workspace.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancellable = matches!(
            &request,
            Request::Open(_)
                | Request::AttachLanguage { .. }
                | Request::DiscoverLive(_)
                | Request::ObserveLive(_)
                | Request::RefreshLive(_)
        );
        self.cancel = Some(cancel.clone());
        self.busy = true;
        self.error = None;
        self.notice = None;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let worker_cancel = cancel.clone();
            let result = cx
                .background_spawn(async move {
                    workspace
                        .lock()
                        .map_err(|_| SessionError::Io)?
                        .execute(request, &worker_cancel)
                })
                .await;
            _ = view.update(cx, |this, cx| {
                // Only the request that still owns this view may publish.
                if this
                    .cancel
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(current, &cancel))
                {
                    this.complete(result, cx);
                }
            });
        })
        .detach();
    }

    fn accept_squad(
        &mut self,
        plans: [managerhub_domain::squad::Plan; 2],
        result: Box<SessionSquad>,
    ) {
        if self.id().as_deref() != Some(result.id()) {
            return;
        }
        self.planning = None;
        self.matchday = None;
        self.scout.hide();
        self.mass = None;
        self.draft_page = None;
        self.clear_inspection();
        self.squad_controls.accept_plans(plans);
        self.squad_controls.invalidate_tactical();
        self.squad = Some(result);
    }

    fn complete(&mut self, result: Result<Response, SessionError>, cx: &mut Context<Self>) {
        let cancelled_live = self.live_request
            && self
                .cancel
                .as_ref()
                .is_some_and(|cancel| cancel.load(Ordering::Acquire));
        self.busy = false;
        self.cancel = None;
        self.cancellable = false;
        let preference_request = std::mem::take(&mut self.preference_request);
        let appearance_request = std::mem::take(&mut self.appearance_request);
        let stats_request = std::mem::take(&mut self.live.stats.request);
        self.live_request = false;
        if cancelled_live {
            // Cancel may arrive after the worker returned but before GPUI
            // receives its result. Never publish that observation. Serialize
            // cleanup through Workspace before another request can start.
            drop(result);
            self.start(Request::ForgetLive, cx);
            self.notice = Some(
                self.t("Live observation cancelled.", "Đã hủy quan sát trực tiếp.")
                    .into(),
            );
            cx.notify();
            return;
        }
        match result {
            Err(error) if stats_request => {
                self.live.stats.failed();
                self.error =
                    Some(format!("{} ({error:?})", self.t(
                    "Statistics layout could not be saved or read. Reload layouts to retry.",
                    "Không thể lưu hoặc đọc bố cục chỉ số. Hãy tải lại bố cục để thử lại."
                )));
            }
            Ok(Response::LiveStatsLayouts(value)) => self.live.stats.accept(value),
            Err(error) if appearance_request => {
                self.appearance.review = None;
                if error == SessionError::StorageConflict {
                    self.preferences = None;
                }
                self.error = Some(self.appearance_error(error));
            }
            Ok(Response::AppearanceBackup(result)) => self.accept_appearance(result, cx),
            Err(error) if preference_request => {
                self.preferences = None;
                self.error = Some(format!(
                    "{} ({error:?})",
                    self.t(
                        "Settings could not be read or saved. Reload settings to retry.",
                        "Không thể đọc hoặc lưu thiết lập. Hãy tải lại thiết lập để thử lại."
                    )
                ));
            }
            Ok(Response::Preferences(value)) => self.accept_preferences(value, cx),
            Ok(Response::Inspections(view)) => self.accept_inspections(view),
            Ok(Response::PlayerLibrary(view)) => self.accept_player_library(view),
            Ok(Response::PlayerLibraryClosed) => self.player_library.view = None,
            Ok(Response::HistoricalLibrary(view)) => self.accept_historical_library(view),
            Ok(Response::HistoricalClosed) => self.historical_library.view = None,
            Err(error) => {
                if matches!(
                    error,
                    SessionError::StaleSelection | SessionError::StorageConflict
                ) && self
                    .player_library
                    .view
                    .as_ref()
                    .is_some_and(|v| v.page.is_some())
                {
                    // A catalogue change invalidates the roster and derived ranking.
                    self.player_library.view = None;
                }
                if self
                    .historical_library
                    .view
                    .as_ref()
                    .is_some_and(|v| v.comparison.is_some())
                {
                    // Do not leave an old confirmed pair on screen after
                    // a stale catalogue/selection or failed second open.
                    self.historical_library.view = None;
                }
                self.restore_uid = None;
                self.error = Some(self.language.error(error));
                self.clear_preview();
            }
            Ok(Response::LiveAdmission(admission)) => {
                let ticket = match &admission {
                    managerhub_fm_live::Admission::Observed(observation) => {
                        Some(observation.ticket().clone())
                    }
                    _ => None,
                };
                self.live_admission = Some(admission);
                if let Some(ticket) = ticket {
                    self.watch_live(ticket, cx);
                }
            }
            Ok(Response::LiveCleared) => {
                self.live_admission = None;
                self.live.invalidate();
            }
            Ok(Response::Selection(selection)) => {
                self.live_admission = None;
                self.live.invalidate();
                self.inspection_library = Default::default();
                self.player_library.view = None;
                self.historical_library.view = None;
                self.planning = None;
                self.matchday = None;
                let same_source = self
                    .selection
                    .as_ref()
                    .is_some_and(|old| old.session_id == selection.session_id);
                let stay_scout = same_source && self.scout.visible;
                if same_source {
                    self.scout.invalidate();
                } else {
                    self.scout = scout::ScoutView::default();
                }
                let same_editor = self
                    .selection
                    .as_ref()
                    .is_some_and(|old| old.session_id == selection.session_id)
                    && selection.context.mode == ReadMode::Editor;
                let stay_mass = same_editor && self.mass.is_some();
                let stay_draft_review = same_editor && self.draft_page.is_some();
                if !stay_mass {
                    self.mass = None;
                }
                self.draft_page = None;
                self.squad = None;
                let same_club = self.selection.as_ref().is_some_and(|old| {
                    old.session_id == selection.session_id
                        && old.context.managed_club.as_ref().map(|c| c.uid)
                            == selection.context.managed_club.as_ref().map(|c| c.uid)
                });
                if !same_club {
                    self.squad_controls.reset();
                } else {
                    self.squad_controls.clear_candidates();
                    self.squad_controls.clear_adoption_undo();
                    self.squad_controls.clear_library();
                    self.squad_controls.invalidate_tactical();
                }
                let previous_offset = self.offset;
                self.restore_uid = self
                    .selection
                    .as_ref()
                    .filter(|previous| previous.session_id == selection.session_id)
                    .and_then(|_| self.details.uid.parse().ok());
                if self
                    .selection
                    .as_ref()
                    .is_none_or(|previous| previous.session_id != selection.session_id)
                {
                    self.kind = EntityKind::Player;
                    self.offset = 0;
                    self.query = IdentityQuery::default();
                    self.query.search = self.search.read(cx).value().to_string();
                }
                self.selection = Some(selection);
                self.confirm_discard = false;
                self.clear_inspection();
                self.total = 0;
                self.offset = 0;
                self.table.update(cx, |table, cx| {
                    table.delegate_mut().rows.clear();
                    table.clear_selection(cx);
                    table.refresh(cx);
                });
                if stay_scout {
                    self.open_scout(cx);
                    return;
                }
                if stay_mass {
                    cx.notify();
                    return;
                }
                if stay_draft_review {
                    self.open_draft_review(0, cx);
                    return;
                }
                self.browse(
                    if self.restore_uid.is_some() {
                        previous_offset
                    } else {
                        0
                    },
                    cx,
                );
            }
            Ok(Response::Squad { plans, result }) => self.accept_squad(*plans, result),
            Ok(Response::OpponentTrialAdopted {
                index,
                previous,
                plans,
                result,
            }) => {
                if self.id().as_deref() == Some(result.id()) {
                    self.accept_squad(*plans, result);
                    self.squad_controls.record_adoption(index, *previous);
                    self.notice = Some(
                        self.t(
                            "Trial XI pinned in the working plan. No save file changed.",
                            "Đã khóa XI thử trong phương án làm việc. Không sửa tệp save.",
                        )
                        .into(),
                    );
                }
            }
            Ok(Response::SquadLibrary(library)) => {
                if self.id().as_ref() == Some(&library.id)
                    && self.squad.is_some()
                    && let Some(result) = self.squad_controls.receive_library(*library)
                {
                    self.squad = Some(result);
                }
            }
            Ok(Response::SquadCandidates(candidates)) => {
                if self.id().as_deref() == Some(candidates.id()) && self.squad.is_some() {
                    self.squad_controls.accept_candidates(candidates, cx);
                }
            }
            Ok(Response::Workbench(result)) => {
                if self.id().as_deref() == Some(result.snapshot.id()) {
                    if result.exported {
                        self.notice = Some(
                            self.t("Workbench archive saved.", "Đã xuất kho giả định.")
                                .into(),
                        );
                    } else if result.imported {
                        self.notice = Some(
                            self.t("Workbench archive imported.", "Đã nhập kho giả định.")
                                .into(),
                        );
                    }
                    if let Some(view) = self.matchday.as_mut() {
                        view.receive_library(result);
                    } else if let Some(view) = self.planning.as_mut() {
                        view.receive_library(result);
                    }
                }
            }
            Ok(Response::OpponentComparison(result)) => {
                if self.id().as_deref() == Some(result.id())
                    && let Some(view) = self.matchday.as_mut()
                {
                    view.receive_opponent_comparison(result);
                }
            }
            Ok(Response::ReportExported { rows }) => {
                self.notice = Some(format!(
                    "{} · {rows} {}",
                    self.t("Report saved", "Đã lưu báo cáo"),
                    self.t("rows", "dòng")
                ));
            }
            Ok(Response::Matchday(result)) => {
                if self.id().as_deref() == Some(result.id())
                    && let Some(view) = self.matchday.as_mut()
                {
                    view.receive(result);
                }
            }
            Ok(Response::ClubPlanning(result)) => {
                self.matchday = None;
                if self.id().as_deref() == Some(result.id())
                    && let Some(view) = self.planning.as_mut()
                {
                    view.receive(result);
                }
            }
            Ok(Response::Scout(result)) => {
                self.planning = None;
                self.matchday = None;
                if self.id().as_deref() == Some(result.id()) {
                    self.mass = None;
                    self.draft_page = None;
                    self.squad = None;
                    self.clear_inspection();
                    self.scout.receive(result);
                }
            }
            Ok(Response::ScoutLibrary(library)) => {
                if self.id().as_ref() == Some(&library.id) && self.scout.visible {
                    self.scout.receive_library(*library);
                }
            }
            Ok(Response::TacticalLibrary(library)) => {
                if self.id().as_ref() == Some(&library.id)
                    && self.squad_controls.receive_tactical_library(*library)
                {
                    self.calculate_tactical(cx);
                }
            }
            Ok(Response::Tactical { plan, result }) => {
                if self.id().as_deref() == Some(result.id()) {
                    self.squad_controls.receive_tactical(plan, result);
                }
            }
            Ok(Response::SetPiece { plan, result }) => {
                if self.id().as_deref() == Some(result.id()) {
                    self.squad_controls.receive_set_piece(plan, result);
                }
            }
            Ok(Response::DevelopmentLibrary(mut library)) => {
                let notice = if library.exported {
                    Some(self.t("Development backup saved.", "Đã lưu bản sao phát triển."))
                } else if library.imported {
                    Some(self.t(
                        "Reviewed development scenarios added; active assumptions unchanged.",
                        "Đã thêm kịch bản phát triển đã xem; giả định hiện tại không đổi.",
                    ))
                } else {
                    None
                };
                if self.id().as_ref() == Some(&library.id)
                    && let Some(view) = self.development.as_mut()
                    && view.uid == library.uid
                {
                    let restore = library.restore.take();
                    view.receive_library(library);
                    if let Some(notice) = notice {
                        self.notice = Some(notice.into());
                    }
                    if let Some(scenario) = restore {
                        view.restore_scenario(scenario);
                        self.calculate_development(false, cx);
                    }
                }
            }
            Ok(Response::Development(result)) => {
                if self.id().as_ref() == Some(&result.id)
                    && let Some(view) = self.development.as_mut()
                    && view.uid == result.uid
                {
                    view.result = Some(result);
                }
            }
            Ok(Response::Page(page)) => {
                self.planning = None;
                self.matchday = None;
                self.scout.hide();
                self.mass = None;
                self.draft_page = None;
                self.squad = None;
                self.kind = page.kind;
                self.total = page.total;
                self.offset = page.offset;
                self.query = page.query;
                self.sort = self.query.sort;
                self.clear_inspection();
                self.table.update(cx, |table, cx| {
                    table.delegate_mut().rows = page.records;
                    table.clear_selection(cx);
                    table.refresh(cx);
                });
                if let Some(uid) = self.restore_uid.take() {
                    let row = self
                        .table
                        .read(cx)
                        .delegate()
                        .rows
                        .iter()
                        .position(|item| item.uid == uid);
                    if let Some(row) = row {
                        self.table
                            .update(cx, |table, cx| table.set_selected_row(row, cx));
                        self.inspect(cx);
                    }
                }
            }
            Ok(Response::Inspection(inspection)) => {
                self.details = DetailRows::from_inspection(&inspection);
                self.inspection = Some(inspection);
                self.section = Section::Profile(ProfileSection::Overview);
                self.field = None;
                self.field_offset = 0;
                self.field_group = None;
                self.clear_preview();
            }
            Ok(Response::Preview(preview)) => {
                self.preview = Some(preview);
            }
            Ok(Response::Preset { preset, result }) => {
                self.batch_counts = Some(result.counts);
                self.preview_preset = Some(preset);
                self.preview = result.preview;
            }
            Ok(Response::Mass(result)) => {
                self.batch_counts = Some(result.counts);
                self.preview = result.preview;
            }
            Ok(Response::DraftPage(page)) => {
                self.planning = None;
                self.matchday = None;
                self.scout.hide();
                self.mass = None;
                self.squad = None;
                self.clear_inspection();
                self.draft_page = Some(page);
            }
            Ok(Response::Closed) => {
                self.inspection_library = Default::default();
                self.player_library.view = None;
                self.historical_library.view = None;
                self.planning = None;
                self.matchday = None;
                self.scout = scout::ScoutView::default();
                self.squad_controls.reset();
                self.mass = None;
                self.draft_page = None;
                self.squad = None;
                self.selection = None;
                self.total = 0;
                self.offset = 0;
                self.clear_inspection();
                self.confirm_discard = false;
                self.table.update(cx, |table, cx| {
                    table.delegate_mut().rows.clear();
                    table.clear_selection(cx);
                    table.refresh(cx);
                });
            }
        }
        cx.notify();
    }

    fn browse(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.browse_kind(self.kind, self.query.clone(), offset, cx);
    }
    fn browse_kind(
        &mut self,
        kind: EntityKind,
        query: IdentityQuery,
        offset: usize,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self.id() {
            self.start(
                Request::Browse {
                    id,
                    kind,
                    query,
                    offset,
                },
                cx,
            );
        }
    }
    fn search(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let mut query = self.query.clone();
        query.search = self.search.read(cx).value().to_string();
        query.sort = self.sort;
        self.browse_kind(self.kind, query, 0, cx);
    }
    fn inspect(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let table = self.table.read(cx);
        let uid = table
            .selected_row()
            .and_then(|row| table.delegate().rows.get(row))
            .map(|record| record.uid);
        if let (Some(id), Some(uid)) = (self.id(), uid) {
            self.clear_inspection();
            self.start(
                Request::Inspect {
                    id,
                    kind: self.kind,
                    uid,
                },
                cx,
            );
        }
    }
    fn preview_field(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(fields) = self
            .inspection
            .as_ref()
            .and_then(|value| value.drafts.as_ref())
        else {
            return;
        };
        let Some(field) = self.field.and_then(|index| fields.fields.get(index)) else {
            return;
        };
        let raw = self.input.read(cx).value().to_string();
        let value = match field.value {
            DraftValue::Number(_) => match raw.trim().parse::<i32>() {
                Ok(number) => DraftValue::Number(number),
                Err(_) => {
                    self.error = Some(self.t("Enter a whole number.", "Nhập số nguyên.").into());
                    cx.notify();
                    return;
                }
            },
            DraftValue::Date(_) => DraftValue::Date(raw.trim().to_owned()),
        };
        if let Some(id) = self.id() {
            let input = DraftInput {
                kind: field.key.kind,
                uid: field.key.uid,
                field: field.key.field.into(),
                value,
            };
            self.clear_preview();
            self.start(Request::Preview { id, input }, cx);
        }
    }
    fn history(&mut self, action: DraftAction, cx: &mut Context<Self>) {
        if let Some(id) = self.id() {
            self.start(Request::History { id, action }, cx);
        }
    }

    fn toolbar(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let can_open = !self.busy && !self.pending();
        let selection = self.selection.as_ref();
        let live_mode = match self.live_admission.as_ref() {
            Some(managerhub_fm_live::Admission::Observed(_)) => Some("Live Editor"),
            _ => None,
        };
        let status = selection
            .map(|s| {
                let mut items = vec![
                    self.t("Offline save", "Save ngoại tuyến").into(),
                    s.source.file_name.clone(),
                ];
                if let Some(summary) = &s.source.summary {
                    items.push(summary.game_version.clone());
                    if let Some(date) = &summary.game_date {
                        items.push(date.clone());
                    }
                }
                if let Some(language) = &s.source.language_db {
                    items.push(language.file_name.clone());
                }
                if let Some(club) = &s.context.managed_club {
                    items.push(club.name.clone());
                }
                items.join(" · ")
            })
            .unwrap_or_else(|| {
                if live_mode.is_some() {
                    self.t("Live FM2013 observation", "Quan sát FM2013 trực tiếp")
                } else {
                    self.t("No active career", "Chưa có sự nghiệp đang hoạt động")
                }
                .into()
            });
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .p_3()
            .flex_none()
            .when(compact, |bar| bar.flex_col().items_start().gap_1().p_2())
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .flex_1()
                    .when(compact, |title| title.w_full().flex_none())
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("ManagerHub"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .truncate()
                            .child(status),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(compact, |actions| actions.flex_wrap().gap_1())
                    .child(
                        Button::new("open")
                            .label(self.t("Open offline save…", "Mở save ngoại tuyến…"))
                            .disabled(!can_open)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open(false, window, cx)),
                            ),
                    )
                    .when(selection.is_some(), |row| {
                        row.child(
                            Button::new("language-db")
                                .label(self.t("Attach .dat", "Gắn .dat"))
                                .disabled(self.busy)
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.open(true, window, cx)),
                                ),
                        )
                        .child(
                            Button::new("close")
                                .label(self.t("Close save", "Đóng save"))
                                .disabled(!can_open)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(id) = this.id() {
                                        this.start(Request::Close { id }, cx);
                                    }
                                })),
                        )
                    })
                    .when(selection.is_some() || live_mode.is_some(), |row| {
                        row.child(
                            Button::new("mode")
                                .label(if selection.is_none() {
                                    live_mode.unwrap_or("Realism")
                                } else if self.editor() {
                                    "Editor"
                                } else {
                                    "Realism"
                                })
                                .disabled(selection.is_none() || self.busy)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(id) = this.id() {
                                        let mode = if this.editor() {
                                            ReadMode::Realism
                                        } else {
                                            ReadMode::Editor
                                        };
                                        this.start(Request::Mode { id, mode }, cx);
                                    }
                                })),
                        )
                    })
                    .child({
                        let library_active = self.inspection_library.view.is_some()
                            || self.player_library.view.is_some()
                            || self.historical_library.view.is_some();
                        let button = Button::new("save-library")
                            .label(if library_active {
                                self.t("Back", "Quay lại")
                            } else {
                                self.t("Library", "Thư viện")
                            })
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.appearance.open = false;
                                this.appearance.review = None;
                                if this.historical_library.view.is_some() {
                                    this.start(
                                        Request::HistoricalLibrary(
                                            crate::workspace::HistoricalAction::Close,
                                        ),
                                        cx,
                                    );
                                } else if this.player_library.view.is_some() {
                                    this.start(
                                        Request::PlayerLibrary(
                                            crate::workspace::PlayerLibraryAction::Close,
                                        ),
                                        cx,
                                    );
                                } else if this.inspection_library.view.is_some() {
                                    this.inspection_library = Default::default();
                                    cx.notify();
                                } else {
                                    this.start(
                                        Request::Inspections(
                                            crate::workspace::InspectionAction::Read,
                                        ),
                                        cx,
                                    );
                                }
                            }));
                        if library_active {
                            button.primary()
                        } else {
                            button
                        }
                    })
                    .child(
                        Button::new("theme")
                            .label(if self.dark {
                                self.t("Light", "Sáng")
                            } else {
                                self.t("Dark", "Tối")
                            })
                            .disabled(self.busy || self.preferences.is_none())
                            .on_click(
                                cx.listener(|this, _, _, cx| this.change_preferences(true, cx)),
                            ),
                    )
                    .child(
                        Button::new("language")
                            .label(match self.language {
                                Language::English => "VI",
                                Language::Vietnamese => "EN",
                            })
                            .disabled(self.busy || self.preferences.is_none())
                            .on_click(
                                cx.listener(|this, _, _, cx| this.change_preferences(false, cx)),
                            ),
                    )
                    .child({
                        let button = Button::new("appearance-backup")
                            .label(self.t("Appearance", "Giao diện"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.appearance.open = !this.appearance.open;
                                this.appearance.review = None;
                                cx.notify();
                            }));
                        if self.appearance.open {
                            button.primary()
                        } else {
                            button
                        }
                    })
                    .when(self.preferences.is_none() && !self.busy, |row| {
                        row.child(
                            Button::new("reload-settings")
                                .small()
                                .label(self.t("Reload settings", "Tải lại thiết lập"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start(Request::ReadPreferences, cx)
                                })),
                        )
                    }),
            )
    }
    fn sidebar(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("offline-navigation")
            .w_48()
            .when(compact, |panel| panel.w(px(152.)).p_2())
            .flex_none()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .p_3()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("DATABASE", "CƠ SỞ DỮ LIỆU")),
            )
            .children(KINDS.into_iter().enumerate().map(|(index, kind)| {
                let button = Button::new(("kind", index))
                    .label(self.language.kind(kind))
                    .disabled(self.selection.is_none() || self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.browse_kind(kind, this.query.clone(), 0, cx);
                    }));
                if self.kind == kind
                    && self.planning.is_none()
                    && self.matchday.is_none()
                    && !self.scout.visible
                    && self.development.is_none()
                    && self.squad.is_none()
                    && self.mass.is_none()
                    && self.draft_page.is_none()
                {
                    button.primary()
                } else {
                    button.ghost()
                }
            }))
            .when(self.editor(), |nav| {
                nav.child(
                    div()
                        .mt_3()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t("EDITOR", "BIÊN TẬP")),
                )
                .child({
                    let button = Button::new("mass-editor")
                        .label(self.t("Mass Edit", "Sửa hàng loạt"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_mass(MassMode::Quick, window, cx)
                        }));
                    if self.mass.is_some() {
                        button.primary()
                    } else {
                        button.ghost()
                    }
                })
                .child({
                    let button = Button::new("draft-review")
                        .label(self.t("Draft review", "Xem bản nháp"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| this.open_draft_review(0, cx)));
                    if self.draft_page.is_some() {
                        button.primary()
                    } else {
                        button.ghost()
                    }
                })
            })
            .child(
                div()
                    .mt_4()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("PLANNING", "LẬP KẾ HOẠCH")),
            )
            .child({
                let button = Button::new("scout-workspace")
                    .label(self.t("Scouting", "Tuyển trạch"))
                    .disabled(self.busy || self.selection.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.open_scout(cx)));
                if self.scout.visible {
                    button.primary()
                } else {
                    button.ghost()
                }
            })
            .child({
                let button = Button::new("club-planning")
                    .label(self.t("Club Planning", "Kế hoạch CLB"))
                    .disabled(
                        self.busy
                            || self
                                .selection
                                .as_ref()
                                .is_none_or(|s| s.context.managed_club.is_none()),
                    )
                    .on_click(
                        cx.listener(|this, _, window, cx| this.open_club_planning(window, cx)),
                    );
                if self.planning.is_some() {
                    button.primary()
                } else {
                    button.ghost()
                }
            })
            .child({
                let button = Button::new("matchday-workspace")
                    .label(self.t("Matchday & staff", "Trận đấu & ban huấn luyện"))
                    .disabled(
                        self.busy
                            || self
                                .selection
                                .as_ref()
                                .is_none_or(|s| s.context.managed_club.is_none()),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.open_matchday(window, cx)));
                if self.matchday.is_some() {
                    button.primary()
                } else {
                    button.ghost()
                }
            })
            .child({
                let button = Button::new("squad-planner")
                    .label(self.t("Squad Planner", "Xếp đội hình"))
                    .disabled(
                        self.busy
                            || self
                                .selection
                                .as_ref()
                                .is_none_or(|s| s.context.managed_club.is_none()),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.recalculate_squad(cx);
                    }));
                if self.squad.is_some() {
                    button.primary()
                } else {
                    button.ghost()
                }
            })
            .when(
                self.squad.is_none() && self.squad_controls.has_constraints(),
                |nav| {
                    nav.child(
                        Button::new("squad-reset-outside")
                            .outline()
                            .small()
                            .label(self.t("Clear A/B constraints", "Xóa ràng buộc A/B"))
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|this, _, _, cx| this.reset_squad_constraints(cx)),
                            ),
                    )
                },
            )
            .when(
                self.selection
                    .as_ref()
                    .is_some_and(|s| s.context.managed_club.is_none()),
                |this| {
                    this.child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "Select your club in Clubs first.",
                                "Chọn CLB quản lý trong mục Câu lạc bộ trước.",
                            )),
                    )
                },
            )
            .child(
                div()
                    .mt_4()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "One local save · Original read-only",
                        "Một save cục bộ · Tệp gốc chỉ đọc",
                    )),
            )
    }
    fn roster(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
    fn inspector(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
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
    fn status(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let status = if let Some(error) = &self.error {
            error.clone()
        } else if self.busy {
            self.t("Working…", "Đang xử lý…").into()
        } else if let Some(notice) = &self.notice {
            notice.clone()
        } else if self.pending() {
            self.t(
                "Pending draft · original unchanged",
                "Có bản nháp · tệp gốc không đổi",
            )
            .into()
        } else {
            self.t(
                "Local only · Original save protected",
                "Cục bộ · Tệp save gốc được bảo vệ",
            )
            .into()
        };
        let draft = self.selection.as_ref().and_then(|s| s.draft.as_ref());
        div()
            .flex()
            .items_center()
            .gap_2()
            .p_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .text_color(if self.error.is_some() {
                        cx.theme().danger
                    } else {
                        cx.theme().muted_foreground
                    })
                    .child(status),
            )
            .when(
                self.busy && self.cancellable && self.cancel.is_some(),
                |this| {
                    this.child(
                        Button::new("cancel")
                            .small()
                            .label(self.t("Cancel", "Hủy"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(cancel) = &this.cancel {
                                    cancel.store(true, Ordering::Release);
                                }
                                cx.notify();
                            })),
                    )
                },
            )
            .when(self.editor(), |this| {
                this.child(
                    Button::new("undo")
                        .small()
                        .label(self.t("Undo", "Hoàn tác"))
                        .disabled(self.busy || draft.is_none_or(|d| d.undo_count == 0))
                        .on_click(
                            cx.listener(|this, _, _, cx| this.history(DraftAction::Undo, cx)),
                        ),
                )
                .child(
                    Button::new("redo")
                        .small()
                        .label(self.t("Redo", "Làm lại"))
                        .disabled(self.busy || draft.is_none_or(|d| d.redo_count == 0))
                        .on_click(
                            cx.listener(|this, _, _, cx| this.history(DraftAction::Redo, cx)),
                        ),
                )
                .child(
                    Button::new("discard")
                        .small()
                        .danger()
                        .label(if self.confirm_discard {
                            self.t("Confirm discard", "Xác nhận bỏ")
                        } else {
                            self.t("Discard drafts…", "Bỏ bản nháp…")
                        })
                        .disabled(self.busy || !self.pending())
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.confirm_discard {
                                this.history(DraftAction::Discard, cx);
                            } else {
                                this.confirm_discard = true;
                                cx.notify();
                            }
                        })),
                )
                .when(self.confirm_discard, |this| {
                    this.child(
                        Button::new("cancel-discard")
                            .small()
                            .label(self.t("Keep drafts", "Giữ bản nháp"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.confirm_discard = false;
                                cx.notify();
                            })),
                    )
                })
            })
    }
}

fn is_live_undo_shortcut(key: &gpui::Keystroke) -> bool {
    key.modifiers == gpui::Modifiers::control() && key.key.eq_ignore_ascii_case("z")
}

fn is_live_check_shortcut(key: &gpui::Keystroke) -> bool {
    key.modifiers == gpui::Modifiers::control() && key.key.eq_ignore_ascii_case("s")
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact = compact_workbench(window.viewport_size());
        self.live.localize_search(self.language, window, cx);
        self.sync_live_queries(cx);
        div()
            .size_full()
            .font_family("Be Vietnam Pro")
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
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
        crate::theme::apply(true, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() { cx.quit(); }
        }).detach();
        if let Err(error) = gpui_kit::open_window(WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1440.), px(860.)), cx))),
            window_min_size: Some(size(px(700.), px(480.))),
            titlebar: Some(TitlebarOptions { title: Some("ManagerHub".into()), ..Default::default() }),
            ..Default::default()
        }, cx, |window, cx| {
            let view = cx.new(|cx| AppView::new(window, cx));
            view.update(cx, |this, cx| {
                this.start(Request::ReadPreferences, cx);
                this.refresh_recovery(cx);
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
    fn workbench_selects_one_pane_on_narrow_or_short_displays() {
        for (width, height) in [(700., 480.), (960., 540.), (1097., 610.), (1049., 850.)] {
            assert!(compact_workbench(size(px(width), px(height))));
        }
        assert!(!compact_workbench(size(px(1440.), px(860.))));
        assert!(!compact_workbench(size(px(1050.), px(620.))));
    }
}
