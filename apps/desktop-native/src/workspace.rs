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
    drafts::DraftValue,
    squad::{Formation, Plan},
};
use managerhub_save_session::{
    BatchRequest, DraftEntity, EntityKind, ReadMode, ScoutRequest, SelectionSession, SessionError,
    open_language_path, open_selected_path,
};
pub(crate) use matchday_library::{WorkbenchAction, WorkbenchView};
pub(crate) use squad_library::{SquadLibraryAction, SquadLibraryView};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
pub(crate) use tactical_library::{TacticalLibraryAction, TacticalLibraryView};

pub(crate) const PAGE_SIZE: usize = 100;
pub(crate) const DRAFT_PAGE_SIZE: usize = 25;

mod protocol;
#[cfg(test)]
mod tests;
pub(crate) use protocol::{Inspection, Request, Response};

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

pub(crate) const fn is_transient_live_error(error: managerhub_fm_live::LiveError) -> bool {
    matches!(
        error,
        managerhub_fm_live::LiveError::ChangingDate
            | managerhub_fm_live::LiveError::Cancelled
            | managerhub_fm_live::LiveError::MemoryUnavailable
            | managerhub_fm_live::LiveError::NoStableCareer
            | managerhub_fm_live::LiveError::OsFailure
            | managerhub_fm_live::LiveError::InvalidDate
    )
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
        // Transient vacation / auto-save / cancellation states keep the ticket
        // so the watcher can retry or refresh. Terminal failures clear it.
        if matches!(result, ObservationCheck::Rejected(error) if !is_transient_live_error(error)) {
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
                if self.session.selected().is_some() {
                    return Err(SessionError::InvalidQuery);
                }
                self.live_candidates.clear();
                self.live_ticket = None;
                let result = managerhub_fm_live::observe(candidate, cancelled);
                Ok(self.accept_live(result, cancelled))
            }
            Request::RefreshLive(ticket) => {
                if self.session.selected().is_some() || self.live_ticket.as_ref() != Some(&ticket) {
                    return Err(SessionError::StaleSelection);
                }
                let result = managerhub_fm_live::refresh_observation(&ticket, cancelled);
                let restore_ticket = matches!(
                    &result,
                    managerhub_fm_live::Admission::Rejected(err)
                        if is_transient_live_error(*err)
                            && *err != managerhub_fm_live::LiveError::Cancelled
                ) && !cancelled.load(Ordering::Acquire);
                let response = self.accept_live(result, cancelled);
                if restore_ticket {
                    self.live_ticket = Some(ticket);
                }
                Ok(response)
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
