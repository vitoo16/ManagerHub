#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use managerhub_save_session::{
    ArtifactArchiveReview, ArtifactKind, BatchPreview, BatchRequest, DraftAction, DraftEntity,
    DraftFields, DraftInput, DraftPage, DraftPreview, IdentityQuery, ReadMode, RoleTarget,
    Selection, SelectionSession, SessionAbilityBudget, SessionEntityDetail, SessionError,
    SessionIdentityPage, SessionPersonPage, SessionRoleFits, WorkbenchChange,
    WorkbenchLegacyBinding, WorkbenchRequest, WorkbenchSnapshot, open_language_path,
    open_selected_path_with_identity, validate_expected_sha256,
};
use managerhub_save_session::{
    EntityKind,
    file_export::{self, ExportSlot},
    historical_library::{
        self, Control as HistoryControl, Mode as HistoryMode, SaveResult as HistorySaveResult,
        Snapshot as HistorySnapshot,
    },
    inspection_library::{self, Snapshot as InspectionSnapshot},
    player_library::{self, Control as PlayerLibraryControl, Snapshot as PlayerLibrarySnapshot},
    preferences::{self, Preferences},
    recovery_inventory::{RecoveryInventory, RecoveryStatus},
};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{
    AppHandle, Emitter, Manager, State, WebviewWindowBuilder,
    menu::{Menu, MenuItem, Submenu},
    webview::NewWindowResponse,
};
use tauri_plugin_dialog::DialogExt;

const MAIN: &str = "main";
const OPEN_REQUESTED: &str = "managerhub-open-requested";

#[derive(Default)]
struct Picker {
    session: Mutex<SelectionSession>,
    recovery: Arc<RecoveryInventory>,
    preferences: Mutex<()>,
    inspections: Mutex<()>,
    player_library: Mutex<()>,
    historical_library: Mutex<()>,
    exports: Mutex<ExportSlot>,
    operation: Mutex<Option<Arc<AtomicBool>>>,
    query_in_flight: AtomicBool,
}

struct OpenOperation {
    picker: Arc<Picker>,
    cancelled: Arc<AtomicBool>,
}

impl Drop for OpenOperation {
    fn drop(&mut self) {
        if let Ok(mut operation) = self.picker.operation.lock() {
            *operation = None;
        }
    }
}

impl OpenOperation {
    fn choose(
        &self,
        app: &AppHandle,
        label: &str,
        extension: &str,
    ) -> Result<Option<PathBuf>, SessionError> {
        app.dialog()
            .file()
            .add_filter(label, &[extension])
            .blocking_pick_file()
            .map(|chosen| chosen.into_path().map_err(|_| SessionError::InvalidPath))
            .transpose()
    }

    fn publish<T>(
        &self,
        update: impl FnOnce(&mut SelectionSession) -> Result<T, SessionError>,
    ) -> Result<T, SessionError> {
        let _operation = self.picker.operation.lock().map_err(|_| SessionError::Io)?;
        if self.cancelled.load(Ordering::Relaxed) {
            return Err(SessionError::Cancelled);
        }
        let mut session = self.picker.session.lock().map_err(|_| SessionError::Io)?;
        update(&mut session)
    }
}

struct QueryOperation(Arc<Picker>);

impl Drop for QueryOperation {
    fn drop(&mut self) {
        self.0.query_in_flight.store(false, Ordering::Release);
    }
}

impl Picker {
    fn begin_query(self: &Arc<Self>) -> Result<QueryOperation, SessionError> {
        self.query_in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
            .map_err(|_| SessionError::Busy)?;
        Ok(QueryOperation(self.clone()))
    }

    fn begin(self: &Arc<Self>) -> Result<OpenOperation, SessionError> {
        let mut operation = self.operation.lock().map_err(|_| SessionError::Io)?;
        if operation.is_some() {
            return Err(SessionError::Busy);
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        *operation = Some(cancelled.clone());
        Ok(OpenOperation {
            picker: self.clone(),
            cancelled,
        })
    }
}

#[tauri::command]
fn native_recovery_status(state: State<'_, Arc<Picker>>) -> RecoveryStatus {
    state.recovery.status()
}

fn start_recovery_inventory(app: &AppHandle, picker: &Picker) {
    if let Some(job) = picker.recovery.begin() {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let path = app.path().app_local_data_dir().ok();
            job.observe(path.as_deref())
        });
    }
}

/// Refresh only the reserved native directory; no arbitrary path, payload read,
/// recovery acknowledgement or write capability is exposed to the renderer.
#[tauri::command]
fn refresh_native_recovery(app: AppHandle, state: State<'_, Arc<Picker>>) -> RecoveryStatus {
    start_recovery_inventory(&app, state.inner());
    state.recovery.status()
}

#[tauri::command]
async fn pick_save(
    expected_sha256: Option<String>,
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
) -> Result<Option<Selection>, SessionError> {
    if let Some(expected) = expected_sha256.as_deref() {
        validate_expected_sha256(expected)?;
    }
    let job = state.inner().begin()?;
    if job
        .picker
        .session
        .lock()
        .map_err(|_| SessionError::Io)?
        .has_pending_drafts()
    {
        return Err(SessionError::PendingDrafts);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = job.choose(&app, "Football Manager", "fm")? else {
            return Ok(None);
        };
        let opened =
            open_selected_path_with_identity(&path, &job.cancelled, expected_sha256.as_deref())?;
        let selection = job.publish(|session| session.select(opened).cloned())?;
        update_title(&app, Some(&selection));
        Ok(Some(selection))
    })
    .await
    .map_err(|_| SessionError::Io)?
}

#[tauri::command]
async fn pick_language_db(
    id: String,
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
) -> Result<Option<Selection>, SessionError> {
    let job = state.inner().begin()?;
    {
        let session = job.picker.session.lock().map_err(|_| SessionError::Io)?;
        if session
            .selected()
            .is_none_or(|selection| selection.id != id)
        {
            return Err(SessionError::StaleSelection);
        }
    }
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = job.choose(&app, "Football Manager language database", "dat")? else {
            return Ok(None);
        };
        let opened = open_language_path(&path, &job.cancelled)?;
        Ok(Some(job.publish(|session| {
            session.attach_language(&id, opened).cloned()
        })?))
    })
    .await
    .map_err(|_| SessionError::Io)?
}

// The renderer supplies a suggested leaf name, never a filesystem path. Only
// the native dialog can grant a destination for one bounded staged transfer.
#[tauri::command]
async fn begin_native_export(
    filename: String,
    size: usize,
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
) -> Result<Option<String>, SessionError> {
    let extension = file_export::export_extension(&filename)?;
    let job = state.inner().begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut slot = job
            .picker
            .exports
            .try_lock()
            .map_err(|_| SessionError::Busy)?;
        slot.ready(size)?;
        let Some(chosen) = app
            .dialog()
            .file()
            .set_title("Save a new file / Lưu tệp mới")
            .set_file_name(filename)
            .add_filter(extension, &[extension])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        if job.cancelled.load(Ordering::Relaxed) {
            return Err(SessionError::Cancelled);
        }
        let path = chosen.into_path().map_err(|_| SessionError::InvalidPath)?;
        let private_root = app
            .path()
            .app_local_data_dir()
            .map_err(|_| SessionError::Io)?;
        slot.begin(&path, extension, size, &private_root).map(Some)
    })
    .await
    .map_err(|_| SessionError::Io)?
}

async fn run_export<T: Send + 'static>(
    picker: Arc<Picker>,
    action: impl FnOnce(&mut ExportSlot) -> Result<T, SessionError> + Send + 'static,
) -> Result<T, SessionError> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut slot = picker.exports.try_lock().map_err(|_| SessionError::Busy)?;
        action(&mut slot)
    })
    .await
    .map_err(|_| SessionError::Io)?
}

#[tauri::command]
async fn append_native_export(
    request: tauri::ipc::Request<'_>,
    state: State<'_, Arc<Picker>>,
) -> Result<usize, SessionError> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(SessionError::InvalidQuery);
    };
    if bytes.is_empty() || bytes.len() > file_export::MAX_EXPORT_CHUNK {
        return Err(SessionError::StorageLimit);
    }
    let id = request
        .headers()
        .get("x-managerhub-export-id")
        .and_then(|header| header.to_str().ok())
        .filter(|id| {
            !id.is_empty() && id.len() <= 20 && id.bytes().all(|byte| byte.is_ascii_digit())
        })
        .ok_or(SessionError::InvalidQuery)?
        .to_owned();
    let bytes = bytes.clone();
    run_export(state.inner().clone(), move |slot| slot.append(&id, &bytes)).await
}

#[tauri::command]
async fn finish_native_export(
    id: String,
    state: State<'_, Arc<Picker>>,
) -> Result<usize, SessionError> {
    run_export(state.inner().clone(), move |slot| slot.finish(&id)).await
}

#[tauri::command]
async fn abort_native_export(
    id: String,
    state: State<'_, Arc<Picker>>,
) -> Result<(), SessionError> {
    run_export(state.inner().clone(), move |slot| {
        slot.abort(&id);
        Ok(())
    })
    .await
}

#[tauri::command]
fn selected_save(state: State<'_, Arc<Picker>>) -> Result<Option<Selection>, SessionError> {
    let session = state.session.lock().map_err(|_| SessionError::Io)?;
    Ok(session.selected().cloned())
}

async fn run_query<T: Send + 'static>(
    state: &Arc<Picker>,
    query: impl FnOnce(&SelectionSession) -> Result<T, SessionError> + Send + 'static,
) -> Result<T, SessionError> {
    let job = state.begin_query()?;
    tauri::async_runtime::spawn_blocking(move || {
        let session = job.0.session.try_lock().map_err(|err| match err {
            std::sync::TryLockError::WouldBlock => SessionError::Busy,
            std::sync::TryLockError::Poisoned(_) => SessionError::Io,
        })?;
        query(&session)
    })
    .await
    .map_err(|_| SessionError::Io)?
}

// App-global stores are independent of the selected save and decoder locks.
#[derive(Clone, Copy)]
enum AppStore {
    Preferences,
    Inspections,
    PlayerLibrary,
    HistoricalLibrary,
}

async fn run_app_store<T: Send + 'static>(
    app: AppHandle,
    state: &Arc<Picker>,
    store: AppStore,
    action: impl FnOnce(&std::path::Path) -> Result<T, SessionError> + Send + 'static,
) -> Result<T, SessionError> {
    let directory = match store {
        AppStore::Preferences => "settings-v1",
        AppStore::Inspections => "library-v1",
        AppStore::PlayerLibrary => "player-library-v1",
        AppStore::HistoricalLibrary => "historical-library-v1",
    };
    let root = app
        .path()
        .app_local_data_dir()
        .map(|path| path.join(directory))
        .map_err(|_| SessionError::Io)?;
    let picker = Arc::clone(state);
    tauri::async_runtime::spawn_blocking(move || {
        let lock = match store {
            AppStore::Preferences => &picker.preferences,
            AppStore::Inspections => &picker.inspections,
            AppStore::PlayerLibrary => &picker.player_library,
            AppStore::HistoricalLibrary => &picker.historical_library,
        };
        let _guard = lock.lock().map_err(|_| SessionError::Io)?;
        action(&root)
    })
    .await
    .map_err(|_| SessionError::Io)?
}

#[tauri::command]
async fn read_native_preferences(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
) -> Result<Option<Preferences>, SessionError> {
    run_app_store(app, state.inner(), AppStore::Preferences, preferences::read).await
}

#[tauri::command]
async fn write_native_preferences(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
    expected: Option<Preferences>,
    value: Preferences,
) -> Result<Preferences, SessionError> {
    run_app_store(app, state.inner(), AppStore::Preferences, move |root| {
        preferences::write(root, expected, value)
    })
    .await
}

#[tauri::command]
async fn read_native_inspections(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
) -> Result<Option<InspectionSnapshot>, SessionError> {
    run_app_store(
        app,
        state.inner(),
        AppStore::Inspections,
        inspection_library::read,
    )
    .await
}

#[tauri::command]
async fn change_native_inspections(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
    expected: Option<String>,
    raw: String,
) -> Result<InspectionSnapshot, SessionError> {
    run_app_store(app, state.inner(), AppStore::Inspections, move |root| {
        inspection_library::change(root, expected.as_deref(), &raw)
    })
    .await
}

#[tauri::command]
async fn read_native_player_library(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
) -> Result<Option<PlayerLibrarySnapshot>, SessionError> {
    run_app_store(
        app,
        state.inner(),
        AppStore::PlayerLibrary,
        player_library::read,
    )
    .await
}

#[tauri::command]
async fn open_native_player_export(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
    id: String,
) -> Result<String, SessionError> {
    run_app_store(app, state.inner(), AppStore::PlayerLibrary, move |root| {
        player_library::open(root, &id)
    })
    .await
}

#[tauri::command]
async fn change_native_player_library(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
    expected: Option<String>,
    action: PlayerLibraryControl,
) -> Result<PlayerLibrarySnapshot, SessionError> {
    run_app_store(app, state.inner(), AppStore::PlayerLibrary, move |root| {
        player_library::control(root, expected.as_deref(), action)
    })
    .await
}

#[tauri::command]
async fn save_native_player_export(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
    expected: Option<String>,
    raw: String,
    legacy: bool,
    archive_sha256: Option<String>,
) -> Result<PlayerLibrarySnapshot, SessionError> {
    run_app_store(
        app,
        state.inner(),
        AppStore::PlayerLibrary,
        move |root| match archive_sha256 {
            Some(sha256) if !legacy => {
                player_library::import_archive(root, expected.as_deref(), &raw, &sha256)
            }
            Some(_) => Err(SessionError::InvalidQuery),
            None => player_library::save(root, expected.as_deref(), &raw, legacy),
        },
    )
    .await
}

#[tauri::command]
async fn read_native_historical_library(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
    mode: HistoryMode,
) -> Result<HistorySnapshot, SessionError> {
    run_app_store(
        app,
        state.inner(),
        AppStore::HistoricalLibrary,
        move |root| historical_library::read(root, mode),
    )
    .await
}
#[tauri::command]
async fn change_native_historical_library(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
    mode: HistoryMode,
    expected: String,
    action: HistoryControl,
) -> Result<HistorySnapshot, SessionError> {
    run_app_store(
        app,
        state.inner(),
        AppStore::HistoricalLibrary,
        move |root| historical_library::control(root, &expected, mode, action),
    )
    .await
}
#[tauri::command]
async fn open_native_historical_snapshot(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
    mode: HistoryMode,
    id: String,
) -> Result<Option<String>, SessionError> {
    run_app_store(
        app,
        state.inner(),
        AppStore::HistoricalLibrary,
        move |root| historical_library::open(root, mode, &id),
    )
    .await
}
#[tauri::command]
async fn stage_native_historical_snapshot(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
    mode: HistoryMode,
    expected: String,
    raw: String,
) -> Result<String, SessionError> {
    run_app_store(
        app,
        state.inner(),
        AppStore::HistoricalLibrary,
        move |root| historical_library::stage(root, &expected, mode, &raw),
    )
    .await
}
#[tauri::command]
async fn commit_native_historical_snapshot(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
    request: historical_library::CommitRequest,
) -> Result<HistorySaveResult, SessionError> {
    run_app_store(
        app,
        state.inner(),
        AppStore::HistoricalLibrary,
        move |root| historical_library::commit_request(root, request),
    )
    .await
}
#[tauri::command]
async fn abort_native_historical_snapshot(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
    mode: HistoryMode,
    expected: String,
    token: String,
) -> Result<(), SessionError> {
    run_app_store(
        app,
        state.inner(),
        AppStore::HistoricalLibrary,
        move |root| historical_library::abort(root, &expected, mode, &token),
    )
    .await
}
#[tauri::command]
async fn remove_native_historical_snapshot(
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
    mode: HistoryMode,
    expected: String,
    id: String,
) -> Result<HistorySnapshot, SessionError> {
    run_app_store(
        app,
        state.inner(),
        AppStore::HistoricalLibrary,
        move |root| {
            historical_library::remove(root, &expected, mode, &id)?;
            historical_library::read(root, mode)
        },
    )
    .await
}

// The application, never the renderer, chooses the private artifact directory.
fn artifact_root(app: &AppHandle) -> Result<PathBuf, SessionError> {
    app.path()
        .app_local_data_dir()
        .map(|path| path.join("artifacts-v1"))
        .map_err(|_| SessionError::Io)
}

#[tauri::command]
async fn read_native_workbench(
    app: AppHandle,
    id: String,
    request: WorkbenchRequest,
    state: State<'_, Arc<Picker>>,
) -> Result<WorkbenchSnapshot, SessionError> {
    let root = artifact_root(&app)?;
    run_query(state.inner(), move |session| {
        session.read_workbench(&id, &request, &root)
    })
    .await
}

#[tauri::command]
async fn read_native_workbench_legacy_binding(
    app: AppHandle,
    id: String,
    request: WorkbenchRequest,
    state: State<'_, Arc<Picker>>,
) -> Result<WorkbenchLegacyBinding, SessionError> {
    let root = artifact_root(&app)?;
    run_query(state.inner(), move |session| {
        session.workbench_legacy_binding(&id, &request, &root)
    })
    .await
}

#[tauri::command]
async fn change_native_workbench(
    app: AppHandle,
    id: String,
    request: WorkbenchRequest,
    expected_revision: String,
    expected_token: Option<String>,
    change: WorkbenchChange,
    state: State<'_, Arc<Picker>>,
) -> Result<WorkbenchSnapshot, SessionError> {
    let root = artifact_root(&app)?;
    run_query(state.inner(), move |session| {
        session.change_workbench(
            &id,
            &request,
            &root,
            &expected_revision,
            expected_token.as_deref(),
            change,
        )
    })
    .await
}

#[tauri::command]
async fn read_native_artifact(
    app: AppHandle,
    id: String,
    kind: ArtifactKind,
    state: State<'_, Arc<Picker>>,
) -> Result<Option<String>, SessionError> {
    let root = artifact_root(&app)?;
    run_query(state.inner(), move |session| {
        session.read_artifact(&id, kind, &root)
    })
    .await
}

#[tauri::command]
async fn write_native_artifact(
    app: AppHandle,
    id: String,
    kind: ArtifactKind,
    raw: String,
    import_only: bool,
    state: State<'_, Arc<Picker>>,
) -> Result<(), SessionError> {
    let root = artifact_root(&app)?;
    run_query(state.inner(), move |session| {
        session.write_artifact(&id, kind, &root, &raw, import_only)
    })
    .await
}

#[tauri::command]
async fn review_native_artifact_archive(
    app: AppHandle,
    id: String,
    kind: ArtifactKind,
    archive: String,
    expected_sha256: Option<String>,
    state: State<'_, Arc<Picker>>,
) -> Result<ArtifactArchiveReview, SessionError> {
    let root = artifact_root(&app)?;
    run_query(state.inner(), move |session| {
        session.review_artifact_archive(&id, kind, &root, &archive, expected_sha256.as_deref())
    })
    .await
}

#[tauri::command]
async fn forget_native_artifact(
    app: AppHandle,
    id: String,
    kind: ArtifactKind,
    state: State<'_, Arc<Picker>>,
) -> Result<(), SessionError> {
    let root = artifact_root(&app)?;
    run_query(state.inner(), move |session| {
        session.forget_artifact(&id, kind, &root)
    })
    .await
}

#[tauri::command]
async fn read_native_development_library(
    app: AppHandle,
    id: String,
    uid: i32,
    state: State<'_, Arc<Picker>>,
) -> Result<managerhub_save_session::DevelopmentLibrarySnapshot, SessionError> {
    let root = artifact_root(&app)?;
    run_query(state.inner(), move |session| {
        session.read_development_library(&id, uid, &root)
    })
    .await
}

#[tauri::command]
async fn write_native_development_library(
    app: AppHandle,
    id: String,
    uid: i32,
    revision: String,
    expected: Option<String>,
    raw: String,
    state: State<'_, Arc<Picker>>,
) -> Result<managerhub_save_session::DevelopmentLibrarySnapshot, SessionError> {
    let root = artifact_root(&app)?;
    run_query(state.inner(), move |session| {
        session.write_development_library(&id, uid, &root, &revision, expected.as_deref(), &raw)
    })
    .await
}

#[tauri::command]
async fn query_native_identities(
    id: String,
    kind: EntityKind,
    query: IdentityQuery,
    offset: usize,
    limit: usize,
    state: State<'_, Arc<Picker>>,
) -> Result<SessionIdentityPage, SessionError> {
    run_query(state.inner(), move |session| {
        session.query(&id, kind, query, offset, limit)
    })
    .await
}

#[tauri::command]
async fn query_native_people(
    id: String,
    kind: EntityKind,
    query: IdentityQuery,
    offset: usize,
    limit: usize,
    state: State<'_, Arc<Picker>>,
) -> Result<SessionPersonPage, SessionError> {
    run_query(state.inner(), move |session| {
        session.query_people(&id, kind, query, offset, limit)
    })
    .await
}

#[tauri::command]
async fn query_native_role_fits(
    id: String,
    uid: i32,
    target: Option<RoleTarget>,
    state: State<'_, Arc<Picker>>,
) -> Result<SessionRoleFits, SessionError> {
    run_query(state.inner(), move |session| {
        session.role_fits(&id, uid, target)
    })
    .await
}

#[tauri::command]
async fn query_native_club_planning(
    id: String,
    request: managerhub_save_session::ClubPlanningRequest,
    state: State<'_, Arc<Picker>>,
) -> Result<managerhub_save_session::SessionClubPlanning, SessionError> {
    run_query(state.inner(), move |session| {
        session.club_planning(&id, request)
    })
    .await
}

#[tauri::command]
async fn query_native_matchday(
    id: String,
    request: managerhub_save_session::MatchdayRequest,
    state: State<'_, Arc<Picker>>,
) -> Result<managerhub_save_session::SessionMatchday, SessionError> {
    run_query(state.inner(), move |session| session.matchday(&id, request)).await
}

#[tauri::command]
async fn query_native_squad(
    id: String,
    plans: [managerhub_save_session::SquadPlan; 2],
    state: State<'_, Arc<Picker>>,
) -> Result<managerhub_save_session::SessionSquad, SessionError> {
    run_query(state.inner(), move |session| session.squad(&id, plans)).await
}

#[tauri::command]
async fn validate_native_squad_plans(
    id: String,
    plans: [managerhub_save_session::SquadPlan; 2],
    state: State<'_, Arc<Picker>>,
) -> Result<managerhub_save_session::ValidatedSquadPlans, SessionError> {
    run_query(state.inner(), move |session| {
        session.validate_squad_plans(&id, plans)
    })
    .await
}

#[tauri::command]
async fn query_native_tactical(
    id: String,
    scenario: managerhub_save_session::TacticalScenario,
    lineup: std::collections::BTreeMap<String, String>,
    state: State<'_, Arc<Picker>>,
) -> Result<managerhub_save_session::SessionTactical, SessionError> {
    run_query(state.inner(), move |session| {
        session.tactical(&id, scenario, lineup)
    })
    .await
}

#[tauri::command]
async fn query_native_scout(
    id: String,
    request: managerhub_save_session::ScoutRequest,
    state: State<'_, Arc<Picker>>,
) -> Result<managerhub_save_session::SessionScout, SessionError> {
    run_query(state.inner(), move |session| session.scout(&id, request)).await
}

#[tauri::command]
async fn query_native_set_piece(
    id: String,
    formation: managerhub_save_session::Formation,
    lineup: std::collections::BTreeMap<String, String>,
    routine: String,
    preferences: std::collections::BTreeMap<String, String>,
    state: State<'_, Arc<Picker>>,
) -> Result<managerhub_save_session::SessionSetPiece, SessionError> {
    run_query(state.inner(), move |session| {
        session.set_piece(&id, formation, lineup, routine, preferences)
    })
    .await
}

#[tauri::command]
async fn query_native_squad_candidates(
    id: String,
    formation: managerhub_save_session::Formation,
    slot_id: Option<String>,
    search: String,
    state: State<'_, Arc<Picker>>,
) -> Result<managerhub_save_session::SessionSquadCandidates, SessionError> {
    run_query(state.inner(), move |session| {
        session.squad_candidates(&id, formation, slot_id, search)
    })
    .await
}

#[tauri::command]
fn query_native_development_source(
    id: String,
    uid: i32,
    state: State<'_, Arc<Picker>>,
) -> Result<managerhub_save_session::DevelopmentSource, SessionError> {
    state
        .session
        .lock()
        .map_err(|_| SessionError::Io)?
        .development_source(&id, uid)
}

#[tauri::command]
fn query_native_development(
    id: String,
    uid: i32,
    scenarios: [managerhub_save_session::DevelopmentScenario; 2],
    request: Option<managerhub_save_session::AllocationRequest>,
    state: State<'_, Arc<Picker>>,
) -> Result<managerhub_save_session::SessionDevelopment, SessionError> {
    state
        .session
        .lock()
        .map_err(|_| SessionError::Io)?
        .development(&id, uid, scenarios, request)
}

#[tauri::command]
fn query_native_ability_budget(
    id: String,
    uid: i32,
    preview_token: Option<String>,
    state: State<'_, Arc<Picker>>,
) -> Result<SessionAbilityBudget, SessionError> {
    state
        .session
        .lock()
        .map_err(|_| SessionError::Io)?
        .ability_budget(&id, uid, preview_token.as_deref())
}

#[tauri::command]
fn query_native_draft_fields(
    id: String,
    kind: DraftEntity,
    uid: i32,
    state: State<'_, Arc<Picker>>,
) -> Result<DraftFields, SessionError> {
    state
        .session
        .lock()
        .map_err(|_| SessionError::Io)?
        .draft_fields(&id, kind, uid)
}

#[tauri::command]
fn query_native_draft_changes(
    id: String,
    offset: usize,
    limit: usize,
    state: State<'_, Arc<Picker>>,
) -> Result<DraftPage, SessionError> {
    state
        .session
        .lock()
        .map_err(|_| SessionError::Io)?
        .draft_changes(&id, offset, limit)
}

async fn run_edit<T: Send + 'static>(
    state: &Arc<Picker>,
    edit: impl FnOnce(&mut SelectionSession) -> Result<T, SessionError> + Send + 'static,
) -> Result<T, SessionError> {
    let job = state.begin()?;
    tauri::async_runtime::spawn_blocking(move || job.publish(edit))
        .await
        .map_err(|_| SessionError::Io)?
}

#[tauri::command]
async fn preview_native_draft(
    id: String,
    inputs: Vec<DraftInput>,
    state: State<'_, Arc<Picker>>,
) -> Result<DraftPreview, SessionError> {
    run_edit(state.inner(), move |session| {
        session.preview_draft(&id, inputs)
    })
    .await
}

#[tauri::command]
async fn preview_native_batch_draft(
    id: String,
    request: BatchRequest,
    state: State<'_, Arc<Picker>>,
) -> Result<BatchPreview, SessionError> {
    run_edit(state.inner(), move |session| {
        session.preview_batch_draft(&id, request)
    })
    .await
}

#[tauri::command]
async fn apply_native_draft(
    id: String,
    token: String,
    state: State<'_, Arc<Picker>>,
) -> Result<Selection, SessionError> {
    run_edit(state.inner(), move |session| {
        session.apply_draft(&id, &token).cloned()
    })
    .await
}

#[tauri::command]
async fn act_native_draft(
    id: String,
    action: DraftAction,
    state: State<'_, Arc<Picker>>,
) -> Result<Selection, SessionError> {
    run_edit(state.inner(), move |session| {
        session.draft_action(&id, action).cloned()
    })
    .await
}

#[tauri::command]
fn query_native_detail(
    id: String,
    kind: EntityKind,
    uid: i32,
    state: State<'_, Arc<Picker>>,
) -> Result<SessionEntityDetail, SessionError> {
    state
        .session
        .lock()
        .map_err(|_| SessionError::Io)?
        .entity_detail(&id, kind, uid)
}

#[tauri::command]
async fn set_native_context(
    id: String,
    mode: ReadMode,
    managed_club_uid: Option<i32>,
    state: State<'_, Arc<Picker>>,
) -> Result<Selection, SessionError> {
    let job = state.inner().begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        job.publish(|session| session.set_context(&id, mode, managed_club_uid).cloned())
    })
    .await
    .map_err(|_| SessionError::Io)?
}

#[tauri::command]
fn close_selected(
    id: String,
    app: AppHandle,
    state: State<'_, Arc<Picker>>,
) -> Result<(), SessionError> {
    let operation = state.operation.lock().map_err(|_| SessionError::Io)?;
    if operation.is_some() {
        return Err(SessionError::Busy);
    }
    state
        .session
        .lock()
        .map_err(|_| SessionError::Io)?
        .close(&id)?;
    drop(operation);
    update_title(&app, None);
    Ok(())
}

#[tauri::command]
fn cancel_selection(state: State<'_, Arc<Picker>>) -> Result<(), SessionError> {
    let operation = state.operation.lock().map_err(|_| SessionError::Io)?;
    if let Some(cancelled) = operation.as_ref() {
        cancelled.store(true, Ordering::Relaxed);
    }
    Ok(())
}

fn update_title(app: &AppHandle, selection: Option<&Selection>) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let title = selection.map_or_else(
            || "ManagerHub".to_owned(),
            |value| format!("ManagerHub — .fm: {}", value.source.file_name),
        );
        if let Err(error) = window.set_title(&title) {
            eprintln!("Could not update native window title: {error}");
        }
    }
}

fn reference_link(url: &tauri::Url) -> bool {
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    match url.host_str() {
        Some("github.com") => url.path().starts_with("/vitoo16/ManagerHub/"),
        Some(
            "www.fmscout.com"
            | "community.sports-interactive.com"
            | "fromthemarshesfm.wordpress.com"
            | "fm-base.co.uk",
        ) => true,
        _ => false,
    }
}

fn local_navigation(url: &tauri::Url) -> bool {
    (url.scheme() == "http" && url.host_str() == Some("tauri.localhost") && url.port().is_none())
        || (url.scheme() == "tauri" && url.host_str() == Some("localhost"))
        || (cfg!(debug_assertions)
            && url.scheme() == "http"
            && url.host_str() == Some("127.0.0.1")
            && url.port() == Some(4173))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(Picker::default()))
        .invoke_handler(tauri::generate_handler![
            pick_save,
            pick_language_db,
            begin_native_export,
            append_native_export,
            finish_native_export,
            abort_native_export,
            selected_save,
            native_recovery_status,
            refresh_native_recovery,
            read_native_preferences,
            write_native_preferences,
            read_native_inspections,
            change_native_inspections,
            read_native_player_library,
            open_native_player_export,
            change_native_player_library,
            save_native_player_export,
            read_native_historical_library,
            change_native_historical_library,
            open_native_historical_snapshot,
            stage_native_historical_snapshot,
            commit_native_historical_snapshot,
            abort_native_historical_snapshot,
            remove_native_historical_snapshot,
            read_native_workbench,
            read_native_workbench_legacy_binding,
            change_native_workbench,
            read_native_artifact,
            write_native_artifact,
            forget_native_artifact,
            review_native_artifact_archive,
            read_native_development_library,
            write_native_development_library,
            query_native_identities,
            query_native_people,
            query_native_role_fits,
            query_native_ability_budget,
            query_native_squad,
            query_native_club_planning,
            query_native_matchday,
            validate_native_squad_plans,
            query_native_squad_candidates,
            query_native_tactical,
            query_native_set_piece,
            query_native_scout,
            query_native_development_source,
            query_native_development,
            query_native_detail,
            query_native_draft_fields,
            query_native_draft_changes,
            preview_native_draft,
            preview_native_batch_draft,
            apply_native_draft,
            act_native_draft,
            set_native_context,
            close_selected,
            cancel_selection
        ])
        .setup(|app| {
            start_recovery_inventory(app.handle(), app.state::<Arc<Picker>>().inner());
            let window = app
                .config()
                .app
                .windows
                .first()
                .ok_or("Missing main window configuration")?;
            WebviewWindowBuilder::from_config(app, window)?
                .on_navigation(local_navigation)
                .on_new_window(|url, _| {
                    if reference_link(&url)
                        && let Err(error) =
                            tauri_plugin_opener::open_url(url.as_str(), None::<&str>)
                    {
                        eprintln!("Could not open external reference: {error}");
                    }
                    NewWindowResponse::Deny
                })
                .build()?;
            let open = MenuItem::with_id(
                app,
                "open-save",
                "Open save… / Mở tệp…",
                true,
                Some("Ctrl+O"),
            )?;
            let file = Submenu::with_items(app, "File / Tệp", true, &[&open])?;
            app.set_menu(Menu::with_items(app, &[&file])?)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let picker = window.state::<Arc<Picker>>();
                if picker
                    .operation
                    .try_lock()
                    .map_or(true, |operation| operation.is_some())
                    || picker
                        .session
                        .try_lock()
                        .map_or(true, |session| session.has_pending_drafts())
                {
                    api.prevent_close();
                    let _ = window.emit("managerhub-drafts-block-close", ());
                }
            }
        })
        .on_menu_event(|app, event| {
            if event.id().as_ref() == "open-save"
                && let Err(error) = app.emit_to(MAIN, OPEN_REQUESTED, ())
            {
                eprintln!("Could not deliver native open request: {error}");
            }
        })
        .run(tauri::generate_context!())
        .expect("ManagerHub desktop runtime failed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_admits_one_operation_and_releases_cancelled_job() {
        let picker = Arc::new(Picker::default());
        let job = picker.begin().unwrap();
        assert!(matches!(picker.begin(), Err(SessionError::Busy)));
        job.cancelled.store(true, Ordering::Relaxed);
        drop(job);
        let next = picker.begin().unwrap();
        assert!(!next.cancelled.load(Ordering::Relaxed));
    }

    #[test]
    fn navigation_stays_local_and_only_documentation_opens_externally() {
        let url = |value: &str| tauri::Url::parse(value).unwrap();
        assert!(local_navigation(&url("http://tauri.localhost/index.html")));
        assert!(!local_navigation(&url(
            "http://tauri.localhost:9000/index.html"
        )));
        assert!(!local_navigation(&url(
            "https://github.com/vitoo16/ManagerHub"
        )));
        assert!(!local_navigation(&url("file:///C:/private.fm")));
        assert!(reference_link(&url(
            "https://github.com/vitoo16/ManagerHub/tree/main/docs"
        )));
        assert!(reference_link(&url(
            "https://www.fmscout.com/a-guide-to-current-ability-in-football-manager.html"
        )));
        assert!(!reference_link(&url("https://github.com/other/repo")));
        assert!(!reference_link(&url(
            "https://www.fmscout.com.example.net/"
        )));
        assert!(!reference_link(&url("https://private@www.fmscout.com/")));
        assert!(!reference_link(&url("http://www.fmscout.com/")));
    }
}
