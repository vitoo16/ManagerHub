//! Validate normalized offline FM2013 records, not process memory or save bytes.
//! Only one player is expanded at a time; reject duplicate keys before using values.
use crate::SessionError;
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Value, value::RawValue};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fmt,
    sync::OnceLock,
};

pub const MAX_PROJECTION_BYTES: usize = 192 * 1024 * 1024;
pub const SCHEMA: &str = "managerhub.fm2013-historical-snapshot";
const EVIDENCE: &[&str] = &[
    "value",
    "source",
    "verification",
    "edition",
    "build",
    "missingReason",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Realism,
    Editor,
}
impl Mode {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Realism => "realism",
            Self::Editor => "editor",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Summary {
    pub schema: String,
    pub schema_version: u8,
    pub id: String,
    pub mode: Mode,
    pub file_name: String,
    pub source_size: u64,
    pub source_sha256: String,
    pub imported_at: String,
    pub captured_at: String,
    pub career_label: String,
    pub edition: String,
    pub build: String,
    pub status: String,
    pub player_count: usize,
    pub coverage_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Validated {
    pub summary: Summary,
    // Includes the ordered native identities and game date for compatible upgrades.
    pub pair_digest: String,
    // Include the complete career evidence, not just its display label.
    pub career_digest: String,
    pub sha256: String,
}

fn invalid<T>() -> Result<T, SessionError> {
    Err(SessionError::InvalidQuery)
}
fn parse<'a, T: Deserialize<'a>>(raw: &'a str) -> Result<T, SessionError> {
    serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)
}
pub(crate) fn digest(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub(crate) fn hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

struct Strict(Value);
impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Strict;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON without duplicate object keys")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Strict, E> {
                Ok(Strict(Value::Null))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Strict, A::Error> {
                let mut v = Vec::new();
                while let Some(Strict(item)) = a.next_element()? {
                    v.push(item);
                }
                Ok(Strict(Value::Array(v)))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Strict, A::Error> {
                let mut v = Map::new();
                while let Some((k, Strict(item))) = a.next_entry()? {
                    if v.insert(k, item).is_some() {
                        return Err(de::Error::custom("duplicate key"));
                    }
                }
                Ok(Strict(Value::Object(v)))
            }
        }
        d.deserialize_any(V)
    }
}

struct RawMap<'a>(BTreeMap<String, &'a RawValue>);
impl<'de> Deserialize<'de> for RawMap<'de> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = RawMap<'de>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON object without duplicate keys")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
                let mut v = BTreeMap::new();
                while let Some((k, item)) = a.next_entry()? {
                    if v.len() >= 20 || v.insert(k, item).is_some() {
                        return Err(de::Error::custom("invalid object keys"));
                    }
                }
                Ok(RawMap(v))
            }
        }
        d.deserialize_map(V)
    }
}
impl<'a> RawMap<'a> {
    fn take(&mut self, key: &str) -> Result<&'a str, SessionError> {
        self.0
            .remove(key)
            .map(RawValue::get)
            .ok_or(SessionError::InvalidQuery)
    }
    fn header(self) -> Result<Value, SessionError> {
        let mut map = Map::new();
        for (k, v) in self.0 {
            if v.get().len() > 64 * 1024 {
                return invalid();
            }
            map.insert(k, parse::<Strict>(v.get())?.0);
        }
        Ok(Value::Object(map))
    }
}

// Deserialize a bounded list of borrowed player JSON slices. An array of
// millions of short invalid values cannot allocate millions of pointers.
struct Players<'a>(Vec<&'a RawValue>);
impl<'de> Deserialize<'de> for Players<'de> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Players<'de>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("bounded player array")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
                let mut v = Vec::new();
                while let Some(item) = a.next_element::<&RawValue>()? {
                    if v.len() >= limit("maxRecords") as usize || item.get().len() > 64 * 1024 {
                        return Err(de::Error::custom("player limit"));
                    }
                    v.push(item);
                }
                Ok(Players(v))
            }
        }
        d.deserialize_seq(V)
    }
}

pub(crate) fn profile() -> &'static Value {
    static PROFILE: OnceLock<Value> = OnceLock::new();
    PROFILE.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../packages/domain/src/fm2013-live-profile.json"
        ))
        .expect("bundled profile")
    })
}
fn keys(v: &Value, expected: &[&str]) -> bool {
    v.as_object().is_some_and(|obj| {
        obj.len() == expected.len() && expected.iter().all(|k| obj.contains_key(*k))
    })
}
fn evidence_keys(v: &Value, extra: &[&str]) -> bool {
    v.as_object().is_some_and(|obj| {
        obj.len() == EVIDENCE.len() + extra.len()
            && EVIDENCE.iter().chain(extra).all(|k| obj.contains_key(*k))
    })
}
fn one(v: &Value, set: &[&str]) -> bool {
    v.as_str().is_some_and(|s| set.contains(&s))
}
fn safe(s: &str, max: usize, empty: bool) -> bool {
    s.encode_utf16().count() <= max
        && (empty
            || !s
                .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
                .is_empty())
        && !s.chars().any(char::is_control)
}
fn text(v: &Value, max: usize, empty: bool) -> bool {
    v.as_str().is_some_and(|s| safe(s, max, empty))
}
fn int(v: &Value, min: u64, max: u64) -> bool {
    v.as_f64()
        .is_some_and(|n| n.fract() == 0.0 && n >= min as f64 && n <= max as f64)
}
fn number(v: &Value) -> u64 {
    v.as_f64().unwrap_or(f64::NAN) as u64
}
fn limit(key: &str) -> u64 {
    profile()["limits"][key].as_u64().expect("bundled limit")
}
fn digits(s: &str, max: u32) -> bool {
    !s.is_empty()
        && s.bytes().all(|b| b.is_ascii_digit())
        && s.parse::<u32>().is_ok_and(|n| n <= max)
}
fn date(s: &str) -> bool {
    if s.len() != 10
        || !s.is_ascii()
        || &s[4..5] != "-"
        || &s[7..8] != "-"
        || !digits(&s[..4], 9999)
        || !digits(&s[5..7], 12)
        || !digits(&s[8..], 31)
    {
        return false;
    }
    let y = s[..4].parse::<u32>().unwrap();
    let m = s[5..7].parse::<usize>().unwrap();
    let d = s[8..].parse::<u32>().unwrap();
    let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    (1..=12).contains(&m)
        && (1..=[
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ][m - 1])
            .contains(&d)
}
fn timestamp(s: &str) -> bool {
    if s.len() < 20
        || s.len() > 40
        || !s.is_ascii()
        || !date(&s[..10])
        || &s[10..11] != "T"
        || &s[13..14] != ":"
        || &s[16..17] != ":"
        || !digits(&s[11..13], 23)
        || !digits(&s[14..16], 59)
        || !digits(&s[17..19], 59)
    {
        return false;
    }
    let mut rest = &s[19..];
    if let Some(f) = rest.strip_prefix('.') {
        let n = f.bytes().take_while(u8::is_ascii_digit).count();
        if !(1..=3).contains(&n) {
            return false;
        }
        rest = &f[n..];
    }
    rest == "Z"
        || (rest.len() == 6
            && matches!(&rest[..1], "+" | "-")
            && &rest[3..4] == ":"
            && digits(&rest[1..3], 23)
            && digits(&rest[4..], 59))
}
fn date_value(v: &Value) -> bool {
    v.as_str().is_some_and(date)
}
fn evidence(v: &Value, source: &str, extra: &[&str], accepts: impl Fn(&Value) -> bool) -> bool {
    evidence_keys(v, extra)
        && v["source"] == source
        && v["edition"] == profile()["edition"]
        && v["build"] == profile()["build"]
        && if v["value"].is_null() {
            v["verification"] == "unsupported"
                && one(
                    &v["missingReason"],
                    &[
                        "not_present",
                        "not_decoded",
                        "not_verified",
                        "incompatible_build",
                        "redacted",
                        "not_applicable",
                    ],
                )
        } else {
            v["verification"] == "provisional"
                && v["missingReason"].is_null()
                && accepts(&v["value"])
        }
}
fn mode_field(
    v: &Value,
    mode: Mode,
    source: &str,
    extra: &[&str],
    reasons: &[&str],
    accepts: impl Fn(&Value) -> bool,
) -> bool {
    evidence(v, source, extra, accepts)
        && (mode == Mode::Editor || (v["value"].is_null() && one(&v["missingReason"], reasons)))
}
fn native_kind(v: &Value) -> bool {
    one(v, &["player", "playerStaff"])
}
fn coverage(v: &Value) -> bool {
    keys(
        v,
        &[
            "nativeKind",
            "observedRecordCount",
            "declaration",
            "verification",
            "bytesScanned",
            "matches",
            "rejected",
            "duplicates",
            "faultCount",
            "stopReason",
            "selectedMappingsExhausted",
            "elapsedMs",
        ],
    ) && native_kind(&v["nativeKind"])
        && v["declaration"] == "caller_declared"
        && v["verification"] == "provisional"
        && int(&v["observedRecordCount"], 0, limit("maxRecords"))
        && int(&v["bytesScanned"], 0, limit("maxBytes"))
        && ["matches", "rejected", "duplicates", "faultCount"]
            .iter()
            .all(|k| int(&v[*k], 0, limit("maxMatches")))
        && int(&v["elapsedMs"], 0, limit("maxDurationMs") + 1000)
        && number(&v["matches"])
            == number(&v["observedRecordCount"]) + number(&v["rejected"]) + number(&v["duplicates"])
        && (v["stopReason"].is_null()
            || one(
                &v["stopReason"],
                &["byte_limit", "time_limit", "record_limit", "match_limit"],
            ))
        && v["selectedMappingsExhausted"].is_boolean()
        && (v["selectedMappingsExhausted"] == false
            || (v["stopReason"].is_null() && number(&v["faultCount"]) == 0))
}
fn relation(v: &Value, kinds: &[&str]) -> bool {
    keys(v, &["nativeId", "name", "relation"])
        && int(&v["nativeId"], 1, 2_147_483_647)
        && text(&v["name"], 128, false)
        && one(&v["relation"], kinds)
}
fn player(v: &Value, id: &str, mode: Mode) -> bool {
    if !keys(
        v,
        &[
            "id",
            "nativeId",
            "nativeKind",
            "firstName",
            "lastName",
            "name",
            "birthDate",
            "calendarAge",
            "primaryNation",
            "attributes",
            "positions",
            "club",
            "actualCa",
            "potentialAbility",
            "contract",
        ],
    ) || !int(&v["nativeId"], 1, 2_147_483_647)
        || !native_kind(&v["nativeKind"])
        || v["id"] != format!("{id}:{}", number(&v["nativeId"]))
    {
        return false;
    }
    let redact = &["redacted"][..];
    let optional = &["redacted", "not_decoded"][..];
    if !["firstName", "lastName"]
        .iter()
        .all(|k| evidence(&v[*k], "live_game", &[], |x| text(x, 64, true)))
        || !evidence(&v["name"], "live_game", &[], |x| text(x, 129, false))
        || !mode_field(
            &v["birthDate"],
            mode,
            "live_game",
            &[],
            optional,
            date_value,
        )
        || !mode_field(
            &v["calendarAge"],
            mode,
            "derived_model",
            &["modelVersion", "asOf"],
            redact,
            |x| int(x, 0, 150),
        )
        || v["calendarAge"]["modelVersion"] != "gregorian-month-day-v1"
        || v["calendarAge"]["asOf"] != "snapshot_game_date"
        || !mode_field(&v["primaryNation"], mode, "live_game", &[], optional, |x| {
            relation(x, &["person_primary_nation"])
        })
        || !evidence(&v["club"], "live_game", &[], |x| {
            relation(x, &["player_team_pointer", "primary_contract_team"])
        })
    {
        return false;
    }
    for (group, extra, min, reasons) in [
        ("attributes", "sourceName", 1, redact),
        ("positions", "nativeCode", 0, optional),
    ] {
        let definitions = profile()[group].as_array().expect("bundled definitions");
        if v[group]
            .as_object()
            .is_none_or(|m| m.len() != definitions.len())
        {
            return false;
        }
        for def in definitions {
            let x = &v[group][def["key"].as_str().expect("definition key")];
            if x[extra] != def[extra]
                || !mode_field(x, mode, "live_game", &[extra], reasons, |x| int(x, min, 20))
            {
                return false;
            }
        }
    }
    let reason = if mode == Mode::Realism {
        "redacted"
    } else {
        "not_verified"
    };
    if !["actualCa", "potentialAbility"]
        .iter()
        .all(|k| evidence(&v[*k], "live_game", &[], |_| false) && v[*k]["missingReason"] == reason)
    {
        return false;
    }
    let contract = &v["contract"];
    let fields = &["weeklyWage", "wageFrequency", "currency", "expiresAt"];
    keys(contract, fields)
        && fields.iter().all(|k| {
            evidence(&contract[*k], "live_game", &[], |_| false)
                && contract[*k]["missingReason"] == "not_decoded"
        })
}

impl Summary {
    pub(crate) fn valid(&self) -> bool {
        self.schema == SCHEMA
            && self.schema_version == 1
            && safe(&self.id, 128, false)
            && safe(&self.file_name, 255, false)
            && !self.file_name.contains(['/', '\\'])
            && (1..=48_000_000).contains(&self.source_size)
            && hash(&self.source_sha256)
            && timestamp(&self.imported_at)
            && timestamp(&self.captured_at)
            && safe(&self.career_label, 128, false)
            && profile()["edition"] == self.edition
            && profile()["build"] == self.build
            && self.player_count <= limit("maxRecords") as usize
            && self.coverage_count <= 2
            && match self.status.as_str() {
                "empty" => self.player_count == 0,
                "partial" => self.player_count > 0,
                "ready" => self.player_count > 0 && self.coverage_count == 2,
                _ => false,
            }
    }
}

#[derive(Debug, Clone)]
pub struct HistoricalPlayerRow {
    pub native_id: u32,
    pub name: Option<String>,
    pub kind: String,
    pub club: Option<String>,
}
#[derive(Debug, Clone)]
pub struct HistoricalPlayerDetail {
    pub row: HistoricalPlayerRow,
    pub attributes: BTreeMap<String, Option<u8>>,
    pub positions: BTreeMap<String, Option<u8>>,
    pub age: Option<u16>,
    pub nation: Option<String>,
}
pub(crate) struct IndexedPlayer {
    pub row: HistoricalPlayerRow,
    pub start: usize,
    pub end: usize,
}
fn observation_name(v: &Value) -> Option<String> {
    v["value"]
        .as_object()
        .and_then(|value| value.get("name"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}
fn player_row(v: &Value) -> HistoricalPlayerRow {
    HistoricalPlayerRow {
        native_id: number(&v["nativeId"]) as u32,
        name: v["name"]["value"].as_str().map(str::to_owned),
        kind: v["nativeKind"].as_str().unwrap_or("").into(),
        club: observation_name(&v["club"]),
    }
}
pub(crate) fn player_detail(raw: &str) -> Result<HistoricalPlayerDetail, SessionError> {
    let v = parse::<Strict>(raw)?.0;
    let values = |key: &str| -> Result<BTreeMap<String, Option<u8>>, SessionError> {
        Ok(v[key]
            .as_object()
            .ok_or(SessionError::InvalidQuery)?
            .iter()
            .map(|(k, v)| {
                (
                    k.clone(),
                    (!v["value"].is_null()).then(|| number(&v["value"]) as u8),
                )
            })
            .collect())
    };
    Ok(HistoricalPlayerDetail {
        row: player_row(&v),
        attributes: values("attributes")?,
        positions: values("positions")?,
        age: (!v["calendarAge"]["value"].is_null())
            .then(|| number(&v["calendarAge"]["value"]) as u16),
        nation: observation_name(&v["primaryNation"]),
    })
}
pub(crate) fn validate(raw: &str) -> Result<Validated, SessionError> {
    validate_indexed(raw, None)
}
pub(crate) fn validate_indexed(
    raw: &str,
    mut index: Option<&mut Vec<IndexedPlayer>>,
) -> Result<Validated, SessionError> {
    if raw.is_empty() || raw.len() > MAX_PROJECTION_BYTES {
        return invalid();
    }
    let mut r: RawMap<'_> = parse(raw)?;
    let mut s: RawMap<'_> = parse(r.take("snapshot")?)?;
    let Players(players) = parse(s.take("players")?)?;
    if players.len() > limit("maxRecords") as usize {
        return invalid();
    }
    let r = r.header()?;
    let s = s.header()?;
    if !keys(
        &r,
        &[
            "schema",
            "schemaVersion",
            "id",
            "mode",
            "fileName",
            "sourceSize",
            "sourceSha256",
            "importedAt",
            "status",
            "diagnostics",
        ],
    ) || !keys(
        &s,
        &[
            "id",
            "careerId",
            "capturedAt",
            "gameDate",
            "captureTimeAuthority",
            "sourceIdentity",
            "readerVersion",
            "edition",
            "build",
            "source",
            "verification",
            "mode",
            "rosterCompleteness",
            "scoutingKnowledge",
            "captureCoverage",
        ],
    ) || r["schema"] != SCHEMA
        || !int(&r["schemaVersion"], 1, 1)
        || !text(&r["id"], 128, false)
        || !int(&r["sourceSize"], 1, 48_000_000)
        || s["id"] != r["id"]
        || s["mode"] != r["mode"]
        || s["edition"] != profile()["edition"]
        || s["build"] != profile()["build"]
        || s["readerVersion"] != profile()["profileVersion"]
        || s["source"] != "live_game"
        || s["verification"] != "provisional"
        || s["captureTimeAuthority"] != "caller_declared"
        || s["rosterCompleteness"] != "unverified"
        || s["scoutingKnowledge"] != "not_decoded"
        || !r["diagnostics"]
            .as_array()
            .is_some_and(|a| a.len() <= 20 && a.iter().all(|x| text(x, 300, true)))
    {
        return invalid();
    }
    let id = r["id"].as_str().unwrap();
    let mode = match r["mode"].as_str() {
        Some("realism") => Mode::Realism,
        Some("editor") => Mode::Editor,
        _ => return invalid(),
    };
    let career = &s["careerId"];
    let identity = &s["sourceIdentity"];
    if !evidence(career, "manual", &["declaration"], |x| text(x, 128, false))
        || career["declaration"] != "user_declared"
        || !evidence(&s["gameDate"], "live_game", &[], date_value)
        || !keys(
            identity,
            &[
                "binarySha256",
                "targetPid",
                "arch",
                "pointerSize",
                "profileVersion",
                "runtimeImageBytesAuthenticated",
                "localOnly",
            ],
        )
        || identity["binarySha256"] != profile()["binarySha256"]
        || !int(&identity["targetPid"], 1, 4_294_967_295)
        || identity["arch"] != "ia32"
        || !int(&identity["pointerSize"], 4, 4)
        || identity["profileVersion"] != profile()["profileVersion"]
        || identity["runtimeImageBytesAuthenticated"] != false
        || identity["localOnly"] != true
    {
        return invalid();
    }
    let Some(c) = s["captureCoverage"].as_array() else {
        return invalid();
    };
    if c.len() > 2
        || !c.iter().all(coverage)
        || (c.len() == 2 && c[0]["nativeKind"] == c[1]["nativeKind"])
    {
        return invalid();
    }
    if r["status"] == "ready"
        && !c.iter().all(|x| {
            x["stopReason"].is_null()
                && number(&x["faultCount"]) == 0
                && number(&x["rejected"]) == 0
                && number(&x["duplicates"]) == 0
                && x["selectedMappingsExhausted"] == true
        })
    {
        return invalid();
    }
    let string = |v: &Value| v.as_str().unwrap_or("").to_owned();
    let summary = Summary {
        schema: SCHEMA.into(),
        schema_version: 1,
        id: id.into(),
        mode,
        file_name: string(&r["fileName"]),
        source_size: number(&r["sourceSize"]),
        source_sha256: string(&r["sourceSha256"]),
        imported_at: string(&r["importedAt"]),
        captured_at: string(&s["capturedAt"]),
        career_label: career["value"]
            .as_str()
            .unwrap_or("Unlabelled career")
            .into(),
        edition: string(&s["edition"]),
        build: string(&s["build"]),
        status: string(&r["status"]),
        player_count: players.len(),
        coverage_count: c.len(),
    };
    if !summary.valid() {
        return invalid();
    }
    let mut ids = HashSet::new();
    let mut pair = Sha256::new();
    pair.update(s["gameDate"]["value"].to_string().as_bytes());
    pair.update([0]);
    for raw_player in players {
        if raw_player.get().len() > 64 * 1024 {
            return invalid();
        }
        let v = parse::<Strict>(raw_player.get())?.0;
        let n = number(&v["nativeId"]);
        if !player(&v, id, mode) || !ids.insert(n) {
            return invalid();
        }
        if let Some(index) = index.as_mut() {
            // raw_player is a borrowed slice of raw, never a newly parsed allocation.
            let start = raw_player.get().as_ptr() as usize - raw.as_ptr() as usize;
            index.push(IndexedPlayer {
                row: player_row(&v),
                start,
                end: start + raw_player.get().len(),
            });
        }
        pair.update(n.to_le_bytes());
        pair.update([u8::from(v["nativeKind"] == "playerStaff")]);
    }
    Ok(Validated {
        summary,
        pair_digest: format!("{:x}", pair.finalize()),
        career_digest: digest(career.to_string()),
        sha256: digest(raw),
    })
}
