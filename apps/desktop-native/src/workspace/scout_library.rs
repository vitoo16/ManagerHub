//! Career-bound shortlist contains only canonical IDs, not duplicated player data.
use super::{ArtifactArchiveAction, ArtifactArchiveState, Workspace};
use managerhub_save_session::{
    ArtifactKind, SavedScoutShortlist, ScoutRequest, SessionError, SessionScout,
};
use std::path::Path;

pub(crate) struct ScoutLibraryView {
    pub(crate) id: String,
    pub(crate) archive: ArtifactArchiveState,
    pub(crate) saved: Option<SavedScoutShortlist>,
    pub(crate) restored: Option<Box<SessionScout>>,
}
pub(crate) enum ScoutLibraryAction {
    Read,
    Archive(ArtifactArchiveAction),
    Save {
        ids: Vec<String>,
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
    pub(super) fn scout_library_at(
        &self,
        id: &str,
        action: ScoutLibraryAction,
        root: &Path,
    ) -> Result<ScoutLibraryView, SessionError> {
        let mut saved = self.session.read_saved_scout_shortlist(id, root)?;
        let mut restored = None;
        let mut archive = ArtifactArchiveState::default();
        match action {
            ScoutLibraryAction::Read => {}
            ScoutLibraryAction::Archive(action) => {
                archive =
                    self.artifact_archive_at(id, ArtifactKind::ScoutShortlist, root, action)?;
                saved = self.session.read_saved_scout_shortlist(id, root)?;
            }

            ScoutLibraryAction::Save { ids, expected } => {
                saved = Some(self.session.save_scout_shortlist(
                    id,
                    root,
                    ids,
                    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                    expected.as_deref(),
                )?);
            }
            ScoutLibraryAction::Restore { expected } => {
                let record = saved
                    .as_ref()
                    .filter(|r| r.raw == expected)
                    .ok_or(SessionError::StorageConflict)?;
                restored = Some(Box::new(self.session.scout(
                    id,
                    ScoutRequest::Shortlist {
                        ids: record.player_ids.clone(),
                    },
                )?));
            }
            ScoutLibraryAction::Forget { expected } => {
                if saved.as_ref().is_none_or(|r| r.raw != expected) {
                    return Err(SessionError::StorageConflict);
                }
                self.session.forget_reviewed_artifact(
                    id,
                    ArtifactKind::ScoutShortlist,
                    root,
                    &expected,
                )?;
                saved = None;
            }
        }
        Ok(ScoutLibraryView {
            id: id.into(),
            saved,
            restored,
            archive,
        })
    }
}
