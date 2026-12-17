//! Bounded user-authored development assumptions, independent of save/draft writes.
use super::{
    SelectionSession, SessionError,
    artifacts::{lock_catalogue, persist_record, read_record, timestamp},
    portable_json::StrictValue,
};
use managerhub_domain::{
    development::{MODEL, Scenario, valid_saved_scenario},
    rca::RcaPlayerInput,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub const MAX_DEVELOPMENT_RECORDS: usize = 20;
const MAX_JSON: usize = 64_000;
const MAX_BYTES: usize = MAX_JSON * 3;
const SCHEMA: &str = "managerhub.development-library.v1";
const ARCHIVE_SCHEMA: &str = "managerhub.user-artifact-archive.v1";
const ARCHIVE_KIND: &str = "development_library";
const MAX_ARCHIVE_BYTES: usize = MAX_BYTES * 2 + 512;
const IMPORTANCE: &str = "managerhub-role-importance-v1";

/// The existing persisted v1 record, shared by both native renderers.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DevelopmentRecord {
    pub id: String,
    pub name: String,
    pub saved_at: String,
    pub revision: String,
    pub scenario: Scenario,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Library {
    schema: String,
    model: String,
    importance_model: String,
    scope: String,
    records: Vec<DevelopmentRecord>,
}

/// Byte-compatible envelope with Browser/Tauri user-artifact backups.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    schema: String,
    kind: String,
    raw: String,
    sha256: String,
}

/// Frozen validation result. Only the session can construct it; confirmation
/// rechecks the original selection, player, destination and storage token.
#[derive(Debug)]
pub struct ReviewedDevelopmentArchive {
    id: String,
    uid: i32,
    path: PathBuf,
    scope: String,
    revision: String,
    expected: Option<String>,
    candidate: String,
    incoming: Vec<DevelopmentRecord>,
}

impl ReviewedDevelopmentArchive {
    pub fn incoming(&self) -> &[DevelopmentRecord] {
        &self.incoming
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevelopmentLibrarySnapshot {
    pub scope: String,
    pub revision: String,
    pub raw: Option<String>,
    pub token: Option<String>,
}

/// Absolute targets, not inferred differences from a discarded baseline.
#[derive(Debug, Serialize)]
pub struct DevelopmentRebaseRow {
    pub key: String,
    pub current: Option<u8>,
    pub previous_target: Option<u8>,
    pub proposed: Option<u8>,
    pub status: DevelopmentRebaseStatus,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum DevelopmentRebaseStatus {
    Retained,
    Satisfied,
    Locked,
    Missing,
}
#[derive(Debug, Serialize)]
pub struct DevelopmentRebase {
    pub rows: Vec<DevelopmentRebaseRow>,
    pub scenario: Option<Scenario>,
}

fn rebase(record: &DevelopmentRecord, player: &RcaPlayerInput) -> DevelopmentRebase {
    use DevelopmentRebaseStatus::*;
    let rating = |key: &str| {
        player
            .attributes
            .get(key)
            .filter(|v| v.fract() == 0.0 && (1.0..=20.0).contains(*v))
            .map(|v| *v as u8)
    };
    let mut scenario = record.scenario.clone();
    let mut rows = Vec::new();
    for (key, target) in &record.scenario.overrides {
        let current = rating(key);
        let (proposed, status) = match current {
            None => (None, Missing),
            Some(value) if value >= *target => {
                scenario.overrides.remove(key);
                (Some(value), Satisfied)
            }
            Some(_) => (Some(*target), Retained),
        };
        rows.push(DevelopmentRebaseRow {
            key: key.clone(),
            current,
            previous_target: Some(*target),
            proposed,
            status,
        });
    }
    for key in &record.scenario.locked {
        let current = rating(key);
        rows.push(DevelopmentRebaseRow {
            key: key.clone(),
            current,
            previous_target: None,
            proposed: current,
            status: if current.is_some() { Locked } else { Missing },
        });
    }
    DevelopmentRebase {
        scenario: valid_saved_scenario(&scenario, Some(player))
            .then_some(scenario)
            .filter(|_| rows.iter().all(|r| r.status != Missing)),
        rows,
    }
}

impl DevelopmentLibrarySnapshot {
    /// Read the already-validated record list; renderer never chooses a storage key.
    pub fn records(&self) -> Result<Vec<DevelopmentRecord>, SessionError> {
        self.raw
            .as_deref()
            .map(|raw| {
                serde_json::from_str::<Library>(raw)
                    .map(|library| library.records)
                    .map_err(|_| SessionError::InvalidQuery)
            })
            .transpose()
            .map(Option::unwrap_or_default)
    }

    /// Encode candidates using the existing v1 envelope. The authoritative write
    /// still validates every record and performs revision/token comparison.
    pub fn proposed_raw(&self, records: Vec<DevelopmentRecord>) -> Result<String, SessionError> {
        if records.len() > MAX_DEVELOPMENT_RECORDS {
            return Err(SessionError::StorageLimit);
        }
        serde_json::to_string(&Library {
            schema: SCHEMA.into(),
            model: MODEL.into(),
            importance_model: IMPORTANCE.into(),
            scope: self.scope.clone(),
            records,
        })
        .map_err(|_| SessionError::InvalidQuery)
    }
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn json_digest(value: &impl Serialize) -> Result<String, SessionError> {
    Ok(digest(
        &serde_json::to_vec(value).map_err(|_| SessionError::InvalidQuery)?,
    ))
}
fn is_digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
// The v1 browser revision sorts the fixed ASCII camelCase attribute/position keys
// with English locale collation, then hashes the JSON string as a JSON value.
fn ordered_ratings(ratings: &BTreeMap<String, f64>) -> Vec<(&str, u8)> {
    let mut ordered: Vec<_> = ratings
        .iter()
        .map(|(key, value)| (key.as_str(), *value as u8))
        .collect();
    ordered.sort_by_cached_key(|(key, _)| key.to_ascii_lowercase());
    ordered
}
fn visible_revision(age: Option<u16>, player: &RcaPlayerInput) -> Result<String, SessionError> {
    let inner = serde_json::to_string(&(
        age,
        ordered_ratings(&player.attributes),
        ordered_ratings(&player.positions),
        player.left_foot.map(|v| v as u8),
        player.right_foot.map(|v| v as u8),
    ))
    .map_err(|_| SessionError::InvalidQuery)?;
    json_digest(&inner)
}

struct Context {
    scope: String,
    revision: String,
    player: RcaPlayerInput,
    path: PathBuf,
}

impl Context {
    fn canonical(&self, raw: &str) -> Result<String, SessionError> {
        if raw.is_empty() || raw.len() > MAX_BYTES || raw.encode_utf16().count() > MAX_JSON {
            return Err(SessionError::InvalidQuery);
        }
        let StrictValue(value) =
            serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?;
        let library: Library =
            serde_json::from_value(value).map_err(|_| SessionError::InvalidQuery)?;
        if library.schema != SCHEMA
            || library.model != MODEL
            || library.importance_model != IMPORTANCE
            || library.scope != self.scope
            || library.records.len() > MAX_DEVELOPMENT_RECORDS
        {
            return Err(SessionError::InvalidQuery);
        }
        for (i, record) in library.records.iter().enumerate() {
            if record.id.is_empty()
                || record.id.len() > 80
                || !record
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                || library.records[..i]
                    .iter()
                    .any(|other| other.id == record.id)
                || record.name.is_empty()
                || record.name.encode_utf16().count() > 80
                || record
                    .name
                    .trim_matches(|c: char| matches!(c, '\u{0009}'..='\u{000d}' | ' ' | '\u{00a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'))
                    != record.name
                || record.name.bytes().any(|b| b <= 0x1f || b == 0x7f)
                || !timestamp(&record.saved_at)
                || !is_digest(&record.revision)
                || !valid_saved_scenario(
                    &record.scenario,
                    (record.revision == self.revision).then_some(&self.player),
                )
            {
                return Err(SessionError::InvalidQuery);
            }
        }
        let canonical = serde_json::to_string(&library).map_err(|_| SessionError::InvalidQuery)?;
        if canonical.len() > MAX_BYTES || canonical.encode_utf16().count() > MAX_JSON {
            return Err(SessionError::InvalidQuery);
        }
        Ok(canonical)
    }

    fn snapshot(&self, raw: Option<String>) -> DevelopmentLibrarySnapshot {
        let token = raw.as_ref().map(|raw| digest(raw.as_bytes()));
        DevelopmentLibrarySnapshot {
            scope: self.scope.clone(),
            revision: self.revision.clone(),
            raw,
            token,
        }
    }

    fn read(&self, root: &Path) -> Result<DevelopmentLibrarySnapshot, SessionError> {
        let raw = read_record(root, &self.path, MAX_BYTES)?
            .map(|raw| self.canonical(&raw))
            .transpose()?;
        Ok(self.snapshot(raw))
    }
}

impl SelectionSession {
    fn development_library_context(
        &self,
        id: &str,
        uid: i32,
        root: &Path,
    ) -> Result<Context, SessionError> {
        let active = self.active(id)?;
        let (player, _) = self.development_input(id, uid)?;
        let sha = &active.selection.source.sha256;
        let build = active
            .selection
            .source
            .summary
            .as_ref()
            .map(|summary| summary.game_version.trim())
            .filter(|value| !value.is_empty());
        let scope = json_digest(&(
            "decoded_save",
            sha,
            format!("{}:{uid}", &sha[..12]),
            uid,
            "FM2013",
            build,
        ))?;
        let revision = visible_revision(active.index.public_player_age(uid), &player)?;
        let path = root.join(format!("development-{scope}.json"));
        Ok(Context {
            scope,
            revision,
            player,
            path,
        })
    }

    pub fn read_development_library(
        &self,
        id: &str,
        uid: i32,
        root: &Path,
    ) -> Result<DevelopmentLibrarySnapshot, SessionError> {
        self.development_library_context(id, uid, root)?.read(root)
    }

    /// Review one stale record from its authoritative library, with no write.
    pub fn preview_development_rebase(
        &self,
        id: &str,
        uid: i32,
        root: &Path,
        revision: &str,
        expected: Option<&str>,
        record_id: &str,
    ) -> Result<DevelopmentRebase, SessionError> {
        let context = self.development_library_context(id, uid, root)?;
        if context.revision != revision {
            return Err(SessionError::StaleSelection);
        }
        let snapshot = context.read(root)?;
        if snapshot.token.as_deref() != expected {
            return Err(SessionError::StorageConflict);
        }
        let record = snapshot
            .records()?
            .into_iter()
            .find(|r| r.id == record_id)
            .ok_or(SessionError::InvalidQuery)?;
        if record.revision == revision {
            return Err(SessionError::InvalidQuery);
        }
        Ok(rebase(&record, &context.player))
    }

    /// Export only the validated user-authored v1 records, never save bytes.
    pub fn export_development_archive(
        &self,
        id: &str,
        uid: i32,
        root: &Path,
        revision: &str,
        expected: &str,
    ) -> Result<(String, DevelopmentLibrarySnapshot), SessionError> {
        let context = self.development_library_context(id, uid, root)?;
        if context.revision != revision {
            return Err(SessionError::StaleSelection);
        }
        let snapshot = context.read(root)?;
        if snapshot.token.as_deref() != Some(expected) {
            return Err(SessionError::StorageConflict);
        }
        if snapshot.records()?.is_empty() {
            return Err(SessionError::InvalidQuery);
        }
        let raw = snapshot.raw.clone().ok_or(SessionError::InvalidQuery)?;
        let archive = Archive {
            schema: ARCHIVE_SCHEMA.into(),
            kind: ARCHIVE_KIND.into(),
            sha256: digest(raw.as_bytes()),
            raw,
        };
        let encoded = serde_json::to_string(&archive).map_err(|_| SessionError::InvalidQuery)?;
        if encoded.len() > MAX_ARCHIVE_BYTES {
            return Err(SessionError::StorageLimit);
        }
        Ok((encoded, snapshot))
    }

    /// Accept the established checksummed Browser/Tauri backup or the legacy raw
    /// v1 JSON. Match their add-only import policy (including duplicate rejection).
    #[allow(clippy::too_many_arguments)]
    pub fn review_development_archive(
        &self,
        id: &str,
        uid: i32,
        root: &Path,
        revision: &str,
        expected: Option<&str>,
        path: &Path,
    ) -> Result<(ReviewedDevelopmentArchive, DevelopmentLibrarySnapshot), SessionError> {
        let context = self.development_library_context(id, uid, root)?;
        if context.revision != revision {
            return Err(SessionError::StaleSelection);
        }
        let snapshot = context.read(root)?;
        if snapshot.token.as_deref() != expected {
            return Err(SessionError::StorageConflict);
        }
        let encoded = crate::read_bounded_json_path(path, MAX_ARCHIVE_BYTES)?;
        let StrictValue(value) =
            serde_json::from_str(&encoded).map_err(|_| SessionError::InvalidQuery)?;
        let raw = if value.get("schema").and_then(|v| v.as_str()) == Some(ARCHIVE_SCHEMA) {
            let archive: Archive =
                serde_json::from_value(value).map_err(|_| SessionError::InvalidQuery)?;
            if archive.kind != ARCHIVE_KIND || archive.sha256 != digest(archive.raw.as_bytes()) {
                return Err(SessionError::InvalidQuery);
            }
            archive.raw
        } else {
            encoded
        };
        let incoming = context.snapshot(Some(context.canonical(&raw)?)).records()?;
        let mut records = incoming.clone();
        if records.is_empty() {
            return Err(SessionError::InvalidQuery);
        }
        for previous in snapshot.records()? {
            if incoming.iter().any(|record| record.id == previous.id) {
                return Err(SessionError::StorageConflict);
            }
            records.push(previous);
        }
        let candidate = context.canonical(&snapshot.proposed_raw(records)?)?;
        Ok((
            ReviewedDevelopmentArchive {
                id: id.into(),
                uid,
                path: context.path,
                scope: context.scope,
                revision: context.revision,
                expected: expected.map(str::to_owned),
                candidate,
                incoming,
            },
            snapshot,
        ))
    }

    /// Use only frozen reviewed bytes, not the file currently at the chosen path.
    /// The shared writer performs the token check under a cross-host lock.
    pub fn confirm_development_archive(
        &self,
        id: &str,
        uid: i32,
        root: &Path,
        review: ReviewedDevelopmentArchive,
    ) -> Result<DevelopmentLibrarySnapshot, SessionError> {
        let context = self.development_library_context(id, uid, root)?;
        if review.id != id
            || review.uid != uid
            || review.path != context.path
            || review.scope != context.scope
            || review.revision != context.revision
        {
            return Err(SessionError::StaleSelection);
        }
        self.write_development_library(
            id,
            uid,
            root,
            &review.revision,
            review.expected.as_deref(),
            &review.candidate,
        )
    }

    /// Compare-and-swap under the shared catalogue lock; None means a missing file,
    /// including legacy import. Preserve the old library on conflict or invalid data.
    pub fn write_development_library(
        &self,
        id: &str,
        uid: i32,
        root: &Path,
        revision: &str,
        expected: Option<&str>,
        raw: &str,
    ) -> Result<DevelopmentLibrarySnapshot, SessionError> {
        let context = self.development_library_context(id, uid, root)?;
        if revision != context.revision {
            return Err(SessionError::StaleSelection);
        }
        let canonical = context.canonical(raw)?;
        let _lock = lock_catalogue(root, "development.lock")?;
        let previous = context.read(root)?;
        if previous.token.as_deref() != expected {
            return Err(SessionError::StorageConflict);
        }
        persist_record(root, &context.path, &canonical, expected.is_none())?;
        Ok(context.snapshot(Some(canonical)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use managerhub_domain::roles::RoleTarget;

    #[test]
    fn rebase_uses_absolute_targets_and_missing_inputs_block_copy() {
        let record = DevelopmentRecord {
            id: "old".into(),
            name: "Old".into(),
            saved_at: "2026-12-01T12:00:00.000Z".into(),
            revision: "0".repeat(64),
            scenario: Scenario {
                target: RoleTarget::new("MC", "central-midfielder", "support").unwrap(),
                benchmark: 16,
                overrides: BTreeMap::from([("passing".into(), 14), ("decisions".into(), 17)]),
                locked: vec!["teamwork".into()],
            },
        };
        let mut player = RcaPlayerInput {
            attributes: BTreeMap::from([
                ("passing".into(), 15.0),
                ("decisions".into(), 12.0),
                ("teamwork".into(), 10.0),
            ]),
            ..Default::default()
        };
        let review = rebase(&record, &player);
        let next = review.scenario.unwrap();
        assert_eq!(next.overrides, BTreeMap::from([("decisions".into(), 17)]));
        assert_eq!(next.locked, record.scenario.locked);
        assert_eq!(
            review
                .rows
                .iter()
                .find(|r| r.key == "passing")
                .unwrap()
                .status,
            DevelopmentRebaseStatus::Satisfied
        );
        assert_eq!(
            review
                .rows
                .iter()
                .find(|r| r.key == "decisions")
                .unwrap()
                .status,
            DevelopmentRebaseStatus::Retained
        );
        assert_eq!(
            review
                .rows
                .iter()
                .find(|r| r.key == "teamwork")
                .unwrap()
                .status,
            DevelopmentRebaseStatus::Locked
        );
        player.attributes.remove("teamwork");
        let review = rebase(&record, &player);
        assert!(review.scenario.is_none());
        assert_eq!(
            review
                .rows
                .iter()
                .find(|r| r.key == "teamwork")
                .unwrap()
                .status,
            DevelopmentRebaseStatus::Missing
        );
    }
}
