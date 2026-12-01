//! Bounded user-authored development assumptions, independent of save/draft writes.
use super::{
    SelectionSession, SessionError,
    artifacts::{persist_record, read_record, timestamp},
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

const MAX_RECORDS: usize = 20;
const MAX_JSON: usize = 64_000;
const MAX_BYTES: usize = MAX_JSON * 3;
const SCHEMA: &str = "managerhub.development-library.v1";
const IMPORTANCE: &str = "managerhub-role-importance-v1";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    id: String,
    name: String,
    saved_at: String,
    revision: String,
    scenario: Scenario,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Library {
    schema: String,
    model: String,
    importance_model: String,
    scope: String,
    records: Vec<Record>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevelopmentLibrarySnapshot {
    pub scope: String,
    pub revision: String,
    pub raw: Option<String>,
    pub token: Option<String>,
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
        let library: Library = serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?;
        if library.schema != SCHEMA
            || library.model != MODEL
            || library.importance_model != IMPORTANCE
            || library.scope != self.scope
            || library.records.len() > MAX_RECORDS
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

    /// Compare-and-swap under the host session lock; None means a missing file,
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
        let previous = context.read(root)?;
        if previous.token.as_deref() != expected {
            return Err(SessionError::StorageConflict);
        }
        persist_record(root, &context.path, &canonical, expected.is_none())?;
        Ok(context.snapshot(Some(canonical)))
    }
}
