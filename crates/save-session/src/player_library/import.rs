//! Bounded, inert CSV/TSV and print-to-HTML normalization for user exports.
//! No file/network resources, DOM rendering, save facts or hidden attributes.
use super::{
    ATTRIBUTES, Dataset, MAX_PLAYERS, MAX_ROSTER_BYTES, Player, PlayerArchive, Record, digest,
    validate_record,
};
use crate::SessionError;
use html5ever::{
    tendril::StrTendril,
    tokenizer::{
        BufferQueue, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts, states::RawKind,
    },
};
use icu_normalizer::DecomposingNormalizer;
use serde::{
    Deserialize, Serialize, Serializer,
    ser::{SerializeMap, SerializeSeq},
};
use std::{collections::BTreeMap, path::Path, sync::OnceLock};

const MAX_TEXT_UNITS: usize = 12_000_000;
const MAX_TEXT_BYTES: usize = 3 * MAX_TEXT_UNITS;
const MAX_COLUMNS: usize = 160;
const MAX_CELL_BYTES: usize = 64 * 1024;

#[derive(Deserialize)]
struct Aliases {
    identity: BTreeMap<String, Vec<String>>,
    attributes: BTreeMap<String, String>,
}
fn aliases() -> &'static Aliases {
    static ALIASES: OnceLock<Aliases> = OnceLock::new();
    ALIASES.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../../packages/domain/src/player-export-header-aliases.json"
        ))
        .expect("bundled export headers")
    })
}
fn normalized(value: &str) -> String {
    DecomposingNormalizer::new_nfkd()
        .normalize(value)
        .chars()
        .flat_map(char::to_lowercase)
        .filter(char::is_ascii_alphanumeric)
        .collect()
}
fn whitespace(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}
fn trim(value: &str) -> &str {
    value.trim_matches(whitespace)
}
fn text(value: Option<&String>) -> Option<String> {
    value
        .map(|v| trim(v))
        .filter(|s| !s.is_empty() && !matches!(*s, "-" | "—"))
        .map(str::to_owned)
}
fn int(value: Option<&String>, min: u8, max: u8, leading_zero: bool) -> Option<u8> {
    let v = trim(value?);
    if v.is_empty()
        || v.len() > 2
        || !v.bytes().all(|c| c.is_ascii_digit())
        || (!leading_zero && v.starts_with('0'))
    {
        return None;
    }
    v.parse::<u8>().ok().filter(|n| (min..=max).contains(n))
}

struct Columns {
    name: usize,
    position: Option<usize>,
    age: Option<usize>,
    club: Option<usize>,
    nation: Option<usize>,
    attributes: Vec<(String, usize)>,
    warnings: Vec<String>,
}
impl Columns {
    fn from_header(row: &[String]) -> Option<Self> {
        let headers: Vec<_> = row.iter().map(|s| normalized(s)).collect();
        let a = aliases();
        let index = |kind: &str| {
            let names: Vec<_> = a.identity[kind].iter().map(|s| normalized(s)).collect();
            headers.iter().position(|h| names.contains(h))
        };
        let mut attributes: Vec<(String, usize)> = Vec::new();
        for (i, h) in headers.iter().enumerate() {
            let key = a.attributes.get(h).map(String::as_str).or_else(|| {
                ATTRIBUTES
                    .iter()
                    .copied()
                    .find(|key| key.eq_ignore_ascii_case(h))
            });
            if let Some(key) = key
                && !attributes.iter().any(|(k, _)| k == key)
            {
                attributes.push((key.into(), i));
            }
        }
        let name = index("name")?;
        let position = index("position");
        let mut warnings = Vec::new();
        if attributes.is_empty() {
            warnings.push("No recognized attribute columns. Player names are imported but role analysis is unavailable.".into());
        }
        if position.is_none() {
            warnings.push("No position column. Position familiarity cannot be assessed.".into());
        }
        if headers.iter().any(|s| {
            matches!(
                s.as_str(),
                "ca" | "pa" | "currentability" | "potentialability"
            )
        }) {
            warnings.push(
                "CA/PA-like export columns were not accepted as verified hidden game values."
                    .into(),
            );
        }
        Some(Self {
            name,
            position,
            age: index("age"),
            club: index("club"),
            nation: index("nation"),
            attributes,
            warnings,
        })
    }
}

// Rows normalize immediately. No second complete table for CSV; HTML retains
// only the largest completed table and the current candidate.
#[derive(Default)]
struct Rows {
    count: usize,
    columns: Option<Columns>,
    players: Vec<Player>,
    skipped: usize,
    masked: usize,
}
impl Rows {
    fn add(&mut self, row: Vec<String>) -> Result<(), SessionError> {
        if row.len() > MAX_COLUMNS || self.count > MAX_PLAYERS {
            return Err(SessionError::StorageLimit);
        }
        if self.count == 0 {
            self.columns = Columns::from_header(&row);
        } else if let Some(c) = &self.columns {
            if let Some(name) = text(row.get(c.name)) {
                let mut attributes = BTreeMap::new();
                for (key, index) in &c.attributes {
                    let raw = row.get(*index);
                    if let Some(value) = int(raw, 1, 20, false) {
                        attributes.insert(key.clone(), value);
                    } else if raw.is_some_and(|v| !trim(v).is_empty() && trim(v) != "-") {
                        self.masked += 1;
                    }
                }
                let field = |index: Option<usize>| text(index.and_then(|i| row.get(i)));
                let player = Player {
                    id: format!("export-row-{}", self.count),
                    name,
                    position: field(c.position),
                    age: int(c.age.and_then(|i| row.get(i)), 14, 60, true),
                    club: field(c.club),
                    nationality: field(c.nation),
                    attributes,
                    source: "game_export".into(),
                    verification: "provisional".into(),
                };
                if !super::text(&player.name, 4096)
                    || [&player.position, &player.club, &player.nationality]
                        .into_iter()
                        .any(|v| v.as_ref().is_some_and(|s| !super::text(s, 4096)))
                {
                    return Err(SessionError::InvalidQuery);
                }
                self.players.push(player);
            } else {
                self.skipped += 1;
            }
        }
        self.count += 1;
        Ok(())
    }
    fn dataset(self, file_name: String, imported_at: String) -> Result<Dataset, SessionError> {
        let mut c = self.columns.ok_or(SessionError::InvalidQuery)?;
        if self.players.is_empty() {
            return Err(SessionError::InvalidQuery);
        }
        if self.skipped > 0 {
            c.warnings.push(format!(
                "{} rows without a player name were skipped.",
                self.skipped
            ));
        }
        if self.masked > 0 {
            c.warnings.push(format!(
                "{} unavailable or unrecognized attribute cells were left unknown.",
                self.masked
            ));
        }
        Ok(Dataset {
            file_name,
            imported_at,
            players: self.players,
            attribute_columns: c.attributes.into_iter().map(|(k, _)| k).collect(),
            warnings: c.warnings,
            source: "game_export".into(),
            actual_ca_available: false,
            potential_ability_available: false,
        })
    }
}
fn delimiter(text: &str) -> Result<char, SessionError> {
    let line = text.split_once('\n').map_or(text, |(a, _)| a);
    let mut counts = [0usize; 3];
    let choices = ['\t', ';', ','];
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '"' {
            if quoted && chars.next_if_eq(&'"').is_some() {
                continue;
            }
            quoted = !quoted;
        } else if !quoted && let Some(index) = choices.iter().position(|c| *c == ch) {
            counts[index] += 1;
        }
    }
    let (mut best_idx, mut max) = (0usize, 0usize);
    for (idx, &count) in counts.iter().enumerate() {
        if count > max {
            max = count;
            best_idx = idx;
        }
    }
    if max == 0 {
        return Err(SessionError::InvalidQuery);
    }
    Ok(choices[best_idx])
}
fn csv(text: &str) -> Result<Rows, SessionError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let delimiter = delimiter(text)?;
    let mut rows = Rows::default();
    let mut row = Vec::new();
    let mut cell = String::new();
    let (mut quoted, mut closed, mut at_start) = (false, false, true);
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.next_if_eq(&'"').is_some() {
                    cell.push('"');
                } else {
                    quoted = false;
                    closed = true;
                }
            } else {
                cell.push(ch);
            }
        } else if ch == '"' && at_start {
            quoted = true;
            at_start = false;
        } else if ch == delimiter {
            row.push(std::mem::take(&mut cell));
            at_start = true;
            closed = false;
            if row.len() >= MAX_COLUMNS {
                return Err(SessionError::StorageLimit);
            }
        } else if matches!(ch, '\r' | '\n') {
            if ch == '\r' {
                chars.next_if_eq(&'\n');
            }
            row.push(std::mem::take(&mut cell));
            if row.iter().any(|v| !trim(v).is_empty()) {
                rows.add(std::mem::take(&mut row))?;
            } else {
                row.clear();
            }
            at_start = true;
            closed = false;
        } else {
            if (closed && !whitespace(ch)) || ch == '"' {
                return Err(SessionError::InvalidQuery);
            }
            cell.push(ch);
            at_start = false;
        }
        if cell.len() > MAX_CELL_BYTES {
            return Err(SessionError::StorageLimit);
        }
    }
    if quoted {
        return Err(SessionError::InvalidQuery);
    }
    row.push(cell);
    if row.iter().any(|v| !trim(v).is_empty()) {
        rows.add(row)?;
    }
    Ok(rows)
}

#[derive(Default)]
struct Tables {
    best: Option<Rows>,
    table: Option<Rows>,
    row: Option<Vec<String>>,
    cell: Option<String>,
    raw: Option<String>,
    blocked: Vec<String>,
    error: Option<SessionError>,
}
impl Tables {
    fn finish_cell(&mut self) -> Result<(), SessionError> {
        if let Some(cell) = self.cell.take() {
            let row = self.row.as_mut().ok_or(SessionError::InvalidQuery)?;
            if row.len() >= MAX_COLUMNS {
                return Err(SessionError::StorageLimit);
            }
            row.push(trim(&cell).to_owned());
        }
        Ok(())
    }
    fn finish_row(&mut self) -> Result<(), SessionError> {
        self.finish_cell()?;
        if let Some(row) = self.row.take()
            && row.len() > 1
        {
            self.table
                .as_mut()
                .ok_or(SessionError::InvalidQuery)?
                .add(row)?;
        }
        Ok(())
    }
    fn finish_table(&mut self) -> Result<(), SessionError> {
        self.finish_row()?;
        if let Some(table) = self.table.take()
            && self
                .best
                .as_ref()
                .is_none_or(|best| table.count > best.count)
        {
            self.best = Some(table);
        }
        Ok(())
    }
    fn start_tag(&mut self, name: &str) -> Result<(), SessionError> {
        match name {
            "table" => {
                if self.table.is_some() {
                    return Err(SessionError::InvalidQuery);
                }
                self.table = Some(Rows::default());
            }
            "tr" if self.table.is_some() => {
                self.finish_row()?;
                self.row = Some(Vec::new());
            }
            "th" | "td" if self.table.is_some() => {
                self.finish_cell()?;
                if self.row.is_none() {
                    self.row = Some(Vec::new());
                }
                self.cell = Some(String::new());
            }
            _ => {}
        }
        Ok(())
    }
    fn end_tag(&mut self, name: &str) -> Result<(), SessionError> {
        match name {
            "th" | "td" if self.table.is_some() => self.finish_cell(),
            "tr" if self.table.is_some() => self.finish_row(),
            "table" if self.table.is_some() => self.finish_table(),
            _ => Ok(()),
        }
    }
}
impl TokenSink for Tables {
    type Handle = ();
    fn process_token(&mut self, token: Token, _line: u64) -> TokenSinkResult<()> {
        if self.error.is_some() {
            return TokenSinkResult::Continue;
        }
        let result = match token {
            Token::TagToken(tag) => {
                let name = tag.name.as_ref();
                let start = tag.kind == html5ever::tokenizer::StartTag;
                if let Some(raw) = &self.raw {
                    if !start && raw == name {
                        self.raw = None;
                    }
                    return TokenSinkResult::Continue;
                }
                // Never execute or retain active/resource/control content. The
                // tokenizer understands quoted tag attributes and named entities.
                if start
                    && let Some(kind) = match name {
                        "script" => Some(RawKind::ScriptData),
                        "style" | "iframe" | "xmp" | "noembed" | "noframes" => {
                            Some(RawKind::Rawtext)
                        }
                        "title" | "textarea" => Some(RawKind::Rcdata),
                        _ => None,
                    }
                {
                    self.raw = Some(name.into());
                    return TokenSinkResult::RawData(kind);
                }
                if matches!(
                    name,
                    "object" | "video" | "audio" | "template" | "svg" | "math"
                ) {
                    if start {
                        if self.blocked.len() >= 64 {
                            self.error = Some(SessionError::StorageLimit);
                        } else {
                            self.blocked.push(name.into());
                        }
                    } else if self.blocked.last().is_some_and(|n| n == name) {
                        self.blocked.pop();
                    }
                    return TokenSinkResult::Continue;
                }
                if !self.blocked.is_empty() {
                    return TokenSinkResult::Continue;
                }
                if start {
                    self.start_tag(name)
                } else {
                    self.end_tag(name)
                }
            }
            Token::CharacterTokens(chars) if self.raw.is_none() && self.blocked.is_empty() => {
                if let Some(cell) = &mut self.cell {
                    if cell.len() + chars.len() > MAX_CELL_BYTES {
                        Err(SessionError::StorageLimit)
                    } else {
                        for ch in chars.chars() {
                            cell.push(if ch == '\u{a0}' { ' ' } else { ch });
                        }
                        Ok(())
                    }
                } else {
                    Ok(())
                }
            }
            Token::NullCharacterToken => Err(SessionError::InvalidQuery),
            Token::EOFToken => {
                if self.raw.is_some() || !self.blocked.is_empty() {
                    Err(SessionError::InvalidQuery)
                } else {
                    self.finish_table()
                }
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            self.error = Some(error);
        }
        TokenSinkResult::Continue
    }
}
fn html(text: &str) -> Result<Rows, SessionError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut input = BufferQueue::default();
    input.push_back(StrTendril::from(text));
    let mut tokenizer = Tokenizer::new(Tables::default(), TokenizerOpts::default());
    let _ = tokenizer.feed(&mut input);
    tokenizer.end();
    if let Some(error) = tokenizer.sink.error {
        return Err(error);
    }
    tokenizer.sink.best.ok_or(SessionError::InvalidQuery)
}

// Browser JSON.stringify preserves attribute insertion order. The decoded
// model uses a lookup map, so stream the original header order at the wire
// boundary without copying the roster or rewriting existing archives.
struct OrderedAttributes<'a>(&'a Player, &'a [String]);
impl Serialize for OrderedAttributes<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.attributes.len()))?;
        for key in self.1 {
            if let Some(value) = self.0.attributes.get(key) {
                map.serialize_entry(key, value)?;
            }
        }
        map.end()
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WirePlayer<'a> {
    id: &'a str,
    name: &'a str,
    position: &'a Option<String>,
    age: Option<u8>,
    club: &'a Option<String>,
    nationality: &'a Option<String>,
    attributes: OrderedAttributes<'a>,
    source: &'a str,
    verification: &'a str,
}
struct OrderedPlayers<'a>(&'a Dataset);
impl Serialize for OrderedPlayers<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.players.len()))?;
        for player in &self.0.players {
            seq.serialize_element(&WirePlayer {
                id: &player.id,
                name: &player.name,
                position: &player.position,
                age: player.age,
                club: &player.club,
                nationality: &player.nationality,
                attributes: OrderedAttributes(player, &self.0.attribute_columns),
                source: &player.source,
                verification: &player.verification,
            })?;
        }
        seq.end()
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WireDataset<'a> {
    file_name: &'a str,
    imported_at: &'a str,
    players: OrderedPlayers<'a>,
    attribute_columns: &'a [String],
    warnings: &'a [String],
    source: &'a str,
    actual_ca_available: bool,
    potential_ability_available: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WireRecord<'a> {
    id: &'a str,
    saved_at: &'a str,
    schema_version: u8,
    dataset: WireDataset<'a>,
}
impl<'a> From<&'a Record> for WireRecord<'a> {
    fn from(record: &'a Record) -> Self {
        let d = &record.dataset;
        Self {
            id: &record.id,
            saved_at: &record.saved_at,
            schema_version: record.schema_version,
            dataset: WireDataset {
                file_name: &d.file_name,
                imported_at: &d.imported_at,
                players: OrderedPlayers(d),
                attribute_columns: &d.attribute_columns,
                warnings: &d.warnings,
                source: &d.source,
                actual_ca_available: d.actual_ca_available,
                potential_ability_available: d.potential_ability_available,
            },
        }
    }
}

struct RecordBuffer {
    bytes: Vec<u8>,
    exceeded: bool,
}
impl std::io::Write for RecordBuffer {
    fn write(&mut self, input: &[u8]) -> std::io::Result<usize> {
        if input.len() > MAX_ROSTER_BYTES - self.bytes.len() {
            self.exceeded = true;
            return Err(std::io::Error::other("player roster limit"));
        }
        self.bytes.extend_from_slice(input);
        Ok(input.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
pub fn read_export_path(path: &Path, imported_at: &str) -> Result<PlayerArchive, SessionError> {
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .ok_or(SessionError::InvalidPath)?
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "csv" | "tsv" | "html" | "htm") {
        return Err(SessionError::InvalidPath);
    }
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or(SessionError::InvalidPath)?
        .to_owned();
    let raw = crate::read_bounded_text_path(path, &extension, MAX_TEXT_BYTES)?;
    if raw.encode_utf16().count() > MAX_TEXT_UNITS {
        return Err(SessionError::StorageLimit);
    }
    if raw.contains('\0') {
        return Err(SessionError::InvalidQuery);
    }
    let rows = if matches!(extension.as_str(), "html" | "htm") {
        html(&raw)?
    } else {
        csv(&raw)?
    };
    let id = format!(
        "native-export-{}",
        digest(&format!("{file_name}\n{imported_at}\n{}", digest(&raw)))
    );
    drop(raw);
    let dataset = rows.dataset(file_name, imported_at.into())?;
    let data = Record {
        id,
        schema_version: 1,
        saved_at: imported_at.into(),
        dataset,
    };
    let summary = validate_record(&data)?;
    let mut buffer = RecordBuffer {
        bytes: Vec::new(),
        exceeded: false,
    };
    serde_json::to_writer(&mut buffer, &WireRecord::from(&data)).map_err(|_| {
        if buffer.exceeded {
            SessionError::StorageLimit
        } else {
            SessionError::InvalidQuery
        }
    })?;
    let raw = String::from_utf8(buffer.bytes).map_err(|_| SessionError::InvalidQuery)?;
    let warnings = data.dataset.warnings;
    let hash = digest(&raw);
    Ok(PlayerArchive {
        summary,
        raw: serde_json::value::RawValue::from_string(raw)
            .map_err(|_| SessionError::InvalidQuery)?,
        hash,
        warnings,
    })
}
