//! App-global Save Library, with only compact historical metadata in the UI.
use super::Workspace;
use chrono::{SecondsFormat, Utc};
use managerhub_save_session::{
    SessionError,
    file_export::{ExportSlot, MAX_EXPORT_CHUNK},
    inspection_library::{self as library, ArchiveReview, InspectionSummary},
};
use std::path::PathBuf;

pub(crate) enum InspectionAction {
    Read,
    Save {
        id: String,
        expected: Option<String>,
    },
    Remove {
        id: String,
        expected: String,
    },
    Export {
        path: PathBuf,
        expected: String,
    },
    ReviewImport {
        path: PathBuf,
    },
    ConfirmImport {
        expected: Option<String>,
    },
    CancelImport,
}

pub(crate) struct InspectionView {
    pub(crate) token: Option<String>,
    pub(crate) records: Vec<InspectionSummary>,
    pub(crate) review: Option<ArchiveReview>,
    pub(crate) exported: bool,
}

pub(super) struct PendingArchive {
    token: Option<String>,
    raw: String,
}

impl Workspace {
    pub(super) fn inspection_library(
        &mut self,
        action: InspectionAction,
    ) -> Result<InspectionView, SessionError> {
        let private = self.artifact_root()?;
        let private = private.parent().ok_or(SessionError::InvalidPath)?;
        let root = private.join("library-v1");
        let mut snapshot = library::read(&root)?;
        let mut review = None;
        let mut exported = false;
        if !matches!(&action, InspectionAction::ConfirmImport { .. }) {
            self.pending_inspection_archive = None;
        }
        match action {
            InspectionAction::Read | InspectionAction::CancelImport => {}
            InspectionAction::Save { id, expected } => {
                snapshot = Some(self.session.save_inspection(
                    &id,
                    &root,
                    expected.as_deref(),
                    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
                )?);
            }
            InspectionAction::Remove { id, expected } => {
                snapshot = Some(library::remove(&root, &expected, &id)?);
            }
            InspectionAction::Export { path, expected } => {
                let current = snapshot
                    .as_ref()
                    .filter(|s| s.token == expected)
                    .ok_or(SessionError::StorageConflict)?;
                let raw = current.archive()?;
                let mut slot = ExportSlot::default();
                let receipt = slot.begin(&path, "json", raw.len(), private)?;
                for chunk in raw.as_bytes().chunks(MAX_EXPORT_CHUNK) {
                    slot.append(&receipt, chunk)?;
                }
                slot.finish(&receipt)?;
                exported = true;
            }
            InspectionAction::ReviewImport { path } => {
                let raw = library::read_archive_path(&path)?;
                review = Some(library::review_archive(&raw, snapshot.as_ref())?);
                self.pending_inspection_archive = Some(PendingArchive {
                    token: snapshot.as_ref().map(|s| s.token.clone()),
                    raw,
                });
            }
            InspectionAction::ConfirmImport { expected } => {
                let pending = self
                    .pending_inspection_archive
                    .take()
                    .ok_or(SessionError::InvalidQuery)?;
                if pending.token != expected {
                    return Err(SessionError::StorageConflict);
                }
                snapshot = Some(library::import_archive(
                    &root,
                    expected.as_deref(),
                    &pending.raw,
                )?);
            }
        }
        Ok(InspectionView {
            token: snapshot.as_ref().map(|s| s.token.clone()),
            records: snapshot.as_ref().map_or_else(Vec::new, |s| s.summaries()),
            review,
            exported,
        })
    }
}
