//! Existing v1 squad plan storage, not a cache of player data.
use super::{ArtifactArchiveAction, ArtifactArchiveState, Workspace};
use managerhub_domain::squad::Plan;
use managerhub_save_session::{
    ArtifactKind, MatchdayPlanKey, SavedSquadPlans, SessionError, SessionSquad, SquadPlanInput,
};
use std::path::Path;

pub(crate) struct SquadLibraryView {
    pub(crate) id: String,
    pub(crate) archive: ArtifactArchiveState,
    pub(crate) saved: Option<SavedSquadPlans>,
    pub(crate) restored: Option<Box<SessionSquad>>,
}
pub(crate) enum SquadLibraryAction {
    Read,
    Archive(ArtifactArchiveAction),
    Save {
        plans: Box<[Plan; 2]>,
        active: MatchdayPlanKey,
        expected: Option<String>,
    },
    Restore {
        expected: String,
    },
    Forget {
        expected: String,
    },
}

impl Workspace {
    pub(super) fn squad_library_at(
        &self,
        id: &str,
        action: SquadLibraryAction,
        root: &Path,
    ) -> Result<SquadLibraryView, SessionError> {
        let mut saved = self.session.read_saved_squad_plans(id, root)?;
        let mut restored = None;
        let mut archive = ArtifactArchiveState::default();
        match action {
            SquadLibraryAction::Read => {}
            SquadLibraryAction::Archive(action) => {
                archive = self.artifact_archive_at(id, ArtifactKind::SquadPlans, root, action)?;
                saved = self.session.read_saved_squad_plans(id, root)?;
            }

            SquadLibraryAction::Save {
                plans,
                active,
                expected,
            } => {
                saved = Some(self.session.save_squad_plans(
                    id,
                    root,
                    SquadPlanInput {
                        plans: *plans,
                        active,
                        saved_at:
                            chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                    },
                    expected.as_deref(),
                )?);
            }
            SquadLibraryAction::Restore { expected } => {
                let record = saved
                    .as_ref()
                    .filter(|v| v.raw == expected)
                    .ok_or(SessionError::StorageConflict)?;
                restored = Some(Box::new(self.session.squad(id, record.plans.clone())?));
            }
            SquadLibraryAction::Forget { expected } => {
                if saved.as_ref().is_none_or(|v| v.raw != expected) {
                    return Err(SessionError::StorageConflict);
                }
                self.session.forget_reviewed_artifact(
                    id,
                    ArtifactKind::SquadPlans,
                    root,
                    &expected,
                )?;
                saved = None;
            }
        }
        Ok(SquadLibraryView {
            id: id.into(),
            saved,
            restored,
            archive,
        })
    }
}
