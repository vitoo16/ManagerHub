//! App-global imported roster library, independent of career and Editor data.
use super::{Response, Workspace};
use managerhub_save_session::{
    SessionError,
    file_export::{ExportSlot, MAX_EXPORT_CHUNK},
    player_library::{
        self as library, Control, ImportedReserveTrial, ImportedReserves, ImportedShortlistAction,
        ImportedShortlistView, ImportedSquad, ImportedSquadCandidates, ImportedSquadStorage,
        ImportedSquadStorageAction, OpenRoster, PlayerArchive, PlayerArchiveReview, PlayerDetail,
        RosterAnalysis, RosterPage, Snapshot,
    },
};
use std::path::PathBuf;

pub(crate) enum PlayerLibraryAction {
    Read,
    Open {
        id: String,
        expected: String,
    },
    Browse {
        id: String,
        query: String,
        offset: usize,
        role: Option<String>,
    },
    Inspect {
        id: String,
        player: String,
    },
    Analyze {
        id: String,
        expected: String,
        player: String,
        formation: managerhub_domain::squad::Formation,
        club: Option<String>,
    },
    Squad {
        id: String,
        expected: String,
        club: Option<String>,
        plans: Box<[managerhub_domain::squad::Plan; 2]>,
    },
    Reserves {
        id: String,
        expected: String,
        club: Option<String>,
        active: managerhub_save_session::MatchdayPlanKey,
        plan: Box<managerhub_domain::squad::Plan>,
    },
    ReserveTrial {
        id: String,
        expected: String,
        club: Option<String>,
        active: managerhub_save_session::MatchdayPlanKey,
        plan: Box<managerhub_domain::squad::Plan>,
        slot_id: String,
        reserve_id: String,
    },
    SquadCandidates {
        id: String,
        expected: String,
        club: Option<String>,
        formation: managerhub_domain::squad::Formation,
        slot_id: String,
        query: String,
    },
    SquadStorage {
        id: String,
        expected: String,
        action: ImportedSquadStorageAction,
    },
    Shortlist {
        id: String,
        expected: String,
        action: ImportedShortlistAction,
    },
    CloseRoster,
    Remove {
        id: String,
        expected: String,
    },
    FinishPartial {
        expected: String,
    },
    Export {
        id: String,
        expected: String,
        path: PathBuf,
    },
    ReviewImport {
        path: PathBuf,
    },
    ReviewFile {
        path: PathBuf,
    },
    ConfirmImport {
        expected: Option<String>,
    },
    CancelImport,
    Close,
}

pub(crate) struct PlayerLibraryView {
    pub(crate) snapshot: Option<Snapshot>,
    pub(crate) page: Option<RosterPage>,
    pub(crate) detail: Option<PlayerDetail>,
    pub(crate) shortlist: Option<ImportedShortlistView>,
    pub(crate) analysis: Option<RosterAnalysis>,
    pub(crate) squad: Option<ImportedSquad>,
    pub(crate) reserves: Option<ImportedReserves>,
    pub(crate) reserve_trial: Option<ImportedReserveTrial>,
    pub(crate) squad_storage: Option<ImportedSquadStorage>,
    pub(crate) squad_candidates: Option<ImportedSquadCandidates>,
    pub(crate) review: Option<PlayerArchiveReview>,
    pub(crate) exported: bool,
}

#[derive(Default)]
pub(super) struct PlayerLibraryState {
    opened: Option<(String, OpenRoster)>,
    pending: Option<(Option<String>, PlayerArchive)>,
    query: String,
    offset: usize,
    role: Option<String>,
    detail: Option<String>,
}
impl PlayerLibraryState {
    fn close_roster(&mut self) {
        self.opened = None;
        self.query.clear();
        self.offset = 0;
        self.role = None;
        self.detail = None;
    }
}

impl Workspace {
    pub(super) fn player_library(
        &mut self,
        action: PlayerLibraryAction,
    ) -> Result<Response, SessionError> {
        if matches!(action, PlayerLibraryAction::Close) {
            self.player_library = Default::default();
            return Ok(Response::PlayerLibraryClosed);
        }
        let artifact_root = self.artifact_root()?;
        let private = artifact_root.parent().ok_or(SessionError::InvalidPath)?;
        let root = private.join("player-library-v1");
        let state = &mut self.player_library;
        let mut snapshot = library::read(&root)?;
        let token = snapshot.as_ref().map(|s| s.token.as_str());
        if state
            .opened
            .as_ref()
            .is_some_and(|(old, _)| Some(old.as_str()) != token)
        {
            state.close_roster();
        }
        if !matches!(&action, PlayerLibraryAction::ConfirmImport { .. }) {
            state.pending = None;
        }
        if !matches!(&action, PlayerLibraryAction::Shortlist { .. })
            && let Some((_, roster)) = state.opened.as_mut()
        {
            roster.cancel_shortlist_review();
        }
        let mut shortlist = None;
        let mut review = None;
        let mut exported = false;
        let mut prepared_page = None;
        let mut prepared_detail = None;
        let mut analysis = None;
        let mut squad = None;
        let mut reserves = None;
        let mut reserve_trial = None;
        if !matches!(&action, PlayerLibraryAction::SquadStorage { .. })
            && let Some((_, roster)) = state.opened.as_mut()
        {
            roster.cancel_squad_review();
        }
        let mut squad_storage = None;
        let mut squad_candidates = None;
        match action {
            PlayerLibraryAction::Read | PlayerLibraryAction::CancelImport => {}
            PlayerLibraryAction::Open { id, expected } => {
                state.close_roster();
                state.opened = Some((
                    expected.clone(),
                    library::open_roster(&root, &id, &expected)?,
                ));
            }
            PlayerLibraryAction::Browse {
                id,
                query,
                offset,
                role,
            } => {
                let (_, roster) = state
                    .opened
                    .as_mut()
                    .filter(|(_, r)| r.summary.id == id)
                    .ok_or(SessionError::StaleSelection)?;
                prepared_page = Some(match role.as_deref() {
                    Some(role) => roster.ranked_page(&query, offset, role)?,
                    None => roster.page(&query, offset)?,
                });
                state.query = query;
                state.offset = offset;
                state.role = role;
                state.detail = None;
            }
            PlayerLibraryAction::Inspect { id, player } => {
                let (_, roster) = state
                    .opened
                    .as_ref()
                    .filter(|(_, r)| r.summary.id == id)
                    .ok_or(SessionError::StaleSelection)?;
                prepared_detail = Some(roster.detail(&player)?);
                state.detail = Some(player);
            }
            PlayerLibraryAction::Analyze {
                id,
                expected,
                player,
                formation,
                club,
            } => {
                if token != Some(expected.as_str()) {
                    return Err(SessionError::StorageConflict);
                }
                let (_, roster) = state
                    .opened
                    .as_ref()
                    .filter(|(token, roster)| token == &expected && roster.summary.id == id)
                    .ok_or(SessionError::StaleSelection)?;
                if state.detail.as_deref() != Some(player.as_str()) {
                    return Err(SessionError::StaleSelection);
                }
                analysis = Some(roster.analyze_planning(&player, formation, club.as_deref())?);
                // The catalogue may have changed during the solve. Do not expose a
                // result paired with an earlier observation token.
                if library::read(&root)?.as_ref().map(|s| s.token.as_str())
                    != Some(expected.as_str())
                {
                    state.close_roster();
                    return Err(SessionError::StorageConflict);
                }
            }
            PlayerLibraryAction::Squad {
                id,
                expected,
                plans,
                club,
            } => {
                if token != Some(expected.as_str()) {
                    return Err(SessionError::StorageConflict);
                }
                let (_, roster) = state
                    .opened
                    .as_ref()
                    .filter(|(token, roster)| token == &expected && roster.summary.id == id)
                    .ok_or(SessionError::StaleSelection)?;
                squad = Some(roster.evaluate_imported_squad(
                    &root,
                    &expected,
                    &plans,
                    club.as_deref(),
                )?);
            }
            PlayerLibraryAction::Reserves {
                id,
                expected,
                club,
                active,
                plan,
            } => {
                if token != Some(expected.as_str()) {
                    return Err(SessionError::StorageConflict);
                }
                let (_, roster) = state
                    .opened
                    .as_ref()
                    .filter(|(token, roster)| token == &expected && roster.summary.id == id)
                    .ok_or(SessionError::StaleSelection)?;
                reserves = Some(roster.imported_reserves(
                    &root,
                    &expected,
                    &plan,
                    club.as_deref(),
                    active,
                )?);
            }
            PlayerLibraryAction::ReserveTrial {
                id,
                expected,
                club,
                active,
                plan,
                slot_id,
                reserve_id,
            } => {
                if token != Some(expected.as_str()) {
                    return Err(SessionError::StorageConflict);
                }
                let (_, roster) = state
                    .opened
                    .as_ref()
                    .filter(|(token, roster)| token == &expected && roster.summary.id == id)
                    .ok_or(SessionError::StaleSelection)?;
                reserve_trial = Some(roster.imported_reserve_trial(
                    &root,
                    &expected,
                    library::ReserveTrialRequest {
                        plan: &plan,
                        club: club.as_deref(),
                        active,
                        slot_id: &slot_id,
                        reserve_id: &reserve_id,
                    },
                )?);
            }
            PlayerLibraryAction::SquadCandidates {
                id,
                expected,
                formation,
                slot_id,
                query,
                club,
            } => {
                if token != Some(expected.as_str()) {
                    return Err(SessionError::StorageConflict);
                }
                let (_, roster) = state
                    .opened
                    .as_ref()
                    .filter(|(token, roster)| token == &expected && roster.summary.id == id)
                    .ok_or(SessionError::StaleSelection)?;
                squad_candidates = Some(roster.imported_squad_candidates(
                    &root,
                    &expected,
                    formation,
                    &slot_id,
                    &query,
                    club.as_deref(),
                )?);
            }
            PlayerLibraryAction::SquadStorage {
                id,
                expected,
                action,
            } => {
                if token != Some(expected.as_str()) {
                    return Err(SessionError::StorageConflict);
                }
                let (_, roster) = state
                    .opened
                    .as_mut()
                    .filter(|(token, roster)| token == &expected && roster.summary.id == id)
                    .ok_or(SessionError::StaleSelection)?;
                squad_storage = Some(roster.imported_squad_storage(
                    &root,
                    &artifact_root,
                    &expected,
                    action,
                )?);
            }
            PlayerLibraryAction::Shortlist {
                id,
                expected,
                action,
            } => {
                if token != Some(expected.as_str()) {
                    return Err(SessionError::StorageConflict);
                }
                let (_, roster) = state
                    .opened
                    .as_mut()
                    .filter(|(token, roster)| token == &expected && roster.summary.id == id)
                    .ok_or(SessionError::StaleSelection)?;
                shortlist =
                    Some(roster.imported_shortlist(&root, &artifact_root, &expected, action)?);
            }
            PlayerLibraryAction::CloseRoster => state.close_roster(),
            PlayerLibraryAction::Remove { id, expected } => {
                snapshot = Some(library::control(
                    &root,
                    Some(&expected),
                    Control::Remove { id },
                )?);
                state.close_roster();
            }
            PlayerLibraryAction::FinishPartial { expected } => {
                snapshot = Some(library::control(
                    &root,
                    Some(&expected),
                    Control::FinishPartial,
                )?);
                state.close_roster();
            }
            PlayerLibraryAction::Export { id, expected, path } => {
                // Keep at most one decoded imported roster payload in memory during export.
                state.close_roster();
                let raw = library::export_archive(&root, &id, &expected)?;
                let mut slot = ExportSlot::default();
                let receipt = slot.begin(&path, "json", raw.len(), private)?;
                for chunk in raw.as_bytes().chunks(MAX_EXPORT_CHUNK) {
                    slot.append(&receipt, chunk)?;
                }
                slot.finish(&receipt)?;
                exported = true;
            }
            action @ (PlayerLibraryAction::ReviewImport { .. }
            | PlayerLibraryAction::ReviewFile { .. }) => {
                state.close_roster();
                let archive = match action {
                    PlayerLibraryAction::ReviewImport { path } => {
                        library::read_archive_path(&path)?
                    }
                    PlayerLibraryAction::ReviewFile { path } => library::read_export_path(
                        &path,
                        &chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                    )?,
                    _ => unreachable!(),
                };
                review = Some(archive.review(&root, token)?);
                state.pending = Some((token.map(str::to_owned), archive));
            }
            PlayerLibraryAction::ConfirmImport { expected } => {
                let (reviewed, archive) = state.pending.take().ok_or(SessionError::InvalidQuery)?;
                if reviewed != expected || expected.as_deref() != token {
                    return Err(SessionError::StorageConflict);
                }
                if archive.review(&root, token)?.duplicate {
                    return Err(SessionError::StorageConflict);
                }
                snapshot = Some(archive.import(&root, token)?);
                state.close_roster();
            }
            PlayerLibraryAction::Close => unreachable!(),
        }
        let page = if prepared_page.is_some() {
            prepared_page
        } else {
            state
                .opened
                .as_mut()
                .map(|(_, r)| match state.role.as_deref() {
                    Some(role) => r.ranked_page(&state.query, state.offset, role),
                    None => r.page(&state.query, state.offset),
                })
                .transpose()?
        };
        let detail = if prepared_detail.is_some() {
            prepared_detail
        } else {
            match (state.opened.as_ref(), state.detail.as_deref()) {
                (Some((_, r)), Some(id)) => Some(r.detail(id)?),
                _ => None,
            }
        };
        Ok(Response::PlayerLibrary(Box::new(PlayerLibraryView {
            snapshot,
            page,
            detail,
            analysis,
            squad,
            reserves,
            reserve_trial,
            squad_storage,
            squad_candidates,
            shortlist,
            review,
            exported,
        })))
    }
}
