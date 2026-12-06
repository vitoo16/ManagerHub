//! Explicit v1 A/B plan preferences attached to the imported dataset fingerprint.
use super::OpenRoster;
use crate::{
    SavedSquadPlans, SessionError, SquadPlanInput,
    artifacts::{self, MAX_RECORD_BYTES, lock_catalogue},
};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

const LOCK: &str = "imported-squad.lock";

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
}

#[derive(Debug)]
pub struct ImportedSquadStorage {
    pub saved: Option<SavedSquadPlans>,
    pub can_persist: bool,
    pub storage_blocked: bool,
    // Only the constrained identities (not attributes); returned on explicit restore.
    pub restored_names: Option<BTreeMap<String, String>>,
}

impl OpenRoster {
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
        &self,
        roster_root: &Path,
        artifact_root: &Path,
        expected_token: &str,
        action: ImportedSquadStorageAction,
    ) -> Result<ImportedSquadStorage, SessionError> {
        use ImportedSquadStorageAction as A;
        let _catalogue = self.guard_planning(roster_root, expected_token)?;
        let _artifact = if matches!(action, A::Read) {
            None
        } else {
            self.saved_squad_path(artifact_root)?;
            Some(lock_catalogue(artifact_root, LOCK)?)
        };
        match action {
            A::Read => {}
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
        })
    }
}
