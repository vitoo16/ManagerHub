//! Offline historical projections. Never opens game memory or a current FM save.
use super::{Response, Workspace};
use managerhub_save_session::{
    ReadMode, SessionError,
    file_export::{ExportSlot, MAX_EXPORT_CHUNK},
    historical_library::{
        self as library, Control, HistoricalArchive, HistoricalComparison, HistoricalObservation,
        HistoricalPlayerDetail, HistoryPage, Mode, OpenHistorical, Snapshot, Summary,
    },
};
use std::path::PathBuf;

pub(crate) enum HistoricalAction {
    Read(Mode),
    Initialize {
        expected: String,
    },
    FinishPartial {
        expected: String,
    },
    Open {
        id: String,
        expected: String,
    },
    Browse {
        id: String,
        query: String,
        offset: usize,
    },
    Inspect {
        id: String,
        uid: u32,
    },
    CloseSnapshot,
    BeginComparison {
        id: String,
        uid: u32,
        expected: String,
    },
    PickComparison {
        id: String,
        expected: String,
    },
    ConfirmComparison {
        first: (String, u32),
        second: (String, u32),
        expected: String,
    },
    CancelComparison,
    ReviewImport {
        mode: Mode,
        path: PathBuf,
    },
    ConfirmImport {
        expected: String,
    },
    CancelImport,
    Export {
        id: String,
        expected: String,
        path: PathBuf,
    },
    Remove {
        id: String,
        expected: String,
    },
    Close,
}
pub(crate) struct HistoricalView {
    pub(crate) mode: Mode,
    pub(crate) snapshot: Snapshot,
    pub(crate) page: Option<HistoryPage>,
    pub(crate) detail: Option<HistoricalPlayerDetail>,
    pub(crate) comparison: Option<ComparisonView>,
    pub(crate) review: Option<Summary>,
    pub(crate) exported: bool,
}
#[derive(Clone)]
pub(crate) struct ComparisonView {
    pub(crate) first: HistoricalObservation,
    pub(crate) second: Option<HistoricalObservation>,
    pub(crate) result: Option<HistoricalComparison>,
}
struct ComparisonState {
    token: String,
    view: ComparisonView,
}
pub(super) struct HistoricalState {
    mode: Mode,
    opened: Option<(String, OpenHistorical)>,
    pending: Option<(String, HistoricalArchive)>,
    comparison: Option<ComparisonState>,
    query: String,
    offset: usize,
    detail: Option<u32>,
}
impl Default for HistoricalState {
    fn default() -> Self {
        Self {
            mode: Mode::Realism,
            opened: None,
            pending: None,
            comparison: None,
            query: String::new(),
            offset: 0,
            detail: None,
        }
    }
}
impl HistoricalState {
    fn reset(&mut self) {
        self.close_snapshot();
        self.comparison = None;
    }
    fn close_snapshot(&mut self) {
        if let Some(pair) = &mut self.comparison {
            pair.view.second = None;
            pair.view.result = None;
        }
        self.opened = None;
        self.query.clear();
        self.offset = 0;
        self.detail = None;
    }
}
impl Workspace {
    pub(super) fn historical_library(
        &mut self,
        action: HistoricalAction,
    ) -> Result<Response, SessionError> {
        if matches!(action, HistoricalAction::Close) {
            self.historical_library = Default::default();
            return Ok(Response::HistoricalClosed);
        }
        let mode = match &action {
            HistoricalAction::Read(mode) => *mode,
            _ => self.historical_library.mode,
        };
        // An active Realism career may not expose any archived Editor projection.
        if mode == Mode::Editor
            && self
                .session
                .selected()
                .is_some_and(|s| s.context.mode == ReadMode::Realism)
        {
            self.historical_library = Default::default();
            return Err(SessionError::InvalidQuery);
        }
        let private = self.artifact_root()?;
        let private = private.parent().ok_or(SessionError::InvalidPath)?;
        let root = private.join("historical-library-v1");
        let state = &mut self.historical_library;
        if matches!(action, HistoricalAction::Read(_)) {
            state.reset();
            state.mode = mode;
        }
        let mut snapshot = library::read(&root, mode)?;
        if state
            .opened
            .as_ref()
            .is_some_and(|(old, _)| old != &snapshot.token)
            || state
                .comparison
                .as_ref()
                .is_some_and(|p| p.token != snapshot.token)
        {
            state.reset();
        }
        if !matches!(action, HistoricalAction::ConfirmImport { .. }) {
            state.pending = None;
        }
        // Invalidate comparison and its compact selection on unrelated
        // actions, including mutations to the library.
        if !matches!(
            &action,
            HistoricalAction::BeginComparison { .. }
                | HistoricalAction::PickComparison { .. }
                | HistoricalAction::ConfirmComparison { .. }
                | HistoricalAction::CancelComparison
                | HistoricalAction::CloseSnapshot
                | HistoricalAction::Browse { .. }
                | HistoricalAction::Inspect { .. }
        ) {
            state.comparison = None;
        }
        let mut review = None;
        let mut exported = false;
        let mut prepared_page = None;
        let mut prepared_detail = None;
        match action {
            HistoricalAction::Read(_) | HistoricalAction::CancelImport => {}
            HistoricalAction::Initialize { expected } => {
                snapshot =
                    library::control(&root, &expected, mode, Control::Begin { summaries: vec![] })?;
            }
            HistoricalAction::FinishPartial { expected } => {
                snapshot = library::control(&root, &expected, mode, Control::FinishPartial)?;
                state.close_snapshot();
            }
            HistoricalAction::Open { id, expected } => {
                state.close_snapshot();
                state.opened = Some((
                    expected.clone(),
                    library::open_indexed(&root, mode, &expected, &id)?,
                ));
            }
            HistoricalAction::Browse { id, query, offset } => {
                let (_, opened) = state
                    .opened
                    .as_ref()
                    .filter(|(_, r)| r.summary().id == id)
                    .ok_or(SessionError::StaleSelection)?;
                prepared_page = Some(opened.page(&query, offset)?);
                state.query = query;
                state.offset = offset;
                state.detail = None;
                if let Some(pair) = &mut state.comparison {
                    pair.view.second = None;
                    pair.view.result = None;
                }
            }
            HistoricalAction::Inspect { id, uid } => {
                let (_, opened) = state
                    .opened
                    .as_ref()
                    .filter(|(_, r)| r.summary().id == id)
                    .ok_or(SessionError::StaleSelection)?;
                prepared_detail = Some(opened.detail(uid)?);
                state.detail = Some(uid);
                if let Some(pair) = &mut state.comparison {
                    pair.view.second = Some(opened.observation(uid)?);
                    pair.view.result = None;
                }
            }
            HistoricalAction::CloseSnapshot => state.close_snapshot(),
            HistoricalAction::BeginComparison { id, uid, expected } => {
                if expected != snapshot.token
                    || state.detail != Some(uid)
                    || state.comparison.is_some()
                {
                    return Err(SessionError::StaleSelection);
                }
                let (_, opened) = state
                    .opened
                    .as_ref()
                    .filter(|(_, r)| r.summary().id == id)
                    .ok_or(SessionError::StaleSelection)?;
                let first = opened.observation(uid)?;
                state.close_snapshot(); // release full first projection before second opens
                state.comparison = Some(ComparisonState {
                    token: expected,
                    view: ComparisonView {
                        first,
                        second: None,
                        result: None,
                    },
                });
            }
            HistoricalAction::PickComparison { id, expected } => {
                let pair = state
                    .comparison
                    .as_ref()
                    .filter(|p| p.token == expected && snapshot.token == expected)
                    .ok_or(SessionError::StaleSelection)?;
                let candidate = snapshot
                    .items
                    .iter()
                    .find(|r| r.id == id)
                    .ok_or(SessionError::InvalidQuery)?;
                if !pair.view.first.compatible(candidate) {
                    return Err(SessionError::InvalidQuery);
                }
                state.close_snapshot();
                state.opened = Some((
                    expected.clone(),
                    library::open_indexed(&root, mode, &expected, &id)?,
                ));
            }
            HistoricalAction::ConfirmComparison {
                first,
                second,
                expected,
            } => {
                let pair = state
                    .comparison
                    .as_mut()
                    .filter(|p| p.token == expected && snapshot.token == expected)
                    .ok_or(SessionError::StaleSelection)?;
                let selected = pair
                    .view
                    .second
                    .as_ref()
                    .ok_or(SessionError::StaleSelection)?;
                if (
                    pair.view.first.summary().id.as_str(),
                    pair.view.first.player().row.native_id,
                ) != (first.0.as_str(), first.1)
                    || (
                        selected.summary().id.as_str(),
                        selected.player().row.native_id,
                    ) != (second.0.as_str(), second.1)
                    || state.detail != Some(second.1)
                {
                    return Err(SessionError::StaleSelection);
                }
                pair.view.result = Some(library::compare_observations(&pair.view.first, selected)?);
            }
            HistoricalAction::CancelComparison => state.reset(),
            HistoricalAction::ReviewImport {
                mode: selected,
                path,
            } => {
                if selected != mode || !snapshot.initialized || !snapshot.pending.is_empty() {
                    return Err(SessionError::StorageConflict);
                }
                state.close_snapshot();
                let archive = library::read_archive_path(&path, mode)?;
                archive.review(&root, &snapshot.token)?;
                review = Some(archive.summary.clone());
                state.pending = Some((snapshot.token.clone(), archive));
            }
            HistoricalAction::ConfirmImport { expected } => {
                let (reviewed, archive) = state.pending.take().ok_or(SessionError::InvalidQuery)?;
                if reviewed != expected || expected != snapshot.token {
                    return Err(SessionError::StorageConflict);
                }
                archive.import(&root, &expected)?;
                snapshot = library::read(&root, mode)?;
            }
            HistoricalAction::Export { id, expected, path } => {
                state.close_snapshot();
                let archive = library::export_archive(&root, mode, &expected, &id)?;
                let mut slot = ExportSlot::default();
                let receipt = slot.begin(
                    &path,
                    "json",
                    archive.prefix.len() + archive.raw.len() + 1,
                    private,
                )?;
                for part in [archive.prefix.as_bytes(), archive.raw.as_bytes(), b"}"] {
                    for chunk in part.chunks(MAX_EXPORT_CHUNK) {
                        slot.append(&receipt, chunk)?;
                    }
                }
                slot.finish(&receipt)?;
                exported = true;
            }
            HistoricalAction::Remove { id, expected } => {
                library::remove(&root, &expected, mode, &id)?;
                snapshot = library::read(&root, mode)?;
                state.close_snapshot();
            }
            HistoricalAction::Close => unreachable!(),
        }
        let page = if prepared_page.is_some() {
            prepared_page
        } else {
            state
                .opened
                .as_ref()
                .map(|(_, r)| r.page(&state.query, state.offset))
                .transpose()?
        };
        let detail = if prepared_detail.is_some() {
            prepared_detail
        } else {
            match (&state.opened, state.detail) {
                (Some((_, r)), Some(uid)) => Some(r.detail(uid)?),
                _ => None,
            }
        };
        Ok(Response::HistoricalLibrary(Box::new(HistoricalView {
            mode,
            snapshot,
            page,
            detail,
            comparison: state.comparison.as_ref().map(|p| p.view.clone()),
            review,
            exported,
        })))
    }
}
