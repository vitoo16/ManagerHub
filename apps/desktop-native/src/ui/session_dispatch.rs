//! AppView initialization, workspace request dispatch, response handling, and draft actions.
use super::*;

impl AppView {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Name / UID"));
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Value / Giá trị"));
        let live = live::LiveControls::new(window, cx);
        // Attribute steppers do not hold focus. Observe only this window's unbound
        // Ctrl+S and Ctrl+Z while the live workspace is visible, even with no focused child.
        let owner = window.window_handle().window_id();
        let live_shortcut = cx.observe_keystrokes(move |this, event, window, cx| {
            if event.action.is_none()
                && window.window_handle().window_id() == owner
                && event.keystroke.modifiers == gpui::Modifiers::none()
                && event.keystroke.key == "escape"
                && this.about_open
            {
                this.about_open = false;
                cx.notify();
                return;
            }
            if event.action.is_none()
                && window.window_handle().window_id() == owner
                && this.selection.is_none()
                && this.historical_library.view.is_none()
                && this.player_library.view.is_none()
                && this.inspection_library.view.is_none()
                && !this.appearance.open
                && !this.about_open
            {
                if is_live_undo_shortcut(&event.keystroke) {
                    this.undo_live_draft(cx);
                } else if is_live_check_shortcut(&event.keystroke) {
                    this.trigger_live_save(cx);
                } else if is_live_select_all_shortcut(&event.keystroke) {
                    let _ = this.trigger_live_select_all(cx);
                } else {
                    let _ = this.handle_live_tab_keystroke(&event.keystroke, cx);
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
        let studio_settings = crate::studio_settings::load_studio_settings();
        let assets_pack = assets_pack::AssetsPackState::from_settings(&studio_settings, window, cx);
        let studio = about_modal::StudioCenterState::new(window, cx);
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
            dark: studio_settings.theme_preset.is_dark(),
            studio_settings,
            assets_pack,
            about_open: false,
            studio,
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

    pub(super) fn change_preferences(&mut self, toggle_theme: bool, cx: &mut Context<Self>) {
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
    pub(super) fn accept_preferences(
        &mut self,
        value: Option<Preferences>,
        cx: &mut Context<Self>,
    ) {
        self.preferences = Some(value);
        let pref_dark = value.is_none_or(|v| v.theme == PreferenceTheme::Dark);
        if pref_dark != self.studio_settings.theme_preset.is_dark() {
            self.studio_settings.theme_preset = if pref_dark {
                crate::studio_settings::ThemePreset::ObsidianPitch
            } else {
                crate::studio_settings::ThemePreset::EditorialSlate
            };
            let _ = crate::studio_settings::save_studio_settings(&self.studio_settings);
        }
        self.dark = self.studio_settings.theme_preset.is_dark();
        self.language = if value.is_some_and(|v| v.locale == Locale::Vi) {
            Language::Vietnamese
        } else {
            Language::English
        };
        crate::theme::apply_preset(self.studio_settings.theme_preset, cx);
        self.table.update(cx, |table, cx| {
            table.delegate_mut().language = self.language;
            table.refresh(cx);
        });
    }
    pub(super) fn t(&self, en: &'static str, vi: &'static str) -> &'static str {
        self.language.text(en, vi)
    }
    pub(super) fn vi(&self) -> bool {
        matches!(self.language, Language::Vietnamese)
    }
    pub(super) fn field_label(&self, kind: DraftEntity, field: &str) -> String {
        draft_ui::field_label(kind, field, self.vi())
    }
    pub(super) fn draft_kind_label(&self, kind: DraftEntity) -> &'static str {
        match kind {
            DraftEntity::Player => self.t("Player", "Cầu thủ"),
            DraftEntity::Staff => self.t("Staff", "Nhân sự"),
            DraftEntity::Club => self.t("Club", "CLB"),
            DraftEntity::Stadium => self.t("Stadium", "Sân vận động"),
        }
    }
    pub(super) fn id(&self) -> Option<String> {
        self.selection.as_ref().map(|value| value.id.clone())
    }
    pub(super) fn editor(&self) -> bool {
        self.selection
            .as_ref()
            .is_some_and(|value| value.context.mode == ReadMode::Editor)
    }
    pub(super) fn pending(&self) -> bool {
        self.selection
            .as_ref()
            .is_some_and(|value| value.draft_pending)
    }
    pub(super) fn clear_preview(&mut self) {
        self.preview = None;
        self.batch_counts = None;
        self.preview_preset = None;
        self.preview_offset = 0;
    }
    pub(super) fn clear_inspection(&mut self) {
        self.development = None;
        self.inspection = None;
        self.details = DetailRows::default();
        self.section = Section::Profile(ProfileSection::Overview);
        self.field = None;
        self.field_offset = 0;
        self.field_group = None;
        self.clear_preview();
    }

    pub(super) fn open(&mut self, language_db: bool, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn start(&mut self, request: Request, cx: &mut Context<Self>) {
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
        let is_soft_refresh = matches!(&request, Request::RefreshLive(_));
        self.live_request = matches!(
            &request,
            Request::DiscoverLive(_) | Request::ObserveLive(_) | Request::RefreshLive(_)
        );
        if is_soft_refresh {
            self.live.prepare_soft_refresh();
        } else if self.live_request || matches!(&request, Request::Open(_) | Request::ForgetLive) {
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

    pub(super) fn accept_squad(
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

    pub(super) fn complete(
        &mut self,
        result: Result<Response, SessionError>,
        cx: &mut Context<Self>,
    ) {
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
                if matches!(
                    admission,
                    managerhub_fm_live::Admission::Rejected(
                        managerhub_fm_live::LiveError::ChangingDate
                            | managerhub_fm_live::LiveError::NoStableCareer
                            | managerhub_fm_live::LiveError::MemoryUnavailable
                            | managerhub_fm_live::LiveError::OsFailure
                            | managerhub_fm_live::LiveError::InvalidDate
                    )
                ) && let Some(managerhub_fm_live::Admission::Observed(existing)) =
                    &self.live_admission
                {
                    let ticket = existing.ticket().clone();
                    self.notice = Some(
                        self.t(
                            "FM is still advancing dates (Vacation/Auto-Save) — keeping session & Matchday Guard connected…",
                            "FM vẫn đang chạy ngày (Nghỉ phép/Auto-Save) — giữ kết nối & Matchday Guard và chờ tự đồng bộ…",
                        )
                        .to_owned(),
                    );
                    self.watch_live(ticket, cx);
                    return;
                }
                let (ticket, has_human, scan_previews) = match &admission {
                    managerhub_fm_live::Admission::Observed(obs) => {
                        self.live.prune_missing_selection(obs.roster());
                        (
                            Some(obs.ticket().clone()),
                            !obs.roster().human_managers().is_empty(),
                            false,
                        )
                    }
                    managerhub_fm_live::Admission::Choose(_) => (None, false, true),
                    _ => (None, false, false),
                };
                self.live_admission = Some(admission);
                if scan_previews {
                    self.scan_running_games(cx);
                }
                if let Some(ticket) = ticket {
                    if has_human {
                        self.live.open_personal_on_connect();
                    }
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

    pub(super) fn browse(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.browse_kind(self.kind, self.query.clone(), offset, cx);
    }
    pub(super) fn browse_kind(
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
    pub(super) fn search(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let mut query = self.query.clone();
        query.search = self.search.read(cx).value().to_string();
        query.sort = self.sort;
        self.browse_kind(self.kind, query, 0, cx);
    }
    pub(super) fn inspect(&mut self, cx: &mut Context<Self>) {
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
    pub(super) fn preview_field(&mut self, cx: &mut Context<Self>) {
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
    pub(super) fn history(&mut self, action: DraftAction, cx: &mut Context<Self>) {
        if let Some(id) = self.id() {
            self.start(Request::History { id, action }, cx);
        }
    }
}
