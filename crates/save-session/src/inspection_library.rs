//! User-owned inspection metadata only. A saved catalogue never opens or certifies an .fm source.
use crate::{
    SessionError,
    artifacts::{lock_catalogue, persist_record, read_record, timestamp},
};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, path::Path};

const FILE: &str = "save-inspections.json";
const LOCK: &str = "save-inspections.lock";
const SCHEMA: &str = "managerhub.save-inspections.v1";
const ARCHIVE_SCHEMA: &str = "managerhub.inspection-archive.v1";
pub const MAX_CATALOG_BYTES: usize = 16 * 1024 * 1024;
const MAX_RECORDS: usize = 50;
const MAX_MEMBERS: usize = 1024;
const MAX_FILE_SIZE: u64 = 256 * 1024 * 1024;

fn required_nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::deserialize(deserializer)
}

fn optional_groups<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec<Group>>, D::Error> {
    Vec::deserialize(deserializer).map(Some)
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Family {
    Afe,
    Fmf,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Support {
    Decoded,
    SignatureOnly,
    Unrecognized,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Inspected,
    Rejected,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Member {
    filename: String,
    offset: u64,
    stored_bytes: u64,
    reported_uncompressed_bytes: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Group {
    name: String,
    member_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArchiveIndex {
    family: String,
    evidence: String,
    member_count: usize,
    directory_offset: u64,
    members: Vec<Member>,
    #[serde(
        default,
        deserialize_with = "optional_groups",
        skip_serializing_if = "Option::is_none"
    )]
    nested_groups: Option<Vec<Group>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Inspection {
    id: String,
    name: String,
    imported_at: String,
    last_modified: u64,
    size: u64,
    #[serde(deserialize_with = "required_nullable")]
    sha256: Option<String>,
    signature: String,
    #[serde(deserialize_with = "required_nullable")]
    detected_family: Option<Family>,
    #[serde(deserialize_with = "required_nullable")]
    edition: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    build: Option<String>,
    support: Support,
    inspection_status: Status,
    warnings: Vec<String>,
    #[serde(deserialize_with = "required_nullable")]
    archive_index: Option<ArchiveIndex>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Catalogue {
    schema: String,
    records: Vec<Inspection>,
}

#[derive(Debug, Serialize)]
pub struct Snapshot {
    pub token: String,
    pub records: Vec<Inspection>,
}

/// Compact renderer-safe historical metadata. No source paths, archive directory
/// payloads or claim that the original still exists.
#[derive(Debug, Clone)]
pub struct InspectionSummary {
    pub id: String,
    pub name: String,
    pub imported_at: String,
    pub size: u64,
    pub edition: Option<String>,
    pub build: Option<String>,
    pub support: &'static str,
    pub signature: String,
    pub sha256: Option<String>,
    pub warnings: Vec<String>,
}

impl Snapshot {
    pub fn summaries(&self) -> Vec<InspectionSummary> {
        self.records
            .iter()
            .map(|r| InspectionSummary {
                id: r.id.clone(),
                name: r.name.clone(),
                imported_at: r.imported_at.clone(),
                size: r.size,
                edition: r.edition.clone(),
                build: r.build.clone(),
                support: match r.support {
                    Support::Decoded => "decoded",
                    Support::SignatureOnly => "signature_only",
                    Support::Unrecognized => "unrecognized",
                },
                signature: r.signature.clone(),
                sha256: r.sha256.clone(),
                warnings: r.warnings.clone(),
            })
            .collect()
    }

    /// Exact versioned archive carrying the canonical records digest.
    pub fn archive(&self) -> Result<String, SessionError> {
        let records =
            serde_json::to_string(&self.records).map_err(|_| SessionError::InvalidQuery)?;
        if records.len() > MAX_CATALOG_BYTES {
            return Err(SessionError::StorageLimit);
        }
        Ok(format!(
            r#"{{"schema":"{ARCHIVE_SCHEMA}","records":{records},"sha256":"{}"}}"#,
            digest(&records)
        ))
    }
}

impl crate::SelectionSession {
    /// Persist the metadata observed at the original verified decode. No new I/O
    /// against the career; current draft contents and location are not exported.
    pub fn save_inspection(
        &self,
        id: &str,
        root: &Path,
        expected: Option<&str>,
        imported_at: String,
    ) -> Result<Snapshot, SessionError> {
        let selected = self
            .selected()
            .filter(|s| s.id == id)
            .ok_or(SessionError::StaleSelection)?;
        let source = &selected.source;
        let build = source
            .summary
            .as_ref()
            .map(|s| s.game_version.clone())
            .unwrap_or_default();
        let mut warnings = vec![
            "Historical metadata from a provisional native decode; not current file verification."
                .to_owned(),
        ];
        if build.is_empty() {
            warnings.push("Game version was not observed.".into());
        }
        let record = Inspection {
            id: source.sha256.clone(),
            name: source.file_name.clone(),
            imported_at,
            last_modified: source
                .inspection_modified_ms
                .ok_or(SessionError::InvalidQuery)?,
            size: source.size,
            sha256: Some(source.sha256.clone()),
            signature: source.inspection_signature.clone(),
            detected_family: signature_family(&source.inspection_signature)?,
            edition: Some("FM2013".into()),
            build: Some(build),
            support: Support::Decoded,
            inspection_status: Status::Inspected,
            warnings,
            archive_index: None,
        };
        let raw = serde_json::to_string(&serde_json::json!({"kind":"save","record": record}))
            .map_err(|_| SessionError::InvalidQuery)?;
        change(root, expected, &raw)
    }
}

pub fn remove(root: &Path, expected: &str, id: &str) -> Result<Snapshot, SessionError> {
    change(
        root,
        Some(expected),
        &serde_json::json!({"kind":"remove","id": id}).to_string(),
    )
}

#[derive(Debug, Clone, Copy)]
pub struct ArchiveReview {
    pub added: usize,
    pub duplicates: usize,
}

pub fn review_archive(
    raw: &str,
    current: Option<&Snapshot>,
) -> Result<ArchiveReview, SessionError> {
    if raw.len() > MAX_CATALOG_BYTES + 256 {
        return Err(SessionError::StorageLimit);
    }
    let archive: InspectionArchive =
        serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?;
    let records = archive.records()?;
    let existing = current.map_or(&[][..], |s| s.records.as_slice());
    let mut review = ArchiveReview {
        added: 0,
        duplicates: 0,
    };
    for record in &records {
        match existing.iter().find(|r| r.id == record.id) {
            Some(old) if old != record => return Err(SessionError::StorageConflict),
            Some(_) => review.duplicates += 1,
            None => review.added += 1,
        }
    }
    if existing.len() + review.added > MAX_RECORDS {
        return Err(SessionError::StorageLimit);
    }
    Ok(review)
}

pub fn import_archive(
    root: &Path,
    expected: Option<&str>,
    raw: &str,
) -> Result<Snapshot, SessionError> {
    let current = read(root)?;
    if current.as_ref().map(|s| s.token.as_str()) != expected {
        return Err(SessionError::StorageConflict);
    }
    review_archive(raw, current.as_ref())?;
    change(
        root,
        expected,
        &format!(r#"{{"kind":"import","archive":{raw}}}"#),
    )
}

/// Bounded read through an explicit native picker. No relative, linked or
/// non-JSON paths; verify the file was unchanged over the read.
pub fn read_archive_path(path: &Path) -> Result<String, SessionError> {
    use std::io::Read;
    let canonical = crate::validate_path(path, "json")?;
    let mut file = crate::open_readonly(&canonical)?;
    let initial = file.metadata()?;
    let limit = MAX_CATALOG_BYTES + 256;
    if initial.len() == 0 || initial.len() > limit as u64 {
        return Err(SessionError::StorageLimit);
    }
    let mut raw = String::new();
    (&mut file)
        .take(limit as u64 + 1)
        .read_to_string(&mut raw)?;
    crate::verify_unchanged(path, &canonical, "json", &file, &initial)?;
    if raw.len() > limit {
        return Err(SessionError::StorageLimit);
    }
    Ok(raw)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InspectionArchive {
    schema: String,
    records: Box<serde_json::value::RawValue>,
    sha256: String,
}

impl InspectionArchive {
    fn records(self) -> Result<Vec<Inspection>, SessionError> {
        let raw = self.records.get();
        if raw.len() > MAX_CATALOG_BYTES {
            return Err(SessionError::StorageLimit);
        }
        if self.schema != ARCHIVE_SCHEMA || digest(raw) != self.sha256 {
            return Err(SessionError::InvalidQuery);
        }
        let records: Vec<Inspection> =
            serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?;
        validate(&records)?;
        Ok(records)
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    Copy {
        records: Vec<Inspection>,
    },
    #[serde(skip_deserializing)]
    Import {
        archive: InspectionArchive,
    },
    Save {
        record: Box<Inspection>,
    },
    Remove {
        id: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ImportKind {
    Import,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportAction {
    kind: ImportKind,
    archive: InspectionArchive,
}

// A directly deserialized RawValue preserves the encoded archive records.
// Internally tagged serde enums buffer values and cannot retain that raw JSON.
fn parse_change(raw: &str) -> Result<Change, serde_json::Error> {
    if let Ok(ImportAction {
        kind: ImportKind::Import,
        archive,
    }) = serde_json::from_str(raw)
    {
        Ok(Change::Import { archive })
    } else {
        serde_json::from_str(raw)
    }
}

fn length(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.encode_utf16().count())
}

fn label(value: &str, max: usize) -> bool {
    length(value, 1, max)
        && !value
            .chars()
            .any(|c| c.is_control() || c == '/' || c == '\\')
}

fn sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn signature_family(value: &str) -> Result<Option<Family>, SessionError> {
    if value.len() > 47 {
        return Err(SessionError::InvalidQuery);
    }
    let parts: Vec<_> = value.split(' ').collect();
    if parts.is_empty()
        || parts.len() > 16
        || parts.iter().any(|part| {
            part.len() != 2
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
        })
    {
        return Err(SessionError::InvalidQuery);
    }
    Ok(match parts.get(2..6) {
        Some(["61", "66", "65", "2E"]) => Some(Family::Afe),
        Some(["66", "6D", "66", "2E"]) => Some(Family::Fmf),
        _ => None,
    })
}

impl ArchiveIndex {
    fn valid(&self, size: u64) -> bool {
        if self.family != "fmf-index-candidate"
            || self.evidence != "experimental"
            || !(1..=MAX_MEMBERS).contains(&self.member_count)
            || self.members.len() != self.member_count
            || self.directory_offset <= 18
            || self.directory_offset > size
        {
            return false;
        }
        let boundary = self.directory_offset - 18;
        let mut names = HashSet::new();
        let mut ordered: Vec<_> = self.members.iter().collect();
        ordered.sort_unstable_by_key(|member| member.offset);
        let mut end = 0;
        for member in ordered {
            if !label(&member.filename, 512)
                || !names.insert(&member.filename)
                || member.offset < end
                || member.offset > boundary
                || member.stored_bytes == 0
                || member.stored_bytes > boundary - member.offset
                || member.reported_uncompressed_bytes == 0
            {
                return false;
            }
            end = member.offset + member.stored_bytes;
        }
        if let Some(groups) = &self.nested_groups {
            if groups.len() > 16 {
                return false;
            }
            let mut total = 0;
            for group in groups {
                if !label(&group.name, 256) || !(1..=MAX_MEMBERS).contains(&group.member_count) {
                    return false;
                }
                total += group.member_count;
            }
            if total >= self.member_count {
                return false;
            }
        }
        true
    }
}

impl Inspection {
    fn valid(&self) -> bool {
        length(&self.id, 1, 1024)
            && length(&self.name, 1, 1024)
            && timestamp(&self.imported_at)
            && self.last_modified <= 9_007_199_254_740_991
            && (1..=MAX_FILE_SIZE).contains(&self.size)
            && self
                .sha256
                .as_ref()
                .is_none_or(|hash| sha256(hash) && *hash == self.id)
            && signature_family(&self.signature).is_ok_and(|family| family == self.detected_family)
            && self.edition.as_ref().is_none_or(|v| length(v, 0, 128))
            && self.build.as_ref().is_none_or(|v| length(v, 0, 128))
            && (self.detected_family.is_none() == (self.support == Support::Unrecognized))
            && (self.support != Support::Decoded
                || (self.edition.is_some() && self.build.is_some()))
            && self.warnings.len() <= 32
            && self.warnings.iter().all(|v| length(v, 0, 1024))
            && self.archive_index.as_ref().is_none_or(|index| {
                self.detected_family == Some(Family::Afe) && index.valid(self.size)
            })
    }
}

fn validate(records: &[Inspection]) -> Result<(), SessionError> {
    if records.len() > MAX_RECORDS {
        return Err(SessionError::StorageLimit);
    }
    let mut ids = HashSet::new();
    if !records
        .iter()
        .all(|record| record.valid() && ids.insert(&record.id))
    {
        return Err(SessionError::InvalidQuery);
    }
    Ok(())
}

fn digest(raw: &str) -> String {
    format!("{:x}", Sha256::digest(raw.as_bytes()))
}

pub fn read(root: &Path) -> Result<Option<Snapshot>, SessionError> {
    let Some(raw) = read_record(root, &root.join(FILE), MAX_CATALOG_BYTES)? else {
        return Ok(None);
    };
    let catalogue: Catalogue =
        serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
    if catalogue.schema != SCHEMA {
        return Err(SessionError::InvalidQuery);
    }
    validate(&catalogue.records)?;
    Ok(Some(Snapshot {
        token: digest(&raw),
        records: catalogue.records,
    }))
}

/// Serialize within the host and acquire an advisory lock across hosts. Compare before modifying;
/// only explicit copy can initialize with legacy records, and it must not clobber.
pub fn change(root: &Path, expected: Option<&str>, raw: &str) -> Result<Snapshot, SessionError> {
    // The action wrapper adds a few bytes to the bounded portable archive.
    if raw.len() > MAX_CATALOG_BYTES + 256 {
        return Err(SessionError::StorageLimit);
    }
    let action = parse_change(raw).map_err(|_| {
        if raw.len() > MAX_CATALOG_BYTES {
            SessionError::StorageLimit
        } else {
            SessionError::InvalidQuery
        }
    })?;
    if raw.len() > MAX_CATALOG_BYTES && !matches!(&action, Change::Import { .. }) {
        return Err(SessionError::StorageLimit);
    }
    let _lock = lock_catalogue(root, LOCK)?;
    let current = read(root)?;
    if current.as_ref().map(|s| s.token.as_str()) != expected {
        return Err(SessionError::StorageConflict);
    }
    let mut records = current.map_or_else(Vec::new, |snapshot| snapshot.records);
    match action {
        Change::Copy { records: legacy } => {
            if expected.is_some() {
                return Err(SessionError::StorageConflict);
            }
            records = legacy;
        }
        Change::Import { archive } => {
            for record in archive.records()? {
                match records.iter().find(|item| item.id == record.id) {
                    Some(existing) if existing != &record => {
                        return Err(SessionError::StorageConflict);
                    }
                    Some(_) => {}
                    None => records.push(record),
                }
            }
        }
        Change::Save { record } => {
            // New unhashable inspections use a fresh opaque CSPRNG key. Historical
            // browser keys remain readable only through the explicit copy path.
            if record.sha256.is_none()
                && !record.id.strip_prefix("inspection:").is_some_and(|id| {
                    id.len() == 32
                        && id
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                })
            {
                return Err(SessionError::InvalidQuery);
            }

            if let Some(existing) = records.iter_mut().find(|item| item.id == record.id) {
                *existing = *record;
            } else {
                records.push(*record);
            }
        }
        Change::Remove { id } => {
            if expected.is_none() || !length(&id, 1, 1024) {
                return Err(SessionError::InvalidQuery);
            }
            records.retain(|record| record.id != id);
        }
    }
    validate(&records)?;
    let catalogue = Catalogue {
        schema: SCHEMA.to_owned(),
        records,
    };
    let raw = serde_json::to_string(&catalogue).map_err(|_| SessionError::InvalidQuery)?;
    if raw.len() > MAX_CATALOG_BYTES {
        return Err(SessionError::StorageLimit);
    }
    persist_record(root, &root.join(FILE), &raw, expected.is_none())?;
    Ok(Snapshot {
        token: digest(&raw),
        records: catalogue.records,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::fs;
    use tempfile::tempdir;

    fn record(byte: char) -> Value {
        let hash = byte.to_string().repeat(64);
        json!({
            "id":hash,"name":"career.fm","importedAt":"2026-12-01T12:00:00.000Z",
            "lastModified":1700000000000_u64,"size":512,"sha256":hash,
            "signature":"02 01 61 66 65 2E","detectedFamily":"afe",
            "edition":null,"build":null,"support":"signature_only","inspectionStatus":"inspected",
            "warnings":["Not decoded"],"archiveIndex":{
                "family":"fmf-index-candidate","evidence":"experimental","memberCount":1,
                "directoryOffset":256,"members":[{"filename":"game_info.dat","offset":0,
                "storedBytes":128,"reportedUncompressedBytes":256}]
            }
        })
    }
    fn copy(records: Vec<Value>) -> String {
        json!({"kind":"copy","records":records}).to_string()
    }
    fn save(record: Value) -> String {
        json!({"kind":"save","record":record}).to_string()
    }
    fn remove(id: &str) -> String {
        json!({"kind":"remove","id":id}).to_string()
    }

    fn archive(records: Vec<Value>) -> String {
        let records = json!(records);
        let sha = digest(&records.to_string());
        json!({"kind":"import","archive":{"schema":ARCHIVE_SCHEMA,"records":records,"sha256":sha}})
            .to_string()
    }

    #[test]
    fn portable_archive_is_add_only_atomic_and_revision_bound() {
        let dir = tempdir().unwrap();
        let first = change(dir.path(), None, &copy(vec![record('a')])).unwrap();
        let mut unicode = record('b');
        unicode["name"] = json!("Mùa giải 🎯.fm");
        let raw = archive(vec![record('a'), unicode.clone()]);
        let merged = change(dir.path(), Some(&first.token), &raw).unwrap();
        assert_eq!(
            serde_json::to_value(&merged.records).unwrap(),
            json!([record('a'), unicode])
        );
        assert_eq!(
            change(dir.path(), Some(&merged.token), &raw).unwrap().token,
            merged.token
        );
        assert_eq!(
            change(dir.path(), Some(&first.token), &raw).unwrap_err(),
            SessionError::StorageConflict
        );
        let mut conflicting = record('a');
        conflicting["name"] = json!("conflict.fm");
        let before = fs::read(dir.path().join(FILE)).unwrap();
        assert_eq!(
            change(
                dir.path(),
                Some(&merged.token),
                &archive(vec![record('c'), conflicting])
            )
            .unwrap_err(),
            SessionError::StorageConflict
        );
        let damaged = raw.replace("Mùa giải", "Mua giai");
        assert_eq!(
            change(dir.path(), Some(&merged.token), &damaged).unwrap_err(),
            SessionError::InvalidQuery
        );
        assert_eq!(
            change(
                dir.path(),
                Some(&merged.token),
                &archive(vec![record('c'), record('c')])
            )
            .unwrap_err(),
            SessionError::InvalidQuery
        );
        assert_eq!(fs::read(dir.path().join(FILE)).unwrap(), before);
        assert_eq!(read(dir.path()).unwrap().unwrap().token, merged.token);
    }

    #[test]
    fn explicit_copy_restart_upsert_and_remove_preserve_other_files() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("library-v1");
        let original = dir.path().join("career.fm");
        fs::write(&original, b"unchanged").unwrap();
        assert!(read(&root).unwrap().is_none());
        assert!(!root.exists());
        let first = change(&root, None, &copy(vec![record('a'), record('b')])).unwrap();
        assert_eq!(first.records.len(), 2);
        let reopened = read(&root).unwrap().unwrap();
        assert_eq!(reopened.token, first.token);
        assert_eq!(
            serde_json::to_value(&reopened.records).unwrap(),
            json!([record('a'), record('b')])
        );
        assert_eq!(
            change(&root, None, &copy(vec![])).unwrap_err(),
            SessionError::StorageConflict
        );
        assert_eq!(
            change(&root, Some(&first.token), &copy(vec![])).unwrap_err(),
            SessionError::StorageConflict
        );
        let mut updated = record('a');
        updated["name"] = json!("Different name.fm");
        let second = change(&root, Some(&first.token), &save(updated)).unwrap();
        assert_ne!(first.token, second.token);
        assert_eq!(second.records.len(), 2);
        assert_eq!(
            change(&root, Some(&first.token), &remove(&"a".repeat(64))).unwrap_err(),
            SessionError::StorageConflict
        );
        let third = change(&root, Some(&second.token), &remove(&"a".repeat(64))).unwrap();
        let empty = change(&root, Some(&third.token), &remove(&"b".repeat(64))).unwrap();
        assert!(empty.records.is_empty());
        assert!(read(&root).unwrap().unwrap().records.is_empty());
        assert_eq!(
            change(&root, None, &copy(vec![record('a')])).unwrap_err(),
            SessionError::StorageConflict
        );
        assert_eq!(fs::read(original).unwrap(), b"unchanged");
    }

    #[test]
    fn validation_rejects_untrusted_metadata_without_touching_catalogue() {
        let dir = tempdir().unwrap();
        let first = change(dir.path(), None, &copy(vec![record('a')])).unwrap();
        let before = fs::read(dir.path().join(FILE)).unwrap();
        for (key, value) in [
            ("size", json!(MAX_FILE_SIZE + 1)),
            ("sha256", json!("b".repeat(64))),
            ("detectedFamily", json!("fmf")),
            ("signature", json!("02 01 61 66 65 2e")),
            ("importedAt", json!("invalid")),
            ("support", json!("decoded")),
            ("rawSave", json!("private bytes")),
            ("archiveIndex", json!({"probes":[]})),
        ] {
            let mut forged = record('a');
            forged[key] = value;
            assert_eq!(
                change(dir.path(), Some(&first.token), &save(forged)).unwrap_err(),
                SessionError::InvalidQuery
            );
        }
        for (key, value) in [
            ("offset", json!(200)),
            ("filename", json!("../file")),
            ("storedBytes", json!(0)),
        ] {
            let mut forged = record('a');
            forged["archiveIndex"]["members"][0][key] = value;
            assert_eq!(
                change(dir.path(), Some(&first.token), &save(forged)).unwrap_err(),
                SessionError::InvalidQuery
            );
        }
        let mut missing = record('a');
        missing.as_object_mut().unwrap().remove("sha256");
        assert_eq!(
            change(dir.path(), Some(&first.token), &save(missing)).unwrap_err(),
            SessionError::InvalidQuery
        );
        assert_eq!(fs::read(dir.path().join(FILE)).unwrap(), before);
        let other = tempdir().unwrap();
        assert_eq!(
            change(other.path(), None, &copy(vec![record('a'), record('a')])).unwrap_err(),
            SessionError::InvalidQuery
        );
        assert!(read(other.path()).unwrap().is_none());
    }

    #[test]
    fn capacity_and_corruption_fail_closed() {
        let dir = tempdir().unwrap();
        let mut records = Vec::new();
        for i in 0..MAX_RECORDS {
            let mut row = record('a');
            let hash = format!("{i:064x}");
            row["id"] = json!(hash);
            row["sha256"] = json!(hash);
            records.push(row);
        }
        let first = change(dir.path(), None, &copy(records)).unwrap();
        assert_eq!(first.records.len(), MAX_RECORDS);
        assert_eq!(
            change(dir.path(), Some(&first.token), &save(record('b'))).unwrap_err(),
            SessionError::StorageLimit
        );
        assert_eq!(read(dir.path()).unwrap().unwrap().token, first.token);
        assert_eq!(
            change(
                dir.path(),
                Some(&first.token),
                &"x".repeat(MAX_CATALOG_BYTES + 1)
            )
            .unwrap_err(),
            SessionError::StorageLimit
        );
        let path = dir.path().join(FILE);
        fs::write(&path, b"corrupt").unwrap();
        assert_eq!(read(dir.path()).unwrap_err(), SessionError::InvalidQuery);
        assert_eq!(
            change(dir.path(), None, &copy(vec![])).unwrap_err(),
            SessionError::InvalidQuery
        );
        assert_eq!(fs::read(path).unwrap(), b"corrupt");
    }

    #[test]
    fn separately_opened_lock_rejects_concurrent_writer() {
        let dir = tempdir().unwrap();
        let first = change(dir.path(), None, &copy(vec![record('a')])).unwrap();
        let lock = lock_catalogue(dir.path(), LOCK).unwrap();
        assert_eq!(
            change(dir.path(), Some(&first.token), &save(record('b'))).unwrap_err(),
            SessionError::StorageConflict
        );
        assert_eq!(read(dir.path()).unwrap().unwrap().token, first.token);
        drop(lock);
        assert_eq!(
            change(dir.path(), Some(&first.token), &save(record('b')))
                .unwrap()
                .records
                .len(),
            2
        );
    }

    #[cfg(unix)]
    #[test]
    fn rejects_linked_catalogue_and_root() {
        use std::os::unix::fs::symlink;
        let dir = tempdir().unwrap();
        let outside = dir.path().join("original");
        fs::write(&outside, b"untouched").unwrap();
        symlink(&outside, dir.path().join(FILE)).unwrap();
        assert_eq!(read(dir.path()).unwrap_err(), SessionError::InvalidPath);
        assert_eq!(
            change(dir.path(), None, &copy(vec![])).unwrap_err(),
            SessionError::InvalidPath
        );
        let root = dir.path().join("linked");
        symlink(dir.path(), &root).unwrap();
        assert_eq!(read(&root).unwrap_err(), SessionError::InvalidPath);
        assert_eq!(fs::read(outside).unwrap(), b"untouched");
    }
}
