//! The native presentation adapter. The existing Rust session remains the only data owner.
mod appearance_backup;
mod artifact_archive;
pub(crate) use appearance_backup::{AppearanceAction, AppearanceResult};
pub(crate) use artifact_archive::{ArtifactArchiveAction, ArtifactArchiveState};
mod development_library;
mod historical_library;
mod inspection_library;
pub(crate) use historical_library::{HistoricalAction, HistoricalView};
mod player_library;
pub(crate) use inspection_library::{InspectionAction, InspectionView};
pub(crate) use player_library::{PlayerLibraryAction, PlayerLibraryView};
mod scout_library;
mod squad_library;
pub(crate) use scout_library::{ScoutLibraryAction, ScoutLibraryView};
mod matchday_library;
mod tactical_library;
pub(crate) use development_library::{LibraryAction, LibraryChange, LibraryView};
use managerhub_domain::{
    development::Scenario,
    drafts::DraftValue,
    squad::{Formation, Plan},
    tactical::Scenario as TacticalScenario,
};
use managerhub_save_session::{
    AllocationRequest, BatchPreview, BatchRequest, ClubPlanningRequest, DraftAction, DraftEntity,
    DraftFields, DraftInput, DraftPage, DraftPreview, EntityKind, IdentityQuery, MatchdayRequest,
    ReadMode, ScoutRequest, Selection, SelectionSession, SessionAbilityBudget, SessionClubPlanning,
    SessionDevelopment, SessionEntityDetail, SessionError, SessionIdentityPage, SessionMatchday,
    SessionRoleFits, SessionScout, SessionSetPiece, SessionSquad, SessionSquadCandidates,
    SessionTactical, open_language_path, open_selected_path,
};
pub(crate) use matchday_library::{WorkbenchAction, WorkbenchView};
pub(crate) use squad_library::{SquadLibraryAction, SquadLibraryView};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
pub(crate) use tactical_library::{TacticalLibraryAction, TacticalLibraryView};

pub(crate) const PAGE_SIZE: usize = 100;
pub(crate) const DRAFT_PAGE_SIZE: usize = 25;

pub(crate) enum Request {
    ReadPreferences,
    ReadLiveStatsLayouts,
    WriteLiveStatsLayouts {
        expected: Option<managerhub_save_session::live_stats::Layouts>,
        value: managerhub_save_session::live_stats::Layouts,
    },
    AppearanceBackup(AppearanceAction),
    Inspections(InspectionAction),
    PlayerLibrary(PlayerLibraryAction),
    HistoricalLibrary(HistoricalAction),
    WritePreferences {
        expected: Option<managerhub_save_session::preferences::Preferences>,
        value: managerhub_save_session::preferences::Preferences,
    },
    DiscoverLive(managerhub_fm_live::ObservationMode),
    ObserveLive(managerhub_fm_live::Candidate),
    RefreshLive(managerhub_fm_live::ObservationTicket),
    ForgetLive,
    Open(PathBuf),
    AttachLanguage {
        id: String,
        path: PathBuf,
    },
    Browse {
        id: String,
        kind: EntityKind,
        query: IdentityQuery,
        offset: usize,
    },
    Inspect {
        id: String,
        kind: EntityKind,
        uid: i32,
    },
    Mode {
        id: String,
        mode: ReadMode,
    },
    Squad {
        id: String,
        plans: Box<[Plan; 2]>,
    },
    AdoptOpponentTrial {
        preview: Box<managerhub_save_session::OpponentTrialAdoption>,
        plans: Box<[Plan; 2]>,
    },
    SquadLibrary {
        id: String,
        action: SquadLibraryAction,
    },
    SquadCandidates {
        id: String,
        formation: Formation,
        slot_id: Option<String>,
        search: String,
    },
    TacticalLibrary {
        id: String,
        action: TacticalLibraryAction,
    },
    Tactical {
        id: String,
        plan: usize,
        scenario: TacticalScenario,
        lineup: BTreeMap<String, String>,
    },
    SetPiece {
        id: String,
        plan: usize,
        formation: Formation,
        lineup: BTreeMap<String, String>,
        routine: String,
        preferences: BTreeMap<String, String>,
    },
    Workbench {
        id: String,
        request: managerhub_save_session::WorkbenchRequest,
        action: WorkbenchAction,
    },
    RestoreOpponentTrial {
        id: String,
        request: managerhub_save_session::WorkbenchRequest,
        revision: String,
        expected: String,
        record_id: String,
    },
    CompareOpponentTrials {
        id: String,
        request: managerhub_save_session::WorkbenchRequest,
        revision: String,
        expected: String,
        record_ids: Vec<String>,
    },
    ExportReport {
        id: String,
        request: Box<managerhub_save_session::ReportRequest>,
        path: PathBuf,
    },
    Matchday {
        id: String,
        request: MatchdayRequest,
    },
    ClubPlanning {
        id: String,
        request: ClubPlanningRequest,
    },
    Scout {
        id: String,
        request: ScoutRequest,
    },
    ScoutAdd {
        id: String,
        uid: i32,
        ids: Vec<String>,
    },
    ScoutLibrary {
        id: String,
        action: ScoutLibraryAction,
    },
    Development {
        id: String,
        uid: i32,
        scenarios: Box<[Scenario; 2]>,
        allocation: Option<AllocationRequest>,
    },
    DevelopmentLibrary {
        id: String,
        uid: i32,
        action: LibraryAction,
    },
    ManagedClub {
        id: String,
        uid: Option<i32>,
    },
    Preview {
        id: String,
        input: DraftInput,
    },
    Preset {
        id: String,
        kind: DraftEntity,
        uid: i32,
        preset: String,
    },
    Mass {
        id: String,
        batch: BatchRequest,
    },
    DraftPage {
        id: String,
        offset: usize,
    },
    Apply {
        id: String,
        token: String,
    },
    History {
        id: String,
        action: DraftAction,
    },
    Close {
        id: String,
    },
}

pub(crate) struct Inspection {
    pub(crate) detail: SessionEntityDetail,
    pub(crate) drafts: Option<DraftFields>,
    pub(crate) roles: Option<SessionRoleFits>,
    pub(crate) ability: Option<SessionAbilityBudget>,
}

pub(crate) enum Response {
    Inspections(Box<InspectionView>),
    PlayerLibrary(Box<PlayerLibraryView>),
    PlayerLibraryClosed,
    HistoricalLibrary(Box<HistoricalView>),
    HistoricalClosed,
    Preferences(Option<managerhub_save_session::preferences::Preferences>),
    LiveStatsLayouts(Option<managerhub_save_session::live_stats::Layouts>),
    AppearanceBackup(AppearanceResult),
    LiveAdmission(managerhub_fm_live::Admission),
    LiveCleared,
    Selection(Box<Selection>),
    Page(SessionIdentityPage),
    Squad {
        plans: Box<[Plan; 2]>,
        result: Box<SessionSquad>,
    },
    OpponentTrialAdopted {
        index: usize,
        previous: Box<Plan>,
        plans: Box<[Plan; 2]>,
        result: Box<SessionSquad>,
    },
    SquadCandidates(Box<SessionSquadCandidates>),
    SquadLibrary(Box<SquadLibraryView>),
    TacticalLibrary(Box<TacticalLibraryView>),
    Tactical {
        plan: usize,
        result: Box<SessionTactical>,
    },
    SetPiece {
        plan: usize,
        result: Box<SessionSetPiece>,
    },
    Workbench(Box<WorkbenchView>),
    Matchday(Box<SessionMatchday>),
    OpponentComparison(Box<managerhub_save_session::SavedOpponentTrialComparison>),
    ReportExported {
        rows: usize,
    },
    ClubPlanning(Box<SessionClubPlanning>),
    Scout(Box<SessionScout>),
    ScoutLibrary(Box<ScoutLibraryView>),
    Development(Box<SessionDevelopment>),
    DevelopmentLibrary(Box<LibraryView>),
    Inspection(Box<Inspection>),
    Preview(DraftPreview),
    Preset {
        preset: String,
        result: Box<BatchPreview>,
    },
    Mass(Box<BatchPreview>),
    DraftPage(DraftPage),
    Closed,
}

#[derive(Default)]
pub(crate) struct Workspace {
    session: SelectionSession,
    live_candidates: Vec<managerhub_fm_live::Candidate>,
    live_ticket: Option<managerhub_fm_live::ObservationTicket>,
    player_library: player_library::PlayerLibraryState,
    historical_library: historical_library::HistoricalState,
    pending_inspection_archive: Option<inspection_library::PendingArchive>,
    #[cfg(test)]
    artifact_root: Option<PathBuf>,
}

/// Resolve the same app-private data root as all existing native artifacts.
/// No renderer input can supply or redirect the recovery observation path.
#[cfg(windows)]
pub(crate) fn observe_recovery(job: managerhub_save_session::recovery_inventory::InventoryJob) {
    let artifact_root = development_library::artifact_root().ok();
    job.observe(artifact_root.as_deref().and_then(std::path::Path::parent));
}

pub(crate) fn default_squad_plans() -> [Plan; 2] {
    [Formation::FourThreeThree, Formation::FourTwoThreeOne].map(|formation| Plan {
        formation,
        locked_slots: Default::default(),
        excluded_player_ids: Vec::new(),
    })
}

impl Workspace {
    fn artifact_root(&self) -> Result<PathBuf, SessionError> {
        #[cfg(test)]
        if let Some(root) = &self.artifact_root {
            return Ok(root.clone());
        }
        development_library::artifact_root()
    }
    fn preferences_root(&self) -> Result<PathBuf, SessionError> {
        Ok(self
            .artifact_root()?
            .parent()
            .ok_or(SessionError::InvalidPath)?
            .join("settings-v1"))
    }
    fn require_managed(&self, id: &str) -> Result<(), SessionError> {
        let selection = self
            .session
            .selected()
            .ok_or(SessionError::StaleSelection)?;
        if selection.id != id {
            return Err(SessionError::StaleSelection);
        }
        if selection.context.managed_club.is_none() {
            return Err(SessionError::InvalidQuery);
        }
        Ok(())
    }
    fn accept_live(
        &mut self,
        result: managerhub_fm_live::Admission,
        cancelled: &AtomicBool,
    ) -> Response {
        use managerhub_fm_live::{Admission, LiveError};
        self.live_candidates.clear();
        self.live_ticket = None;
        if cancelled.load(Ordering::Acquire) {
            return Response::LiveAdmission(Admission::Rejected(LiveError::Cancelled));
        }
        match &result {
            Admission::Choose(candidates) => self.live_candidates.clone_from(candidates),
            Admission::Observed(observation) => {
                self.live_ticket = Some(observation.ticket().clone())
            }
            _ => {}
        }
        Response::LiveAdmission(result)
    }

    /// Periodic read-only status check. It does not go through execute's
    /// unrelated view invalidation or create an active SelectionSession.
    pub(crate) fn check_live(
        &mut self,
        ticket: &managerhub_fm_live::ObservationTicket,
        cancel: &AtomicBool,
    ) -> managerhub_fm_live::ObservationCheck {
        use managerhub_fm_live::{LiveError, ObservationCheck};
        if self.session.selected().is_some() || self.live_ticket.as_ref() != Some(ticket) {
            return ObservationCheck::Rejected(LiveError::ProcessChanged);
        }
        let result = managerhub_fm_live::check_observation(ticket, cancel);
        // A changed date or age limit retains only the ticket for an explicit
        // refresh. Other failures require the user to select a process again.
        if matches!(result, ObservationCheck::Rejected(error)
            if !matches!(error, LiveError::ChangingDate | LiveError::Cancelled))
        {
            self.live_ticket = None;
        }
        result
    }

    pub(crate) fn execute(
        &mut self,
        request: Request,
        cancelled: &AtomicBool,
    ) -> Result<Response, SessionError> {
        if cancelled.load(Ordering::Acquire) {
            return Err(SessionError::Cancelled);
        }
        if !matches!(
            &request,
            Request::PlayerLibrary(_)
                | Request::ReadPreferences
                | Request::WritePreferences { .. }
                | Request::ReadLiveStatsLayouts
                | Request::WriteLiveStatsLayouts { .. }
                | Request::AppearanceBackup(_)
        ) {
            self.player_library = Default::default();
        }
        if !matches!(
            &request,
            Request::HistoricalLibrary(_)
                | Request::ReadPreferences
                | Request::WritePreferences { .. }
                | Request::ReadLiveStatsLayouts
                | Request::WriteLiveStatsLayouts { .. }
                | Request::AppearanceBackup(_)
        ) {
            self.historical_library = Default::default();
        }
        match request {
            Request::DiscoverLive(mode) => {
                self.live_candidates.clear();
                self.live_ticket = None;
                // Never leave the old offline index masquerading as a live database.
                if self.session.selected().is_some() {
                    return Err(SessionError::InvalidQuery);
                }
                let result = managerhub_fm_live::discover_with_mode(mode, cancelled);
                Ok(self.accept_live(result, cancelled))
            }
            Request::ObserveLive(candidate) => {
                let candidates = std::mem::take(&mut self.live_candidates);
                if self.session.selected().is_some() || !candidates.contains(&candidate) {
                    return Err(SessionError::StaleSelection);
                }
                self.live_ticket = None;
                let result = managerhub_fm_live::observe(candidate, cancelled);
                Ok(self.accept_live(result, cancelled))
            }
            Request::RefreshLive(ticket) => {
                if self.session.selected().is_some() || self.live_ticket.as_ref() != Some(&ticket) {
                    return Err(SessionError::StaleSelection);
                }
                self.live_ticket = None;
                let result = managerhub_fm_live::refresh_observation(&ticket, cancelled);
                Ok(self.accept_live(result, cancelled))
            }
            Request::ForgetLive => {
                self.live_candidates.clear();
                self.live_ticket = None;
                Ok(Response::LiveCleared)
            }
            Request::HistoricalLibrary(action) => self.historical_library(action),
            Request::PlayerLibrary(action) => self.player_library(action),
            Request::Inspections(action) => Ok(Response::Inspections(Box::new(
                self.inspection_library(action)?,
            ))),
            Request::AppearanceBackup(action) => self.appearance_backup(action),
            Request::ReadLiveStatsLayouts => Ok(Response::LiveStatsLayouts(
                managerhub_save_session::live_stats::read(&self.preferences_root()?)?,
            )),
            Request::WriteLiveStatsLayouts { expected, value } => Ok(Response::LiveStatsLayouts(
                Some(managerhub_save_session::live_stats::write(
                    &self.preferences_root()?,
                    expected,
                    value,
                )?),
            )),
            Request::ReadPreferences => Ok(Response::Preferences(
                managerhub_save_session::preferences::read(&self.preferences_root()?)?,
            )),
            Request::WritePreferences { expected, value } => Ok(Response::Preferences(Some(
                managerhub_save_session::preferences::write(
                    &self.preferences_root()?,
                    expected,
                    value,
                )?,
            ))),
            Request::Open(path) => {
                self.live_candidates.clear();
                self.live_ticket = None;
                if self.session.has_pending_drafts() {
                    return Err(SessionError::PendingDrafts);
                }
                let opened = open_selected_path(&path, cancelled)?;
                if cancelled.load(Ordering::Acquire) {
                    return Err(SessionError::Cancelled);
                }
                Ok(Response::Selection(Box::new(
                    self.session.select(opened)?.clone(),
                )))
            }
            Request::AttachLanguage { id, path } => {
                let opened = open_language_path(&path, cancelled)?;
                if cancelled.load(Ordering::Acquire) {
                    return Err(SessionError::Cancelled);
                }
                Ok(Response::Selection(Box::new(
                    self.session.attach_language(&id, opened)?.clone(),
                )))
            }
            Request::Browse {
                id,
                kind,
                query,
                offset,
            } => Ok(Response::Page(
                self.session.query(&id, kind, query, offset, PAGE_SIZE)?,
            )),
            Request::Inspect { id, kind, uid } => {
                let detail = self.session.entity_detail(&id, kind, uid)?;
                let drafts = if detail.mode == ReadMode::Editor {
                    draft_kind(kind)
                        .map(|kind| self.session.draft_fields(&id, kind, uid))
                        .transpose()?
                } else {
                    None
                };
                let roles = if kind == EntityKind::Player {
                    Some(self.session.role_fits(&id, uid, None)?)
                } else {
                    None
                };
                let ability = if kind == EntityKind::Player && detail.mode == ReadMode::Editor {
                    Some(self.session.ability_budget(&id, uid, None)?)
                } else {
                    None
                };
                Ok(Response::Inspection(Box::new(Inspection {
                    detail,
                    drafts,
                    roles,
                    ability,
                })))
            }
            Request::Mode { id, mode } => {
                let club = self
                    .session
                    .selected()
                    .and_then(|selection| selection.context.managed_club.as_ref())
                    .map(|club| club.uid);
                Ok(Response::Selection(Box::new(
                    self.session.set_context(&id, mode, club)?.clone(),
                )))
            }
            Request::Squad { id, plans } => {
                self.require_managed(&id)?;
                self.session.validate_squad_plans(&id, *plans.clone())?;
                let result = self.session.squad(&id, *plans.clone())?;
                Ok(Response::Squad {
                    plans,
                    result: Box::new(result),
                })
            }
            Request::AdoptOpponentTrial { preview, plans } => {
                self.require_managed(preview.id())?;
                let index = preview.plan_index();
                let previous = Box::new(plans[index].clone());
                let (plans, result) = self.session.adopt_opponent_trial(*preview, *plans)?;
                Ok(Response::OpponentTrialAdopted {
                    index,
                    previous,
                    plans: Box::new(plans),
                    result: Box::new(result),
                })
            }
            Request::SquadLibrary { id, action } => {
                self.require_managed(&id)?;
                Ok(Response::SquadLibrary(Box::new(self.squad_library_at(
                    &id,
                    action,
                    &self.artifact_root()?,
                )?)))
            }
            Request::SquadCandidates {
                id,
                formation,
                slot_id,
                search,
            } => {
                self.require_managed(&id)?;
                Ok(Response::SquadCandidates(Box::new(
                    self.session
                        .squad_candidates(&id, formation, slot_id, search)?,
                )))
            }
            Request::TacticalLibrary { id, action } => {
                self.require_managed(&id)?;
                Ok(Response::TacticalLibrary(Box::new(
                    self.tactical_library_at(&id, action, &self.artifact_root()?)?,
                )))
            }
            Request::Tactical {
                id,
                plan,
                scenario,
                lineup,
            } => {
                self.require_managed(&id)?;
                if plan >= 2 {
                    return Err(SessionError::InvalidQuery);
                }
                Ok(Response::Tactical {
                    plan,
                    result: Box::new(self.session.tactical(&id, scenario, lineup)?),
                })
            }
            Request::SetPiece {
                id,
                plan,
                formation,
                lineup,
                routine,
                preferences,
            } => {
                self.require_managed(&id)?;
                if plan >= 2 {
                    return Err(SessionError::InvalidQuery);
                }
                Ok(Response::SetPiece {
                    plan,
                    result: Box::new(self.session.set_piece(
                        &id,
                        formation,
                        lineup,
                        routine,
                        preferences,
                    )?),
                })
            }
            Request::Scout { id, request } => {
                Ok(Response::Scout(Box::new(self.session.scout(&id, request)?)))
            }
            Request::Workbench {
                id,
                request,
                action,
            } => Ok(Response::Workbench(Box::new(self.workbench_at(
                &id,
                request,
                action,
                &self.artifact_root()?,
            )?))),
            Request::RestoreOpponentTrial {
                id,
                request,
                revision,
                expected,
                record_id,
            } => Ok(Response::Matchday(Box::new(
                self.session.restore_opponent_trial(
                    &id,
                    &request,
                    &self.artifact_root()?,
                    &revision,
                    &expected,
                    &record_id,
                )?,
            ))),
            Request::CompareOpponentTrials {
                id,
                request,
                revision,
                expected,
                record_ids,
            } => Ok(Response::OpponentComparison(Box::new(
                self.session.compare_opponent_trials(
                    &id,
                    &request,
                    &self.artifact_root()?,
                    &revision,
                    &expected,
                    &record_ids,
                )?,
            ))),
            Request::ExportReport { id, request, path } => {
                let report = self.session.report(&id, *request)?;
                let artifacts = self.artifact_root()?;
                let private_root = artifacts.parent().ok_or(SessionError::InvalidPath)?;
                let mut export = managerhub_save_session::file_export::ExportSlot::default();
                let receipt = export.begin(&path, "csv", report.csv.len(), private_root)?;
                export.append(&receipt, report.csv.as_bytes())?;
                export.finish(&receipt)?;
                Ok(Response::ReportExported { rows: report.rows })
            }
            Request::Matchday { id, request } => Ok(Response::Matchday(Box::new(
                self.session.matchday(&id, request)?,
            ))),
            Request::ClubPlanning { id, request } => Ok(Response::ClubPlanning(Box::new(
                self.session.club_planning(&id, request)?,
            ))),
            Request::ScoutAdd { id, uid, mut ids } => {
                let player_id = self.session.scout_player_id(&id, uid)?;
                if !ids.contains(&player_id) {
                    ids.push(player_id);
                }
                Ok(Response::Scout(Box::new(
                    self.session.scout(&id, ScoutRequest::Shortlist { ids })?,
                )))
            }
            Request::ScoutLibrary { id, action } => Ok(Response::ScoutLibrary(Box::new(
                self.scout_library_at(&id, action, &self.artifact_root()?)?,
            ))),
            Request::Development {
                id,
                uid,
                scenarios,
                allocation,
            } => Ok(Response::Development(Box::new(
                self.session.development(&id, uid, *scenarios, allocation)?,
            ))),
            Request::DevelopmentLibrary { id, uid, action } => {
                let root = self.artifact_root()?;
                Ok(Response::DevelopmentLibrary(Box::new(
                    self.development_library_at(&id, uid, action, &root)?,
                )))
            }
            Request::ManagedClub { id, uid } => {
                let mode = self
                    .session
                    .selected()
                    .ok_or(SessionError::StaleSelection)?
                    .context
                    .mode;
                Ok(Response::Selection(Box::new(
                    self.session.set_context(&id, mode, uid)?.clone(),
                )))
            }
            Request::Preview { id, input } => Ok(Response::Preview(
                self.session.preview_draft(&id, vec![input])?,
            )),
            Request::Preset {
                id,
                kind,
                uid,
                preset,
            } => {
                let result = self.session.preview_batch_draft(
                    &id,
                    BatchRequest::Preset {
                        kind,
                        uid,
                        preset: preset.clone(),
                    },
                )?;
                Ok(Response::Preset {
                    preset,
                    result: Box::new(result),
                })
            }
            Request::Mass { id, batch } => {
                if !matches!(batch, BatchRequest::Mass { .. }) {
                    return Err(SessionError::InvalidQuery);
                }
                Ok(Response::Mass(Box::new(
                    self.session.preview_batch_draft(&id, batch)?,
                )))
            }
            Request::DraftPage { id, offset } => Ok(Response::DraftPage(
                self.session.draft_changes(&id, offset, DRAFT_PAGE_SIZE)?,
            )),
            Request::Apply { id, token } => Ok(Response::Selection(Box::new(
                self.session.apply_draft(&id, &token)?.clone(),
            ))),
            Request::History { id, action } => Ok(Response::Selection(Box::new(
                self.session.draft_action(&id, action)?.clone(),
            ))),
            Request::Close { id } => {
                self.session.close(&id)?;
                Ok(Response::Closed)
            }
        }
    }
}

pub(crate) fn draft_kind(kind: EntityKind) -> Option<DraftEntity> {
    match kind {
        EntityKind::Player => Some(DraftEntity::Player),
        EntityKind::Staff => Some(DraftEntity::Staff),
        EntityKind::Club => Some(DraftEntity::Club),
        EntityKind::Stadium => Some(DraftEntity::Stadium),
        _ => None,
    }
}

pub(crate) fn display_value(value: &DraftValue) -> String {
    match value {
        DraftValue::Number(value) => value.to_string(),
        DraftValue::Date(value) => value.clone(),
    }
}

/// Existing seven semantic display tiers. Zero is accepted only for fields whose
/// source contract permits it; ability, reputation and role fit use other scales.
pub(crate) fn attribute_tier(value: i64, allow_zero: bool) -> Option<usize> {
    if value < i64::from(!allow_zero) || value > 20 {
        return None;
    }
    Some(match value {
        0..=6 => 0,
        7..=9 => 1,
        10..=11 => 2,
        12..=14 => 3,
        15..=16 => 4,
        17..=19 => 5,
        _ => 6,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn selection(response: Response) -> Box<Selection> {
        let Response::Selection(value) = response else {
            panic!("expected selection")
        };
        value
    }

    #[test]
    fn native_session_round_trip_keeps_original_immutable() {
        use std::{fs, process::Command};
        let dir = tempfile::tempdir().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert!(
            Command::new("node")
                .current_dir(root)
                .arg("tests/native/generate-fixtures.mjs")
                .arg(dir.path())
                .status()
                .unwrap()
                .success()
        );
        let path = dir
            .path()
            .join("13.3.3f359652-plain.fm")
            .canonicalize()
            .unwrap();
        let original = fs::read(&path).unwrap();
        let cancel = AtomicBool::new(false);
        let mut workspace = Workspace::default();
        let opened = selection(
            workspace
                .execute(Request::Open(path.clone()), &cancel)
                .unwrap(),
        );
        assert_eq!(opened.context.mode, ReadMode::Realism);
        let kinds = [
            EntityKind::Player,
            EntityKind::Staff,
            EntityKind::Club,
            EntityKind::Team,
            EntityKind::Stadium,
            EntityKind::Nation,
            EntityKind::Competition,
        ];
        let mut player = None;
        let mut club = None;
        for kind in kinds {
            let Response::Page(page) = workspace
                .execute(
                    Request::Browse {
                        id: opened.id.clone(),
                        kind,
                        query: IdentityQuery::default(),
                        offset: 0,
                    },
                    &cancel,
                )
                .unwrap()
            else {
                panic!("expected page")
            };
            assert!(page.records.len() <= PAGE_SIZE);
            let uid = page
                .records
                .first()
                .expect("synthetic fixture contains all entity kinds")
                .uid;
            let Response::Inspection(inspection) = workspace
                .execute(
                    Request::Inspect {
                        id: opened.id.clone(),
                        kind,
                        uid,
                    },
                    &cancel,
                )
                .unwrap()
            else {
                panic!("expected details")
            };
            assert_eq!(inspection.detail.mode, ReadMode::Realism);
            assert!(inspection.drafts.is_none());
            assert!(inspection.ability.is_none());
            assert!(
                serde_json::to_value(&inspection.detail).unwrap()["record"]
                    .get("private")
                    .is_none()
            );
            if kind == EntityKind::Player {
                player = Some(uid);
                assert!(inspection.roles.is_some());
            }
            if kind == EntityKind::Club {
                club = Some(uid);
            }
        }
        let uid = player.unwrap();
        use managerhub_domain::roles::{RoleTarget, role_choices};
        let labels: std::collections::BTreeMap<String, String> =
            serde_json::from_str(include_str!("../assets/role-labels-vi.json")).unwrap();
        let mut count = 0;
        for role in role_choices() {
            assert!(labels.get(role.id).is_some_and(|v| !v.is_empty()));
            for position in role.positions {
                for duty in role.duties.iter().filter(|d| d.as_str() != "automatic") {
                    let target = RoleTarget::new(position, role.id, duty).unwrap();
                    assert_eq!(target.position(), position);
                    assert_eq!(target.role_id(), role.id);
                    assert_eq!(target.duty(), duty);
                    count += 1;
                }
            }
        }
        assert!(count > 0);
        assert!(RoleTarget::new("MC", "central-midfielder", "automatic").is_none());
        assert!(RoleTarget::new("MC", "not-a-role", "support").is_none());
        let scenario = Scenario {
            target: RoleTarget::new("MC", "central-midfielder", "support").unwrap(),
            benchmark: 16,
            overrides: Default::default(),
            locked: Vec::new(),
        };
        let request_development = |id: String| Request::Development {
            id,
            uid,
            scenarios: Box::new([scenario.clone(), scenario.clone()]),
            allocation: Some(AllocationRequest {
                scenario: scenario.clone(),
                points: 6,
            }),
        };
        let Response::Development(realism_dev) = workspace
            .execute(request_development(opened.id.clone()), &cancel)
            .unwrap()
        else {
            panic!("expected development");
        };
        assert_eq!(realism_dev.mode, ReadMode::Realism);
        assert!(
            realism_dev
                .results
                .iter()
                .all(|result| result.editor.is_none())
        );
        let allocation = realism_dev.allocation.as_ref().unwrap();
        assert_eq!(allocation.used + allocation.unused, 6);
        workspace.artifact_root = Some(dir.path().join("artifacts"));
        let mut library = |action| -> Result<Box<LibraryView>, SessionError> {
            let Response::DevelopmentLibrary(response) = workspace.execute(
                Request::DevelopmentLibrary {
                    id: opened.id.clone(),
                    uid,
                    action,
                },
                &cancel,
            )?
            else {
                panic!("expected development library");
            };
            assert_eq!(response.id, opened.id);
            assert_eq!(response.uid, uid);
            Ok(response)
        };
        let empty = library(LibraryAction::Read).unwrap();
        assert!(empty.records.is_empty());
        let change = |snapshot: &LibraryView, change| LibraryAction::Change {
            revision: snapshot.snapshot.revision.clone(),
            expected: snapshot.snapshot.token.clone(),
            change,
        };
        let saved = library(change(
            &empty,
            LibraryChange::Save {
                name: "Phát triển A".into(),
                scenario: scenario.clone(),
            },
        ))
        .unwrap();
        assert_eq!(saved.records.len(), 1);
        let record_id = saved.records[0].id.clone();
        assert!(matches!(
            library(change(
                &empty,
                LibraryChange::Save {
                    name: "stale".into(),
                    scenario: scenario.clone()
                }
            )),
            Err(SessionError::StorageConflict)
        ));
        let restored = library(change(
            &saved,
            LibraryChange::Restore {
                record_id: record_id.clone(),
            },
        ))
        .unwrap();
        assert_eq!(restored.restore, Some(scenario.clone()));
        let renamed = library(change(
            &restored,
            LibraryChange::Rename {
                record_id: record_id.clone(),
                name: "Đổi tên".into(),
            },
        ))
        .unwrap();
        assert_eq!(renamed.records[0].name, "Đổi tên");
        let duplicate = library(change(
            &renamed,
            LibraryChange::Duplicate {
                record_id: record_id.clone(),
                name: "Bản sao".into(),
            },
        ))
        .unwrap();
        assert_eq!(duplicate.records.len(), 2);
        let removed = library(change(
            &duplicate,
            LibraryChange::Forget {
                record_id: duplicate.records[0].id.clone(),
            },
        ))
        .unwrap();
        assert_eq!(removed.records, renamed.records);
        assert!(removed.rebase.is_none());
        assert!(matches!(
            library(change(
                &removed,
                LibraryChange::ReviewRebase {
                    record_id: record_id.clone()
                }
            )),
            Err(SessionError::InvalidQuery)
        ));
        let outside = tempfile::tempdir().unwrap();
        let backup = outside.path().join("development.json");
        let exported = library(change(
            &removed,
            LibraryChange::ExportArchive {
                path: backup.clone(),
            },
        ))
        .unwrap();
        assert!(exported.exported && exported.restore.is_none());
        assert_eq!(exported.snapshot.token, removed.snapshot.token);
        let original_backup = fs::read(&backup).unwrap();
        assert!(matches!(
            library(change(
                &removed,
                LibraryChange::ExportArchive {
                    path: backup.clone()
                }
            )),
            Err(SessionError::StorageConflict)
        ));
        assert_eq!(fs::read(&backup).unwrap(), original_backup);
        assert!(matches!(
            library(change(
                &removed,
                LibraryChange::ExportArchive {
                    path: dir.path().join("private.json")
                }
            )),
            Err(SessionError::InvalidPath)
        ));
        let cleared = library(change(
            &removed,
            LibraryChange::Forget {
                record_id: record_id.clone(),
            },
        ))
        .unwrap();
        assert!(cleared.records.is_empty());
        let mut reviewed = library(change(
            &cleared,
            LibraryChange::ReviewArchive {
                path: backup.clone(),
            },
        ))
        .unwrap();
        assert!(reviewed.records.is_empty() && reviewed.restore.is_none() && !reviewed.imported);
        assert_eq!(
            reviewed.archive_review.as_ref().unwrap().incoming(),
            removed.records
        );
        fs::remove_file(&backup).unwrap();
        let confirmation = reviewed.archive_review.take().unwrap();
        let imported = library(change(
            &reviewed,
            LibraryChange::ConfirmArchive(confirmation),
        ))
        .unwrap();
        assert!(imported.imported && imported.restore.is_none() && imported.rebase.is_none());
        assert_eq!(imported.records, removed.records);
        assert!(!workspace.session.has_pending_drafts());
        assert_eq!(fs::read(&path).unwrap(), original);

        assert!(matches!(
            workspace.execute(
                Request::Preset {
                    id: opened.id.clone(),
                    kind: DraftEntity::Player,
                    uid,
                    preset: "inspire_morale".into()
                },
                &cancel
            ),
            Err(SessionError::EditorRequired)
        ));
        let language_path = dir.path().join("language.dat").canonicalize().unwrap();
        let language_bytes = fs::read(&language_path).unwrap();
        let attached = selection(
            workspace
                .execute(
                    Request::AttachLanguage {
                        id: opened.id.clone(),
                        path: language_path.clone(),
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert_eq!(attached.session_id, opened.session_id);
        assert!(attached.source.language_db.is_some());
        assert_eq!(language_bytes, fs::read(language_path).unwrap());
        let managed = selection(
            workspace
                .execute(
                    Request::ManagedClub {
                        id: attached.id.clone(),
                        uid: club,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert_eq!(managed.session_id, opened.session_id);
        assert_eq!(managed.context.managed_club.as_ref().map(|c| c.uid), club);
        use managerhub_domain::{
            club_planning::{Assumptions, Decision},
            club_strategy::ContinuityCriteria,
        };
        use managerhub_save_session::{CONTRACT_PAGE_SIZE, PlanningData};
        let mut planning = |request| {
            let Response::ClubPlanning(result) = workspace.execute(
                Request::ClubPlanning {
                    id: managed.id.clone(),
                    request,
                },
                &cancel,
            )?
            else {
                panic!("expected club planning")
            };
            assert_eq!(result.id(), managed.id);
            Ok::<_, SessionError>(result)
        };
        let runway = planning(ClubPlanningRequest::Runway {
            offset: 0,
            weeks: 52,
        })
        .unwrap();
        assert!(matches!(
            runway.request(),
            ClubPlanningRequest::Runway {
                offset: 0,
                weeks: 52
            }
        ));
        let PlanningData::Runway(r) = runway.data() else {
            panic!("expected runway")
        };
        assert!(r.total > 0 && r.rows.len() <= CONTRACT_PAGE_SIZE);
        let managed_player = r.rows[0].uid;
        let search = planning(ClubPlanningRequest::Search {
            decision: Decision::Keep,
            query: managed_player.to_string(),
        })
        .unwrap();
        assert!(
            matches!(search.data(), PlanningData::Search(rows) if rows.iter().any(|row|row.uid==managed_player))
        );
        let transfer = planning(ClubPlanningRequest::Transfer {
            uid: managed_player,
            formation: Formation::FourThreeThree,
            assumptions: Assumptions {
                decision: Decision::Keep,
                fee_gbp: None,
                weekly_club_wage_gbp: None,
                weeks: 52,
            },
        })
        .unwrap();
        assert!(
            matches!(transfer.data(), PlanningData::Transfer(r) if r.financial.wage_delta==Some(0) && r.lineup.roster_after==r.lineup.roster_before)
        );
        assert!(matches!(
            planning(ClubPlanningRequest::Transfer {
                uid: i32::MAX,
                formation: Formation::FourThreeThree,
                assumptions: Assumptions {
                    decision: Decision::Buy,
                    fee_gbp: Some(0),
                    weekly_club_wage_gbp: Some(0),
                    weeks: 52
                }
            }),
            Err(SessionError::InvalidQuery)
        ));
        assert!(
            matches!(planning(ClubPlanningRequest::Youth{formation:Formation::FourThreeThree,max_age:21,offset:0}).unwrap().data(),PlanningData::Youth(r) if r.rows.len()<=10)
        );
        assert!(matches!(
            planning(ClubPlanningRequest::Continuity {
                plan: default_squad_plans()[0].clone(),
                criteria: ContinuityCriteria {
                    years: 3,
                    max_age: 32,
                    maximum_weekly_wage_gbp: None,
                    minimum_average_fit: 65
                }
            })
            .unwrap()
            .data(),
            PlanningData::Continuity(_)
        ));
        assert!(matches!(
            planning(ClubPlanningRequest::Runway {
                offset: 1,
                weeks: 52
            }),
            Err(SessionError::InvalidQuery)
        ));
        use managerhub_save_session::ScoutResult;
        let mut scout = |request| {
            let Response::Scout(result) = workspace.execute(request, &cancel)? else {
                panic!("expected scouting result")
            };
            assert_eq!(result.id(), managed.id);
            Ok::<_, SessionError>(result)
        };
        let shortlist = scout(Request::ScoutAdd {
            id: managed.id.clone(),
            uid,
            ids: vec![],
        })
        .unwrap();
        let ScoutResult::Shortlist { rows } = shortlist.data() else {
            panic!("expected shortlist")
        };
        assert_eq!(rows.len(), 1);
        let player_id = rows[0].player.id.clone();
        let ids = vec![player_id.clone()];
        assert!(
            matches!(scout(Request::ScoutAdd { id: managed.id.clone(), uid, ids: ids.clone() }).unwrap().data(), ScoutResult::Shortlist { rows } if rows.len() == 1)
        );
        assert!(
            scout(Request::ScoutAdd {
                id: managed.id.clone(),
                uid: i32::MAX,
                ids: vec![]
            })
            .is_err()
        );
        assert!(
            matches!(scout(Request::Scout { id: managed.id.clone(), request: ScoutRequest::Roles { ids: ids.clone(), role_id: "advanced-forward".into(), reference_id: Some(player_id.clone()) } }).unwrap().data(), ScoutResult::Roles { rows, reference } if rows.len() == 1 && reference.as_ref().is_some_and(|r| r.player.id == player_id))
        );
        assert!(matches!(
            scout(Request::Scout {
                id: managed.id.clone(),
                request: ScoutRequest::Contribution {
                    player_id: player_id.clone(),
                    club_uid: club,
                    formation: Formation::FourThreeThree
                }
            })
            .unwrap()
            .data(),
            ScoutResult::Contribution(_)
        ));
        assert!(
            matches!(scout(Request::Scout { id: managed.id.clone(), request: ScoutRequest::Club { ids: ids.clone(), club_uid: club.unwrap(), formation: Formation::FourThreeThree, slot_id: "st".into(), candidate_id: Some(player_id) } }).unwrap().data(), ScoutResult::Club { slot_need, .. } if slot_need.slot.id == "st" && slot_need.candidates.len() == 1)
        );
        let mut scout_library = |action| {
            let Response::ScoutLibrary(result) = workspace.execute(
                Request::ScoutLibrary {
                    id: managed.id.clone(),
                    action,
                },
                &cancel,
            )?
            else {
                panic!("expected scout library")
            };
            assert_eq!(result.id, managed.id);
            Ok::<_, SessionError>(result)
        };
        assert!(
            scout_library(ScoutLibraryAction::Read)
                .unwrap()
                .saved
                .is_none()
        );
        let saved = scout_library(ScoutLibraryAction::Save {
            ids: ids.clone(),
            expected: None,
        })
        .unwrap()
        .saved
        .unwrap();
        assert_eq!(saved.player_ids, ids);
        assert!(saved.saved_at.ends_with('Z'));
        assert!(matches!(
            scout_library(ScoutLibraryAction::Save {
                ids: vec![],
                expected: None
            }),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            scout_library(ScoutLibraryAction::Forget {
                expected: "stale".into()
            }),
            Err(SessionError::StorageConflict)
        ));
        let restored = scout_library(ScoutLibraryAction::Restore {
            expected: saved.raw.clone(),
        })
        .unwrap()
        .restored
        .unwrap();
        assert!(matches!(restored.data(), ScoutResult::Shortlist { rows } if rows.len() == 1));
        assert!(
            matches!(restored.request(), ScoutRequest::Shortlist { ids: restored_ids } if *restored_ids == ids)
        );
        assert!(
            scout_library(ScoutLibraryAction::Forget {
                expected: saved.raw
            })
            .unwrap()
            .saved
            .is_none()
        );
        assert!(
            scout_library(ScoutLibraryAction::Read)
                .unwrap()
                .saved
                .is_none()
        );
        let Response::Squad {
            plans,
            result: squad,
        } = workspace
            .execute(
                Request::Squad {
                    id: managed.id.clone(),
                    plans: Box::new(default_squad_plans()),
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected squad")
        };
        assert_eq!(squad.solutions()[0].formation, Formation::FourThreeThree);
        assert_eq!(squad.solutions()[1].formation, Formation::FourTwoThreeOne);
        assert!(
            squad
                .solutions()
                .iter()
                .all(|solution| solution.lineup.len() <= 11)
        );
        assert!(squad.roster_counts().0 > 0);
        assert_eq!(squad.id(), managed.id);
        let mut tactics = TacticalScenario::new(Formation::FourThreeThree);
        use managerhub_domain::tactical::{Level, Point};
        tactics.instructions.defensive_line = Level::High;
        tactics.instructions.pressing = Level::Low;
        assert!(tactics.set_position(true, "lb", Point { x: 2, y: 7 }));
        assert_eq!(tactics.position(true, "lb"), Some(Point { x: 2, y: 7 }));
        assert_ne!(tactics.position(false, "lb"), Some(Point { x: 2, y: 7 }));
        assert!(!tactics.set_position(true, "lb", Point { x: 0, y: 7 }));
        assert!(!tactics.set_position(true, "fake", Point { x: 2, y: 7 }));
        let lineup = if squad.solutions()[0].complete {
            squad.solutions()[0]
                .lineup
                .iter()
                .map(|a| (a.slot.id.clone(), a.player_id.clone()))
                .collect()
        } else {
            BTreeMap::new()
        };
        let Response::Tactical { plan, result } = workspace
            .execute(
                Request::Tactical {
                    id: managed.id.clone(),
                    plan: 0,
                    scenario: tactics.clone(),
                    lineup: lineup.clone(),
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected tactical");
        };
        assert_eq!(plan, 0);
        assert_eq!(result.id(), managed.id);
        assert_eq!(result.report().complete, squad.solutions()[0].complete);
        if !result.report().complete {
            assert!(result.report().alternatives.is_empty());
        }
        let mut bad_lineup = lineup.clone();
        bad_lineup.insert("gk".into(), "forged:1".into());
        assert!(matches!(
            workspace.execute(
                Request::Tactical {
                    id: managed.id.clone(),
                    plan: 0,
                    scenario: tactics.clone(),
                    lineup: bad_lineup
                },
                &cancel
            ),
            Err(SessionError::InvalidQuery)
        ));
        let mut routines = 0;
        for (routine, _) in managerhub_domain::set_piece::routine_choices() {
            routines += 1;
            let Response::SetPiece { plan, result } = workspace
                .execute(
                    Request::SetPiece {
                        id: managed.id.clone(),
                        plan: 0,
                        formation: Formation::FourThreeThree,
                        lineup: lineup.clone(),
                        routine: routine.into(),
                        preferences: BTreeMap::new(),
                    },
                    &cancel,
                )
                .unwrap()
            else {
                panic!("expected set-piece");
            };
            assert_eq!(plan, 0);
            assert_eq!(result.id(), managed.id);
            assert_eq!(result.formation(), Formation::FourThreeThree);
            assert_eq!(result.routine(), routine);
            assert!(result.preferences().is_empty());
            assert_eq!(result.report().is_some(), squad.solutions()[0].complete);
        }
        assert_eq!(routines, 6);
        tactics.reset_position(true, "lb");
        assert_eq!(tactics.position(true, "lb"), tactics.position(false, "lb"));
        assert!(tactics.set_position(true, "lb", Point { x: 3, y: 8 }));
        let tactical_pair = [tactics, TacticalScenario::new(Formation::FourTwoThreeOne)];
        let mut library = |action| -> Result<Box<TacticalLibraryView>, SessionError> {
            let Response::TacticalLibrary(response) = workspace.execute(
                Request::TacticalLibrary {
                    id: managed.id.clone(),
                    action,
                },
                &cancel,
            )?
            else {
                panic!("expected tactical library")
            };
            assert_eq!(response.id, managed.id);
            Ok(response)
        };
        assert!(
            library(TacticalLibraryAction::Read)
                .unwrap()
                .saved
                .is_none()
        );
        let saved = library(TacticalLibraryAction::Save {
            scenarios: Box::new(tactical_pair.clone()),
            expected: None,
        })
        .unwrap()
        .saved
        .unwrap();
        assert_eq!(saved.scenarios, tactical_pair);
        assert!(matches!(
            library(TacticalLibraryAction::Save {
                scenarios: Box::new(tactical_pair.clone()),
                expected: None
            }),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            library(TacticalLibraryAction::Restore {
                formations: [Formation::FourThreeThree; 2],
                expected: saved.raw.clone()
            }),
            Err(SessionError::InvalidQuery)
        ));
        let restored = library(TacticalLibraryAction::Restore {
            formations: tactical_pair.each_ref().map(|s| s.formation),
            expected: saved.raw.clone(),
        })
        .unwrap();
        assert!(restored.restored);
        assert_eq!(restored.saved.unwrap().scenarios, tactical_pair);
        assert!(matches!(
            library(TacticalLibraryAction::Forget {
                expected: "stale".into()
            }),
            Err(SessionError::StorageConflict)
        ));
        assert!(
            library(TacticalLibraryAction::Forget {
                expected: saved.raw
            })
            .unwrap()
            .saved
            .is_none()
        );
        assert!(!workspace.session.has_pending_drafts());
        assert_eq!(fs::read(&path).unwrap(), original);

        assert_eq!(*plans, default_squad_plans());
        let Response::SquadCandidates(candidates) = workspace
            .execute(
                Request::SquadCandidates {
                    id: managed.id.clone(),
                    formation: Formation::FourThreeThree,
                    slot_id: None,
                    search: String::new(),
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected candidates");
        };
        assert_eq!(candidates.id(), managed.id);
        assert_eq!(candidates.formation(), Formation::FourThreeThree);
        assert!(candidates.slot_id().is_none());
        assert_eq!(candidates.search(), "");
        assert!(candidates.total() > 0 && candidates.records().len() <= 60);
        let candidate = candidates.records().first().unwrap();
        let mut constrained = default_squad_plans();
        constrained[0]
            .excluded_player_ids
            .push(candidate.player_id.clone());
        let Response::Squad { plans, result } = workspace
            .execute(
                Request::Squad {
                    id: managed.id.clone(),
                    plans: Box::new(constrained.clone()),
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected constrained squad");
        };
        assert_eq!(*plans, constrained);
        assert!(
            result.solutions()[0]
                .lineup
                .iter()
                .all(|a| a.player_id != candidate.player_id)
        );
        let mut locked_candidate = None;
        for slot in managerhub_domain::squad::slots(Formation::FourThreeThree) {
            let Response::SquadCandidates(result) = workspace
                .execute(
                    Request::SquadCandidates {
                        id: managed.id.clone(),
                        formation: Formation::FourThreeThree,
                        slot_id: Some(slot.id.clone()),
                        search: String::new(),
                    },
                    &cancel,
                )
                .unwrap()
            else {
                panic!("expected slot candidates");
            };
            assert_eq!(result.slot_id(), Some(slot.id.as_str()));
            if let Some(candidate) = result.records().first() {
                assert!(candidate.score.is_some());
                locked_candidate = Some((slot.id.clone(), candidate.player_id.clone()));
                break;
            }
        }
        let (slot, player) =
            locked_candidate.expect("Fixture has at least one eligible slot candidate");
        constrained[1].formation = Formation::FourThreeThree;
        constrained[1].locked_slots.insert(slot, player);
        let mut library = |action| -> Result<Box<SquadLibraryView>, SessionError> {
            let Response::SquadLibrary(response) = workspace.execute(
                Request::SquadLibrary {
                    id: managed.id.clone(),
                    action,
                },
                &cancel,
            )?
            else {
                panic!("expected squad library");
            };
            assert_eq!(response.id, managed.id);
            Ok(response)
        };
        use managerhub_save_session::MatchdayPlanKey;
        let empty = library(SquadLibraryAction::Read).unwrap();
        assert!(empty.saved.is_none() && empty.restored.is_none());
        let saved = library(SquadLibraryAction::Save {
            plans: Box::new(constrained.clone()),
            active: MatchdayPlanKey::B,
            expected: None,
        })
        .unwrap()
        .saved
        .unwrap();
        assert_eq!(saved.plans, constrained);
        assert!(matches!(saved.active, MatchdayPlanKey::B));
        assert!(matches!(
            library(SquadLibraryAction::Save {
                plans: Box::new(default_squad_plans()),
                active: MatchdayPlanKey::A,
                expected: None,
            }),
            Err(SessionError::StorageConflict)
        ));
        let restored = library(SquadLibraryAction::Restore {
            expected: saved.raw.clone(),
        })
        .unwrap();
        assert_eq!(restored.saved.unwrap().plans, constrained);
        assert_eq!(restored.restored.unwrap().id(), managed.id);
        assert!(matches!(
            library(SquadLibraryAction::Forget {
                expected: "stale".into()
            }),
            Err(SessionError::StorageConflict)
        ));
        assert!(
            library(SquadLibraryAction::Forget {
                expected: saved.raw
            })
            .unwrap()
            .saved
            .is_none()
        );
        assert!(!workspace.session.has_pending_drafts());
        assert_eq!(fs::read(&path).unwrap(), original);
        constrained[0].excluded_player_ids.push("forged:1".into());
        assert!(matches!(
            workspace.execute(
                Request::Squad {
                    id: managed.id.clone(),
                    plans: Box::new(constrained)
                },
                &cancel
            ),
            Err(SessionError::InvalidQuery)
        ));

        let editor = selection(
            workspace
                .execute(
                    Request::Mode {
                        id: managed.id.clone(),
                        mode: ReadMode::Editor,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert_eq!(editor.session_id, opened.session_id);
        let Response::Development(editor_dev) = workspace
            .execute(request_development(editor.id.clone()), &cancel)
            .unwrap()
        else {
            panic!("expected development");
        };
        assert_eq!(editor_dev.mode, ReadMode::Editor);
        assert!(
            editor_dev
                .results
                .iter()
                .all(|result| result.editor.is_some())
        );
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(matches!(
            workspace.execute(
                Request::Inspect {
                    id: opened.id.clone(),
                    kind: EntityKind::Player,
                    uid
                },
                &cancel
            ),
            Err(SessionError::StaleSelection)
        ));
        let Response::Inspection(inspected) = workspace
            .execute(
                Request::Inspect {
                    id: editor.id.clone(),
                    kind: EntityKind::Player,
                    uid,
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected details")
        };
        let ability = inspected.ability.as_ref().unwrap();
        assert!(!ability.source.auto_match_available);
        let fields = inspected.drafts.unwrap();
        let field = fields
            .fields
            .iter()
            .find(|f| f.key.field == "attributes.finishing")
            .unwrap();
        let next = if field.value == DraftValue::Number(20) {
            19
        } else {
            20
        };
        assert!(!display_value(&field.value).is_empty());
        let Response::Preview(preview) = workspace
            .execute(
                Request::Preview {
                    id: editor.id.clone(),
                    input: DraftInput {
                        kind: DraftEntity::Player,
                        uid,
                        field: "attributes.finishing".into(),
                        value: DraftValue::Number(next),
                    },
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected preview")
        };
        assert_eq!(preview.changes[0].after, DraftValue::Number(next));
        let applied = selection(
            workspace
                .execute(
                    Request::Apply {
                        id: editor.id.clone(),
                        token: preview.token,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert!(applied.draft_pending);
        assert!(matches!(
            workspace.execute(
                Request::Close {
                    id: applied.id.clone()
                },
                &cancel
            ),
            Err(SessionError::PendingDrafts)
        ));
        assert!(matches!(
            workspace.execute(Request::Open(path.clone()), &cancel),
            Err(SessionError::PendingDrafts)
        ));
        let undone = selection(
            workspace
                .execute(
                    Request::History {
                        id: applied.id.clone(),
                        action: DraftAction::Undo,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert!(undone.draft_pending); // Redo history remains pending work.
        assert_eq!(undone.draft.as_ref().unwrap().changed_fields, 0);
        assert_eq!(undone.draft.as_ref().unwrap().redo_count, 1);
        let redone = selection(
            workspace
                .execute(
                    Request::History {
                        id: undone.id.clone(),
                        action: DraftAction::Redo,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert!(redone.draft_pending);
        let realism = selection(
            workspace
                .execute(
                    Request::Mode {
                        id: redone.id.clone(),
                        mode: ReadMode::Realism,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        let Response::Inspection(inspected) = workspace
            .execute(
                Request::Inspect {
                    id: realism.id.clone(),
                    kind: EntityKind::Player,
                    uid,
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected details")
        };
        assert!(inspected.drafts.is_none());
        let editor = selection(
            workspace
                .execute(
                    Request::Mode {
                        id: realism.id.clone(),
                        mode: ReadMode::Editor,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        let discarded = selection(
            workspace
                .execute(
                    Request::History {
                        id: editor.id.clone(),
                        action: DraftAction::Discard,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        // All presets share the core's permission, validation and transaction path.
        assert!(matches!(
            workspace.execute(
                Request::Preset {
                    id: discarded.id.clone(),
                    kind: DraftEntity::Player,
                    uid,
                    preset: "boost_finances_facilities".into(),
                },
                &cancel
            ),
            Err(SessionError::InvalidQuery)
        ));
        let Response::Preset { preset, result } = workspace
            .execute(
                Request::Preset {
                    id: discarded.id.clone(),
                    kind: DraftEntity::Player,
                    uid,
                    preset: "inspire_morale".into(),
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected preset preview");
        };
        assert_eq!(preset, "inspire_morale");
        assert_eq!(result.counts.matched, 1);
        assert_eq!(result.counts.changed, 1);
        let player_preview = result.preview.unwrap();
        assert!(
            player_preview
                .changes
                .iter()
                .all(|change| change.key.uid == uid
                    && change.key.kind == DraftEntity::Player
                    && change.before != change.after)
        );
        assert!(!workspace.session.has_pending_drafts());

        let club_uid = club.unwrap();
        let Response::Preset { result, .. } = workspace
            .execute(
                Request::Preset {
                    id: discarded.id.clone(),
                    kind: DraftEntity::Club,
                    uid: club_uid,
                    preset: "boost_finances_facilities".into(),
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected club preset preview");
        };
        assert_eq!(result.counts.matched, 1);
        let club_preview = result.preview.unwrap();
        assert!(
            club_preview
                .changes
                .iter()
                .all(|change| change.key.uid == club_uid && change.key.kind == DraftEntity::Club)
        );
        assert!(matches!(
            workspace.execute(
                Request::Apply {
                    id: discarded.id.clone(),
                    token: player_preview.token
                },
                &cancel
            ),
            Err(SessionError::StalePreview)
        ));
        let Response::Preset { result, .. } = workspace
            .execute(
                Request::Preset {
                    id: discarded.id.clone(),
                    kind: DraftEntity::Club,
                    uid: club_uid,
                    preset: "inspire_team".into(),
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected squad preset preview");
        };
        assert_eq!(result.counts.matched, squad.roster_counts().0);
        assert_eq!(
            result.counts.matched,
            result.counts.changed + result.counts.unchanged + result.counts.unavailable
        );
        let squad_preview = result.preview.unwrap();
        assert!(
            squad_preview.changes.iter().all(
                |change| change.key.kind == DraftEntity::Player && change.key.field == "morale"
            )
        );
        assert!(!workspace.session.has_pending_drafts());
        let applied = selection(
            workspace
                .execute(
                    Request::Apply {
                        id: discarded.id.clone(),
                        token: squad_preview.token,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert!(applied.draft_pending);
        assert_eq!(applied.draft.as_ref().unwrap().undo_count, 1);
        let undone = selection(
            workspace
                .execute(
                    Request::History {
                        id: applied.id.clone(),
                        action: DraftAction::Undo,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert_eq!(undone.draft.as_ref().unwrap().changed_fields, 0);
        let redone = selection(
            workspace
                .execute(
                    Request::History {
                        id: undone.id.clone(),
                        action: DraftAction::Redo,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert!(redone.draft.as_ref().unwrap().changed_fields > 0);
        let Response::Preset { result, .. } = workspace
            .execute(
                Request::Preset {
                    id: redone.id.clone(),
                    kind: DraftEntity::Club,
                    uid: club_uid,
                    preset: "inspire_team".into(),
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected no-op squad preset");
        };
        assert_eq!(result.counts.changed, 0);
        assert!(result.preview.is_none());
        let discarded = selection(
            workspace
                .execute(
                    Request::History {
                        id: redone.id.clone(),
                        action: DraftAction::Discard,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        use managerhub_save_session::{BatchScope, MassField};
        let mass_request = |id: String, field: &str, value| Request::Mass {
            id,
            batch: BatchRequest::Mass {
                kind: DraftEntity::Player,
                scope: BatchScope {
                    all: false,
                    search: String::new(),
                    club_uid: Some(club_uid),
                    maximum_age: None,
                },
                fields: vec![MassField {
                    field: field.into(),
                    value,
                }],
            },
        };
        assert!(matches!(
            workspace.execute(
                mass_request(discarded.id.clone(), "squadNumber", 15),
                &cancel
            ),
            Err(SessionError::Draft(_))
        ));
        let Response::Mass(result) = workspace
            .execute(mass_request(discarded.id.clone(), "actualCa", 200), &cancel)
            .unwrap()
        else {
            panic!("expected mass preview");
        };
        assert_eq!(result.counts.matched, squad.roster_counts().0);
        let mass_preview = result.preview.unwrap();
        let n = mass_preview.changes.len();
        assert!(n > 0);
        assert!(
            mass_preview
                .changes
                .iter()
                .all(|c| c.key.field == "actualCa" && c.after == DraftValue::Number(200))
        );
        assert!(!workspace.session.has_pending_drafts());
        let applied = selection(
            workspace
                .execute(
                    Request::Apply {
                        id: discarded.id.clone(),
                        token: mass_preview.token,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        let Response::DraftPage(page) = workspace
            .execute(
                Request::DraftPage {
                    id: applied.id.clone(),
                    offset: 0,
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected draft page");
        };
        assert_eq!(page.total, n);
        assert!(page.changes.len() <= DRAFT_PAGE_SIZE);
        assert!(page.changes.iter().all(|c| c.key.field == "actualCa"
            && c.value == DraftValue::Number(200)
            && c.value != c.original));

        let Response::Mass(no_op) = workspace
            .execute(mass_request(applied.id.clone(), "actualCa", 200), &cancel)
            .unwrap()
        else {
            panic!("expected mass no-op");
        };
        assert!(no_op.preview.is_none());
        let realism = selection(
            workspace
                .execute(
                    Request::Mode {
                        id: applied.id.clone(),
                        mode: ReadMode::Realism,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert!(matches!(
            workspace.execute(
                Request::DraftPage {
                    id: realism.id.clone(),
                    offset: 0
                },
                &cancel
            ),
            Err(SessionError::EditorRequired)
        ));
        assert!(matches!(
            workspace.execute(mass_request(realism.id.clone(), "actualCa", 199), &cancel),
            Err(SessionError::EditorRequired)
        ));
        let editor = selection(
            workspace
                .execute(
                    Request::Mode {
                        id: realism.id,
                        mode: ReadMode::Editor,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        let undone = selection(
            workspace
                .execute(
                    Request::History {
                        id: editor.id.clone(),
                        action: DraftAction::Undo,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        let Response::DraftPage(page) = workspace
            .execute(
                Request::DraftPage {
                    id: undone.id.clone(),
                    offset: 0,
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("expected empty page");
        };
        assert_eq!(page.total, 0);
        let redone = selection(
            workspace
                .execute(
                    Request::History {
                        id: undone.id.clone(),
                        action: DraftAction::Redo,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert_eq!(redone.draft.as_ref().unwrap().changed_fields, n);
        let discarded = selection(
            workspace
                .execute(
                    Request::History {
                        id: redone.id.clone(),
                        action: DraftAction::Discard,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert!(matches!(
            workspace.execute(
                Request::Close {
                    id: discarded.id.clone()
                },
                &cancel
            ),
            Ok(Response::Closed)
        ));
        assert_eq!(original, fs::read(path).unwrap());
    }

    #[test]
    fn attribute_tiers_preserve_exact_display_scale() {
        assert_eq!(attribute_tier(0, false), None);
        assert_eq!(attribute_tier(0, true), Some(0));
        for (value, expected) in [
            (1, 0),
            (6, 0),
            (7, 1),
            (9, 1),
            (10, 2),
            (11, 2),
            (12, 3),
            (14, 3),
            (15, 4),
            (16, 4),
            (17, 5),
            (19, 5),
            (20, 6),
        ] {
            assert_eq!(attribute_tier(value, false), Some(expected));
        }
        assert_eq!(attribute_tier(-1, true), None);
        assert_eq!(attribute_tier(21, true), None);
    }

    #[test]
    fn native_browser_workbench_archives_review_and_copy_without_touching_originals() {
        use managerhub_save_session::{WorkbenchKind, WorkbenchRequest};
        use std::{fs, process::Command};
        let dir = tempfile::tempdir().unwrap();
        assert!(
            Command::new("node")
                .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .arg("tests/native/generate-workbench-legacy-fixtures.mjs")
                .arg(dir.path())
                .status()
                .unwrap()
                .success()
        );
        let cases: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.path().join("legacy.json")).unwrap()).unwrap();
        let case = &cases[0];
        let path = dir
            .path()
            .join(case["file"].as_str().unwrap())
            .canonicalize()
            .unwrap();
        let original = fs::read(&path).unwrap();
        let root = dir.path().join("private").join("artifacts");
        let cancel = AtomicBool::new(false);
        let mut workspace = Workspace {
            artifact_root: Some(root.clone()),
            ..Default::default()
        };
        let opened = selection(
            workspace
                .execute(Request::Open(path.clone()), &cancel)
                .unwrap(),
        );
        let managed = selection(
            workspace
                .execute(
                    Request::ManagedClub {
                        id: opened.id,
                        uid: Some(case["club"].as_i64().unwrap() as i32),
                    },
                    &cancel,
                )
                .unwrap(),
        );
        let id = managed.id;
        for (kind, item) in case["archives"].as_object().unwrap() {
            let request: WorkbenchRequest = serde_json::from_value(serde_json::json!({
                "kind":kind,"active":case["active"],"plan":case["plan"],
            }))
            .unwrap();
            let archive_path = dir.path().join(format!("browser-{kind}.json"));
            let archive = item["archive"].as_str().unwrap();
            fs::write(&archive_path, archive).unwrap();
            let mut library = |action| {
                let Response::Workbench(view) = workspace
                    .execute(
                        Request::Workbench {
                            id: id.clone(),
                            request: request.clone(),
                            action,
                        },
                        &cancel,
                    )
                    .unwrap()
                else {
                    panic!("workbench expected")
                };
                view
            };
            let empty = library(WorkbenchAction::Read);
            assert!(empty.records.is_empty());
            let preview = || WorkbenchAction::ReviewArchive {
                revision: empty.snapshot.revision().into(),
                expected: None,
                path: archive_path.clone(),
            };
            let reviewed = library(preview());
            assert_eq!(reviewed.snapshot.token(), None);
            let review = reviewed.archive_review.unwrap();
            assert_eq!(review.legacy_skipped(), Some(1));
            assert_eq!(review.added().len(), 1);
            drop(review);
            assert!(library(WorkbenchAction::Read).records.is_empty());
            let review = library(preview()).archive_review.unwrap();
            let restored = library(WorkbenchAction::ConfirmArchive(review));
            assert!(restored.imported && restored.archive_review.is_none());
            assert_eq!(restored.records.len(), 1);
            assert_eq!(
                restored.records[0].id,
                item["record"]["id"].as_str().unwrap()
            );
            assert_eq!(
                restored.records[0].value.clone().into_json().unwrap(),
                item["record"]["value"]
            );
            assert!(restored.records[0].current);
            if request.kind == WorkbenchKind::Review {
                let summary = restored.summary.as_ref().unwrap();
                assert_eq!(summary.scored, 1);
                assert_eq!(summary.wins, 1);
            }
            let duplicate = library(WorkbenchAction::ReviewArchive {
                revision: restored.snapshot.revision().into(),
                expected: restored.snapshot.token().map(str::to_owned),
                path: archive_path.clone(),
            })
            .archive_review
            .unwrap();
            assert_eq!(duplicate.legacy_skipped(), Some(1));
            assert_eq!(duplicate.duplicates(), 1);
            assert!(duplicate.added().is_empty());
            assert_eq!(fs::read_to_string(&archive_path).unwrap(), archive);
        }
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(!workspace.session.has_pending_drafts());
    }

    #[test]
    fn native_matchday_and_typed_workbench_preserve_original_and_scope() {
        use managerhub_domain::{club_strategy::ContinuityCriteria, matchday::Strategy};
        use managerhub_save_session::{
            ManualMatchReview, MatchdayData, MatchdayPlanKey, WorkbenchKind, WorkbenchRequest,
            WorkbenchValue,
        };
        use std::{fs, process::Command};
        let dir = tempfile::tempdir().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert!(
            Command::new("node")
                .current_dir(root)
                .arg("tests/native/generate-fixtures.mjs")
                .arg(dir.path())
                .status()
                .unwrap()
                .success()
        );
        let path = dir
            .path()
            .join("matchday-boundaries.fm")
            .canonicalize()
            .unwrap();
        let original = fs::read(&path).unwrap();
        let cancel = AtomicBool::new(false);
        let mut workspace = Workspace {
            artifact_root: Some(dir.path().join("private").join("artifacts")),
            ..Default::default()
        };
        let opened = selection(
            workspace
                .execute(Request::Open(path.clone()), &cancel)
                .unwrap(),
        );
        let managed = selection(
            workspace
                .execute(
                    Request::ManagedClub {
                        id: opened.id,
                        uid: Some(9030),
                    },
                    &cancel,
                )
                .unwrap(),
        );
        let id = managed.id;
        let mut plan = default_squad_plans()[0].clone();
        let player = workspace.session.scout_player_id(&id, 50000).unwrap();
        plan.locked_slots.insert("gk".into(), player.clone());
        let mut run = |request: MatchdayRequest| {
            let Response::Matchday(result) = workspace.execute(
                Request::Matchday {
                    id: id.clone(),
                    request,
                },
                &cancel,
            )?
            else {
                panic!("matchday result expected")
            };
            assert_eq!(result.id(), id);
            Ok::<_, SessionError>(result)
        };
        let leadership = run(MatchdayRequest::Leadership { plan: plan.clone() }).unwrap();
        let MatchdayData::Leadership(Some(leadership)) = leadership.data() else {
            panic!("complete XI expected")
        };
        assert_eq!(leadership.rows.len(), 11);
        let captain = leadership.candidates.first().unwrap().id.clone();
        let reserves = run(MatchdayRequest::Reserves { plan: plan.clone() }).unwrap();
        let MatchdayData::Reserves(Some(depth)) = reserves.data() else {
            panic!("complete XI expected");
        };
        assert_eq!(depth.rows.len(), 11);
        assert!(
            depth.simultaneous_slots <= depth.covered_slots
                && depth.simultaneous_slots <= depth.distinct_scored
        );
        let starters: std::collections::BTreeSet<_> =
            leadership.rows.iter().map(|row| row.id.as_str()).collect();
        assert!(
            depth
                .rows
                .iter()
                .flat_map(|row| &row.candidates)
                .all(|row| !starters.contains(row.player_id.as_str()))
        );

        let reserve_id = depth.rows[0].candidates[0].player_id.clone();
        let trial = run(MatchdayRequest::ReserveTrial {
            plan: plan.clone(),
            slot_id: "gk".into(),
            reserve_id: reserve_id.clone(),
        })
        .unwrap();
        assert!(
            matches!(trial.data(), MatchdayData::ReserveTrial(Some(report)) if report.solution.complete && report.comparison.changed_slots == Some(1) && report.incoming[0].player_id == reserve_id && report.released_pins == ["gk"])
        );
        assert!(matches!(
            run(MatchdayRequest::ReserveTrial {
                plan: plan.clone(),
                slot_id: "gk".into(),
                reserve_id: player.clone()
            }),
            Err(SessionError::InvalidQuery)
        ));

        let contingency = run(MatchdayRequest::Contingency {
            plan: plan.clone(),
            absent_ids: vec![player.clone()],
            strategy: Strategy::PreserveSlots,
        })
        .unwrap();
        assert!(
            matches!(contingency.data(),MatchdayData::Contingency(Some(report)) if report.solution.complete && report.released_pins==["gk"] && report.comparison.changed_slots==Some(1))
        );
        assert!(matches!(
            run(MatchdayRequest::Contingency {
                plan: plan.clone(),
                absent_ids: vec![player.clone(), player.clone()],
                strategy: Strategy::Reorganize
            }),
            Err(SessionError::InvalidQuery)
        ));
        let training = run(MatchdayRequest::Training {
            plan: plan.clone(),
            benchmark: 20,
        })
        .unwrap();
        assert!(matches!(
            training.request(),
            MatchdayRequest::Training { benchmark: 20, .. }
        ));
        assert!(
            matches!(training.data(),MatchdayData::Training(Some(report)) if report.rows.len()==11 && report.benchmark==20)
        );
        assert!(matches!(
            run(MatchdayRequest::Training {
                plan: plan.clone(),
                benchmark: 21
            }),
            Err(SessionError::InvalidQuery)
        ));
        assert!(
            matches!(run(MatchdayRequest::Review{plan:plan.clone(),active:MatchdayPlanKey::B}).unwrap().data(),MatchdayData::Review(Some(r)) if r.plan==MatchdayPlanKey::B && r.intended_lineup.len()==11 && r.verification=="provisional")
        );
        let opponent = run(MatchdayRequest::Opponent {
            uid: 9029,
            formation: plan.formation,
        })
        .unwrap();
        let MatchdayData::Opponent(report) = opponent.data() else {
            panic!("opponent expected")
        };
        assert!(report.solution.complete);
        let query = report.club.full_name.clone();
        let matchups = run(MatchdayRequest::OpponentMatchups {
            uid: 9029,
            formation: plan.formation,
            plan: plan.clone(),
            active: MatchdayPlanKey::B,
        })
        .unwrap();
        assert!(
            matches!(matchups.data(),MatchdayData::OpponentMatchups(result) if result.active==MatchdayPlanKey::B && result.own.complete && result.opposition.solution.complete && result.lanes.as_ref().is_some_and(|lanes| lanes.len()==7))
        );
        let trial = run(MatchdayRequest::OpponentTrial {
            uid: 9029,
            formation: plan.formation,
            plan: plan.clone(),
            active: MatchdayPlanKey::B,
            priority: managerhub_domain::opposition::Priority {
                lane: managerhub_domain::opposition::Lane::OwnLeftAttack,
                attribute: "pace".into(),
            },
        })
        .unwrap();
        assert!(matches!(trial.data(), MatchdayData::OpponentTrial(result)
            if result.baseline.active == MatchdayPlanKey::B
            && result.trial.as_ref().is_some_and(|t| t.alternative.complete
                && t.alternative.lineup.iter().any(|a| a.slot.id == "gk" && a.player_id == player))));
        let incomplete = run(MatchdayRequest::OpponentMatchups {
            uid: 9028,
            formation: plan.formation,
            plan: plan.clone(),
            active: MatchdayPlanKey::A,
        })
        .unwrap();
        assert!(
            matches!(incomplete.data(),MatchdayData::OpponentMatchups(result) if result.own.complete && !result.opposition.solution.complete && result.lanes.is_none())
        );
        assert!(matches!(
            run(MatchdayRequest::OpponentMatchups {
                uid: 9030,
                formation: plan.formation,
                plan: plan.clone(),
                active: MatchdayPlanKey::A,
            }),
            Err(SessionError::InvalidQuery)
        ));
        assert!(
            matches!(run(MatchdayRequest::OpponentSearch{query}).unwrap().data(),MatchdayData::OpponentSearch(rows) if rows.iter().any(|r|r.uid==9029) && rows.iter().all(|r|r.uid!=9030))
        );
        assert!(matches!(
            run(MatchdayRequest::Opponent {
                uid: 9030,
                formation: plan.formation
            }),
            Err(SessionError::InvalidQuery)
        ));
        assert!(
            matches!(run(MatchdayRequest::Briefing{plan:plan.clone(),active:MatchdayPlanKey::A,scenario:TacticalScenario::new(plan.formation)}).unwrap().data(),MatchdayData::Briefing(report) if report.cautions.is_some())
        );
        let review = ManualMatchReview {
            opponent: " Harbor City ".into(),
            match_date: "2013-02-03".into(),
            goals_for: Some(1),
            goals_against: Some(0),
            shots_for: None,
            shots_against: None,
            possession: None,
            intention: " build up ".into(),
            observation: " đánh giá ".into(),
            next_adjustment: String::new(),
        };
        assert!(
            ManualMatchReview {
                goals_against: None,
                ..review.clone()
            }
            .normalize()
            .is_none()
        );
        assert!(
            ManualMatchReview {
                match_date: "2013-02-30".into(),
                ..review.clone()
            }
            .normalize()
            .is_none()
        );
        assert!(
            ManualMatchReview {
                possession: Some(101),
                ..review.clone()
            }
            .normalize()
            .is_none()
        );
        let review = review.normalize().unwrap();
        assert_eq!(review.opponent, "Harbor City");
        assert_eq!(review.observation, "đánh giá");
        let MatchdayData::OpponentTrial(report) = trial.data() else {
            panic!("trial expected")
        };
        let opposition =
            managerhub_save_session::OpponentTrialAssumption::from_report(report).unwrap();
        let values = [
            WorkbenchValue::Opposition(opposition),
            WorkbenchValue::Contingency {
                absent_ids: vec![player],
                strategy: Strategy::PreserveSlots,
            },
            WorkbenchValue::Leadership {
                captain_id: captain,
                vice_id: String::new(),
            },
            WorkbenchValue::Training(17),
            WorkbenchValue::Continuity(ContinuityCriteria {
                years: 3,
                max_age: 34,
                maximum_weekly_wage_gbp: None,
                minimum_average_fit: 70,
            }),
            WorkbenchValue::Review(review),
        ];
        let mut library = |request: &WorkbenchRequest, action| {
            let Response::Workbench(view) = workspace.execute(
                Request::Workbench {
                    id: id.clone(),
                    request: request.clone(),
                    action,
                },
                &cancel,
            )?
            else {
                panic!("workbench expected")
            };
            assert_eq!(view.snapshot.id(), id);
            assert_eq!(view.request.kind, request.kind);
            assert_eq!(view.request.active, request.active);
            Ok::<_, SessionError>(view)
        };
        for value in values {
            let request = WorkbenchRequest {
                kind: value.kind(),
                active: MatchdayPlanKey::A,
                plan: plan.clone(),
            };
            let empty = library(&request, WorkbenchAction::Read).unwrap();
            assert!(empty.records.is_empty());
            assert_eq!(
                empty.summary.is_some(),
                request.kind == WorkbenchKind::Review
            );
            let expected_json = value.clone().into_json().unwrap();
            let saved = library(
                &request,
                WorkbenchAction::Save {
                    revision: empty.snapshot.revision().into(),
                    expected: None,
                    value: value.clone(),
                },
            )
            .unwrap();
            assert_eq!(saved.records.len(), 1);
            let record = &saved.records[0];
            if let Some(summary) = &saved.summary {
                assert_eq!(
                    (
                        summary.scored,
                        summary.wins,
                        summary.goals_for,
                        summary.goals_against
                    ),
                    (1, 1, Some(1), Some(0))
                );
            }
            assert!(record.current);
            assert!(record.saved_at.ends_with('Z'));
            assert_eq!(record.value.clone().into_json().unwrap(), expected_json);
            assert!(matches!(
                library(
                    &request,
                    WorkbenchAction::Save {
                        revision: empty.snapshot.revision().into(),
                        expected: None,
                        value
                    }
                ),
                Err(SessionError::StorageConflict)
            ));
            let reread = library(&request, WorkbenchAction::Read).unwrap();
            assert_eq!(reread.records[0].id, record.id);
            let mut different = request.clone();
            different.plan.locked_slots.clear();
            let older = library(&different, WorkbenchAction::Read).unwrap();
            if let Some(summary) = &older.summary {
                assert_eq!(summary.scored, 1);
            }
            assert_eq!(older.records.len(), 1);
            assert!(!older.records[0].current);
            // The same explicit, bounded file flow must work for every kind.
            let archive = dir.path().join(format!("{:?}-archive.json", request.kind));
            let export = || WorkbenchAction::ExportArchive {
                revision: saved.snapshot.revision().into(),
                expected: saved.snapshot.token().unwrap().into(),
                path: archive.clone(),
            };
            let exported = library(&request, export()).unwrap();
            assert!(exported.exported);
            assert_eq!(exported.snapshot.token(), saved.snapshot.token());
            let bytes = fs::read(&archive).unwrap();
            assert!(matches!(
                library(&request, export()),
                Err(SessionError::StorageConflict)
            ));
            assert_eq!(fs::read(&archive).unwrap(), bytes);
            let removal = WorkbenchAction::Remove {
                revision: saved.snapshot.revision().into(),
                expected: saved.snapshot.token().map(str::to_owned),
                record_id: record.id.clone(),
            };
            let removed = library(&request, removal).unwrap();
            assert!(removed.records.is_empty());
            let preview = || WorkbenchAction::ReviewArchive {
                revision: removed.snapshot.revision().into(),
                expected: removed.snapshot.token().map(str::to_owned),
                path: archive.clone(),
            };
            let reviewed = library(&request, preview()).unwrap();
            assert_eq!(reviewed.snapshot.token(), removed.snapshot.token());
            let review = reviewed.archive_review.unwrap();
            assert_eq!(review.added().len(), 1);
            assert!(review.added()[0].current);
            assert_eq!(
                review.added()[0].value.clone().into_json().unwrap(),
                expected_json
            );
            assert_eq!(review.duplicates(), 0);
            drop(review);
            assert!(
                library(&request, WorkbenchAction::Read)
                    .unwrap()
                    .records
                    .is_empty()
            );
            let review = library(&request, preview())
                .unwrap()
                .archive_review
                .unwrap();
            let restored = library(&request, WorkbenchAction::ConfirmArchive(review)).unwrap();
            assert!(restored.imported);
            assert_eq!(restored.snapshot.token(), saved.snapshot.token());
            assert_eq!(restored.records[0].id, record.id);
            if let Some(summary) = &restored.summary {
                assert_eq!(summary.scored, 1);
                assert_eq!(summary.wins, 1);
            }
        }
        let opposition_request = WorkbenchRequest {
            kind: WorkbenchKind::Opposition,
            active: MatchdayPlanKey::B,
            plan: plan.clone(),
        };
        let empty = library(&opposition_request, WorkbenchAction::Read).unwrap();
        let saved = library(
            &opposition_request,
            WorkbenchAction::Save {
                revision: empty.snapshot.revision().into(),
                expected: None,
                value: WorkbenchValue::Opposition(
                    managerhub_save_session::OpponentTrialAssumption::from_report(report).unwrap(),
                ),
            },
        )
        .unwrap();
        let mut second_scenario =
            managerhub_save_session::OpponentTrialAssumption::from_report(report).unwrap();
        second_scenario.priority.attribute = "acceleration".into();
        let second = library(
            &opposition_request,
            WorkbenchAction::Save {
                revision: saved.snapshot.revision().into(),
                expected: saved.snapshot.token().map(str::to_owned),
                value: WorkbenchValue::Opposition(second_scenario),
            },
        )
        .unwrap();
        let request = WorkbenchRequest {
            kind: WorkbenchKind::Training,
            active: MatchdayPlanKey::B,
            plan,
        };
        let empty = library(&request, WorkbenchAction::Read).unwrap();
        assert!(matches!(
            library(
                &request,
                WorkbenchAction::Save {
                    revision: empty.snapshot.revision().into(),
                    expected: None,
                    value: WorkbenchValue::Leadership {
                        captain_id: String::new(),
                        vice_id: String::new()
                    }
                }
            ),
            Err(SessionError::InvalidQuery)
        ));
        let archive = dir.path().join("opposition-trials.json");
        let export_action = |path| WorkbenchAction::ExportArchive {
            revision: second.snapshot.revision().into(),
            expected: second.snapshot.token().unwrap().into(),
            path,
        };
        let exported = library(&opposition_request, export_action(archive.clone())).unwrap();
        assert!(exported.exported);
        assert_eq!(exported.snapshot.token(), second.snapshot.token());
        assert!(archive.is_file());
        let archive_before = fs::read(&archive).unwrap();
        assert!(matches!(
            library(&opposition_request, export_action(archive.clone())),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            library(
                &opposition_request,
                export_action(dir.path().join("private").join("bad.json"))
            ),
            Err(SessionError::InvalidPath)
        ));
        assert_eq!(fs::read(&archive).unwrap(), archive_before);
        let removed = library(
            &opposition_request,
            WorkbenchAction::Remove {
                revision: second.snapshot.revision().into(),
                expected: second.snapshot.token().map(str::to_owned),
                record_id: saved.records[0].id.clone(),
            },
        )
        .unwrap();
        assert_eq!(removed.records.len(), 1);
        let preview_action = || WorkbenchAction::ReviewArchive {
            revision: removed.snapshot.revision().into(),
            expected: removed.snapshot.token().map(str::to_owned),
            path: archive.clone(),
        };
        let mut reviewed = library(&opposition_request, preview_action()).unwrap();
        assert_eq!(reviewed.snapshot.token(), removed.snapshot.token());
        let preview = reviewed.archive_review.take().unwrap();
        assert_eq!(preview.added().len(), 1);
        assert_eq!(preview.duplicates(), 1);
        drop(preview);
        assert_eq!(
            library(&opposition_request, WorkbenchAction::Read)
                .unwrap()
                .snapshot
                .token(),
            removed.snapshot.token()
        );
        let preview = library(&opposition_request, preview_action())
            .unwrap()
            .archive_review
            .unwrap();
        let imported = library(
            &opposition_request,
            WorkbenchAction::ConfirmArchive(preview),
        )
        .unwrap();
        assert!(imported.imported);
        assert!(imported.archive_review.is_none());
        assert_eq!(imported.snapshot.token(), second.snapshot.token());
        assert_eq!(imported.records.len(), 2);
        let second = imported;
        let Response::OpponentComparison(comparison) = workspace
            .execute(
                Request::CompareOpponentTrials {
                    id: id.clone(),
                    request: opposition_request.clone(),
                    revision: second.snapshot.revision().into(),
                    expected: second.snapshot.token().unwrap().into(),
                    record_ids: vec![
                        saved.records[0].id.clone(),
                        second
                            .records
                            .iter()
                            .find(|r| r.id != saved.records[0].id)
                            .unwrap()
                            .id
                            .clone(),
                    ],
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("comparison expected")
        };
        assert_eq!(comparison.id(), id);
        assert_eq!(comparison.baseline.active, MatchdayPlanKey::B);
        assert_eq!(comparison.trials.len(), 2);
        assert_eq!(comparison.trials[0].scenario.priority.attribute, "pace");
        assert_eq!(
            comparison.trials[1].scenario.priority.attribute,
            "acceleration"
        );
        let restore_request = Request::RestoreOpponentTrial {
            id: id.clone(),
            request: opposition_request,
            revision: second.snapshot.revision().into(),
            expected: second.snapshot.token().unwrap().into(),
            record_id: saved.records[0].id.clone(),
        };
        let Response::Matchday(restored) = workspace.execute(restore_request, &cancel).unwrap()
        else {
            panic!("restored trial expected")
        };
        assert_eq!(
            serde_json::to_value(restored.data()).unwrap(),
            serde_json::to_value(trial.data()).unwrap()
        );
        let MatchdayRequest::OpponentTrial { plan, active, .. } = restored.request() else {
            panic!("trial request expected")
        };
        assert_eq!(*active, MatchdayPlanKey::B);
        let before = [default_squad_plans()[1].clone(), plan.clone()];
        let expected = restored.opponent_trial_adoption().unwrap();
        let Response::OpponentTrialAdopted {
            index,
            previous,
            plans,
            result,
        } = workspace
            .execute(
                Request::AdoptOpponentTrial {
                    preview: Box::new(expected),
                    plans: Box::new(before.clone()),
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("adopted trial response expected");
        };
        assert_eq!(index, 1);
        assert_eq!(*previous, before[1]);
        assert_eq!(plans[0], before[0]);
        assert_eq!(plans[1].locked_slots.len(), 11);
        let MatchdayData::OpponentTrial(report) = restored.data() else {
            panic!("trial expected")
        };
        let alternate = &report.trial.as_ref().unwrap().alternative;
        assert!(result.solutions()[1].complete);
        assert!(
            alternate
                .lineup
                .iter()
                .all(|a| plans[1].locked_slots.get(&a.slot.id) == Some(&a.player_id))
        );
        // The explicit working-plan undo follows the same normal squad route.
        let Response::Squad {
            plans: undone,
            result,
        } = workspace
            .execute(
                Request::Squad {
                    id: id.clone(),
                    plans: Box::new([plans[0].clone(), *previous]),
                },
                &cancel,
            )
            .unwrap()
        else {
            panic!("squad response expected")
        };
        assert_eq!(*undone, before);
        assert_eq!(
            serde_json::to_value(&result.solutions()[1]).unwrap(),
            serde_json::to_value(&report.baseline.own).unwrap()
        );

        assert!(!workspace.session.has_pending_drafts());
        assert_eq!(fs::read(&path).unwrap(), original);
    }

    #[test]
    fn native_report_exports_are_revision_bound_add_only_and_mode_safe() {
        use managerhub_domain::roles::RoleTarget;
        use managerhub_save_session::{ManualMatchReview, MatchdayPlanKey, ReportRequest};
        use std::{fs, process::Command};
        let dir = tempfile::tempdir().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert!(
            Command::new("node")
                .current_dir(root)
                .arg("tests/native/generate-fixtures.mjs")
                .arg(dir.path())
                .status()
                .unwrap()
                .success()
        );
        let path = dir
            .path()
            .join("matchday-boundaries.fm")
            .canonicalize()
            .unwrap();
        let original = fs::read(&path).unwrap();
        let private = dir.path().join("private");
        fs::create_dir(&private).unwrap();
        let cancel = AtomicBool::new(false);
        let mut workspace = Workspace {
            artifact_root: Some(private.join("artifacts")),
            ..Default::default()
        };
        let opened = selection(
            workspace
                .execute(Request::Open(path.clone()), &cancel)
                .unwrap(),
        );
        let selected = selection(
            workspace
                .execute(
                    Request::ManagedClub {
                        id: opened.id,
                        uid: Some(9030),
                    },
                    &cancel,
                )
                .unwrap(),
        );
        let id = selected.id;
        let player = workspace.session.scout_player_id(&id, 50000).unwrap();
        let mut plan = default_squad_plans()[0].clone();
        plan.locked_slots.insert("gk".into(), player.clone());
        let scenario = TacticalScenario::new(plan.formation);
        let development = Scenario {
            target: RoleTarget::new("MC", "central-midfielder", "support").unwrap(),
            benchmark: 16,
            overrides: Default::default(),
            locked: vec![],
        };
        let observations = ManualMatchReview {
            opponent: "=1+1".into(),
            match_date: "2013-02-03".into(),
            goals_for: Some(2),
            goals_against: Some(0),
            shots_for: None,
            shots_against: None,
            possession: None,
            intention: "tiến công".into(),
            observation: r#"@note "Việt""#.into(),
            next_adjustment: String::new(),
        };
        let cases = [
            (
                ReportRequest::Squad {
                    plans: Box::new([plan.clone(), default_squad_plans()[1].clone()]),
                },
                22,
            ),
            (
                ReportRequest::Tactical {
                    plan: plan.clone(),
                    active: MatchdayPlanKey::A,
                    scenario: scenario.clone(),
                },
                0,
            ),
            (
                ReportRequest::Scout {
                    ids: vec![player.clone()],
                },
                1,
            ),
            (
                ReportRequest::Development {
                    uid: 50000,
                    scenarios: Box::new([development.clone(), development.clone()]),
                },
                0,
            ),
            (
                ReportRequest::Briefing {
                    plan: plan.clone(),
                    active: MatchdayPlanKey::B,
                    scenario: scenario.clone(),
                },
                12,
            ),
            (
                ReportRequest::Review {
                    plan: plan.clone(),
                    active: MatchdayPlanKey::A,
                    observation: observations.clone(),
                },
                19,
            ),
        ];
        for (request, expected_rows) in &cases {
            let out = dir.path().join(request.filename("test.fm"));
            let expected = workspace.session.report(&id, request.clone()).unwrap();
            assert!(expected.rows > 0 && (*expected_rows == 0 || expected.rows == *expected_rows));
            let Response::ReportExported { rows } = workspace
                .execute(
                    Request::ExportReport {
                        id: id.clone(),
                        request: Box::new(request.clone()),
                        path: out.clone(),
                    },
                    &cancel,
                )
                .unwrap()
            else {
                panic!("export expected")
            };
            assert_eq!(rows, expected.rows);
            let bytes = fs::read(&out).unwrap();
            assert_eq!(bytes, expected.csv.as_bytes());
            assert!(bytes.starts_with(&[0xef, 0xbb, 0xbf]));
            let header = expected.csv.lines().next().unwrap();
            assert!(!header.contains("CA value") && !header.contains("PA value"));
            assert!(matches!(
                workspace.execute(
                    Request::ExportReport {
                        id: id.clone(),
                        request: Box::new(request.clone()),
                        path: out.clone()
                    },
                    &cancel
                ),
                Err(SessionError::StorageConflict)
            ));
            assert_eq!(fs::read(out).unwrap(), bytes);
        }
        let review = workspace.session.report(&id, cases[5].0.clone()).unwrap();
        assert!(review.csv.contains(r#""'=1+1""#) && review.csv.contains(r#""'@note ""Việt""""#));
        assert!(
            review
                .csv
                .contains("Manual user observation; not verified match data")
        );
        let tactical = workspace.session.report(&id, cases[1].0.clone()).unwrap();
        assert!(tactical.csv.contains("manager-authored pitch grid 1..19"));
        assert!(matches!(
            workspace.execute(
                Request::ExportReport {
                    id: id.clone(),
                    request: Box::new(cases[0].0.clone()),
                    path: path.clone()
                },
                &cancel
            ),
            Err(SessionError::InvalidPath)
        ));
        let private_file = private.join("blocked.csv");
        assert!(matches!(
            workspace.execute(
                Request::ExportReport {
                    id: id.clone(),
                    request: Box::new(cases[0].0.clone()),
                    path: private_file.clone()
                },
                &cancel
            ),
            Err(SessionError::InvalidPath)
        ));
        assert!(!private_file.exists());
        let forged = dir.path().join("forged.csv");
        assert!(matches!(
            workspace.execute(
                Request::ExportReport {
                    id: id.clone(),
                    request: Box::new(ReportRequest::Scout {
                        ids: vec!["forged:50000".into()]
                    }),
                    path: forged.clone()
                },
                &cancel
            ),
            Err(SessionError::InvalidQuery)
        ));
        assert!(!forged.exists());
        let selected = selection(
            workspace
                .execute(
                    Request::Mode {
                        id: id.clone(),
                        mode: ReadMode::Editor,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        let editor = workspace
            .session
            .report(&selected.id, cases[3].0.clone())
            .unwrap();
        assert!(editor.csv.lines().next().unwrap().contains("CA value"));
        let stale = dir.path().join("stale.csv");
        assert!(matches!(
            workspace.execute(
                Request::ExportReport {
                    id,
                    request: Box::new(cases[0].0.clone()),
                    path: stale.clone()
                },
                &cancel
            ),
            Err(SessionError::StaleSelection)
        ));
        assert!(!stale.exists());
        assert_eq!(fs::read(path).unwrap(), original);
    }

    #[test]
    fn historical_comparison_requires_explicit_current_pair() {
        use HistoricalAction as A;
        use managerhub_save_session::historical_library::{self as history, Mode};
        let dir = tempfile::tempdir().unwrap();
        assert!(
            std::process::Command::new("node")
                .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .arg("tests/native/generate-historical-library-fixtures.mjs")
                .arg(dir.path())
                .status()
                .unwrap()
                .success()
        );
        let private = dir.path().join("private");
        let store = private.join("historical-library-v1");
        let cancel = AtomicBool::new(false);
        let mut w = Workspace {
            artifact_root: Some(private.join("artifacts-v1")),
            ..Default::default()
        };
        let run = |w: &mut Workspace, a| -> Result<Box<HistoricalView>, SessionError> {
            match w.execute(Request::HistoricalLibrary(a), &cancel)? {
                Response::HistoricalLibrary(v) => Ok(v),
                _ => panic!("expected history"),
            }
        };
        for (mode, label) in [(Mode::Realism, "realism"), (Mode::Editor, "editor")] {
            let v = run(&mut w, A::Read(mode)).unwrap();
            run(
                &mut w,
                A::Initialize {
                    expected: v.snapshot.token,
                },
            )
            .unwrap();
            for suffix in ["archive", "second-archive"] {
                let v = run(
                    &mut w,
                    A::ReviewImport {
                        mode,
                        path: dir.path().join(format!("{label}-{suffix}.json")),
                    },
                )
                .unwrap();
                run(
                    &mut w,
                    A::ConfirmImport {
                        expected: v.snapshot.token,
                    },
                )
                .unwrap();
            }
        }
        let first = "snapshot-test".to_string();
        let second = "snapshot-second".to_string();
        let v = run(&mut w, A::Read(Mode::Editor)).unwrap();
        let t = v.snapshot.token;
        let begin = || A::BeginComparison {
            id: first.clone(),
            uid: 42,
            expected: t.clone(),
        };
        let pick = |id: String| A::PickComparison {
            id,
            expected: t.clone(),
        };
        let confirm = |uid| A::ConfirmComparison {
            first: (first.clone(), 42),
            second: (second.clone(), uid),
            expected: t.clone(),
        };
        run(
            &mut w,
            A::Open {
                id: first.clone(),
                expected: t.clone(),
            },
        )
        .unwrap();
        assert!(run(&mut w, begin()).is_err());
        run(
            &mut w,
            A::Inspect {
                id: first.clone(),
                uid: 42,
            },
        )
        .unwrap();
        let v = run(&mut w, begin()).unwrap();
        assert!(
            v.page.is_none()
                && v.detail.is_none()
                && v.comparison.as_ref().unwrap().second.is_none()
        );
        assert!(run(&mut w, pick(first.clone())).is_err());
        assert!(run(&mut w, confirm(43)).is_err());
        let v = run(&mut w, pick(second.clone())).unwrap();
        assert!(v.detail.is_none());
        assert!(v.comparison.as_ref().unwrap().second.is_none());
        assert_eq!(v.page.unwrap().summary.id, second);
        let v = run(
            &mut w,
            A::Inspect {
                id: second.clone(),
                uid: 43,
            },
        )
        .unwrap();
        let pair = v.comparison.as_ref().unwrap();
        assert_eq!(pair.first.player().row.native_id, 42);
        assert_eq!(pair.second.as_ref().unwrap().player().row.native_id, 43);
        assert!(pair.result.is_none());
        assert!(run(&mut w, confirm(42)).is_err());
        let v = run(&mut w, confirm(43)).unwrap();
        assert_eq!(
            v.comparison
                .unwrap()
                .result
                .unwrap()
                .attributes
                .iter()
                .find(|r| r.key == "passing")
                .unwrap()
                .difference,
            Some(3)
        );
        let v = run(
            &mut w,
            A::Browse {
                id: second.clone(),
                query: "42".into(),
                offset: 0,
            },
        )
        .unwrap();
        assert!(v.comparison.unwrap().result.is_none());
        assert!(run(&mut w, confirm(43)).is_err());
        run(
            &mut w,
            A::Inspect {
                id: second.clone(),
                uid: 42,
            },
        )
        .unwrap();
        let v = run(&mut w, confirm(42)).unwrap();
        assert!(v.comparison.unwrap().result.is_some());
        let v = run(&mut w, A::CloseSnapshot).unwrap();
        assert!(v.page.is_none() && v.comparison.unwrap().second.is_none());
        run(&mut w, pick(second.clone())).unwrap();
        run(
            &mut w,
            A::Inspect {
                id: second.clone(),
                uid: 43,
            },
        )
        .unwrap();
        let v = run(&mut w, A::CancelComparison).unwrap();
        assert!(v.comparison.is_none() && v.page.is_none() && v.detail.is_none());
        assert!(run(&mut w, confirm(43)).is_err());
        run(
            &mut w,
            A::Open {
                id: first.clone(),
                expected: t.clone(),
            },
        )
        .unwrap();
        run(
            &mut w,
            A::Inspect {
                id: first.clone(),
                uid: 42,
            },
        )
        .unwrap();
        run(&mut w, begin()).unwrap();
        run(&mut w, pick(second.clone())).unwrap();
        run(
            &mut w,
            A::Inspect {
                id: second.clone(),
                uid: 43,
            },
        )
        .unwrap();
        // An independent catalogue mutation invalidates the compact pair.
        history::remove(&store, &t, Mode::Realism, &second).unwrap();
        assert!(run(&mut w, confirm(43)).is_err());
        let v = run(&mut w, A::Read(Mode::Realism)).unwrap();
        assert!(v.comparison.is_none() && v.detail.is_none());
        assert!(run(&mut w, pick(first)).is_err());
    }

    #[test]
    fn historical_snapshots_adapter_is_mode_scoped_and_portable() {
        use HistoricalAction as Action;
        use managerhub_save_session::historical_library::{self as history, Mode};
        use std::{fs, process::Command};
        let dir = tempfile::tempdir().unwrap();
        assert!(
            Command::new("node")
                .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .arg("tests/native/generate-historical-library-fixtures.mjs")
                .arg(dir.path())
                .status()
                .unwrap()
                .success()
        );
        let private = dir.path().join("private");
        let cancel = AtomicBool::new(false);
        let mut workspace = Workspace {
            artifact_root: Some(private.join("artifacts-v1")),
            ..Default::default()
        };
        let run = |w: &mut Workspace, action| -> Result<Box<HistoricalView>, SessionError> {
            let Response::HistoricalLibrary(view) =
                w.execute(Request::HistoricalLibrary(action), &cancel)?
            else {
                panic!("expected history");
            };
            Ok(view)
        };
        let first = run(&mut workspace, Action::Read(Mode::Realism)).unwrap();
        assert!(!first.snapshot.initialized && !first.exported);
        let r = dir.path().join("realism-archive.json");
        let e = dir.path().join("editor-archive.json");
        assert!(
            run(
                &mut workspace,
                Action::ReviewImport {
                    mode: Mode::Realism,
                    path: r.clone()
                }
            )
            .is_err()
        );
        let initialized = run(
            &mut workspace,
            Action::Initialize {
                expected: first.snapshot.token,
            },
        )
        .unwrap();
        assert!(initialized.snapshot.initialized);
        let preview = run(
            &mut workspace,
            Action::ReviewImport {
                mode: Mode::Realism,
                path: r.clone(),
            },
        )
        .unwrap();
        assert_eq!(preview.review.as_ref().unwrap().player_count, 2);
        assert!(preview.snapshot.items.is_empty());
        let cancelled = run(&mut workspace, Action::CancelImport).unwrap();
        assert!(cancelled.review.is_none() && cancelled.snapshot.items.is_empty());
        assert!(
            run(
                &mut workspace,
                Action::ConfirmImport {
                    expected: cancelled.snapshot.token
                }
            )
            .is_err()
        );
        let preview = run(
            &mut workspace,
            Action::ReviewImport {
                mode: Mode::Realism,
                path: r.clone(),
            },
        )
        .unwrap();
        let restored = run(
            &mut workspace,
            Action::ConfirmImport {
                expected: preview.snapshot.token,
            },
        )
        .unwrap();
        let id = restored.snapshot.items[0].id.clone();
        let expected = restored.snapshot.token;
        assert!(
            run(
                &mut workspace,
                Action::ReviewImport {
                    mode: Mode::Realism,
                    path: r.clone()
                }
            )
            .is_err()
        );
        assert_eq!(
            run(
                &mut workspace,
                Action::Open {
                    id: id.clone(),
                    expected: expected.clone()
                }
            )
            .unwrap()
            .page
            .unwrap()
            .total,
            2
        );
        assert_eq!(
            run(
                &mut workspace,
                Action::Browse {
                    id: id.clone(),
                    query: "43".into(),
                    offset: 0
                }
            )
            .unwrap()
            .page
            .unwrap()
            .rows[0]
                .native_id,
            43
        );
        assert_eq!(
            run(
                &mut workspace,
                Action::Inspect {
                    id: id.clone(),
                    uid: 43
                }
            )
            .unwrap()
            .detail
            .unwrap()
            .attributes["passing"],
            None
        );
        assert!(
            run(&mut workspace, Action::CloseSnapshot)
                .unwrap()
                .page
                .is_none()
        );
        let out = dir.path().join("export.json");
        assert!(
            run(
                &mut workspace,
                Action::Export {
                    id: id.clone(),
                    expected: expected.clone(),
                    path: out.clone()
                }
            )
            .unwrap()
            .exported
        );
        assert_eq!(fs::read(&out).unwrap(), fs::read(&r).unwrap());
        assert!(
            run(
                &mut workspace,
                Action::Export {
                    id: id.clone(),
                    expected,
                    path: out
                }
            )
            .is_err()
        );
        let editor = run(&mut workspace, Action::Read(Mode::Editor)).unwrap();
        assert_eq!(editor.mode, Mode::Editor);
        assert!(
            editor.snapshot.items.is_empty() && editor.page.is_none() && editor.detail.is_none()
        );
        run(
            &mut workspace,
            Action::Initialize {
                expected: editor.snapshot.token,
            },
        )
        .unwrap();
        assert!(
            run(
                &mut workspace,
                Action::ReviewImport {
                    mode: Mode::Realism,
                    path: r.clone()
                }
            )
            .is_err()
        );
        let editor = run(
            &mut workspace,
            Action::ReviewImport {
                mode: Mode::Editor,
                path: e,
            },
        )
        .unwrap();
        let editor = run(
            &mut workspace,
            Action::ConfirmImport {
                expected: editor.snapshot.token,
            },
        )
        .unwrap();
        run(
            &mut workspace,
            Action::Open {
                id: id.clone(),
                expected: editor.snapshot.token,
            },
        )
        .unwrap();
        assert_eq!(
            run(
                &mut workspace,
                Action::Inspect {
                    id: id.clone(),
                    uid: 42
                }
            )
            .unwrap()
            .detail
            .unwrap()
            .attributes["passing"],
            Some(15)
        );
        // Switching the active career to Realism closes and prohibits private history.
        assert!(
            Command::new("node")
                .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .arg("tests/native/generate-fixtures.mjs")
                .arg(dir.path())
                .status()
                .unwrap()
                .success()
        );
        let path = dir
            .path()
            .join("13.3.3f359652-plain.fm")
            .canonicalize()
            .unwrap();
        let original = fs::read(&path).unwrap();
        let selected = selection(
            workspace
                .execute(Request::Open(path.clone()), &cancel)
                .unwrap(),
        );
        assert_eq!(selected.context.mode, ReadMode::Realism);
        assert!(matches!(
            run(&mut workspace, Action::Read(Mode::Editor)),
            Err(SessionError::InvalidQuery)
        ));
        let selected = selection(
            workspace
                .execute(
                    Request::Mode {
                        id: selected.id,
                        mode: ReadMode::Editor,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert_eq!(
            run(&mut workspace, Action::Read(Mode::Editor))
                .unwrap()
                .snapshot
                .items
                .len(),
            1
        );
        let selected = selection(
            workspace
                .execute(
                    Request::Mode {
                        id: selected.id,
                        mode: ReadMode::Realism,
                    },
                    &cancel,
                )
                .unwrap(),
        );
        assert!(matches!(
            run(
                &mut workspace,
                Action::Inspect {
                    id: id.clone(),
                    uid: 42
                }
            ),
            Err(SessionError::StaleSelection)
        ));
        workspace
            .execute(Request::Close { id: selected.id }, &cancel)
            .unwrap();
        assert_eq!(fs::read(path).unwrap(), original);
        let realism = run(&mut workspace, Action::Read(Mode::Realism)).unwrap();
        assert_eq!(realism.mode, Mode::Realism);
        assert!(realism.detail.is_none() && realism.page.is_none());
        run(
            &mut workspace,
            Action::Remove {
                id,
                expected: realism.snapshot.token,
            },
        )
        .unwrap();
        assert!(
            run(&mut workspace, Action::Read(Mode::Editor))
                .unwrap()
                .snapshot
                .items
                .is_empty()
        );
        assert!(matches!(
            workspace
                .execute(Request::HistoricalLibrary(Action::Close), &cancel)
                .unwrap(),
            Response::HistoricalClosed
        ));
        assert!(workspace.session.selected().is_none());
        assert!(!private.join("artifacts-v1").exists());
        let store = private.join("historical-library-v1");
        // A separate old migration plan must be explicitly finished.
        let partial = dir.path().join("partial");
        let old = partial.join("historical-library-v1");
        let t = history::read(&old, Mode::Realism).unwrap().token;
        let summary = history::read_archive_path(&r, Mode::Realism)
            .unwrap()
            .summary;
        history::control(
            &old,
            &t,
            Mode::Realism,
            history::Control::Begin {
                summaries: vec![summary],
            },
        )
        .unwrap();
        let mut previous = Workspace {
            artifact_root: Some(partial.join("artifacts-v1")),
            ..Default::default()
        };
        let pending = run(&mut previous, Action::Read(Mode::Realism)).unwrap();
        assert_eq!(pending.snapshot.pending.len(), 1);
        assert!(
            run(
                &mut previous,
                Action::ReviewImport {
                    mode: Mode::Realism,
                    path: r
                }
            )
            .is_err()
        );
        assert!(
            run(
                &mut previous,
                Action::FinishPartial {
                    expected: pending.snapshot.token
                }
            )
            .unwrap()
            .snapshot
            .pending
            .is_empty()
        );
        assert!(
            history::read(&store, Mode::Realism)
                .unwrap()
                .items
                .is_empty()
        );
    }

    #[test]
    fn native_player_file_review_cancel_confirm_and_reopen() {
        use PlayerLibraryAction as Action;
        use std::fs;
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("private");
        let cancel = AtomicBool::new(false);
        let mut workspace = Workspace {
            artifact_root: Some(private.join("artifacts-v1")),
            ..Default::default()
        };
        let run = |w: &mut Workspace, action| -> Result<Box<PlayerLibraryView>, SessionError> {
            let Response::PlayerLibrary(view) =
                w.execute(Request::PlayerLibrary(action), &cancel)?
            else {
                panic!("expected player library");
            };
            Ok(view)
        };
        let raw = dir.path().join("roster.csv");
        let source =
            "Name,Position,Age,Passing,CA,PA\nNguyễn Văn A,ST,22,15,180,200\nTwo,GK,61,?,150,190";
        fs::write(&raw, source).unwrap();
        let review = run(&mut workspace, Action::ReviewFile { path: raw.clone() }).unwrap();
        assert_eq!(review.review.as_ref().unwrap().summary.player_count, 2);
        assert_eq!(review.review.as_ref().unwrap().warnings.len(), 2);
        assert!(review.snapshot.is_none());
        run(&mut workspace, Action::CancelImport).unwrap();
        assert!(run(&mut workspace, Action::ConfirmImport { expected: None }).is_err());
        let reviewed = run(&mut workspace, Action::ReviewFile { path: raw.clone() }).unwrap();
        let id = reviewed.review.unwrap().summary.id;
        // The exact reviewed bytes are retained; changing the source after review
        // does not silently change what the user approved.
        fs::write(&raw, "Name,Passing\nDifferent,20").unwrap();
        let saved = run(&mut workspace, Action::ConfirmImport { expected: None })
            .unwrap()
            .snapshot
            .unwrap();
        assert_eq!(saved.items[0].id, id);
        let roster = run(
            &mut workspace,
            Action::Open {
                id: id.clone(),
                expected: saved.token.clone(),
            },
        )
        .unwrap();
        assert_eq!(roster.page.unwrap().rows[0].name, "Nguyễn Văn A");
        let result = run(
            &mut workspace,
            Action::Inspect {
                id: id.clone(),
                player: "export-row-1".into(),
            },
        )
        .unwrap()
        .detail
        .unwrap();
        assert_eq!(result.attributes["passing"], 15);
        assert_eq!(result.attributes.len(), 1);
        assert!(result.roles.iter().all(|r| r.score.is_none()));
        let ranked = run(
            &mut workspace,
            Action::Browse {
                id: id.clone(),
                query: String::new(),
                offset: 0,
                role: Some("advanced-forward".into()),
            },
        )
        .unwrap()
        .page
        .unwrap();
        assert!(
            ranked
                .rows
                .iter()
                .all(|r| r.role_fit.unwrap().score.is_none())
        );
        // A concurrent catalogue update cannot reuse a previously selected ranking.
        let store = private.join("player-library-v1");
        let other = managerhub_save_session::player_library::read_export_path(
            &raw,
            "2026-12-06T00:00:00.000Z",
        )
        .unwrap();
        let saved = other.import(&store, Some(&saved.token)).unwrap();
        assert!(matches!(
            run(
                &mut workspace,
                Action::Browse {
                    id: id.clone(),
                    query: String::new(),
                    offset: 0,
                    role: Some("advanced-forward".into()),
                }
            ),
            Err(SessionError::StaleSelection)
        ));
        let refreshed = run(&mut workspace, Action::Read).unwrap();
        assert!(refreshed.page.is_none() && refreshed.detail.is_none());
        assert_eq!(refreshed.snapshot.unwrap().items.len(), 2);
        let reopened = run(
            &mut workspace,
            Action::Open {
                id: id.clone(),
                expected: saved.token.clone(),
            },
        )
        .unwrap();
        assert!(reopened.page.unwrap().role.is_none() && reopened.detail.is_none());
        let out = dir.path().join("archive.json");
        run(
            &mut workspace,
            Action::Export {
                id,
                expected: saved.token,
                path: out.clone(),
            },
        )
        .unwrap();
        assert!(managerhub_save_session::player_library::read_archive_path(&out).is_ok());
        assert_eq!(
            fs::read_to_string(raw).unwrap(),
            "Name,Passing\nDifferent,20"
        );
        assert!(workspace.session.selected().is_none());
    }

    #[test]
    fn imported_planning_rejects_an_external_catalogue_change() {
        use PlayerLibraryAction as Action;
        use managerhub_domain::squad::Formation;
        use managerhub_save_session::player_library::{self as library, Control};
        let temp = tempfile::tempdir().unwrap();
        let private = temp.path().join("private");
        let root = private.join("player-library-v1");
        let source = temp.path().join("roster.csv");
        let bytes = b"Name,Position,Club,Passing\nCandidate,ST,Away,15";
        std::fs::write(&source, bytes).unwrap();
        let archive = library::read_export_path(&source, "2026-12-05T08:00:00.000Z").unwrap();
        let id = archive.summary.id.clone();
        let saved = archive.import(&root, None).unwrap();
        let mut workspace = Workspace {
            artifact_root: Some(private.join("artifacts-v1")),
            ..Default::default()
        };
        let cancel = AtomicBool::new(false);
        let run = |w: &mut Workspace, action| -> Result<Box<PlayerLibraryView>, SessionError> {
            let Response::PlayerLibrary(view) =
                w.execute(Request::PlayerLibrary(action), &cancel)?
            else {
                panic!("expected player library");
            };
            Ok(view)
        };
        let opened = run(
            &mut workspace,
            Action::Open {
                id: id.clone(),
                expected: saved.token.clone(),
            },
        )
        .unwrap();
        let player = opened.page.unwrap().rows[0].id.clone();
        run(
            &mut workspace,
            Action::Inspect {
                id: id.clone(),
                player: player.clone(),
            },
        )
        .unwrap();
        let request = || Action::Analyze {
            id: id.clone(),
            expected: saved.token.clone(),
            player: player.clone(),
            formation: Formation::FourTwoThreeOne,
            club: None,
        };
        assert!(run(&mut workspace, request()).unwrap().analysis.is_some());
        let squad = || Action::Squad {
            club: None,
            id: id.clone(),
            expected: saved.token.clone(),
            plans: Box::new(std::array::from_fn(|_| managerhub_domain::squad::Plan {
                formation: Formation::FourThreeThree,
                locked_slots: Default::default(),
                excluded_player_ids: vec![],
            })),
        };
        let result = run(&mut workspace, squad()).unwrap().squad.unwrap();
        assert_eq!(result.player_count, 1);
        assert!(
            result
                .solutions
                .iter()
                .all(|s| !s.complete && s.lineup.is_empty())
        );
        assert!(run(&mut workspace, Action::Read).unwrap().squad.is_none());
        let reserves = |club: &str, expected: &str| Action::Reserves {
            id: id.clone(),
            expected: expected.to_owned(),
            club: Some(club.into()),
            active: managerhub_save_session::MatchdayPlanKey::B,
            plan: Box::new(default_squad_plans()[0].clone()),
        };
        let depth = run(&mut workspace, reserves("Away", &saved.token))
            .unwrap()
            .reserves
            .unwrap();
        assert!(depth.depth.is_none()); // Sparse export never fabricates a baseline.
        assert_eq!(depth.active, managerhub_save_session::MatchdayPlanKey::B);
        assert_eq!(depth.club.as_deref(), Some("Away"));
        assert!(matches!(
            run(&mut workspace, reserves("away", &saved.token)),
            Err(SessionError::InvalidQuery)
        ));
        assert!(matches!(
            run(&mut workspace, reserves("Away", "stale")),
            Err(SessionError::StorageConflict)
        ));
        assert!(
            run(&mut workspace, Action::Read)
                .unwrap()
                .reserves
                .is_none()
        );

        let trial = |club: &str, expected: &str| Action::ReserveTrial {
            id: id.clone(),
            expected: expected.to_owned(),
            club: Some(club.into()),
            active: managerhub_save_session::MatchdayPlanKey::B,
            plan: Box::new(default_squad_plans()[0].clone()),
            slot_id: "st".into(),
            reserve_id: player.clone(),
        };
        let attempt = run(&mut workspace, trial("Away", &saved.token))
            .unwrap()
            .reserve_trial
            .unwrap();
        assert!(attempt.report.is_none());
        assert_eq!(attempt.club.as_deref(), Some("Away"));
        assert_eq!(attempt.active, managerhub_save_session::MatchdayPlanKey::B);
        assert!(matches!(
            run(&mut workspace, trial("away", &saved.token)),
            Err(SessionError::InvalidQuery)
        ));
        assert!(matches!(
            run(&mut workspace, trial("Away", "stale")),
            Err(SessionError::StorageConflict)
        ));
        assert!(
            run(&mut workspace, Action::Read)
                .unwrap()
                .reserve_trial
                .is_none()
        );

        let scoped = |club: &str| match squad() {
            Action::Squad {
                id,
                expected,
                plans,
                ..
            } => Action::Squad {
                id,
                expected,
                plans,
                club: Some(club.to_owned()),
            },
            _ => unreachable!(),
        };
        let group = run(&mut workspace, scoped("Away")).unwrap().squad.unwrap();
        assert_eq!(group.club.as_deref(), Some("Away"));
        assert_eq!(group.player_count, 1);
        assert!(matches!(
            run(&mut workspace, scoped("away")),
            Err(SessionError::InvalidQuery)
        ));
        use managerhub_save_session::player_library::ImportedSquadStorageAction as Store;
        let squad_store = || Action::SquadStorage {
            id: id.clone(),
            expected: saved.token.clone(),
            action: Store::Read,
        };
        let storage = run(&mut workspace, squad_store())
            .unwrap()
            .squad_storage
            .unwrap();
        assert!(storage.can_persist && storage.saved.is_none() && !storage.storage_blocked);
        let candidates = || Action::SquadCandidates {
            club: None,
            id: id.clone(),
            expected: saved.token.clone(),
            formation: Formation::FourThreeThree,
            slot_id: "st".into(),
            query: "Candidate".into(),
        };
        let choices = run(&mut workspace, candidates())
            .unwrap()
            .squad_candidates
            .unwrap();
        assert_eq!(choices.declared, 1);
        assert_eq!(choices.total, 0); // Sparse attributes are not fabricated.
        assert!(choices.records.is_empty());
        let scoped_candidates = |club: &str| match candidates() {
            Action::SquadCandidates {
                id,
                expected,
                formation,
                slot_id,
                query,
                ..
            } => Action::SquadCandidates {
                id,
                expected,
                formation,
                slot_id,
                query,
                club: Some(club.to_owned()),
            },
            _ => unreachable!(),
        };
        let group = run(&mut workspace, scoped_candidates("Away"))
            .unwrap()
            .squad_candidates
            .unwrap();
        assert_eq!(group.club.as_deref(), Some("Away"));
        assert_eq!(group.declared, 1);
        assert!(matches!(
            run(&mut workspace, scoped_candidates("away")),
            Err(SessionError::InvalidQuery)
        ));
        assert!(
            run(&mut workspace, Action::Read)
                .unwrap()
                .squad_candidates
                .is_none()
        );
        let squad_action = |action| Action::SquadStorage {
            id: id.clone(),
            expected: saved.token.clone(),
            action,
        };
        let record = run(
            &mut workspace,
            squad_action(Store::Save {
                input: Box::new(managerhub_save_session::SquadPlanInput {
                    plans: std::array::from_fn(|_| managerhub_domain::squad::Plan {
                        formation: Formation::FourThreeThree,
                        locked_slots: Default::default(),
                        excluded_player_ids: vec![],
                    }),
                    active: managerhub_save_session::MatchdayPlanKey::A,
                    saved_at: "2026-12-05T08:00:00.000Z".into(),
                }),
                expected: None,
            }),
        )
        .unwrap()
        .squad_storage
        .unwrap()
        .saved
        .unwrap();
        let backup = temp.path().join("squad-backup.json");
        assert!(
            run(
                &mut workspace,
                squad_action(Store::ExportBackup {
                    path: backup.clone(),
                    expected: record.raw.clone()
                })
            )
            .unwrap()
            .squad_storage
            .unwrap()
            .exported
        );
        run(
            &mut workspace,
            squad_action(Store::Forget {
                expected: record.raw.clone(),
            }),
        )
        .unwrap();
        let review = || {
            squad_action(Store::ReviewBackup {
                path: backup.clone(),
            })
        };
        let first = run(&mut workspace, review())
            .unwrap()
            .squad_storage
            .unwrap()
            .preview
            .unwrap();
        assert_eq!(
            first.status,
            managerhub_save_session::ArtifactArchiveStatus::Available
        );
        // The unrelated candidate request must cancel the exact pending review.
        run(&mut workspace, candidates()).unwrap();
        assert!(matches!(
            run(
                &mut workspace,
                squad_action(Store::ConfirmBackup {
                    sha256: first.sha256
                })
            ),
            Err(SessionError::StorageConflict)
        ));
        let second = run(&mut workspace, review())
            .unwrap()
            .squad_storage
            .unwrap()
            .preview
            .unwrap();
        let restored = run(
            &mut workspace,
            squad_action(Store::ConfirmBackup {
                sha256: second.sha256,
            }),
        )
        .unwrap()
        .squad_storage
        .unwrap();
        assert_eq!(restored.saved.unwrap().raw, record.raw);
        assert!(restored.restored_names.is_none());

        use managerhub_save_session::player_library::ImportedShortlistAction as Scout;
        let shortlist = |action| Action::Shortlist {
            id: id.clone(),
            expected: saved.token.clone(),
            action,
        };
        let depth = || {
            shortlist(Scout::SlotDepth {
                club: "Away".into(),
                formation: Formation::FourTwoThreeOne,
                slot_id: "st".into(),
                trial_id: Some(player.clone()),
            })
        };
        run(&mut workspace, shortlist(Scout::Add(player.clone()))).unwrap();
        let result = run(&mut workspace, depth())
            .unwrap()
            .shortlist
            .unwrap()
            .slot_need
            .unwrap();
        assert_eq!(result.club_player_count, 1);
        assert_eq!(result.candidates[0].status, "already-in-club");
        assert!(result.incumbent.is_none() && result.candidate_depth_trial.is_none());
        assert!(
            run(&mut workspace, shortlist(Scout::Read))
                .unwrap()
                .shortlist
                .unwrap()
                .slot_need
                .is_none()
        );
        assert!(
            run(&mut workspace, depth())
                .unwrap()
                .shortlist
                .unwrap()
                .slot_need
                .is_some()
        );

        library::control(
            &root,
            Some(&saved.token),
            Control::Remove { id: id.clone() },
        )
        .unwrap();
        assert!(matches!(
            run(&mut workspace, request()),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            run(&mut workspace, squad()),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            run(&mut workspace, reserves("Away", &saved.token)),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            run(&mut workspace, trial("Away", &saved.token)),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            run(&mut workspace, squad_store()),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            run(&mut workspace, candidates()),
            Err(SessionError::StorageConflict)
        ));

        assert!(matches!(
            run(&mut workspace, depth()),
            Err(SessionError::StorageConflict)
        ));
        let refreshed = run(&mut workspace, Action::Read).unwrap();
        assert!(
            refreshed.page.is_none() && refreshed.detail.is_none() && refreshed.analysis.is_none()
        );
        assert_eq!(std::fs::read(&source).unwrap(), bytes);
        assert!(workspace.session.selected().is_none());
    }

    #[test]
    fn player_export_library_is_bounded_and_portable_without_career() {
        use PlayerLibraryAction as Action;
        use std::{fs, process::Command};
        let dir = tempfile::tempdir().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert!(
            Command::new("node")
                .current_dir(root)
                .args(["tests/native/validate-player-library-ipc.mjs", "generate"])
                .arg(dir.path())
                .status()
                .unwrap()
                .success()
        );
        let private = dir.path().join("private");
        let cancel = AtomicBool::new(false);
        let mut workspace = Workspace {
            artifact_root: Some(private.join("artifacts-v1")),
            ..Default::default()
        };
        let run = |w: &mut Workspace, action| -> Result<Box<PlayerLibraryView>, SessionError> {
            let Response::PlayerLibrary(view) =
                w.execute(Request::PlayerLibrary(action), &cancel)?
            else {
                panic!("expected player library");
            };
            Ok(view)
        };
        let archive = dir.path().join("archive.json");
        assert!(
            run(&mut workspace, Action::Read)
                .unwrap()
                .snapshot
                .is_none()
        );
        let review = run(
            &mut workspace,
            Action::ReviewImport {
                path: archive.clone(),
            },
        )
        .unwrap()
        .review
        .unwrap();
        assert!(!review.duplicate);
        assert_eq!(review.summary.player_count, 2);
        run(&mut workspace, Action::CancelImport).unwrap();
        assert!(matches!(
            run(&mut workspace, Action::ConfirmImport { expected: None }),
            Err(SessionError::InvalidQuery)
        ));
        run(
            &mut workspace,
            Action::ReviewImport {
                path: archive.clone(),
            },
        )
        .unwrap();
        let saved = run(&mut workspace, Action::ConfirmImport { expected: None })
            .unwrap()
            .snapshot
            .unwrap();
        let id = saved.items[0].id.clone();
        let token = saved.token;
        let preview = run(
            &mut workspace,
            Action::ReviewImport {
                path: archive.clone(),
            },
        )
        .unwrap()
        .review
        .unwrap();
        assert!(preview.duplicate);
        assert!(matches!(
            run(
                &mut workspace,
                Action::ConfirmImport {
                    expected: Some(token.clone())
                }
            ),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            run(
                &mut workspace,
                Action::Open {
                    id: id.clone(),
                    expected: "stale".into()
                }
            ),
            Err(SessionError::StorageConflict)
        ));
        let opened = run(
            &mut workspace,
            Action::Open {
                id: id.clone(),
                expected: token.clone(),
            },
        )
        .unwrap()
        .page
        .unwrap();
        assert_eq!(opened.total, 2);
        let player = opened.rows[0].id.clone();
        assert_eq!(opened.rows[0].name, "Nguyễn Văn A");
        let filtered = run(
            &mut workspace,
            Action::Browse {
                id: id.clone(),
                query: "NGUYỄN".into(),
                offset: 0,
                role: None,
            },
        )
        .unwrap()
        .page
        .unwrap();
        assert_eq!(filtered.total, 1);
        let detail = run(
            &mut workspace,
            Action::Inspect {
                id: id.clone(),
                player,
            },
        )
        .unwrap()
        .detail
        .unwrap();
        assert_eq!(detail.attributes.len(), 48);
        assert!(detail.attributes.values().all(|v| (1..=20).contains(v)));
        assert_eq!(detail.roles.len(), 10);
        let role = "advanced-forward".to_owned();
        let ranked = run(
            &mut workspace,
            Action::Browse {
                id: id.clone(),
                query: String::new(),
                offset: 0,
                role: Some(role.clone()),
            },
        )
        .unwrap();
        assert!(ranked.detail.is_none());
        let ranked = ranked.page.unwrap();
        assert_eq!(ranked.total, 2);
        assert_eq!(ranked.role.as_deref(), Some(role.as_str()));
        assert!(ranked.rows.iter().all(|row| row.role_fit.is_some()));
        let selected = &ranked.rows[0];
        let inspection = run(
            &mut workspace,
            Action::Inspect {
                id: id.clone(),
                player: selected.id.clone(),
            },
        )
        .unwrap();
        let score = inspection
            .detail
            .unwrap()
            .roles
            .into_iter()
            .find(|r| r.id == role)
            .unwrap();
        assert_eq!(score.score, selected.role_fit.unwrap().score);
        assert_eq!(
            inspection.page.unwrap().role.as_deref(),
            Some(role.as_str())
        );
        let analyze = |candidate: String, expected: String, club: Option<String>| Action::Analyze {
            id: id.clone(),
            expected,
            player: candidate,
            formation: managerhub_domain::squad::Formation::FourThreeThree,
            club,
        };
        let analysis = run(
            &mut workspace,
            analyze(selected.id.clone(), token.clone(), None),
        )
        .unwrap();
        assert!(matches!(
            analysis.analysis,
            Some(managerhub_save_session::player_library::RosterAnalysis::Contribution(ref result))
                if result.status == "insufficient-data" && result.role_fit_delta.is_none()
        ));
        assert_eq!(analysis.page.unwrap().role.as_deref(), Some(role.as_str()));
        let same_club = run(
            &mut workspace,
            analyze(
                selected.id.clone(),
                token.clone(),
                Some("Harbor City".into()),
            ),
        )
        .unwrap();
        assert!(matches!(
            same_club.analysis,
            Some(managerhub_save_session::player_library::RosterAnalysis::ClubTrial(ref result))
                if result.status == "already-in-club"
        ));
        assert!(matches!(
            run(
                &mut workspace,
                analyze(selected.id.clone(), "stale".into(), None)
            ),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            run(
                &mut workspace,
                analyze(ranked.rows[1].id.clone(), token.clone(), None)
            ),
            Err(SessionError::StaleSelection)
        ));
        assert!(
            run(&mut workspace, Action::Read)
                .unwrap()
                .analysis
                .is_none()
        );
        assert!(matches!(
            run(
                &mut workspace,
                Action::Browse {
                    id: id.clone(),
                    query: String::new(),
                    offset: 0,
                    role: Some("invalid".into())
                }
            ),
            Err(SessionError::InvalidQuery)
        ));
        assert!(!private.join("artifacts-v1").exists());
        use managerhub_save_session::player_library::ImportedShortlistAction as Scout;
        let scout = |action| Action::Shortlist {
            id: id.clone(),
            expected: token.clone(),
            action,
        };
        let added = run(&mut workspace, scout(Scout::Add(selected.id.clone()))).unwrap();
        assert_eq!(added.shortlist.unwrap().rows.len(), 1);
        let saved = run(
            &mut workspace,
            scout(Scout::Save {
                expected: None,
                saved_at: "2026-12-05T08:00:00.000Z".into(),
            }),
        )
        .unwrap()
        .shortlist
        .unwrap()
        .saved
        .unwrap();
        let backup = dir.path().join("shortlist-backup.json");
        run(
            &mut workspace,
            scout(Scout::ExportBackup {
                path: backup.clone(),
                expected: saved.raw.clone(),
            }),
        )
        .unwrap();
        run(
            &mut workspace,
            scout(Scout::Forget {
                expected: saved.raw,
            }),
        )
        .unwrap();
        let preview = run(&mut workspace, scout(Scout::ReviewBackup { path: backup }))
            .unwrap()
            .shortlist
            .unwrap()
            .preview
            .unwrap();
        run(&mut workspace, Action::Read).unwrap();
        assert!(matches!(
            run(
                &mut workspace,
                scout(Scout::ConfirmBackup {
                    sha256: preview.sha256
                })
            ),
            Err(SessionError::StorageConflict)
        ));
        assert_eq!(
            run(&mut workspace, scout(Scout::Read))
                .unwrap()
                .shortlist
                .unwrap()
                .rows
                .len(),
            1
        );
        let plain = run(
            &mut workspace,
            Action::Browse {
                id: id.clone(),
                query: "NGUYỄN".into(),
                offset: 0,
                role: None,
            },
        )
        .unwrap();
        assert!(plain.detail.is_none() && plain.analysis.is_none());
        assert!(matches!(
            run(
                &mut workspace,
                analyze(selected.id.clone(), token.clone(), None)
            ),
            Err(SessionError::StaleSelection)
        ));
        let plain = plain.page.unwrap();
        assert_eq!(plain.total, 1);
        assert!(plain.role.is_none() && plain.rows[0].role_fit.is_none());

        assert!(matches!(
            run(
                &mut workspace,
                Action::Browse {
                    id: id.clone(),
                    query: String::new(),
                    offset: 50,
                    role: None,
                }
            ),
            Err(SessionError::InvalidQuery)
        ));
        assert!(matches!(
            run(
                &mut workspace,
                Action::Inspect {
                    id: "wrong".into(),
                    player: "wrong".into()
                }
            ),
            Err(SessionError::StaleSelection)
        ));
        run(&mut workspace, Action::CloseRoster).unwrap();
        assert!(matches!(
            run(&mut workspace, scout(Scout::Read)),
            Err(SessionError::StaleSelection)
        ));

        assert!(matches!(
            run(
                &mut workspace,
                analyze(selected.id.clone(), token.clone(), None)
            ),
            Err(SessionError::StaleSelection)
        ));
        assert!(
            run(
                &mut workspace,
                Action::Export {
                    id: id.clone(),
                    expected: token.clone(),
                    path: dir.path().join("exported.json")
                }
            )
            .unwrap()
            .exported
        );
        assert_eq!(
            fs::read(dir.path().join("exported.json")).unwrap(),
            fs::read(&archive).unwrap()
        );
        assert!(
            run(
                &mut workspace,
                Action::Export {
                    id: id.clone(),
                    expected: token.clone(),
                    path: archive.clone()
                }
            )
            .is_err()
        );
        assert!(
            run(
                &mut workspace,
                Action::Remove {
                    id: id.clone(),
                    expected: token
                }
            )
            .unwrap()
            .snapshot
            .unwrap()
            .items
            .is_empty()
        );
        assert!(matches!(
            workspace
                .execute(Request::PlayerLibrary(Action::Close), &cancel)
                .unwrap(),
            Response::PlayerLibraryClosed
        ));
        assert!(workspace.session.selected().is_none());
        assert_eq!(
            fs::read_dir(private.join("artifacts-v1"))
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect::<Vec<_>>(),
            ["imported-scout.lock"]
        );
        // A prior host's pending migration may only be finished explicitly.
        let partial_root = dir.path().join("partial");
        let previous = partial_root.join("player-library-v1");
        let summary = managerhub_save_session::player_library::read_archive_path(&archive)
            .unwrap()
            .summary;
        let pending = managerhub_save_session::player_library::control(
            &previous,
            None,
            managerhub_save_session::player_library::Control::Begin {
                summaries: vec![summary],
            },
        )
        .unwrap();
        let mut partial = Workspace {
            artifact_root: Some(partial_root.join("artifacts-v1")),
            ..Default::default()
        };
        assert_eq!(
            run(&mut partial, Action::Read)
                .unwrap()
                .snapshot
                .unwrap()
                .pending
                .len(),
            1
        );
        assert!(matches!(
            run(&mut partial, Action::ReviewImport { path: archive }),
            Err(SessionError::StorageConflict)
        ));
        assert!(
            run(
                &mut partial,
                Action::FinishPartial {
                    expected: pending.token
                }
            )
            .unwrap()
            .snapshot
            .unwrap()
            .pending
            .is_empty()
        );
    }

    #[test]
    fn inspection_library_native_roundtrip_is_historical_and_add_only() {
        use std::{fs, process::Command};
        let dir = tempfile::tempdir().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert!(
            Command::new("node")
                .current_dir(root)
                .arg("tests/native/generate-fixtures.mjs")
                .arg(dir.path())
                .status()
                .unwrap()
                .success()
        );
        let path = dir
            .path()
            .join("matchday-boundaries.fm")
            .canonicalize()
            .unwrap();
        let original = fs::read(&path).unwrap();
        let private = dir.path().join("private");
        let cancel = AtomicBool::new(false);
        let mut workspace = Workspace {
            artifact_root: Some(private.join("artifacts-v1")),
            ..Default::default()
        };
        let run = |w: &mut Workspace, action| -> Result<Box<InspectionView>, SessionError> {
            let Response::Inspections(view) = w.execute(Request::Inspections(action), &cancel)?
            else {
                panic!("expected inspections");
            };
            Ok(view)
        };
        let empty = run(&mut workspace, InspectionAction::Read).unwrap();
        assert!(empty.token.is_none());
        assert!(empty.records.is_empty());
        let selected = selection(
            workspace
                .execute(Request::Open(path.clone()), &cancel)
                .unwrap(),
        );
        let saved = run(
            &mut workspace,
            InspectionAction::Save {
                id: selected.id.clone(),
                expected: None,
            },
        )
        .unwrap();
        assert_eq!(saved.records.len(), 1);
        assert_eq!(
            saved.records[0].sha256.as_deref(),
            Some(selected.source.sha256.as_str())
        );
        assert_eq!(saved.records[0].size, original.len() as u64);
        assert_eq!(
            saved.records[0].signature,
            original[..16]
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        let expected = saved.token.clone().unwrap();
        assert!(matches!(
            run(
                &mut workspace,
                InspectionAction::Save {
                    id: selected.id.clone(),
                    expected: None
                }
            ),
            Err(SessionError::StorageConflict)
        ));
        assert!(matches!(
            run(
                &mut workspace,
                InspectionAction::Save {
                    id: "stale".into(),
                    expected: Some(expected.clone())
                }
            ),
            Err(SessionError::StaleSelection)
        ));
        let archive = dir.path().join("inspections.json");
        assert!(
            run(
                &mut workspace,
                InspectionAction::Export {
                    path: archive.clone(),
                    expected: expected.clone()
                }
            )
            .unwrap()
            .exported
        );
        let raw = fs::read_to_string(&archive).unwrap();
        assert!(!raw.contains(&path.to_string_lossy().to_string()));
        assert!(
            run(
                &mut workspace,
                InspectionAction::Export {
                    path: archive.clone(),
                    expected: expected.clone()
                }
            )
            .is_err()
        );
        assert_eq!(fs::read_to_string(&archive).unwrap(), raw);
        let review = run(
            &mut workspace,
            InspectionAction::ReviewImport {
                path: archive.clone(),
            },
        )
        .unwrap()
        .review
        .unwrap();
        assert_eq!((review.added, review.duplicates), (0, 1));
        run(&mut workspace, InspectionAction::CancelImport).unwrap();
        assert!(matches!(
            run(
                &mut workspace,
                InspectionAction::ConfirmImport {
                    expected: Some(expected.clone())
                }
            ),
            Err(SessionError::InvalidQuery)
        ));
        let removed = run(
            &mut workspace,
            InspectionAction::Remove {
                id: saved.records[0].id.clone(),
                expected: expected.clone(),
            },
        )
        .unwrap();
        assert!(removed.records.is_empty());
        assert!(matches!(
            run(
                &mut workspace,
                InspectionAction::Remove {
                    id: saved.records[0].id.clone(),
                    expected
                }
            ),
            Err(SessionError::StorageConflict)
        ));
        workspace
            .execute(
                Request::Close {
                    id: selected.id.clone(),
                },
                &cancel,
            )
            .unwrap();
        let review = run(
            &mut workspace,
            InspectionAction::ReviewImport {
                path: archive.clone(),
            },
        )
        .unwrap()
        .review
        .unwrap();
        assert_eq!((review.added, review.duplicates), (1, 0));
        assert!(
            run(
                &mut workspace,
                InspectionAction::ConfirmImport {
                    expected: removed.token.clone()
                }
            )
            .unwrap()
            .records
            .len()
                == 1
        );
        assert!(workspace.session.selected().is_none());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(
            run(&mut workspace, InspectionAction::Read)
                .unwrap()
                .review
                .is_none()
        );
        let corrupt = dir.path().join("corrupt.json");
        fs::write(
            &corrupt,
            raw.replace("matchday-boundaries.fm", "changed.fm"),
        )
        .unwrap();
        assert!(matches!(
            run(
                &mut workspace,
                InspectionAction::ReviewImport { path: corrupt }
            ),
            Err(SessionError::InvalidQuery)
        ));
    }

    #[test]
    fn preferences_are_independent_of_selection_and_conflicts_fail_closed() {
        use managerhub_save_session::preferences::{Glass, Locale, Preferences, Schema, Theme};
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let mut workspace = Workspace {
            artifact_root: Some(dir.path().join("artifacts-v1")),
            ..Default::default()
        };
        assert!(matches!(
            workspace
                .execute(Request::ReadPreferences, &cancel)
                .unwrap(),
            Response::Preferences(None)
        ));
        let value = Preferences {
            schema: Schema::V1,
            theme: Theme::Light,
            glass: Glass::Off,
            locale: Locale::Vi,
        };
        assert!(
            matches!(workspace.execute(Request::WritePreferences { expected: None, value }, &cancel).unwrap(), Response::Preferences(Some(p)) if p == value)
        );
        let mut restarted = Workspace {
            artifact_root: workspace.artifact_root.clone(),
            ..Default::default()
        };
        assert!(
            matches!(restarted.execute(Request::ReadPreferences, &cancel).unwrap(), Response::Preferences(Some(p)) if p == value)
        );
        assert!(matches!(
            restarted.execute(
                Request::WritePreferences {
                    expected: None,
                    value
                },
                &cancel
            ),
            Err(SessionError::StorageConflict)
        ));
        let path = dir.path().join("settings-v1/preferences.json");
        std::fs::write(&path, b"invalid").unwrap();
        assert!(matches!(
            workspace.execute(Request::ReadPreferences, &cancel),
            Err(SessionError::InvalidQuery)
        ));
        assert!(matches!(
            workspace.execute(
                Request::WritePreferences {
                    expected: Some(value),
                    value
                },
                &cancel
            ),
            Err(SessionError::InvalidQuery)
        ));
        assert_eq!(std::fs::read(path).unwrap(), b"invalid");
        assert!(workspace.session.selected().is_none());
        assert!(!dir.path().join("artifacts-v1").exists());
    }

    #[test]
    fn live_stats_layout_preferences_are_independent_and_restart_safe() {
        use managerhub_save_session::live_stats::{Layouts, Metric, StatKind};
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("artifacts-v1");
        let cancel = AtomicBool::new(false);
        let mut first = Workspace {
            artifact_root: Some(root.clone()),
            ..Default::default()
        };
        let mut second = Workspace {
            artifact_root: Some(root.clone()),
            ..Default::default()
        };
        assert!(matches!(
            first
                .execute(Request::ReadLiveStatsLayouts, &cancel)
                .unwrap(),
            Response::LiveStatsLayouts(None)
        ));
        let mut value = Layouts::default();
        value
            .replace(StatKind::Player, vec![Metric::Assists, Metric::Goals])
            .unwrap();
        assert!(
            matches!(first.execute(Request::WriteLiveStatsLayouts { expected: None, value: value.clone() }, &cancel).unwrap(),
            Response::LiveStatsLayouts(Some(saved)) if saved == value)
        );
        assert!(matches!(
            second.execute(
                Request::WriteLiveStatsLayouts {
                    expected: None,
                    value: Layouts::default()
                },
                &cancel
            ),
            Err(SessionError::StorageConflict)
        ));
        assert!(
            matches!(second.execute(Request::ReadLiveStatsLayouts, &cancel).unwrap(),
            Response::LiveStatsLayouts(Some(saved)) if saved == value)
        );
        assert!(matches!(
            second.execute(Request::ReadPreferences, &cancel).unwrap(),
            Response::Preferences(None)
        ));
        assert!(first.session.selected().is_none());
        assert!(second.session.selected().is_none());
        assert!(first.live_ticket.is_none());
        assert!(second.live_ticket.is_none());
        assert!(!root.exists());
        assert!(
            dir.path()
                .join("settings-v1/live-stats-layouts.json")
                .is_file()
        );
    }

    #[test]
    fn late_cancel_rejects_live_admission_at_workspace_boundary() {
        use managerhub_fm_live::{Admission, LiveError};
        let mut workspace = Workspace::default();
        let cancelled = AtomicBool::new(false);
        assert!(matches!(
            workspace.accept_live(Admission::NoProcess, &cancelled),
            Response::LiveAdmission(Admission::NoProcess)
        ));
        cancelled.store(true, Ordering::Release);
        for result in [Admission::NoProcess, Admission::Choose(Vec::new())] {
            assert!(matches!(
                workspace.accept_live(result, &cancelled),
                Response::LiveAdmission(Admission::Rejected(LiveError::Cancelled))
            ));
            assert!(workspace.live_candidates.is_empty());
            assert!(workspace.live_ticket.is_none());
            assert!(workspace.session.selected().is_none());
        }
        assert!(matches!(
            workspace.execute(Request::ForgetLive, &AtomicBool::new(false)),
            Ok(Response::LiveCleared)
        ));
    }

    #[cfg(not(windows))]
    #[test]
    fn live_discovery_does_not_create_an_offline_or_live_selection() {
        let mut workspace = Workspace::default();
        let cancel = AtomicBool::new(false);
        assert!(matches!(
            workspace
                .execute(
                    Request::DiscoverLive(managerhub_fm_live::ObservationMode::Public),
                    &cancel
                )
                .unwrap(),
            Response::LiveAdmission(managerhub_fm_live::Admission::Rejected(
                managerhub_fm_live::LiveError::UnsupportedPlatform
            ))
        ));
        assert!(workspace.session.selected().is_none());
        assert!(workspace.live_candidates.is_empty());
        assert!(workspace.live_ticket.is_none());
        assert!(matches!(
            workspace.execute(Request::ForgetLive, &cancel),
            Ok(Response::LiveCleared)
        ));
        cancel.store(true, Ordering::Release);
        assert!(matches!(
            workspace.execute(
                Request::DiscoverLive(managerhub_fm_live::ObservationMode::Public),
                &cancel
            ),
            Err(SessionError::Cancelled)
        ));
    }

    #[test]
    fn no_selection_or_cancelled_request_cannot_read_or_mutate() {
        let mut workspace = Workspace::default();
        let cancel = AtomicBool::new(false);
        assert!(matches!(
            workspace.execute(
                Request::Browse {
                    id: "1".into(),
                    kind: EntityKind::Player,
                    query: IdentityQuery::default(),
                    offset: 0
                },
                &cancel
            ),
            Err(SessionError::StaleSelection)
        ));
        cancel.store(true, Ordering::Release);
        assert!(matches!(
            workspace.execute(Request::Open(Path::new("missing.fm").to_owned()), &cancel),
            Err(SessionError::Cancelled)
        ));
    }
}
