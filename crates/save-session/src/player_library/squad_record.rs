//! Explicit v1 A/B plan preferences attached to the imported dataset fingerprint.
use super::{OpenRoster, export_imported_file};
use crate::{
    MatchdayPlanKey, SavedSquadPlans, SessionError, SquadPlanInput,
    artifacts::{self, MAX_RECORD_BYTES, lock_catalogue},
    artifacts::{ArtifactArchiveStatus, ArtifactKind},
    reports::squad_csv,
};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

const LOCK: &str = "imported-squad.lock";
const MAX_BACKUP_BYTES: usize = MAX_RECORD_BYTES * 2 + 512;

pub enum ImportedSquadStorageAction {
    Read,
    Save {
        input: Box<SquadPlanInput>,
        expected: Option<String>,
    },
    Restore {
        expected: String,
    },
    Forget {
        expected: String,
    },
    ExportCsv {
        plans: Box<[managerhub_domain::squad::Plan; 2]>,
        club: Option<String>,
        path: PathBuf,
    },
    ExportBackup {
        path: PathBuf,
        expected: String,
    },
    ReviewBackup {
        path: PathBuf,
    },
    ConfirmBackup {
        sha256: String,
    },
    CancelBackup,
}

#[derive(Debug)]
pub struct SquadBackupPreview {
    pub sha256: String,
    pub saved_at: String,
    pub active: MatchdayPlanKey,
    pub pins: [usize; 2],
    pub exclusions: [usize; 2],
    pub status: ArtifactArchiveStatus,
}
fn preview(
    sha256: String,
    record: &SavedSquadPlans,
    status: ArtifactArchiveStatus,
) -> SquadBackupPreview {
    SquadBackupPreview {
        sha256,
        saved_at: record.saved_at.clone(),
        active: record.active,
        pins: std::array::from_fn(|i| record.plans[i].locked_slots.len()),
        exclusions: std::array::from_fn(|i| record.plans[i].excluded_player_ids.len()),
        status,
    }
}

#[derive(Debug)]
pub struct ImportedSquadStorage {
    pub saved: Option<SavedSquadPlans>,
    pub can_persist: bool,
    pub storage_blocked: bool,
    // Only the constrained identities (not attributes); returned on explicit restore.
    pub restored_names: Option<BTreeMap<String, String>>,
    pub preview: Option<SquadBackupPreview>,
    pub exported: bool,
}

impl OpenRoster {
    pub fn cancel_squad_review(&mut self) {
        self.pending_squad_backup = None;
    }

    fn saved_squad_path(&self, root: &Path) -> Result<PathBuf, SessionError> {
        let digest = self.shortlist.digest().ok_or(SessionError::InvalidQuery)?;
        Ok(root.join(format!("squad-export-{digest}.json")))
    }

    fn decode_imported_squad(&self, raw: &str) -> Result<SavedSquadPlans, SessionError> {
        let digest = self.shortlist.digest().ok_or(SessionError::InvalidQuery)?;
        artifacts::validated_squad_record(raw, digest, |plans| {
            self.validate_imported_plans(plans, true)
        })
    }

    fn read_imported_squad(&self, root: &Path) -> Result<Option<SavedSquadPlans>, SessionError> {
        if self.shortlist.digest().is_none() {
            return Ok(None);
        }
        artifacts::read_record(root, &self.saved_squad_path(root)?, MAX_RECORD_BYTES)?
            .map(|raw| self.decode_imported_squad(&raw))
            .transpose()
    }

    fn expected_imported_squad(
        &self,
        root: &Path,
        expected: Option<&str>,
    ) -> Result<Option<SavedSquadPlans>, SessionError> {
        let saved = self.read_imported_squad(root)?;
        if saved.as_ref().map(|s| s.raw.as_str()) != expected {
            return Err(SessionError::StorageConflict);
        }
        Ok(saved)
    }

    pub fn imported_squad_storage(
        &mut self,
        roster_root: &Path,
        artifact_root: &Path,
        expected_token: &str,
        action: ImportedSquadStorageAction,
    ) -> Result<ImportedSquadStorage, SessionError> {
        use ImportedSquadStorageAction as A;
        let _catalogue = self.guard_planning(roster_root, expected_token)?;
        if !matches!(action, A::ConfirmBackup { .. }) {
            self.cancel_squad_review();
        }
        let _artifact = if matches!(
            action,
            A::Save { .. } | A::Restore { .. } | A::Forget { .. } | A::ConfirmBackup { .. }
        ) {
            self.saved_squad_path(artifact_root)?;
            Some(lock_catalogue(artifact_root, LOCK)?)
        } else {
            None
        };
        let mut review = None;
        let mut exported = false;
        match action {
            A::Read | A::CancelBackup => {}
            A::Save { input, expected } => {
                let path = self.saved_squad_path(artifact_root)?;
                self.expected_imported_squad(artifact_root, expected.as_deref())?;
                // Check bounds/membership before serializing any caller-supplied IDs.
                self.validate_imported_plans(&input.plans, true)?;
                let raw = artifacts::squad_record_json(
                    self.shortlist.digest().ok_or(SessionError::InvalidQuery)?,
                    *input,
                )?;
                let record = self.decode_imported_squad(&raw)?;
                artifacts::persist_record(artifact_root, &path, &record.raw, expected.is_none())?;
            }
            A::Restore { expected } => {
                // Read once under lock; the record and names must describe the same revision.
                let record = self
                    .expected_imported_squad(artifact_root, Some(&expected))?
                    .ok_or(SessionError::StorageConflict)?;
                let ids: HashSet<_> = record
                    .plans
                    .iter()
                    .flat_map(|plan| plan.locked_slots.values().chain(&plan.excluded_player_ids))
                    .collect();
                let restored_names = Some(
                    self.data
                        .players
                        .iter()
                        .filter(|p| ids.contains(&p.id))
                        .map(|p| (p.id.clone(), p.name.clone()))
                        .collect(),
                );
                return Ok(ImportedSquadStorage {
                    saved: Some(record),
                    can_persist: true,
                    storage_blocked: false,
                    restored_names,
                    preview: None,
                    exported: false,
                });
            }
            A::Forget { expected } => {
                let path = self.saved_squad_path(artifact_root)?;
                self.expected_imported_squad(artifact_root, Some(&expected))?
                    .ok_or(SessionError::StorageConflict)?;
                artifacts::regular_file(&path)?.ok_or(SessionError::StorageConflict)?;
                fs::remove_file(path)?;
                #[cfg(unix)]
                fs::File::open(artifact_root)?.sync_all()?;
            }
            A::ExportCsv { plans, club, path } => {
                let squad = self.solve_imported_squad(&plans, club.as_deref())?;
                let label = club.as_ref().map_or_else(
                    || "game_export (provisional)".to_owned(),
                    |club| format!("game_export (provisional; observed club: {club})"),
                );
                let interpretation = if club.is_some() {
                    "User-exported provisional attributes; exact observed club group, not verified membership. Role-fit heuristic only. Not CA/PA or predicted match performance."
                } else {
                    "User-exported provisional attributes; role-fit heuristic only. Not CA/PA or predicted match performance."
                };
                let report = squad_csv(&squad.solutions, &label, interpretation)?;
                export_imported_file(artifact_root, &path, "csv", &report.csv)?;
                exported = true;
            }
            A::ExportBackup { path, expected } => {
                let saved = self
                    .expected_imported_squad(artifact_root, Some(&expected))?
                    .ok_or(SessionError::StorageConflict)?;
                let raw = artifacts::encode_archive(ArtifactKind::SquadPlans, saved.raw)?;
                export_imported_file(artifact_root, &path, "json", &raw)?;
                exported = true;
            }
            A::ReviewBackup { path } => {
                let raw = crate::read_bounded_json_path(&path, MAX_BACKUP_BYTES)?;
                let archive = artifacts::decode_archive(ArtifactKind::SquadPlans, &raw)?;
                let record = self.decode_imported_squad(&archive.raw)?;
                let status = match self.read_imported_squad(artifact_root)? {
                    Some(old) if old.raw == record.raw => ArtifactArchiveStatus::Identical,
                    Some(_) => ArtifactArchiveStatus::Conflict,
                    None => ArtifactArchiveStatus::Available,
                };
                review = Some(preview(archive.sha256.clone(), &record, status));
                if status == ArtifactArchiveStatus::Available {
                    self.pending_squad_backup = Some(archive);
                }
            }
            A::ConfirmBackup { sha256 } => {
                let archive = self
                    .pending_squad_backup
                    .take()
                    .filter(|a| a.sha256 == sha256)
                    .ok_or(SessionError::StorageConflict)?;
                self.expected_imported_squad(artifact_root, None)?;
                let record = self.decode_imported_squad(&archive.raw)?;
                let path = self.saved_squad_path(artifact_root)?;
                artifacts::persist_record(artifact_root, &path, &record.raw, true)?;
                review = Some(preview(sha256, &record, ArtifactArchiveStatus::Restored));
            }
        }
        let (saved, storage_blocked) = match self.read_imported_squad(artifact_root) {
            Ok(saved) => (saved, false),
            Err(_) => (None, true),
        };
        Ok(ImportedSquadStorage {
            saved,
            can_persist: self.shortlist.digest().is_some(),
            storage_blocked,
            restored_names: None,
            preview: review,
            exported,
        })
    }
}
