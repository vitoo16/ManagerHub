mod layout;
mod reader;
mod tables;

use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicBool, Ordering},
};

use crate::{DecodeError, verify_game_db_hmac};
use layout::{ClubBase, PersonName};
use reader::{GameReader, RecordId};

const TABLE_COUNT: usize = 51;
const MAX_INDEX_RECORDS: usize = 2_000_000;
const MAX_IDENTITY_NAME_BYTES: usize = 1024;
const MAX_INDEX_TEXT_BYTES: usize = 96 * 1024 * 1024;
pub const MAX_GAME_DB_BYTES: usize = crate::archive::MAX_MEMBER_BYTES;
pub const MAX_IDENTITY_PAGE: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    Player,
    Staff,
    Club,
    Team,
    Stadium,
    Nation,
    Competition,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityIdentity {
    pub uid: i32,
    pub row_id: i32,
    pub name: Option<String>,
    pub club_uid: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityCounts {
    pub players: usize,
    pub staff: usize,
    pub humans: usize,
    pub clubs: usize,
    pub teams: usize,
    pub stadiums: usize,
    pub nations: usize,
    pub competitions: usize,
    pub cities: usize,
    pub awards: usize,
    pub injuries: usize,
    pub derbies: usize,
    pub currencies: usize,
    pub languages: usize,
    pub total_persons: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseIndexSummary {
    pub game_db_version: u16,
    pub header_game_date: Option<String>,
    pub counts: EntityCounts,
    pub checksum_verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityPage<'a> {
    pub total: usize,
    pub offset: usize,
    pub records: &'a [EntityIdentity],
}

/// A compact, read-only identity index. No binary buffers or private attributes are kept.
#[derive(Debug)]
pub struct DatabaseIndex {
    summary: DatabaseIndexSummary,
    players: Vec<EntityIdentity>,
    staff: Vec<EntityIdentity>,
    clubs: Vec<EntityIdentity>,
    teams: Vec<EntityIdentity>,
    stadiums: Vec<EntityIdentity>,
    nations: Vec<EntityIdentity>,
    competitions: Vec<EntityIdentity>,
}

impl DatabaseIndex {
    pub fn summary(&self) -> &DatabaseIndexSummary {
        &self.summary
    }

    fn rows(&self, kind: EntityKind) -> &[EntityIdentity] {
        match kind {
            EntityKind::Player => &self.players,
            EntityKind::Staff => &self.staff,
            EntityKind::Club => &self.clubs,
            EntityKind::Team => &self.teams,
            EntityKind::Stadium => &self.stadiums,
            EntityKind::Nation => &self.nations,
            EntityKind::Competition => &self.competitions,
        }
    }

    /// Pages are ordered by UID, with a fixed server-side maximum, even for out-of-range offsets.
    pub fn page(&self, kind: EntityKind, offset: usize, limit: usize) -> Option<IdentityPage<'_>> {
        if !(1..=MAX_IDENTITY_PAGE).contains(&limit) {
            return None;
        }
        let rows = self.rows(kind);
        if offset > rows.len() {
            return None;
        }
        let end = offset.saturating_add(limit).min(rows.len());
        Some(IdentityPage {
            total: rows.len(),
            offset,
            records: &rows[offset..end],
        })
    }

    pub fn find(&self, kind: EntityKind, uid: i32) -> Option<&EntityIdentity> {
        let rows = self.rows(kind);
        rows.binary_search_by_key(&uid, |row| row.uid)
            .ok()
            .map(|idx| &rows[idx])
    }
}

struct NamedRecord {
    ids: RecordId,
    name: String,
}
struct RawTeam {
    ids: RecordId,
    owner_club_row_id: i32,
    is_national_team: bool,
}
struct RawPerson {
    ids: RecordId,
    name: PersonName,
    team_row_id: i64,
    tag: i64,
    playing_row_id: Option<i64>,
}

#[derive(Default)]
struct IndexBuilder {
    table_counts: Vec<usize>,
    records: usize,
    text_bytes: usize,
    clubs: Vec<ClubBase>,
    competitions: Vec<NamedRecord>,
    nations: Vec<ClubBase>,
    stadiums: Vec<NamedRecord>,
    teams: Vec<RawTeam>,
    persons: Vec<RawPerson>,
    first_names: HashMap<i32, String>,
    second_names: HashMap<i32, String>,
    common_names: HashMap<i32, String>,
    playing_rows: HashSet<i32>,
}

impl IndexBuilder {
    fn table_count(&mut self, r: &mut GameReader<'_>) -> Result<usize, DecodeError> {
        let count = r.table_header()?;
        self.table_counts.push(count);
        Ok(count)
    }

    fn account_records(&mut self, count: usize) -> Result<(), DecodeError> {
        self.records = self
            .records
            .checked_add(count)
            .ok_or(DecodeError::SizeLimitExceeded)?;
        if self.records > MAX_INDEX_RECORDS {
            return Err(DecodeError::SizeLimitExceeded);
        }
        Ok(())
    }

    fn account_text(&mut self, count: usize) -> Result<(), DecodeError> {
        self.text_bytes = self
            .text_bytes
            .checked_add(count)
            .ok_or(DecodeError::SizeLimitExceeded)?;
        if self.text_bytes > MAX_INDEX_TEXT_BYTES {
            return Err(DecodeError::SizeLimitExceeded);
        }
        Ok(())
    }

    fn read_table<T>(
        &mut self,
        r: &mut GameReader<'_>,
        mut read: impl FnMut(&mut GameReader<'_>) -> Result<T, DecodeError>,
        text_size: impl Fn(&T) -> usize,
    ) -> Result<Vec<T>, DecodeError> {
        let count = self.table_count(r)?;
        self.account_records(count)?;
        let mut values = Vec::new();
        for _ in 0..count {
            let value = read(r)?;
            self.account_text(text_size(&value))?;
            values.push(value);
        }
        r.table_footer()?;
        Ok(values)
    }

    fn skip_fixed_table(
        &mut self,
        r: &mut GameReader<'_>,
        width: usize,
    ) -> Result<(), DecodeError> {
        let count = self.table_count(r)?;
        r.take(
            count
                .checked_mul(width)
                .ok_or(DecodeError::SizeLimitExceeded)?,
        )?;
        r.table_footer()
    }

    fn skip_table(
        &mut self,
        r: &mut GameReader<'_>,
        mut read: impl FnMut(&mut GameReader<'_>) -> Result<(), DecodeError>,
    ) -> Result<(), DecodeError> {
        let count = self.table_count(r)?;
        for _ in 0..count {
            read(r)?;
        }
        r.table_footer()
    }

    fn read_names(&mut self, r: &mut GameReader<'_>) -> Result<(), DecodeError> {
        for target in 0..3 {
            let count = self.table_count(r)?;
            self.account_records(count)?;
            let mut names = HashMap::new();
            for _ in 0..count {
                r.u8()?;
                let name = r.string()?;
                self.account_text(name.len())?;
                r.skip(12)?;
                if names.insert(r.record()?.row_id, name).is_some() {
                    return Err(DecodeError::CorruptDatabase);
                }
            }
            r.table_footer()?;
            match target {
                0 => self.first_names = names,
                1 => self.second_names = names,
                _ => self.common_names = names,
            }
        }
        Ok(())
    }

    fn read_persons(&mut self, r: &mut GameReader<'_>) -> Result<(), DecodeError> {
        let count = self.table_count(r)?;
        for _ in 0..count {
            let tag = r.u8()?;
            if let Some(person) = layout::read_person(r, tag)? {
                self.account_records(1)?;
                self.account_text(person.name.full_name.len())?;
                self.persons.push(person);
            }
        }
        r.table_footer()
    }

    fn read_playing_data(&mut self, r: &mut GameReader<'_>) -> Result<(), DecodeError> {
        let count = self.table_count(r)?;
        self.account_records(count)?;
        for _ in 0..count {
            r.skip(70)?;
            if !self.playing_rows.insert(r.record()?.row_id) {
                return Err(DecodeError::CorruptDatabase);
            }
        }
        r.table_footer()
    }

    fn finish(
        mut self,
        version: u16,
        header_game_date: Option<String>,
        checksum_verified: bool,
        cancel: &AtomicBool,
    ) -> Result<DatabaseIndex, DecodeError> {
        let check_cancel = || {
            if cancel.load(Ordering::Relaxed) {
                Err(DecodeError::Cancelled)
            } else {
                Ok(())
            }
        };
        if self.table_counts.len() != TABLE_COUNT {
            return Err(DecodeError::CorruptDatabase);
        }
        let mut club_by_row = HashMap::new();
        for club in &self.clubs {
            if club_by_row.insert(club.ids.row_id, club).is_some() {
                return Err(DecodeError::CorruptDatabase);
            }
        }
        let mut team_by_row = HashMap::new();
        let mut teams = Vec::new();
        let mut linked_team_bytes = 0usize;
        for team in &self.teams {
            check_cancel()?;
            let owner = (!team.is_national_team)
                .then(|| club_by_row.get(&team.owner_club_row_id).copied())
                .flatten();
            let club_uid = owner.map(|club| club.ids.uid);
            if team_by_row.insert(team.ids.row_id, club_uid).is_some() {
                return Err(DecodeError::CorruptDatabase);
            }
            let name = owner.and_then(|club| first_nonempty(&club.short_name, &club.full_name));
            if let Some(name) = name {
                check_identity_name(name)?;
                linked_team_bytes = linked_team_bytes
                    .checked_add(name.len())
                    .ok_or(DecodeError::SizeLimitExceeded)?;
                if linked_team_bytes > MAX_INDEX_TEXT_BYTES - self.text_bytes {
                    return Err(DecodeError::SizeLimitExceeded);
                }
            }
            let name = name.map(str::to_owned);
            teams.push(identity(team.ids, name, club_uid));
        }
        drop(club_by_row);
        self.account_text(linked_team_bytes)?;
        let mut players = Vec::new();
        let mut staff = Vec::new();
        let mut humans = 0;
        // Take ownership of raw persons; release each name as soon as its identity is projected.
        for person in std::mem::take(&mut self.persons) {
            check_cancel()?;
            let name =
                person
                    .name
                    .resolve(&self.first_names, &self.second_names, &self.common_names);
            let club_uid = i32::try_from(person.team_row_id)
                .ok()
                .filter(|id| *id >= 0)
                .and_then(|id| team_by_row.get(&id).copied().flatten());
            check_identity_name(&name)?;
            let is_player = person
                .playing_row_id
                .and_then(|id| i32::try_from(id).ok())
                .is_some_and(|id| self.playing_rows.contains(&id));
            let is_staff = matches!(person.tag, 1 | 3 | 9);
            let added = usize::from(is_player) + usize::from(is_staff);
            if players.len() + staff.len() + added > MAX_INDEX_RECORDS {
                return Err(DecodeError::SizeLimitExceeded);
            }
            self.account_text(
                name.len()
                    .checked_mul(added)
                    .ok_or(DecodeError::SizeLimitExceeded)?,
            )?;
            match (is_player, is_staff) {
                (true, true) => {
                    players.push(identity(person.ids, Some(name.clone()), club_uid));
                    staff.push(identity(person.ids, Some(name), club_uid));
                }
                (true, false) => players.push(identity(person.ids, Some(name), club_uid)),
                (false, true) => staff.push(identity(person.ids, Some(name), club_uid)),
                (false, false) => {}
            }
            if person.tag == 9 {
                humans += 1;
            }
        }
        for name in self
            .clubs
            .iter()
            .map(|row| &row.full_name)
            .chain(self.nations.iter().map(|row| &row.full_name))
            .chain(self.stadiums.iter().map(|row| &row.name))
            .chain(self.competitions.iter().map(|row| &row.name))
        {
            check_identity_name(name)?;
        }
        let clubs = self
            .clubs
            .into_iter()
            .map(|row| identity(row.ids, Some(row.full_name), None))
            .collect::<Vec<_>>();
        let nations = self
            .nations
            .into_iter()
            .map(|row| identity(row.ids, Some(row.full_name), None))
            .collect::<Vec<_>>();
        let to_identity = |row: NamedRecord| {
            identity(row.ids, nonempty(row.name.trim()).map(str::to_owned), None)
        };
        let stadiums = self
            .stadiums
            .into_iter()
            .map(to_identity)
            .collect::<Vec<_>>();
        let competitions = self
            .competitions
            .into_iter()
            .map(to_identity)
            .collect::<Vec<_>>();
        let mut result = DatabaseIndex {
            summary: DatabaseIndexSummary {
                game_db_version: version,
                header_game_date,
                checksum_verified,
                counts: EntityCounts {
                    players: players.len(),
                    staff: staff.len(),
                    humans,
                    clubs: clubs.len(),
                    teams: teams.len(),
                    stadiums: stadiums.len(),
                    nations: nations.len(),
                    competitions: competitions.len(),
                    cities: self.table_counts[1],
                    awards: self.table_counts[0],
                    injuries: self.table_counts[6],
                    derbies: self.table_counts[22],
                    currencies: self.table_counts[5],
                    languages: self.table_counts[8],
                    total_persons: self.table_counts[24],
                },
            },
            players,
            staff,
            clubs,
            teams,
            stadiums,
            nations,
            competitions,
        };
        for rows in [
            &mut result.players,
            &mut result.staff,
            &mut result.clubs,
            &mut result.teams,
            &mut result.stadiums,
            &mut result.nations,
            &mut result.competitions,
        ] {
            check_cancel()?;
            rows.sort_unstable_by_key(|row| row.row_id);
            if rows.windows(2).any(|pair| pair[0].row_id == pair[1].row_id) {
                return Err(DecodeError::CorruptDatabase);
            }
            rows.sort_unstable_by_key(|row| row.uid);
            if rows.windows(2).any(|pair| pair[0].uid == pair[1].uid) {
                return Err(DecodeError::CorruptDatabase);
            }
        }
        check_cancel()?;
        Ok(result)
    }
}

fn check_identity_name(name: &str) -> Result<(), DecodeError> {
    if name.len() > MAX_IDENTITY_NAME_BYTES {
        return Err(DecodeError::SizeLimitExceeded);
    }
    Ok(())
}

fn nonempty(value: &str) -> Option<&str> {
    (!value.is_empty()).then_some(value)
}
fn first_nonempty<'a>(first: &'a str, second: &'a str) -> Option<&'a str> {
    nonempty(first).or_else(|| nonempty(second))
}
fn identity(ids: RecordId, name: Option<String>, club_uid: Option<i32>) -> EntityIdentity {
    EntityIdentity {
        uid: ids.uid,
        row_id: ids.row_id,
        name,
        club_uid,
    }
}

impl PersonName {
    fn resolve(
        &self,
        first_names: &HashMap<i32, String>,
        second_names: &HashMap<i32, String>,
        common_names: &HashMap<i32, String>,
    ) -> String {
        let first = first_names
            .get(&(self.first_name_row_id as i32))
            .map_or("", String::as_str);
        let last = second_names
            .get(&(self.second_name_row_id as i32))
            .map_or("", String::as_str);
        if self.common_name_row_id >= 0
            && let Some(name) = common_names
                .get(&(self.common_name_row_id as i32))
                .and_then(|name| nonempty(name.trim()))
        {
            return name.to_owned();
        }
        let mut joined = String::with_capacity(first.len() + last.len() + 1);
        joined.push_str(first);
        if !first.is_empty() && !last.is_empty() {
            joined.push(' ');
        }
        joined.push_str(last);
        first_nonempty(joined.trim(), self.full_name.trim()).map_or_else(
            || format!("Person #{}", self.first_name_row_id),
            str::to_owned,
        )
    }
}

/// Parse exactly the observed FM2013 table layouts and link only the identity projection.
/// A verified HMAC is conditional on supplying the signing key; structural-only remains explicit.
pub fn parse_game_db_index(
    bytes: &[u8],
    signing_key: Option<&[u8]>,
    cancel: &AtomicBool,
) -> Result<DatabaseIndex, DecodeError> {
    if bytes.len() > MAX_GAME_DB_BYTES {
        return Err(DecodeError::SizeLimitExceeded);
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(DecodeError::Cancelled);
    }
    if let Some(key) = signing_key {
        verify_game_db_hmac(bytes, key)?;
    }
    let mut r = GameReader::new(bytes, cancel);
    if r.take(6)? != b"\x02\x01tad." {
        return Err(DecodeError::CorruptDatabase);
    }
    let version = r.u16()? as u16;
    if !matches!(
        version,
        0x757 | 0x75f | 0x763 | 0x765 | 0x76e | 0x773 | 0x774
    ) {
        return Err(DecodeError::UnsupportedDbVersion);
    }
    r.ver = i64::from(version);
    r.skip(1 + 4 + 2)?;
    let header_game_date = r.date5()?;
    r.skip(15 + 8)?;
    let n1 = r.i8()?;
    for _ in r.repeat(n1)? {
        if r.u8()? != 0 {
            r.skip(1 + 0x45)?;
        }
    }
    let n2 = r.i8()?;
    for _ in r.repeat(n2)? {
        if r.u8()? != 0 {
            r.skip(0x29)?;
        }
    }
    for _ in 0..2 {
        let count = r.u32()?;
        for _ in r.repeat(count)? {
            r.skip_string()?;
        }
    }
    r.u8()?;
    let mut index = IndexBuilder::default();
    tables::read_tables(&mut r, &mut index)?;
    for width in [8, 8, 10] {
        let count = r.i32()?;
        if count > 0 {
            r.skip(count * width)?;
        }
    }
    let count = r.i32()?;
    for _ in r.repeat(count)? {
        layout::skip_contract_history(&mut r)?;
    }
    let count = r.i32()?;
    for _ in r.repeat(count)? {
        r.skip(4 + 1 + 4 + 4 + 4 + 4 + 4 + 4 + 2 + 4 + 1)?;
        if r.ver >= 0x747 {
            r.u8()?;
        }
    }
    r.i32()?;
    layout::skip_variant_list(&mut r)?;
    if r.i32()? != 64 {
        return Err(DecodeError::CorruptDatabase);
    }
    r.skip(64)?;
    if !r.is_empty() {
        return Err(DecodeError::CorruptDatabase);
    }
    index.finish(version, header_game_date, signing_key.is_some(), cancel)
}
