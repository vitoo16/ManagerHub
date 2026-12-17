//! Opt-in game-export rosters, not decoded career facts. Only the chosen roster crosses IPC.
mod import;
mod planning;
mod shortlist;
mod squad_record;
pub use import::read_export_path;
pub use planning::{
    ImportedReserveTrial, ImportedReserves, ImportedSlotCandidate, ImportedSquad,
    ImportedSquadCandidates, ReserveTrialRequest, RosterAnalysis,
};
pub use shortlist::{
    ImportedRoleComparison, ImportedShortlistAction, ImportedShortlistRow, ImportedShortlistView,
};
pub use squad_record::{ImportedSquadStorage, ImportedSquadStorageAction, SquadBackupPreview};

use crate::{
    SessionError,
    artifacts::{lock_catalogue, persist_record, read_record, regular_file, timestamp},
};
use managerhub_domain::roles::{RoleFit, ScoredRole, analyze_roles, baseline_role_fit};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{self, MapAccess, Visitor},
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

const SCHEMA: &str = "managerhub.player-library.v1";
const MANIFEST: &str = "catalogue.json";
const LOCK: &str = "catalogue.lock";
const MAX_COUNT: usize = 20;
const MAX_MANIFEST_BYTES: usize = 256 * 1024;
pub const MAX_ROSTER_BYTES: usize = 48 * 1024 * 1024;
const ARCHIVE_SCHEMA: &str = "managerhub.player-export-archive.v1";
const MAX_ARCHIVE_BYTES: usize = MAX_ROSTER_BYTES + 256;
const MAX_PLAYERS: usize = 20_000;
// The exported attribute vocabulary is a wire-format allowlist, not another scoring model.
const ATTRIBUTES: &[&str] = &[
    "corners",
    "crossing",
    "dribbling",
    "finishing",
    "firstTouch",
    "freeKickTaking",
    "heading",
    "longShots",
    "longThrows",
    "marking",
    "passing",
    "penaltyTaking",
    "tackling",
    "technique",
    "aggression",
    "anticipation",
    "bravery",
    "composure",
    "concentration",
    "decisions",
    "determination",
    "flair",
    "leadership",
    "offTheBall",
    "positioning",
    "teamwork",
    "vision",
    "workRate",
    "acceleration",
    "agility",
    "balance",
    "jumpingReach",
    "naturalFitness",
    "pace",
    "stamina",
    "strength",
    "aerialReach",
    "commandOfArea",
    "communication",
    "eccentricity",
    "handling",
    "kicking",
    "oneOnOnes",
    "reflexes",
    "rushingOut",
    "throwing",
    "punching",
    "tendencyToPunch",
];

fn required_nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::deserialize(d)
}

fn unique_attributes<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, u8>, D::Error> {
    struct Attributes;
    impl<'de> Visitor<'de> for Attributes {
        type Value = BTreeMap<String, u8>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("attribute map with unique keys")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut values = BTreeMap::new();
            while let Some((key, value)) = map.next_entry()? {
                if values.insert(key, value).is_some() {
                    return Err(de::Error::custom("duplicate attribute key"));
                }
            }
            Ok(values)
        }
    }
    d.deserialize_map(Attributes)
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Summary {
    pub id: String,
    pub saved_at: String,
    pub file_name: String,
    pub imported_at: String,
    pub player_count: usize,
    pub attribute_count: usize,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Player {
    id: String,
    name: String,
    #[serde(deserialize_with = "required_nullable")]
    position: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    age: Option<u8>,
    #[serde(deserialize_with = "required_nullable")]
    club: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    nationality: Option<String>,
    #[serde(deserialize_with = "unique_attributes")]
    attributes: BTreeMap<String, u8>,
    source: String,
    verification: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Dataset {
    file_name: String,
    imported_at: String,
    players: Vec<Player>,
    attribute_columns: Vec<String>,
    warnings: Vec<String>,
    source: String,
    actual_ca_available: bool,
    potential_ability_available: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    id: String,
    schema_version: u8,
    saved_at: String,
    dataset: Dataset,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    summary: Summary,
    sha256: String,
}

#[derive(Default, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Catalogue {
    schema: String,
    entries: Vec<Entry>,
    pending: Vec<Summary>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub token: String,
    pub items: Vec<Summary>,
    pub pending: Vec<Summary>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Control {
    Begin { summaries: Vec<Summary> },
    Remove { id: String },
    FinishPartial,
}

fn digest(raw: &str) -> String {
    format!("{:x}", Sha256::digest(raw.as_bytes()))
}
fn hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.encode_utf16().count() <= max && !value.contains('\0')
}
fn valid_id(value: &str) -> bool {
    text(value, 128)
}
fn valid_summary(s: &Summary) -> bool {
    valid_id(&s.id)
        && timestamp(&s.saved_at)
        && timestamp(&s.imported_at)
        && text(&s.file_name, 1024)
        && (1..=MAX_PLAYERS).contains(&s.player_count)
        && s.attribute_count <= ATTRIBUTES.len()
}
fn valid_catalogue(c: &Catalogue) -> bool {
    let mut ids = HashSet::new();
    c.schema == SCHEMA
        && c.entries.len() + c.pending.len() <= MAX_COUNT
        && c.entries
            .iter()
            .all(|e| hash(&e.sha256) && valid_summary(&e.summary) && ids.insert(&e.summary.id))
        && c.pending
            .iter()
            .all(|s| valid_summary(s) && ids.insert(&s.id))
}
fn parse_record(raw: &str) -> Result<(Record, Summary), SessionError> {
    if raw.is_empty() || raw.len() > MAX_ROSTER_BYTES {
        return Err(SessionError::StorageLimit);
    }
    let record: Record = serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?;
    let summary = validate_record(&record)?;
    Ok((record, summary))
}
fn validate_record(record: &Record) -> Result<Summary, SessionError> {
    let d = &record.dataset;
    let summary = Summary {
        id: record.id.clone(),
        saved_at: record.saved_at.clone(),
        file_name: d.file_name.clone(),
        imported_at: d.imported_at.clone(),
        player_count: d.players.len(),
        attribute_count: d.attribute_columns.len(),
    };
    let mut columns = HashSet::new();
    let mut ids = HashSet::new();
    if record.schema_version != 1
        || !valid_summary(&summary)
        || d.source != "game_export"
        || d.actual_ca_available
        || d.potential_ability_available
        || d.warnings.len() > 32
        || !d.warnings.iter().all(|w| text(w, 2048))
        || !d
            .attribute_columns
            .iter()
            .all(|key| ATTRIBUTES.contains(&key.as_str()) && columns.insert(key.as_str()))
        || !d.players.iter().all(|p| {
            valid_id(&p.id)
                && ids.insert(&p.id)
                && text(&p.name, 4096)
                && p.source == "game_export"
                && p.verification == "provisional"
                && p.age.is_none_or(|a| (14..=60).contains(&a))
                && [&p.position, &p.club, &p.nationality]
                    .into_iter()
                    .all(|v| v.as_ref().is_none_or(|s| text(s, 4096)))
                && p.attributes
                    .iter()
                    .all(|(key, v)| columns.contains(key.as_str()) && (1..=20).contains(v))
        })
    {
        return Err(SessionError::InvalidQuery);
    }
    Ok(summary)
}

fn validate(raw: &str) -> Result<Summary, SessionError> {
    parse_record(raw).map(|(_, summary)| summary)
}

fn roster_path(root: &Path, id: &str) -> PathBuf {
    root.join(format!("roster-{}.json", digest(id)))
}
fn managed_roster(name: &OsStr) -> bool {
    name.to_str()
        .and_then(|s| s.strip_prefix("roster-"))
        .and_then(|s| s.strip_suffix(".json"))
        .is_some_and(hash)
}
fn ensure_no_unindexed_rosters(root: &Path) -> Result<(), SessionError> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err.into()),
    };
    for (index, entry) in entries.take(2049).enumerate() {
        if index >= 2048 {
            return Err(SessionError::StorageLimit);
        }
        if managed_roster(&entry?.file_name()) {
            return Err(SessionError::InvalidQuery);
        }
    }
    Ok(())
}
fn load(root: &Path) -> Result<Option<(String, Catalogue)>, SessionError> {
    let Some(raw) = read_record(root, &root.join(MANIFEST), MAX_MANIFEST_BYTES)? else {
        // An absent catalogue with existing roster files is recovery, not first use.
        ensure_no_unindexed_rosters(root)?;
        return Ok(None);
    };
    let c: Catalogue = serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
    if !valid_catalogue(&c) {
        return Err(SessionError::InvalidQuery);
    }
    Ok(Some((digest(&raw), c)))
}
fn snapshot(token: String, c: Catalogue) -> Snapshot {
    Snapshot {
        token,
        items: c.entries.into_iter().map(|e| e.summary).collect(),
        pending: c.pending,
    }
}
pub fn read(root: &Path) -> Result<Option<Snapshot>, SessionError> {
    Ok(load(root)?.map(|(token, c)| snapshot(token, c)))
}
fn compare(root: &Path, expected: Option<&str>) -> Result<Catalogue, SessionError> {
    let found = load(root)?;
    if found.as_ref().map(|(token, _)| token.as_str()) != expected {
        return Err(SessionError::StorageConflict);
    }
    Ok(found.map_or_else(
        || Catalogue {
            schema: SCHEMA.into(),
            ..Default::default()
        },
        |(_, c)| c,
    ))
}
fn persist(root: &Path, c: Catalogue, fresh: bool) -> Result<Snapshot, SessionError> {
    if !valid_catalogue(&c) {
        return Err(SessionError::InvalidQuery);
    }
    let raw = serde_json::to_string(&c).map_err(|_| SessionError::InvalidQuery)?;
    if raw.len() > MAX_MANIFEST_BYTES {
        return Err(SessionError::StorageLimit);
    }
    persist_record(root, &root.join(MANIFEST), &raw, fresh)?;
    Ok(snapshot(digest(&raw), c))
}

// Only unpublished managed roster files are eligible for cleanup. The catalogue is authoritative;
// commit it before deleting a roster. No arbitrary paths or unrelated files are ever deleted.
fn cleanup(root: &Path, c: &Catalogue) -> Result<(), SessionError> {
    let live: HashSet<_> = c
        .entries
        .iter()
        .map(|e| roster_path(root, &e.summary.id))
        .collect();
    for (index, entry) in fs::read_dir(root)?.take(2049).enumerate() {
        if index >= 2048 {
            return Err(SessionError::StorageLimit);
        }
        let entry = entry?;
        if managed_roster(&entry.file_name())
            && !live.contains(&entry.path())
            && regular_file(&entry.path())?.is_some()
        {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

pub fn control(
    root: &Path,
    expected: Option<&str>,
    action: Control,
) -> Result<Snapshot, SessionError> {
    let _lock = lock_catalogue(root, LOCK)?;
    let mut c = compare(root, expected)?;
    match action {
        Control::Begin { summaries } => {
            if expected.is_some() {
                return Err(SessionError::StorageConflict);
            }
            c.pending = summaries;
            if !valid_catalogue(&c) {
                return Err(SessionError::InvalidQuery);
            }
            persist(root, c, true)
        }
        Control::FinishPartial => {
            if expected.is_none() || c.pending.is_empty() {
                return Err(SessionError::InvalidQuery);
            }
            c.pending.clear();
            persist(root, c, false)
        }
        Control::Remove { id } => {
            if expected.is_none() || !c.pending.is_empty() || !valid_id(&id) {
                return Err(SessionError::InvalidQuery);
            }
            let index = c
                .entries
                .iter()
                .position(|e| e.summary.id == id)
                .ok_or(SessionError::InvalidQuery)?;
            cleanup(root, &c)?;
            let path = roster_path(root, &id);
            // Refuse links/reparse records before removing the manifest reference.
            regular_file(&path)?;
            c.entries.remove(index);
            let result = persist(root, c, false)?;
            if regular_file(&path)?.is_some() {
                fs::remove_file(path)?;
            }
            Ok(result)
        }
    }
}

pub fn save(
    root: &Path,
    expected: Option<&str>,
    raw: &str,
    legacy: bool,
) -> Result<Snapshot, SessionError> {
    let summary = validate(raw)?;
    let _lock = lock_catalogue(root, LOCK)?;
    let mut c = compare(root, expected)?;
    if c.entries.iter().any(|e| e.summary.id == summary.id) {
        return Err(SessionError::StorageConflict);
    }
    if legacy {
        let index = c
            .pending
            .iter()
            .position(|s| s == &summary)
            .ok_or(SessionError::InvalidQuery)?;
        c.pending.remove(index);
    } else if !c.pending.is_empty() || c.entries.len() >= MAX_COUNT {
        return Err(SessionError::StorageLimit);
    }
    // Publish an empty manifest before the first payload. A later missing manifest
    // is never interpreted as a new library when roster files survive.
    if expected.is_none() {
        persist(
            root,
            Catalogue {
                schema: SCHEMA.into(),
                ..Default::default()
            },
            true,
        )?;
    }
    cleanup(root, &c)?;
    let sha256 = digest(raw);
    persist_record(root, &roster_path(root, &summary.id), raw, true)?;
    c.entries.push(Entry { summary, sha256 });
    persist(root, c, false)
}

/// Portable import is deliberately the same no-clobber transaction as ordinary saves.
/// The Rust storage owner independently verifies the exact archive payload digest.
pub fn import_archive(
    root: &Path,
    expected: Option<&str>,
    raw: &str,
    sha256: &str,
) -> Result<Snapshot, SessionError> {
    if raw.is_empty() || raw.len() > MAX_ROSTER_BYTES {
        return Err(SessionError::StorageLimit);
    }
    if !hash(sha256) || digest(raw) != sha256 {
        return Err(SessionError::InvalidQuery);
    }
    save(root, expected, raw, false)
}

fn open_record(
    root: &Path,
    requested: &str,
    expected: Option<&str>,
) -> Result<(String, Record, Summary), SessionError> {
    if !valid_id(requested) {
        return Err(SessionError::InvalidQuery);
    }
    let _lock = lock_catalogue(root, LOCK)?;
    let (token, c) = load(root)?.ok_or(SessionError::InvalidQuery)?;
    if expected.is_some_and(|expected| expected != token) {
        return Err(SessionError::StorageConflict);
    }
    if !c.pending.is_empty() {
        return Err(SessionError::StorageConflict);
    }
    let e = c
        .entries
        .iter()
        .find(|e| e.summary.id == requested)
        .ok_or(SessionError::InvalidQuery)?;
    let raw = read_record(root, &roster_path(root, requested), MAX_ROSTER_BYTES)?
        .ok_or(SessionError::InvalidQuery)?;
    let (record, summary) = parse_record(&raw)?;
    if digest(&raw) != e.sha256 || summary != e.summary {
        return Err(SessionError::InvalidQuery);
    }
    // Preserve exact JSON property order for existing browser roster fingerprints.
    Ok((raw, record, summary))
}

pub fn open(root: &Path, requested: &str) -> Result<String, SessionError> {
    open_record(root, requested, None).map(|(raw, _, _)| raw)
}

/// Pointer-free public projections of a single selected export roster.
#[derive(Debug, Clone)]
pub struct PlayerRow {
    pub id: String,
    pub name: String,
    pub position: Option<String>,
    pub age: Option<u8>,
    pub club: Option<String>,
    pub nationality: Option<String>,
    pub role_fit: Option<RoleFit>,
}

impl From<&Player> for PlayerRow {
    fn from(p: &Player) -> Self {
        Self {
            id: p.id.clone(),
            name: p.name.clone(),
            position: p.position.clone(),
            age: p.age,
            club: p.club.clone(),
            nationality: p.nationality.clone(),
            role_fit: None,
        }
    }
}

#[derive(Debug)]
pub struct RosterPage {
    pub query: String,
    pub role: Option<String>,
    pub summary: Summary,
    pub total: usize,
    pub offset: usize,
    pub rows: Vec<PlayerRow>,
}

#[derive(Debug)]
pub struct PlayerDetail {
    pub row: PlayerRow,
    pub attributes: BTreeMap<String, u8>,
    pub roles: Vec<ScoredRole<'static>>,
}

// Only the selected filter/role is retained; no second copy of player data.
struct RankedRoster {
    query: String,
    role: String,
    ranks: Vec<(usize, RoleFit)>,
}

pub struct OpenRoster {
    pub summary: Summary,
    data: Dataset,
    ranked: Option<RankedRoster>,
    shortlist: shortlist::State,
    pending_squad_backup: Option<crate::artifacts::Archive>,
}

pub fn open_roster(root: &Path, id: &str, expected: &str) -> Result<OpenRoster, SessionError> {
    let (raw, record, summary) = open_record(root, id, Some(expected))?;
    let shortlist = shortlist::State::new(shortlist::roster_digest(&raw), expected.to_owned());
    Ok(OpenRoster {
        summary,
        data: record.dataset,
        ranked: None,
        shortlist,
        pending_squad_backup: None,
    })
}

// Export only user-chosen new files, never inside the app-private store.
fn export_imported_file(
    root: &Path,
    path: &Path,
    extension: &str,
    raw: &str,
) -> Result<(), SessionError> {
    use crate::file_export::{ExportSlot, MAX_EXPORT_CHUNK};
    let private = root.parent().ok_or(SessionError::InvalidPath)?;
    let mut slot = ExportSlot::default();
    let receipt = slot.begin(path, extension, raw.len(), private)?;
    for chunk in raw.as_bytes().chunks(MAX_EXPORT_CHUNK) {
        slot.append(&receipt, chunk)?;
    }
    slot.finish(&receipt)?;
    Ok(())
}

fn roster_query(query: &str, offset: usize) -> Result<String, SessionError> {
    if query.encode_utf16().count() > 120 || offset > MAX_PLAYERS || !offset.is_multiple_of(50) {
        return Err(SessionError::InvalidQuery);
    }
    Ok(query.trim().to_lowercase())
}

fn matches_query(player: &Player, query: &str) -> bool {
    query.is_empty()
        || [&player.name, &player.id]
            .iter()
            .any(|s| s.to_lowercase().contains(query))
        || player
            .club
            .as_ref()
            .is_some_and(|s| s.to_lowercase().contains(query))
}

impl OpenRoster {
    pub fn page(&mut self, query: &str, offset: usize) -> Result<RosterPage, SessionError> {
        let normalized = roster_query(query, offset)?;
        self.ranked = None;
        let mut total = 0;
        let mut rows = Vec::new();
        for player in &self.data.players {
            if matches_query(player, &normalized) {
                if total >= offset && rows.len() < 50 {
                    rows.push(PlayerRow::from(player));
                }
                total += 1;
            }
        }
        if offset > 0 && offset >= total {
            return Err(SessionError::InvalidQuery);
        }
        Ok(RosterPage {
            query: query.to_owned(),
            role: None,
            summary: self.summary.clone(),
            total,
            offset,
            rows,
        })
    }

    /// Rank an explicitly selected imported roster by FM2013 reference attributes only.
    /// Export positions are display text, not verified familiarity or eligibility.
    pub fn ranked_page(
        &mut self,
        query: &str,
        offset: usize,
        role: &str,
    ) -> Result<RosterPage, SessionError> {
        let normalized = roster_query(query, offset)?;
        // Validate the role even for an empty filter; never accept an unknown model.
        if baseline_role_fit("FM2013", role, |_| None).is_none() {
            return Err(SessionError::InvalidQuery);
        }
        if self
            .ranked
            .as_ref()
            .is_none_or(|r| r.query != normalized || r.role != role)
        {
            self.ranked = None;
            let mut ranks: Vec<_> = self
                .data
                .players
                .iter()
                .enumerate()
                .filter(|(_, player)| matches_query(player, &normalized))
                .map(|(index, player)| {
                    baseline_role_fit("FM2013", role, |key| player.attributes.get(key).copied())
                        .map(|fit| (index, fit))
                        .ok_or(SessionError::InvalidQuery)
                })
                .collect::<Result<_, _>>()?;
            // Unscorable records remain visible after scored records. A source-row
            // tie-break keeps pages deterministic, including identical observations.
            ranks.sort_unstable_by(|(ai, a), (bi, b)| {
                b.score
                    .cmp(&a.score)
                    .then_with(|| b.coverage.total_cmp(&a.coverage))
                    .then_with(|| ai.cmp(bi))
            });
            self.ranked = Some(RankedRoster {
                query: normalized,
                role: role.to_owned(),
                ranks,
            });
        }
        let ranked = self.ranked.as_ref().ok_or(SessionError::InvalidQuery)?;
        let total = ranked.ranks.len();
        if offset > 0 && offset >= total {
            return Err(SessionError::InvalidQuery);
        }
        let rows = ranked
            .ranks
            .iter()
            .skip(offset)
            .take(50)
            .map(|(index, fit)| {
                let mut row = PlayerRow::from(&self.data.players[*index]);
                row.role_fit = Some(*fit);
                row
            })
            .collect();
        Ok(RosterPage {
            query: query.to_owned(),
            role: Some(role.to_owned()),
            summary: self.summary.clone(),
            total,
            offset,
            rows,
        })
    }

    pub fn detail(&self, id: &str) -> Result<PlayerDetail, SessionError> {
        let player = self
            .data
            .players
            .iter()
            .find(|p| p.id == id)
            .ok_or(SessionError::InvalidQuery)?;
        Ok(PlayerDetail {
            row: PlayerRow::from(player),
            attributes: player.attributes.clone(),
            roles: analyze_roles("FM2013", |key| player.attributes.get(key).copied()),
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchiveEnvelope {
    schema: String,
    sha256: String,
    record: Box<serde_json::value::RawValue>,
}

pub struct PlayerArchive {
    pub summary: Summary,
    raw: Box<serde_json::value::RawValue>,
    hash: String,
    warnings: Vec<String>,
}

pub struct PlayerArchiveReview {
    pub summary: Summary,
    pub duplicate: bool,
    pub warnings: Vec<String>,
}

fn envelope(raw: &str, sha: &str) -> String {
    format!(r#"{{"schema":"{ARCHIVE_SCHEMA}","sha256":"{sha}","record":{raw}}}"#)
}

pub fn read_archive_path(path: &Path) -> Result<PlayerArchive, SessionError> {
    let raw = crate::read_bounded_json_path(path, MAX_ARCHIVE_BYTES)?;
    let archive: ArchiveEnvelope =
        serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
    let record = archive.record.get();
    if archive.schema != ARCHIVE_SCHEMA
        || !hash(&archive.sha256)
        || digest(record) != archive.sha256
        || envelope(record, &archive.sha256) != raw
        || !crate::portable_json::compact_record(record)
    {
        return Err(SessionError::InvalidQuery);
    }
    let (parsed, summary) = parse_record(record)?;
    Ok(PlayerArchive {
        summary,
        raw: archive.record,
        hash: archive.sha256,
        warnings: parsed.dataset.warnings,
    })
}

impl PlayerArchive {
    pub fn review(
        &self,
        root: &Path,
        expected: Option<&str>,
    ) -> Result<PlayerArchiveReview, SessionError> {
        let catalogue = compare(root, expected)?;
        if !catalogue.pending.is_empty() {
            return Err(SessionError::StorageConflict);
        }
        let existing = catalogue
            .entries
            .iter()
            .find(|e| e.summary.id == self.summary.id);
        let duplicate = match existing {
            Some(e) if e.summary == self.summary && e.sha256 == self.hash => true,
            Some(_) => return Err(SessionError::StorageConflict),
            None if catalogue.entries.len() >= MAX_COUNT => return Err(SessionError::StorageLimit),
            None => false,
        };
        Ok(PlayerArchiveReview {
            summary: self.summary.clone(),
            duplicate,
            warnings: self.warnings.clone(),
        })
    }

    pub fn import(self, root: &Path, expected: Option<&str>) -> Result<Snapshot, SessionError> {
        import_archive(root, expected, self.raw.get(), &self.hash)
    }
}

pub fn export_archive(root: &Path, id: &str, expected: &str) -> Result<String, SessionError> {
    let (raw, _, _) = open_record(root, id, Some(expected))?;
    if !crate::portable_json::compact_record(&raw) {
        return Err(SessionError::InvalidQuery);
    }
    let sha = digest(&raw);
    Ok(envelope(&raw, &sha))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use tempfile::tempdir;

    fn record(key: &str) -> Value {
        json!({"id":key,"schemaVersion":1,"savedAt":"2026-12-01T12:00:00.000Z","dataset":{
            "fileName":"squad.csv","importedAt":"2026-12-01T11:00:00.000Z","players":[{
                "id":"export-row-1","name":"Nguyễn Văn A","position":"ST","age":21,"club":"Harbor City","nationality":null,
                "attributes":{"passing":12,"finishing":17},"source":"game_export","verification":"provisional"}],
            "attributeColumns":["passing","finishing"],"warnings":[],"source":"game_export","actualCaAvailable":false,"potentialAbilityAvailable":false
        }})
    }
    fn raw(key: &str) -> String {
        record(key).to_string()
    }

    #[test]
    fn portable_envelope_requires_exact_browser_compact_spellings() {
        let dir = tempdir().unwrap();
        let raw = raw("portable");
        let path = dir.path().join("archive.json");
        fs::write(&path, envelope(&raw, &digest(&raw))).unwrap();
        assert_eq!(read_archive_path(&path).unwrap().summary.id, "portable");
        let escaped = raw.replace("Nguyễn", "Nguy\\u1ec5n");
        let pretty = serde_json::to_string_pretty(&record("portable")).unwrap();
        for invalid in [escaped, pretty] {
            fs::write(&path, envelope(&invalid, &digest(&invalid))).unwrap();
            assert!(matches!(
                read_archive_path(&path),
                Err(SessionError::InvalidQuery)
            ));
        }
    }

    #[test]
    fn opened_roster_pages_remain_bounded_without_redecoding() {
        let dir = tempdir().unwrap();
        let mut payload = record("paged");
        let template = payload["dataset"]["players"][0].clone();
        payload["dataset"]["players"] = json!(
            (0..123)
                .map(|i| {
                    let mut player = template.clone();
                    player["id"] = json!(format!("row-{i}"));
                    player["name"] = json!(format!("Nguyễn {i}"));
                    player
                })
                .collect::<Vec<_>>()
        );
        let saved = save(dir.path(), None, &payload.to_string(), false).unwrap();
        let mut roster = open_roster(dir.path(), "paged", &saved.token).unwrap();
        assert_eq!(roster.page("", 0).unwrap().rows.len(), 50);
        assert_eq!(roster.page("", 50).unwrap().rows.len(), 50);
        let last = roster.page("", 100).unwrap();
        assert_eq!((last.rows.len(), last.total), (23, 123));
        assert_eq!(last.rows[0].id, "row-100");
        assert_eq!(roster.page("NGUYỄN 12", 0).unwrap().total, 4);
        assert!(roster.page("", 150).is_err());
        assert!(roster.page("", 1).is_err());
        fs::write(roster_path(dir.path(), "paged"), "broken").unwrap();
        assert_eq!(roster.detail("row-100").unwrap().attributes["passing"], 12);
        assert!(export_archive(dir.path(), "paged", &saved.token).is_err());
    }

    #[test]
    fn ranking_retains_unknowns_and_stable_page_order_with_one_cache() {
        let dir = tempdir().unwrap();
        let mut payload = record("ranked");
        let template = payload["dataset"]["players"][0].clone();
        let role = "advanced-forward";
        let attributes = managerhub_domain::roles::score_baseline(role, |_| Some(20)).unwrap();
        let keys: Vec<_> = attributes
            .evidence()
            .iter()
            .map(|e| e.attribute())
            .collect();
        payload["dataset"]["attributeColumns"] = json!(keys);
        payload["dataset"]["players"] = json!(
            (0..123)
                .map(|i| {
                    let mut player = template.clone();
                    player["id"] = json!(format!("row-{i}"));
                    player["name"] = json!(format!("Nguyễn {i}"));
                    // Higher score late in the source; identical scores preserve source order;
                    // unknown rows remain visible and are never turned into zeroes.
                    player["attributes"] = if i < 2 {
                        json!({})
                    } else {
                        let value = if i >= 100 { 20 } else { 1 };
                        serde_json::to_value(
                            keys.iter()
                                .map(|key| (*key, value))
                                .collect::<BTreeMap<_, _>>(),
                        )
                        .unwrap()
                    };
                    player
                })
                .collect::<Vec<_>>()
        );
        let saved = save(dir.path(), None, &payload.to_string(), false).unwrap();
        let mut roster = open_roster(dir.path(), "ranked", &saved.token).unwrap();
        let first = roster.ranked_page("", 0, role).unwrap();
        assert_eq!(first.rows.len(), 50);
        assert_eq!(first.total, 123);
        assert_eq!(first.rows[0].id, "row-100");
        assert_eq!(first.rows[0].role_fit.unwrap().score, Some(100));
        assert_eq!(first.rows[23].id, "row-2");
        assert_eq!(first.rows[23].role_fit.unwrap().score, Some(0));
        let cache = roster.ranked.as_ref().unwrap().ranks.as_ptr();
        let second = roster.ranked_page("", 50, role).unwrap();
        let tail = roster.ranked_page("", 100, role).unwrap();
        assert_eq!(roster.ranked.as_ref().unwrap().ranks.as_ptr(), cache);
        assert_eq!(second.rows.len(), 50);
        assert_eq!(tail.rows.len(), 23);
        assert_eq!(tail.rows[21].id, "row-0");
        assert_eq!(tail.rows[21].role_fit.unwrap().score, None);
        assert_eq!(tail.rows[22].id, "row-1");
        let ids: HashSet<_> = first
            .rows
            .iter()
            .chain(&second.rows)
            .chain(&tail.rows)
            .map(|r| &r.id)
            .collect();
        assert_eq!(ids.len(), 123);
        assert!(roster.ranked_page("", 150, role).is_err());
        assert!(roster.ranked_page("", 1, role).is_err());
        assert!(roster.ranked_page("no match", 0, "bad-role").is_err());
        assert_eq!(roster.ranked_page("NGUYỄN 12", 0, role).unwrap().total, 4);
        assert_eq!(roster.ranked_page("no match", 0, role).unwrap().total, 0);
        let detail = roster.detail("row-0").unwrap();
        assert!(
            detail
                .roles
                .iter()
                .all(|r| r.score.is_none() && r.coverage == 0.)
        );
        assert!(roster.page("", 0).unwrap().rows[0].role_fit.is_none());
        assert!(roster.ranked.is_none()); // source browse unchanged
    }

    #[test]
    fn portable_archive_checks_digest_preserves_exact_bytes_and_never_clobbers() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("library");
        let raw = record("legacy").to_string();
        let sha = digest(&raw);
        assert_eq!(
            import_archive(&root, None, &raw, &"0".repeat(64)).unwrap_err(),
            SessionError::InvalidQuery
        );
        assert!(read(&root).unwrap().is_none());
        let first = import_archive(&root, None, &raw, &sha).unwrap();
        assert_eq!(open(&root, "legacy").unwrap(), raw);
        let second = record("second").to_string();
        assert_eq!(
            import_archive(&root, None, &second, &digest(&second)).unwrap_err(),
            SessionError::StorageConflict
        );
        assert_eq!(
            import_archive(&root, Some(&first.token), &raw, &sha).unwrap_err(),
            SessionError::StorageConflict
        );
        let mut conflicting = record("legacy");
        conflicting["dataset"]["players"][0]["attributes"]["passing"] = json!(13);
        let conflicting = conflicting.to_string();
        assert_eq!(
            import_archive(
                &root,
                Some(&first.token),
                &conflicting,
                &digest(&conflicting)
            )
            .unwrap_err(),
            SessionError::StorageConflict
        );
        let duplicated = raw.replace("\"passing\":12", "\"passing\":11,\"passing\":12");
        assert_ne!(duplicated, raw);
        assert_eq!(
            import_archive(&root, Some(&first.token), &duplicated, &digest(&duplicated))
                .unwrap_err(),
            SessionError::InvalidQuery
        );
        assert_eq!(read(&root).unwrap().unwrap().token, first.token);
        assert_eq!(open(&root, "legacy").unwrap(), raw);
        let final_snapshot =
            import_archive(&root, Some(&first.token), &second, &digest(&second)).unwrap();
        assert_eq!(final_snapshot.items.len(), 2);
        assert_eq!(open(&root, "second").unwrap(), second);
    }

    #[test]
    fn resumable_copy_exact_bytes_and_explicit_partial_finish() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let a = raw("old-1");
        let b = raw("old-2");
        let c = raw("old-3");
        let plan = vec![
            validate(&a).unwrap(),
            validate(&b).unwrap(),
            validate(&c).unwrap(),
        ];
        fs::write(root.join("unrelated.json"), "keep").unwrap();
        assert!(read(root).unwrap().is_none());
        let begun = control(
            root,
            None,
            Control::Begin {
                summaries: plan.clone(),
            },
        )
        .unwrap();
        assert_eq!(begun.pending, plan);
        assert_eq!(
            save(root, Some(&begun.token), &a, false).unwrap_err(),
            SessionError::StorageLimit
        );
        let copied = save(root, Some(&begun.token), &a, true).unwrap();
        assert_eq!(copied.items.len(), 1);
        assert_eq!(copied.pending.len(), 2);
        assert_eq!(
            open(root, "old-1").unwrap_err(),
            SessionError::StorageConflict
        );
        // A newly opened catalogue can resume the remaining IDs without reading all payloads.
        let reopened = read(root).unwrap().unwrap();
        assert_eq!(reopened.token, copied.token);
        assert_eq!(
            save(root, Some(&begun.token), &b, true).unwrap_err(),
            SessionError::StorageConflict
        );
        let second = save(root, Some(&reopened.token), &b, true).unwrap();
        let done = control(root, Some(&second.token), Control::FinishPartial).unwrap();
        assert_eq!(done.items.len(), 2);
        assert!(done.pending.is_empty());
        assert_eq!(open(root, "old-1").unwrap(), a);
        assert_eq!(open(root, "old-2").unwrap(), b);
        assert!(open(root, "old-3").is_err());
        assert_eq!(
            fs::read_to_string(root.join("unrelated.json")).unwrap(),
            "keep"
        );
        assert_eq!(
            control(root, None, Control::Begin { summaries: vec![] }).unwrap_err(),
            SessionError::StorageConflict
        );
    }

    #[test]
    fn save_open_delete_and_manifest_only_listing() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let a = raw("one");
        let b = raw("two");
        let empty = control(root, None, Control::Begin { summaries: vec![] }).unwrap();
        let one = save(root, Some(&empty.token), &a, false).unwrap();
        let two = save(root, Some(&one.token), &b, false).unwrap();
        assert_eq!(open(root, "two").unwrap(), b);
        fs::write(roster_path(root, "one"), "corrupt").unwrap();
        // Summary list doesn't read or cache either roster. Corrupt record fails only when selected.
        assert_eq!(read(root).unwrap().unwrap().items.len(), 2);
        assert!(open(root, "one").is_err());
        assert_eq!(open(root, "two").unwrap(), b);
        assert_eq!(
            control(root, Some(&one.token), Control::Remove { id: "two".into() }).unwrap_err(),
            SessionError::StorageConflict
        );
        let removed =
            control(root, Some(&two.token), Control::Remove { id: "one".into() }).unwrap();
        assert!(!roster_path(root, "one").exists());
        assert_eq!(removed.items.len(), 1);
    }

    #[test]
    fn rejects_hidden_facts_and_invalid_legacy_without_publishing() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let mut invalid = Vec::new();
        for (key, value) in [
            ("actualCa", json!(150)),
            ("nativeId", json!(42)),
            ("hiddenPlaying", json!({"dirtiness":1})),
            ("verification", json!("verified")),
            ("age", json!(99)),
            ("source", json!("decoded_save")),
            ("attributes", json!({"finishing":21})),
            ("attributes", json!({"secret":12})),
        ] {
            let mut row = record("one");
            row["dataset"]["players"][0][key] = value;
            invalid.push(row);
        }
        let mut duplicate = record("one");
        let p = duplicate["dataset"]["players"][0].clone();
        duplicate["dataset"]["players"]
            .as_array_mut()
            .unwrap()
            .push(p);
        invalid.push(duplicate);
        let mut bad = record("one");
        bad["dataset"]["potentialAbilityAvailable"] = json!(true);
        invalid.push(bad);
        for row in invalid {
            assert!(save(root, None, &row.to_string(), false).is_err());
        }
        assert!(read(root).unwrap().is_none());
        let a = raw("a");
        let mut summary = validate(&a).unwrap();
        summary.player_count += 1;
        let plan = control(
            root,
            None,
            Control::Begin {
                summaries: vec![summary],
            },
        )
        .unwrap();
        assert!(save(root, Some(&plan.token), &a, true).is_err());
        assert_eq!(read(root).unwrap().unwrap().token, plan.token);
        assert!(!roster_path(root, "a").exists());
    }

    #[test]
    fn capacity_conflict_and_orphan_recovery() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let mut token = None;
        for n in 0..MAX_COUNT {
            let s = save(root, token.as_deref(), &raw(&format!("key-{n}")), false).unwrap();
            token = Some(s.token);
        }
        assert_eq!(
            save(root, token.as_deref(), &raw("overflow"), false).unwrap_err(),
            SessionError::StorageLimit
        );
        assert_eq!(
            save(root, token.as_deref(), &raw("key-1"), false).unwrap_err(),
            SessionError::StorageConflict
        );
        let held = lock_catalogue(root, LOCK).unwrap();
        assert_eq!(
            control(
                root,
                token.as_deref(),
                Control::Remove { id: "key-0".into() }
            )
            .unwrap_err(),
            SessionError::StorageConflict
        );
        drop(held);
        let path = roster_path(root, "abandoned");
        fs::write(&path, raw("abandoned")).unwrap();
        let result = control(
            root,
            token.as_deref(),
            Control::Remove { id: "key-0".into() },
        )
        .unwrap();
        assert!(!path.exists());
        assert_eq!(result.items.len(), MAX_COUNT - 1);
        fs::write(root.join(MANIFEST), "malformed").unwrap();
        assert!(save(root, Some(&result.token), &raw("new"), false).is_err());
        assert_eq!(
            fs::read_to_string(root.join(MANIFEST)).unwrap(),
            "malformed"
        );
        assert!(roster_path(root, "key-1").exists());
    }

    #[test]
    fn missing_manifest_with_roster_files_is_not_a_fresh_library() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let record = raw("one");
        save(root, None, &record, false).unwrap();
        fs::remove_file(root.join(MANIFEST)).unwrap();
        assert!(read(root).is_err());
        assert!(control(root, None, Control::Begin { summaries: vec![] }).is_err());
        assert!(save(root, None, &raw("other"), false).is_err());
        assert_eq!(
            fs::read_to_string(roster_path(root, "one")).unwrap(),
            record
        );
    }

    #[cfg(unix)]
    #[test]
    fn linked_rosters_and_catalogue_rejected() {
        use std::os::unix::fs::symlink;
        let dir = tempdir().unwrap();
        let root = dir.path().join("library");
        let outside = dir.path().join("unrelated");
        fs::write(&outside, "preserve").unwrap();
        let a = save(&root, None, &raw("one"), false).unwrap();
        let path = roster_path(&root, "one");
        fs::remove_file(&path).unwrap();
        symlink(&outside, &path).unwrap();
        assert!(open(&root, "one").is_err());
        assert!(control(&root, Some(&a.token), Control::Remove { id: "one".into() }).is_err());
        assert_eq!(fs::read_to_string(&outside).unwrap(), "preserve");
        fs::remove_file(root.join(MANIFEST)).unwrap();
        symlink(&outside, root.join(MANIFEST)).unwrap();
        assert!(read(&root).is_err());
        assert!(save(&root, None, &raw("other"), false).is_err());
    }

    #[test]
    fn maximum_player_count_single_roster() {
        let dir = tempdir().unwrap();
        let mut r = record("large");
        let attrs: BTreeMap<_, _> = ATTRIBUTES.iter().map(|&k| (k, 12)).collect();
        r["dataset"]["attributeColumns"] = json!(ATTRIBUTES);
        let mut p = r["dataset"]["players"][0].clone();
        p["attributes"] = json!(attrs);
        r["dataset"]["players"] = Value::Array(
            (0..MAX_PLAYERS)
                .map(|i| {
                    let mut player = p.clone();
                    player["id"] = json!(format!("export-row-{i}"));
                    player
                })
                .collect(),
        );
        let raw = r.to_string();
        drop(r);
        let s = save(dir.path(), None, &raw, false).unwrap();
        assert_eq!(s.items[0].player_count, MAX_PLAYERS);
        assert_eq!(open(dir.path(), "large").unwrap(), raw);
        drop(raw);
        let mut roster = open_roster(dir.path(), "large", &s.token).unwrap();
        let first = roster.ranked_page("", 0, "advanced-forward").unwrap();
        let last = roster
            .ranked_page("", MAX_PLAYERS - 50, "advanced-forward")
            .unwrap();
        assert_eq!((first.total, last.total), (MAX_PLAYERS, MAX_PLAYERS));
        assert_eq!(
            last.rows.last().unwrap().id,
            format!("export-row-{}", MAX_PLAYERS - 1)
        );
        assert!(
            first
                .rows
                .iter()
                .chain(&last.rows)
                .all(|r| r.role_fit.unwrap().score == Some(58))
        );
        assert_eq!(roster.ranked.as_ref().unwrap().ranks.len(), MAX_PLAYERS);
        // Exact output remains one roster and list remains a tiny summary.
        assert!(serde_json::to_string(&s).unwrap().len() < 1024);
    }
}
