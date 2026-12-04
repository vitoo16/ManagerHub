//! Explicit named development scenarios, in the same private v1 store as Tauri.
use super::Workspace;
use chrono::{SecondsFormat, Utc};
use managerhub_domain::development::Scenario;
use managerhub_save_session::{
    DevelopmentLibrarySnapshot, DevelopmentRebase, DevelopmentRecord, MAX_DEVELOPMENT_RECORDS,
    SessionError,
};
use std::path::{Path, PathBuf};

pub(crate) struct LibraryView {
    pub(crate) id: String,
    pub(crate) uid: i32,
    pub(crate) snapshot: DevelopmentLibrarySnapshot,
    pub(crate) records: Vec<DevelopmentRecord>,
    pub(crate) rebase: Option<DevelopmentRebase>,
    pub(crate) restore: Option<Scenario>,
}
pub(crate) enum LibraryAction {
    Read,
    Change {
        revision: String,
        expected: Option<String>,
        change: LibraryChange,
    },
}
pub(crate) enum LibraryChange {
    Save { name: String, scenario: Scenario },
    Forget { record_id: String },
    Rename { record_id: String, name: String },
    Duplicate { record_id: String, name: String },
    Restore { record_id: String },
    ReviewRebase { record_id: String },
}

pub(super) fn artifact_root() -> Result<PathBuf, SessionError> {
    // Matches Tauri's app_local_data_dir() and its established bundle identifier.
    dirs::data_local_dir()
        .map(|path| path.join("com.managerhub.desktop").join("artifacts-v1"))
        .ok_or(SessionError::Io)
}

fn add_record(
    records: &mut Vec<DevelopmentRecord>,
    name: String,
    revision: String,
    scenario: Scenario,
) -> Result<(), SessionError> {
    if records.len() >= MAX_DEVELOPMENT_RECORDS {
        return Err(SessionError::StorageLimit);
    }
    let now = Utc::now();
    let id = (0..=MAX_DEVELOPMENT_RECORDS)
        .map(|i| format!("scenario-{}-{i}", now.timestamp_millis()))
        .find(|id| !records.iter().any(|record| &record.id == id))
        .ok_or(SessionError::StorageLimit)?;
    records.insert(
        0,
        DevelopmentRecord {
            id,
            name: name.trim().into(),
            saved_at: now.to_rfc3339_opts(SecondsFormat::Millis, true),
            revision,
            scenario,
        },
    );
    Ok(())
}

impl Workspace {
    pub(super) fn development_library_at(
        &self,
        id: &str,
        uid: i32,
        action: LibraryAction,
        root: &Path,
    ) -> Result<LibraryView, SessionError> {
        let mut snapshot = self.session.read_development_library(id, uid, root)?;
        let mut records = snapshot.records()?;
        let LibraryAction::Change {
            revision,
            expected,
            change,
        } = action
        else {
            return Ok(LibraryView {
                id: id.into(),
                uid,
                snapshot,
                records,
                rebase: None,
                restore: None,
            });
        };
        if snapshot.revision != revision {
            return Err(SessionError::StaleSelection);
        }
        if snapshot.token != expected {
            return Err(SessionError::StorageConflict);
        }
        let index = |record_id: &str| {
            records
                .iter()
                .position(|r| r.id == record_id)
                .ok_or(SessionError::InvalidQuery)
        };
        match change {
            LibraryChange::Save { name, scenario } => {
                add_record(&mut records, name, revision.clone(), scenario)?;
            }
            LibraryChange::Forget { record_id } => {
                let i = index(&record_id)?;
                records.remove(i);
            }
            LibraryChange::Rename { record_id, name } => {
                let i = index(&record_id)?;
                records[i].name = name.trim().into();
            }
            LibraryChange::Duplicate { record_id, name } => {
                let record = records[index(&record_id)?].clone();
                add_record(&mut records, name, record.revision, record.scenario)?;
            }
            LibraryChange::Restore { record_id } => {
                let record = &records[index(&record_id)?];
                if record.revision != revision {
                    return Err(SessionError::StaleSelection);
                }
                let restore = Some(record.scenario.clone());
                return Ok(LibraryView {
                    id: id.into(),
                    uid,
                    snapshot,
                    records,
                    rebase: None,
                    restore,
                });
            }
            LibraryChange::ReviewRebase { record_id } => {
                let rebase = self.session.preview_development_rebase(
                    id,
                    uid,
                    root,
                    &revision,
                    expected.as_deref(),
                    &record_id,
                )?;
                return Ok(LibraryView {
                    id: id.into(),
                    uid,
                    snapshot,
                    records,
                    rebase: Some(rebase),
                    restore: None,
                });
            }
        }
        let raw = snapshot.proposed_raw(records)?;
        snapshot = self.session.write_development_library(
            id,
            uid,
            root,
            &revision,
            expected.as_deref(),
            &raw,
        )?;
        records = snapshot.records()?;
        Ok(LibraryView {
            id: id.into(),
            uid,
            snapshot,
            records,
            rebase: None,
            restore: None,
        })
    }
}
