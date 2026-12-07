//! Bounded native typed access to the existing revision- and token-bound v1 library.
use super::Workspace;
use managerhub_save_session::{
    ManualReviewSummary, ReviewedWorkbenchArchive, SavedWorkbenchRecord, SessionError,
    WorkbenchChange, WorkbenchRequest, WorkbenchSnapshot, WorkbenchValue,
    file_export::{ExportSlot, MAX_EXPORT_CHUNK},
};
use std::path::{Path, PathBuf};

pub(crate) struct WorkbenchView {
    pub(crate) request: WorkbenchRequest,
    pub(crate) snapshot: WorkbenchSnapshot,
    pub(crate) records: Vec<SavedWorkbenchRecord>,
    pub(crate) summary: Option<ManualReviewSummary>,
    pub(crate) archive_review: Option<Box<ReviewedWorkbenchArchive>>,
    pub(crate) exported: bool,
    pub(crate) imported: bool,
}
pub(crate) enum WorkbenchAction {
    Read,
    ExportArchive {
        revision: String,
        expected: String,
        path: PathBuf,
    },
    ReviewArchive {
        revision: String,
        expected: Option<String>,
        path: PathBuf,
    },
    ConfirmArchive(Box<ReviewedWorkbenchArchive>),
    Save {
        revision: String,
        expected: Option<String>,
        value: WorkbenchValue,
    },
    Remove {
        revision: String,
        expected: Option<String>,
        record_id: String,
    },
}
impl Workspace {
    pub(super) fn workbench_at(
        &self,
        id: &str,
        request: WorkbenchRequest,
        action: WorkbenchAction,
        root: &Path,
    ) -> Result<WorkbenchView, SessionError> {
        let mut archive_review = None;
        let mut exported = false;
        let mut imported = false;
        let snapshot = match action {
            WorkbenchAction::Read => self.session.read_workbench(id, &request, root)?,
            WorkbenchAction::ExportArchive {
                revision,
                expected,
                path,
            } => {
                let (raw, current) = self
                    .session
                    .export_workbench_archive(id, &request, root, &revision, &expected)?;
                let mut slot = ExportSlot::default();
                let private = root.parent().ok_or(SessionError::InvalidPath)?;
                let receipt = slot.begin(&path, "json", raw.len(), private)?;
                for chunk in raw.as_bytes().chunks(MAX_EXPORT_CHUNK) {
                    slot.append(&receipt, chunk)?;
                }
                slot.finish(&receipt)?;
                exported = true;
                current
            }
            WorkbenchAction::ReviewArchive {
                revision,
                expected,
                path,
            } => {
                let (reviewed, current) = self.session.review_workbench_archive(
                    id,
                    &request,
                    root,
                    &revision,
                    expected.as_deref(),
                    &path,
                )?;
                archive_review = Some(Box::new(reviewed));
                current
            }
            WorkbenchAction::ConfirmArchive(review) => {
                imported = true;
                self.session
                    .confirm_workbench_archive(id, &request, root, *review)?
            }
            WorkbenchAction::Save {
                revision,
                expected,
                value,
            } => {
                if value.kind() != request.kind {
                    return Err(SessionError::InvalidQuery);
                }
                let now = chrono::Utc::now();
                let record_id = format!("native-{}-{}", std::process::id(), now.timestamp_micros());
                let change = WorkbenchChange::Save {
                    record_id,
                    saved_at: now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                    value: value.into_json()?,
                };
                self.session.change_workbench(
                    id,
                    &request,
                    root,
                    &revision,
                    expected.as_deref(),
                    change,
                )?
            }
            WorkbenchAction::Remove {
                revision,
                expected,
                record_id,
            } => self.session.change_workbench(
                id,
                &request,
                root,
                &revision,
                expected.as_deref(),
                WorkbenchChange::Remove { record_id },
            )?,
        };
        let records = snapshot.records()?;
        let summary = (request.kind == managerhub_save_session::WorkbenchKind::Review).then(|| {
            managerhub_save_session::summarize_manual_reviews(records.iter().filter_map(|record| {
                match &record.value {
                    WorkbenchValue::Review(value) => Some(value),
                    _ => None,
                }
            }))
        });
        Ok(WorkbenchView {
            request,
            snapshot,
            records,
            summary,
            archive_review,
            exported,
            imported,
        })
    }
}
