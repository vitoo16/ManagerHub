use super::*;

const ARCHIVE_SCHEMA: &str = "managerhub.historical-projection-archive.v1";
const MAX_ARCHIVE_BYTES: usize = MAX_PROJECTION_BYTES + 256;
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ArchiveHeader {
    schema: String,
    mode: Mode,
    sha256: String,
    realism_sha256: Option<String>,
}
fn archive_prefix(mode: Mode, binding: &ArchiveBinding) -> String {
    let sibling = binding
        .realism_sha256
        .as_ref()
        .map_or_else(|| "null".into(), |sha| format!(r#""{sha}""#));
    format!(
        r#"{{"schema":"{ARCHIVE_SCHEMA}","mode":"{}","sha256":"{}","realismSha256":{sibling},"record":"#,
        mode.name(),
        binding.sha256
    )
}
pub struct HistoricalArchive {
    pub summary: Summary,
    binding: ArchiveBinding,
    validated: Validated,
    raw: String,
    offset: usize,
}
impl HistoricalArchive {
    fn record(&self) -> &str {
        &self.raw[self.offset..self.raw.len() - 1]
    }
    pub fn review(&self, root: &Path, expected: &str) -> Result<(), SessionError> {
        let _lock = lock_catalogue(root, LOCK)?;
        let (c, _) = check(root, expected)?;
        let mode = self.summary.mode;
        if !planned(&c, mode, &self.summary, None) {
            return conflict();
        }
        if c.entries.iter().any(|e| {
            e.summary.mode == mode
                && (e.summary.id == self.summary.id
                    || e.summary.source_sha256 == self.summary.source_sha256)
        }) {
            return conflict();
        }
        if c.entries.iter().filter(|e| e.summary.mode == mode).count() >= MAX_PER_MODE {
            return Err(SessionError::StorageLimit);
        }
        if mode == Mode::Editor {
            let sibling = c
                .entries
                .iter()
                .find(|e| {
                    pair(&self.validated, e)
                        && e.summary.coverage_count == self.summary.coverage_count
                        && self.binding.realism_sha256.as_deref() == Some(e.sha256.as_str())
                })
                .ok_or(SessionError::StorageConflict)?;
            // Stream the companion hash during preview; commit revalidates its
            // typed record after staging and releasing the reviewed payload.
            let path = record_path(root, sibling);
            let canonical = crate::validate_path(&path, "json")?;
            let mut file = crate::open_readonly(&canonical)?;
            let initial = file.metadata()?;
            if initial.len() == 0 || initial.len() > MAX_PROJECTION_BYTES as u64 {
                return invalid();
            }
            let sha = crate::fingerprint(
                &mut file,
                initial.len(),
                &std::sync::atomic::AtomicBool::new(false),
            )?;
            crate::verify_unchanged(&path, &canonical, "json", &file, &initial)?;
            if sha != sibling.sha256 {
                return invalid();
            }
        }
        Ok(())
    }
    pub fn import(self, root: &Path, expected: &str) -> Result<SaveResult, SessionError> {
        self.review(root, expected)?;
        let mode = self.summary.mode;
        let token = stage(root, expected, mode, self.record())?;
        let binding = self.binding;
        drop(self.raw);
        let result = commit_archive(root, expected, mode, &token, &binding);
        if result.is_err() {
            let _ = abort(root, expected, mode, &token);
        }
        result
    }
}

pub fn read_archive_path(path: &Path, mode: Mode) -> Result<HistoricalArchive, SessionError> {
    use std::io::Read;
    let canonical = crate::validate_path(path, "json")?;
    let mut file = crate::open_readonly(&canonical)?;
    let initial = file.metadata()?;
    if initial.len() == 0 || initial.len() > MAX_ARCHIVE_BYTES as u64 {
        return Err(SessionError::StorageLimit);
    }
    let mut bytes = Vec::with_capacity(256);
    (&mut file)
        .take(initial.len().min(256))
        .read_to_end(&mut bytes)?;
    let marker = b",\"record\":";
    let offset = bytes
        .windows(marker.len())
        .position(|v| v == marker)
        .map(|i| i + marker.len())
        .ok_or(SessionError::InvalidQuery)?;
    let head = std::str::from_utf8(&bytes[..offset - marker.len()])
        .map_err(|_| SessionError::InvalidQuery)?;
    let header: ArchiveHeader =
        serde_json::from_str(&format!("{head}}}")).map_err(|_| SessionError::InvalidQuery)?;
    let binding = ArchiveBinding {
        sha256: header.sha256,
        realism_sha256: header.realism_sha256,
    };
    if header.schema != ARCHIVE_SCHEMA
        || header.mode != mode
        || !hash(&binding.sha256)
        || match mode {
            Mode::Realism => binding.realism_sha256.is_some(),
            Mode::Editor => !binding.realism_sha256.as_deref().is_some_and(hash),
        }
        || archive_prefix(mode, &binding).as_bytes() != &bytes[..offset]
    {
        return invalid();
    }
    bytes
        .try_reserve_exact(initial.len() as usize - bytes.len())
        .map_err(|_| SessionError::StorageLimit)?;
    (&mut file)
        .take(MAX_ARCHIVE_BYTES as u64 + 1 - bytes.len() as u64)
        .read_to_end(&mut bytes)?;
    crate::verify_unchanged(path, &canonical, "json", &file, &initial)?;
    if bytes.len() > MAX_ARCHIVE_BYTES || bytes.len() as u64 != initial.len() {
        return Err(SessionError::StorageLimit);
    }
    let raw = String::from_utf8(bytes).map_err(|_| SessionError::InvalidQuery)?;
    if !raw.ends_with('}') || raw.len() <= offset + 1 {
        return invalid();
    }
    let record = &raw[offset..raw.len() - 1];
    if !crate::portable_json::compact_record(record) {
        return invalid();
    }
    let validated = validate(record)?;
    if validated.summary.mode != mode || validated.sha256 != binding.sha256 {
        return invalid();
    }
    Ok(HistoricalArchive {
        summary: validated.summary.clone(),
        validated,
        binding,
        raw,
        offset,
    })
}

pub struct HistoricalExport {
    pub prefix: String,
    pub raw: String,
}
pub fn export_archive(
    root: &Path,
    mode: Mode,
    expected: &str,
    id: &str,
) -> Result<HistoricalExport, SessionError> {
    let _lock = lock_catalogue(root, LOCK)?;
    let (c, _) = check(root, expected)?;
    let e = c
        .entries
        .iter()
        .find(|e| e.summary.mode == mode && e.summary.id == id)
        .ok_or(SessionError::InvalidQuery)?;
    let realism_sha256 = if mode == Mode::Editor {
        let sibling = c
            .entries
            .iter()
            .find(|r| pair(e, r))
            .ok_or(SessionError::StorageConflict)?;
        let companion = read_entry(root, sibling)?;
        if !crate::portable_json::compact_record(&companion) {
            return invalid();
        }
        Some(sibling.sha256.clone())
    } else {
        None
    };
    let raw = read_entry(root, e)?;
    if !crate::portable_json::compact_record(&raw) {
        return invalid();
    }
    let binding = ArchiveBinding {
        sha256: e.sha256.clone(),
        realism_sha256,
    };
    Ok(HistoricalExport {
        prefix: archive_prefix(mode, &binding),
        raw,
    })
}
