//! Shared local file transaction for the three established single-record libraries.
use super::{Request, ScoutLibraryAction, SquadLibraryAction, TacticalLibraryAction, Workspace};
use managerhub_save_session::{
    ArtifactKind, ReviewedArtifactArchive, SessionError,
    file_export::{ExportSlot, MAX_EXPORT_CHUNK},
};
use std::path::{Path, PathBuf};

pub(crate) enum ArtifactArchiveAction {
    Export {
        expected: String,
        path: PathBuf,
    },
    Review {
        expected: Option<String>,
        path: PathBuf,
    },
    Confirm(Box<ReviewedArtifactArchive>),
}

impl ArtifactArchiveAction {
    pub(crate) fn request(self, id: String, kind: ArtifactKind) -> Request {
        match kind {
            ArtifactKind::SquadPlans => Request::SquadLibrary {
                id,
                action: SquadLibraryAction::Archive(self),
            },
            ArtifactKind::TacticalScenarios => Request::TacticalLibrary {
                id,
                action: TacticalLibraryAction::Archive(self),
            },
            ArtifactKind::ScoutShortlist => Request::ScoutLibrary {
                id,
                action: ScoutLibraryAction::Archive(self),
            },
        }
    }
}

#[derive(Default)]
pub(crate) struct ArtifactArchiveState {
    pub(crate) review: Option<Box<ReviewedArtifactArchive>>,
    pub(crate) exported: bool,
    pub(crate) imported: bool,
}

impl Workspace {
    pub(super) fn artifact_archive_at(
        &self,
        id: &str,
        kind: ArtifactKind,
        root: &Path,
        action: ArtifactArchiveAction,
    ) -> Result<ArtifactArchiveState, SessionError> {
        let mut state = ArtifactArchiveState::default();
        match action {
            ArtifactArchiveAction::Export { expected, path } => {
                let raw = self
                    .session
                    .export_artifact_archive(id, kind, root, &expected)?;
                let mut slot = ExportSlot::default();
                let receipt = slot.begin(
                    &path,
                    "json",
                    raw.len(),
                    root.parent().ok_or(SessionError::InvalidPath)?,
                )?;
                for chunk in raw.as_bytes().chunks(MAX_EXPORT_CHUNK) {
                    slot.append(&receipt, chunk)?;
                }
                slot.finish(&receipt)?;
                state.exported = true;
            }
            ArtifactArchiveAction::Review { expected, path } => {
                state.review = Some(Box::new(self.session.review_artifact_file(
                    id,
                    kind,
                    root,
                    expected.as_deref(),
                    &path,
                )?));
            }
            ArtifactArchiveAction::Confirm(review) => {
                self.session
                    .confirm_artifact_file(id, kind, root, *review)?;
                state.imported = true;
            }
        }
        Ok(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{Response, default_squad_plans};
    use managerhub_domain::tactical::Scenario;
    use managerhub_save_session::{
        ArtifactArchiveStatus, EntityKind, MatchdayPlanKey, SquadPlanInput,
    };
    use std::{fs, process::Command, sync::atomic::AtomicBool};

    fn run(
        workspace: &mut Workspace,
        id: &str,
        kind: ArtifactKind,
        action: ArtifactArchiveAction,
        cancel: &AtomicBool,
    ) -> Result<(Option<String>, ArtifactArchiveState), SessionError> {
        let response = workspace.execute(action.request(id.to_owned(), kind), cancel)?;
        match response {
            Response::SquadLibrary(view) => {
                assert_eq!(view.id, id);
                assert!(view.restored.is_none());
                Ok((view.saved.map(|r| r.raw), view.archive))
            }
            Response::TacticalLibrary(view) => {
                assert_eq!(view.id, id);
                assert!(!view.restored);
                Ok((view.saved.map(|r| r.raw), view.archive))
            }
            Response::ScoutLibrary(view) => {
                assert_eq!(view.id, id);
                assert!(view.restored.is_none());
                Ok((view.saved.map(|r| r.raw), view.archive))
            }
            _ => panic!("expected artifact library"),
        }
    }

    #[test]
    fn native_three_artifact_backups_are_local_frozen_and_never_applied() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            Command::new("node")
                .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .arg("tests/native/generate-fixtures.mjs")
                .arg(dir.path())
                .status()
                .unwrap()
                .success()
        );
        let source = dir.path().join("13.3.3f359652-plain.fm");
        let original = fs::read(&source).unwrap();
        let root = dir.path().join("private").join("artifacts");
        let cancel = AtomicBool::new(false);
        let mut workspace = Workspace::default();
        let Response::Selection(selection) = workspace
            .execute(Request::Open(source.clone()), &cancel)
            .unwrap()
        else {
            panic!("expected selection");
        };
        workspace.artifact_root = Some(root.clone());
        let id = &selection.id;
        let time = "2026-12-01T12:00:00.000Z".to_owned();
        let plans = default_squad_plans();
        let scenarios = plans.each_ref().map(|plan| Scenario::new(plan.formation));
        workspace
            .session
            .save_squad_plans(
                id,
                &root,
                SquadPlanInput {
                    plans,
                    active: MatchdayPlanKey::B,
                    saved_at: time.clone(),
                },
                None,
            )
            .unwrap();
        workspace
            .session
            .save_tactical_scenarios(id, &root, scenarios, time.clone(), None)
            .unwrap();
        let uid = workspace
            .session
            .page(id, EntityKind::Player, 0, 1)
            .unwrap()
            .records[0]
            .uid;
        let player_id = format!("{}:{uid}", &selection.source.sha256[..12]);
        workspace
            .session
            .save_scout_shortlist(id, &root, vec![player_id], time, None)
            .unwrap();

        for (kind, name) in [
            (ArtifactKind::SquadPlans, "squad"),
            (ArtifactKind::TacticalScenarios, "tactical"),
            (ArtifactKind::ScoutShortlist, "scout"),
        ] {
            let expected = workspace
                .session
                .read_artifact(id, kind, &root)
                .unwrap()
                .unwrap();
            let path = dir.path().join(format!("{name}.json"));
            let (saved, state) = run(
                &mut workspace,
                id,
                kind,
                ArtifactArchiveAction::Export {
                    expected: expected.clone(),
                    path: path.clone(),
                },
                &cancel,
            )
            .unwrap();
            assert_eq!(saved.as_deref(), Some(expected.as_str()));
            assert!(state.exported && state.review.is_none() && !state.imported);
            let bytes = fs::read(&path).unwrap();
            assert!(matches!(
                run(
                    &mut workspace,
                    id,
                    kind,
                    ArtifactArchiveAction::Export {
                        expected: expected.clone(),
                        path: path.clone()
                    },
                    &cancel
                ),
                Err(SessionError::StorageConflict)
            ));
            assert_eq!(fs::read(&path).unwrap(), bytes);
            assert!(matches!(
                run(
                    &mut workspace,
                    id,
                    kind,
                    ArtifactArchiveAction::Export {
                        expected: expected.clone(),
                        path: root.join("prohibited.json")
                    },
                    &cancel
                ),
                Err(SessionError::InvalidPath)
            ));
            workspace
                .session
                .forget_reviewed_artifact(id, kind, &root, &expected)
                .unwrap();
            let (saved, mut reviewed) = run(
                &mut workspace,
                id,
                kind,
                ArtifactArchiveAction::Review {
                    expected: None,
                    path: path.clone(),
                },
                &cancel,
            )
            .unwrap();
            assert!(saved.is_none() && !reviewed.imported && !reviewed.exported);
            assert_eq!(
                reviewed.review.as_ref().unwrap().status(),
                ArtifactArchiveStatus::Available
            );
            assert!(
                workspace
                    .session
                    .read_artifact(id, kind, &root)
                    .unwrap()
                    .is_none()
            );
            fs::remove_file(path).unwrap();
            let (saved, imported) = run(
                &mut workspace,
                id,
                kind,
                ArtifactArchiveAction::Confirm(reviewed.review.take().unwrap()),
                &cancel,
            )
            .unwrap();
            assert!(imported.imported && imported.review.is_none() && !imported.exported);
            assert_eq!(saved.as_deref(), Some(expected.as_str()));
        }
        assert_eq!(fs::read(source).unwrap(), original);
        assert!(!workspace.session.has_pending_drafts());
    }
}
