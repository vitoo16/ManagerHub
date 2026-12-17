//! Source/club-scoped tactical geometry, never a decoded tactic or an edited save.
use super::{ArtifactArchiveAction, ArtifactArchiveState, Workspace};
use managerhub_domain::{squad::Formation, tactical::Scenario};
use managerhub_save_session::{ArtifactKind, SavedTacticalScenarios, SessionError};
use std::path::Path;

pub(crate) struct TacticalLibraryView {
    pub(crate) id: String,
    pub(crate) archive: ArtifactArchiveState,
    pub(crate) saved: Option<SavedTacticalScenarios>,
    pub(crate) restored: bool,
}
pub(crate) enum TacticalLibraryAction {
    Read,
    Archive(ArtifactArchiveAction),
    Save {
        scenarios: Box<[Scenario; 2]>,
        expected: Option<String>,
    },
    Restore {
        formations: [Formation; 2],
        expected: String,
    },
    Forget {
        expected: String,
    },
}
impl Workspace {
    pub(super) fn tactical_library_at(
        &self,
        id: &str,
        action: TacticalLibraryAction,
        root: &Path,
    ) -> Result<TacticalLibraryView, SessionError> {
        let mut saved = self.session.read_saved_tactical_scenarios(id, root)?;
        let mut restored = false;
        let mut archive = ArtifactArchiveState::default();
        match action {
            TacticalLibraryAction::Read => {}
            TacticalLibraryAction::Archive(action) => {
                archive =
                    self.artifact_archive_at(id, ArtifactKind::TacticalScenarios, root, action)?;
                saved = self.session.read_saved_tactical_scenarios(id, root)?;
            }

            TacticalLibraryAction::Save {
                scenarios,
                expected,
            } => {
                saved = Some(self.session.save_tactical_scenarios(
                    id,
                    root,
                    *scenarios,
                    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                    expected.as_deref(),
                )?);
            }
            TacticalLibraryAction::Restore {
                formations,
                expected,
            } => {
                let record = saved
                    .as_ref()
                    .filter(|r| r.raw == expected)
                    .ok_or(SessionError::StorageConflict)?;
                if record.scenarios.each_ref().map(|s| s.formation) != formations {
                    return Err(SessionError::InvalidQuery);
                }
                restored = true;
            }
            TacticalLibraryAction::Forget { expected } => {
                if saved.as_ref().is_none_or(|r| r.raw != expected) {
                    return Err(SessionError::StorageConflict);
                }
                self.session.forget_reviewed_artifact(
                    id,
                    ArtifactKind::TacticalScenarios,
                    root,
                    &expected,
                )?;
                saved = None;
            }
        };
        Ok(TacticalLibraryView {
            id: id.into(),
            saved,
            restored,
            archive,
        })
    }
}
