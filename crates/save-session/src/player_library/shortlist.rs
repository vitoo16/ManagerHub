//! Source-bound imported scouting. No data duplication or decoded-career access.
use super::{LOCK, OpenRoster, Player, PlayerRow, compare, digest, lock_catalogue};
use crate::{
    MAX_SHORTLIST, SavedScoutShortlist, SessionError,
    artifacts::{self, Archive, ArtifactArchiveStatus, ArtifactKind},
    file_export::{ExportSlot, MAX_EXPORT_CHUNK},
    reports::Csv,
};
use managerhub_domain::roles::{ScoredRole, analyze_roles, score_baseline};
use serde::Deserialize;
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

const MAX_HASH_BYTES: usize = 24_000_000;
const MAX_RECORD_BYTES: usize = 5_000;
const MAX_BACKUP_BYTES: usize = MAX_RECORD_BYTES * 2 + 512;
const SHORTLIST_LOCK: &str = "imported-scout.lock";

// The browser hashes JSON.stringify({fileName,source,players,attributeColumns}).
// Borrow original compact JSON values rather than reserialize the BTreeMap of
// attributes (which would reorder keys) or allocate another decoded roster.
pub(super) fn roster_digest(raw: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Record<'a> {
        #[serde(borrow)]
        dataset: Fields<'a>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Fields<'a> {
        #[serde(borrow)]
        file_name: &'a RawValue,
        #[serde(borrow)]
        source: &'a RawValue,
        #[serde(borrow)]
        players: &'a RawValue,
        #[serde(borrow)]
        attribute_columns: &'a RawValue,
    }
    let f = serde_json::from_str::<Record<'_>>(raw).ok()?.dataset;
    let fields = [f.file_name, f.source, f.players, f.attribute_columns];
    let keys = [
        r#"{"fileName":"#,
        r#","source":"#,
        r#","players":"#,
        r#","attributeColumns":"#,
    ];
    let len = 1
        + keys.iter().map(|k| k.len()).sum::<usize>()
        + fields.iter().map(|f| f.get().len()).sum::<usize>();
    if len > MAX_HASH_BYTES
        || !fields
            .iter()
            .all(|f| crate::portable_json::compact_record(f.get()))
    {
        return None;
    }
    let mut hash = Sha256::new();
    for (key, field) in keys.into_iter().zip(fields) {
        hash.update(key.as_bytes());
        hash.update(field.get().as_bytes());
    }
    hash.update(b"}");
    Some(format!("{:x}", hash.finalize()))
}

#[derive(Default)]
pub(super) struct State {
    digest: Option<String>,
    token: String,
    ids: Vec<String>,
    pending: Option<Archive>,
}
impl State {
    pub(super) fn digest(&self) -> Option<&str> {
        self.digest.as_deref()
    }

    pub(super) fn token(&self) -> &str {
        &self.token
    }

    pub(super) fn new(digest: Option<String>, token: String) -> Self {
        Self {
            digest,
            token,
            ..Default::default()
        }
    }
}

pub enum ImportedShortlistAction {
    Read,
    Add(String),
    Remove(String),
    Compare {
        role: String,
        reference: Option<String>,
    },
    SlotDepth {
        club: String,
        formation: managerhub_domain::squad::Formation,
        slot_id: String,
        trial_id: Option<String>,
    },
    Save {
        expected: Option<String>,
        saved_at: String,
    },
    Restore {
        expected: String,
    },
    Forget {
        expected: String,
    },
    ExportCsv {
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
pub struct ImportedShortlistRow {
    pub player: PlayerRow,
    pub best_role: Option<ScoredRole<'static>>,
}
#[derive(Debug)]
pub struct ImportedRoleRow {
    pub player: PlayerRow,
    pub fit: ScoredRole<'static>,
}
#[derive(Debug)]
pub struct ImportedRoleComparison {
    pub rows: Vec<ImportedRoleRow>,
    pub reference: Option<ImportedRoleRow>,
}
#[derive(Debug)]
pub struct BackupPreview {
    pub sha256: String,
    pub saved_at: String,
    pub count: usize,
    pub status: ArtifactArchiveStatus,
}
#[derive(Debug)]
pub struct ImportedShortlistView {
    pub rows: Vec<ImportedShortlistRow>,
    pub saved: Option<SavedScoutShortlist>,
    pub can_persist: bool,
    pub storage_blocked: bool,
    pub comparison: Option<ImportedRoleComparison>,
    pub slot_need: Option<Box<crate::SlotNeed<Option<String>>>>,
    pub preview: Option<BackupPreview>,
    pub exported: bool,
}

impl OpenRoster {
    pub fn cancel_shortlist_review(&mut self) {
        self.shortlist.pending = None;
    }
    fn shortlist_player(&self, id: &str) -> Result<&Player, SessionError> {
        self.data
            .players
            .iter()
            .find(|p| p.id == id)
            .ok_or(SessionError::InvalidQuery)
    }
    fn validate_shortlist(&self, ids: &[String]) -> Result<(), SessionError> {
        if ids.len() > MAX_SHORTLIST || ids.iter().collect::<HashSet<_>>().len() != ids.len() {
            return Err(SessionError::InvalidQuery);
        }
        for id in ids {
            self.shortlist_player(id)?;
        }
        Ok(())
    }
    fn shortlist_rows(&self) -> Result<Vec<ImportedShortlistRow>, SessionError> {
        self.shortlist
            .ids
            .iter()
            .map(|id| {
                let player = self.shortlist_player(id)?;
                Ok(ImportedShortlistRow {
                    player: player.into(),
                    best_role: analyze_roles("FM2013", |key| player.attributes.get(key).copied())
                        .into_iter()
                        .find(|role| role.score.is_some()),
                })
            })
            .collect()
    }
    fn shortlist_comparison(
        &self,
        role: &str,
        reference: Option<&str>,
    ) -> Result<ImportedRoleComparison, SessionError> {
        score_baseline(role, |_| None).ok_or(SessionError::InvalidQuery)?;
        let row = |id: &str| {
            let player = self.shortlist_player(id)?;
            Ok(ImportedRoleRow {
                player: player.into(),
                fit: score_baseline(role, |key| player.attributes.get(key).copied())
                    .ok_or(SessionError::InvalidQuery)?,
            })
        };
        let mut rows = self
            .shortlist
            .ids
            .iter()
            .map(|id| row(id))
            .collect::<Result<Vec<_>, SessionError>>()?;
        rows.sort_by(|a, b| {
            b.fit
                .score
                .cmp(&a.fit.score)
                .then_with(|| b.fit.coverage.total_cmp(&a.fit.coverage))
        });
        Ok(ImportedRoleComparison {
            rows,
            reference: reference.map(row).transpose()?,
        })
    }
    fn saved_path(&self, root: &Path) -> Result<PathBuf, SessionError> {
        // Separate imported-export and native-save scopes even if a fingerprint coincides.
        let digest = self
            .shortlist
            .digest
            .as_deref()
            .ok_or(SessionError::InvalidQuery)?;
        Ok(root.join(format!("scout-export-{digest}.json")))
    }
    fn decode_shortlist(&self, raw: &str) -> Result<SavedScoutShortlist, SessionError> {
        artifacts::validated_scout_record(
            raw,
            self.shortlist
                .digest
                .as_deref()
                .ok_or(SessionError::InvalidQuery)?,
            |ids| self.validate_shortlist(ids),
        )
    }
    fn read_shortlist(&self, root: &Path) -> Result<Option<SavedScoutShortlist>, SessionError> {
        if self.shortlist.digest.is_none() {
            return Ok(None);
        }
        artifacts::read_record(root, &self.saved_path(root)?, MAX_RECORD_BYTES)?
            .map(|raw| self.decode_shortlist(&raw))
            .transpose()
    }
    fn expected_shortlist(
        &self,
        root: &Path,
        expected: Option<&str>,
    ) -> Result<Option<SavedScoutShortlist>, SessionError> {
        let saved = self.read_shortlist(root)?;
        if saved.as_ref().map(|r| r.raw.as_str()) != expected {
            return Err(SessionError::StorageConflict);
        }
        Ok(saved)
    }
    fn shortlist_csv(&self) -> Result<String, SessionError> {
        let mut csv = Csv::new(&[
            "Player",
            "Position",
            "Club",
            "Age",
            "Best observed role (heuristic)",
            "Role fit / 100 (heuristic)",
            "Attribute coverage (%)",
            "Source",
            "Interpretation",
        ]);
        for row in self.shortlist_rows()? {
            let role = row.best_role.as_ref();
            csv.row([
                row.player.name,
                row.player.position.unwrap_or_default(),
                row.player.club.unwrap_or_default(),
                row.player.age.map_or_else(String::new, |v| v.to_string()),
                role.map_or_else(String::new, |r| r.title.to_owned()),
                role.and_then(|r| r.score).map_or_else(String::new, |v| v.to_string()),
                role.map_or_else(String::new, |r| ((r.coverage * 100.).round() as u8).to_string()),
                "game_export (provisional)".into(),
                "Observed exported attributes only; not verified CA/PA, transfer value or a signing recommendation.".into(),
            ]);
        }
        Ok(csv.finish()?.csv)
    }
    fn export_shortlist_file(
        &self,
        root: &Path,
        path: &Path,
        extension: &str,
        raw: &str,
    ) -> Result<(), SessionError> {
        let private = root.parent().ok_or(SessionError::InvalidPath)?;
        let mut slot = ExportSlot::default();
        let receipt = slot.begin(path, extension, raw.len(), private)?;
        for chunk in raw.as_bytes().chunks(MAX_EXPORT_CHUNK) {
            slot.append(&receipt, chunk)?;
        }
        slot.finish(&receipt)?;
        Ok(())
    }

    /// The catalogue lock is acquired before the artifact lock so a stale
    /// roster cannot publish a user record. Both use existing bounded IO.
    pub fn imported_shortlist(
        &mut self,
        roster_root: &Path,
        artifact_root: &Path,
        expected_token: &str,
        action: ImportedShortlistAction,
    ) -> Result<ImportedShortlistView, SessionError> {
        use ImportedShortlistAction as A;
        if expected_token != self.shortlist.token {
            return Err(SessionError::StorageConflict);
        }
        let _catalogue = lock_catalogue(roster_root, LOCK)?;
        let catalogue = compare(roster_root, Some(expected_token))?;
        if !catalogue.pending.is_empty()
            || !catalogue.entries.iter().any(|e| e.summary == self.summary)
        {
            return Err(SessionError::StaleSelection);
        }
        // Exactly the reviewed backup survives until confirmation. Any other
        // shortlist action cancels it (never silently imports or overwrites).
        if !matches!(action, A::ConfirmBackup { .. }) {
            self.shortlist.pending = None;
        }
        let mut comparison = None;
        let mut slot_need = None;
        let mut preview = None;
        let mut exported = false;
        match action {
            A::Read | A::CancelBackup => {}
            A::Add(id) => {
                self.shortlist_player(&id)?;
                if self.shortlist.ids.contains(&id) || self.shortlist.ids.len() >= MAX_SHORTLIST {
                    return Err(SessionError::InvalidQuery);
                }
                self.shortlist.ids.push(id);
            }
            A::Remove(id) => {
                let index = self
                    .shortlist
                    .ids
                    .iter()
                    .position(|p| p == &id)
                    .ok_or(SessionError::InvalidQuery)?;
                self.shortlist.ids.remove(index);
            }
            A::Compare { role, reference } => {
                comparison = Some(self.shortlist_comparison(&role, reference.as_deref())?);
            }
            A::SlotDepth {
                club,
                formation,
                slot_id,
                trial_id,
            } => {
                slot_need = Some(Box::new(self.analyze_slot_need(
                    &self.shortlist.ids,
                    &club,
                    formation,
                    &slot_id,
                    trial_id.as_deref(),
                )?));
            }
            A::Save { expected, saved_at } => {
                let path = self.saved_path(artifact_root)?;
                let _lock = lock_catalogue(artifact_root, SHORTLIST_LOCK)?;
                self.expected_shortlist(artifact_root, expected.as_deref())?;
                let raw = artifacts::scout_record_json(
                    self.shortlist
                        .digest
                        .as_deref()
                        .ok_or(SessionError::InvalidQuery)?,
                    self.shortlist.ids.clone(),
                    saved_at,
                )?;
                let record = self.decode_shortlist(&raw)?;
                artifacts::persist_record(artifact_root, &path, &record.raw, expected.is_none())?;
            }
            A::Restore { expected } => {
                let record = self
                    .expected_shortlist(artifact_root, Some(&expected))?
                    .ok_or(SessionError::StorageConflict)?;
                self.shortlist.ids = record.player_ids;
            }
            A::Forget { expected } => {
                let path = self.saved_path(artifact_root)?;
                let _lock = lock_catalogue(artifact_root, SHORTLIST_LOCK)?;
                self.expected_shortlist(artifact_root, Some(&expected))?
                    .ok_or(SessionError::StorageConflict)?;
                artifacts::regular_file(&path)?.ok_or(SessionError::StorageConflict)?;
                fs::remove_file(path)?;
                #[cfg(unix)]
                fs::File::open(artifact_root)?.sync_all()?;
            }
            A::ExportCsv { path } => {
                if self.shortlist.ids.is_empty() {
                    return Err(SessionError::InvalidQuery);
                }
                self.export_shortlist_file(artifact_root, &path, "csv", &self.shortlist_csv()?)?;
                exported = true;
            }
            A::ExportBackup { path, expected } => {
                let saved = self
                    .expected_shortlist(artifact_root, Some(&expected))?
                    .ok_or(SessionError::StorageConflict)?;
                let archive = Archive {
                    schema: artifacts::ARCHIVE_SCHEMA.into(),
                    kind: ArtifactKind::ScoutShortlist,
                    sha256: digest(&saved.raw),
                    raw: saved.raw,
                };
                let raw =
                    serde_json::to_string(&archive).map_err(|_| SessionError::InvalidQuery)?;
                self.export_shortlist_file(artifact_root, &path, "json", &raw)?;
                exported = true;
            }
            A::ReviewBackup { path } => {
                let raw = crate::read_bounded_json_path(&path, MAX_BACKUP_BYTES)?;
                let archive: Archive =
                    serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
                if archive.schema != artifacts::ARCHIVE_SCHEMA
                    || archive.kind != ArtifactKind::ScoutShortlist
                    || archive.sha256 != digest(&archive.raw)
                {
                    return Err(SessionError::InvalidQuery);
                }
                let record = self.decode_shortlist(&archive.raw)?;
                let status = match self.read_shortlist(artifact_root)? {
                    Some(old) if old.raw == record.raw => ArtifactArchiveStatus::Identical,
                    Some(_) => ArtifactArchiveStatus::Conflict,
                    None => ArtifactArchiveStatus::Available,
                };
                preview = Some(BackupPreview {
                    sha256: archive.sha256.clone(),
                    saved_at: record.saved_at,
                    count: record.player_ids.len(),
                    status,
                });
                if status == ArtifactArchiveStatus::Available {
                    self.shortlist.pending = Some(archive);
                }
            }
            A::ConfirmBackup { sha256 } => {
                let archive = self
                    .shortlist
                    .pending
                    .take()
                    .filter(|p| p.sha256 == sha256)
                    .ok_or(SessionError::StorageConflict)?;
                let path = self.saved_path(artifact_root)?;
                let _lock = lock_catalogue(artifact_root, SHORTLIST_LOCK)?;
                self.expected_shortlist(artifact_root, None)?;
                let record = self.decode_shortlist(&archive.raw)?;
                artifacts::persist_record(artifact_root, &path, &record.raw, true)?;
            }
        }
        let (saved, storage_blocked) = match self.read_shortlist(artifact_root) {
            Ok(saved) => (saved, false),
            Err(_) => (None, true),
        };
        Ok(ImportedShortlistView {
            rows: self.shortlist_rows()?,
            saved,
            can_persist: self.shortlist.digest.is_some(),
            storage_blocked,
            comparison,
            slot_need,
            preview,
            exported,
        })
    }
}
