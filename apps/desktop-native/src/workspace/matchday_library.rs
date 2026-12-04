//! Bounded native typed access to the existing revision- and token-bound v1 library.
use super::Workspace;
use managerhub_save_session::{
    ManualReviewSummary, SavedWorkbenchRecord, SessionError, WorkbenchChange, WorkbenchRequest,
    WorkbenchSnapshot, WorkbenchValue,
};
use std::path::Path;

pub(crate) struct WorkbenchView {
    pub(crate) request: WorkbenchRequest,
    pub(crate) snapshot: WorkbenchSnapshot,
    pub(crate) records: Vec<SavedWorkbenchRecord>,
    pub(crate) summary: Option<ManualReviewSummary>,
}
pub(crate) enum WorkbenchAction {
    Read,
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
        let snapshot = match action {
            WorkbenchAction::Read => self.session.read_workbench(id, &request, root)?,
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
        })
    }
}
