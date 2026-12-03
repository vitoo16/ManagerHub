#[cfg(feature = "writer-candidate")]
pub(crate) mod candidate;
mod entity_data;
mod layout;
mod person_data;
mod query;
mod reader;
mod tables;

use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::{DecodeError, LanguageDb, ManagedHuman, verify_game_db_hmac};
pub use entity_data::{
    ClubDetail, CompetitionDetail, Finance, FinanceType, ManagedClub, NationDetail, OpponentClub,
    StadiumDetail, TeamDetail,
};
use entity_data::{
    OrganizationCounts, OrganizationIndex, OrganizationRows, RawClub, RawStadium, RawTeam,
};
use layout::{ClubBase, RawPersonBiography};
use person_data::{
    Biography, PersonJob, PersonNames, PlayerBody, PlayerFacts, StaffBody, StaffFacts,
};
pub use person_data::{
    PersonListRow, PlayerDetail, PublicContract, PublicFootball, ReadMode, StaffDetail,
    position_summary,
};
pub use query::{IdentityQuery, IdentitySort, QueryPage};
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

#[derive(Debug)]
struct IndexedFacts<T> {
    identities: Vec<EntityIdentity>,
    facts: Vec<T>,
    name_order: OnceLock<Vec<u32>>,
    club_uid_order: OnceLock<Vec<u32>>,
    club_name_order: OnceLock<Vec<u32>>,
}

impl<T> IndexedFacts<T> {
    fn new(rows: Vec<(EntityIdentity, T)>) -> Result<Self, DecodeError> {
        let (identities, facts) = ordered_facts(rows)?;
        Ok(Self {
            identities,
            facts,
            name_order: OnceLock::new(),
            club_uid_order: OnceLock::new(),
            club_name_order: OnceLock::new(),
        })
    }

    fn get(&self, uid: i32) -> Option<(&EntityIdentity, &T)> {
        let i = self
            .identities
            .binary_search_by_key(&uid, |row| row.uid)
            .ok()?;
        Some((&self.identities[i], &self.facts[i]))
    }
}

/// Read-only repository of indexed identities and compact person facts. The full member buffer is not retained.
#[derive(Debug)]
pub struct DatabaseIndex {
    summary: DatabaseIndexSummary,
    effective_game_date: Option<String>,
    players: IndexedFacts<PlayerFacts>,
    staff: IndexedFacts<StaffFacts>,
    organizations: OrganizationIndex,
    city_names: HashMap<i32, String>,
}

impl DatabaseIndex {
    pub fn summary(&self) -> &DatabaseIndexSummary {
        &self.summary
    }

    /// Save summary date takes precedence over the game database header, when available.
    pub fn apply_save_summary(&mut self, summary: &crate::SaveSummary) {
        if let Some(date) = &summary.game_date {
            self.effective_game_date = Some(date.clone());
        }
    }

    pub fn apply_language_db(&mut self, mut language: LanguageDb) {
        self.organizations.apply_language_names(&mut language);
        // Retain only names referenced by this career; all other base-DB names are dropped.
        let mut cities = self.organizations.referenced_cities();
        cities.extend(
            self.players
                .facts
                .iter()
                .filter_map(|player| player.biography.birth_city_uid),
        );
        language.cities.retain(|uid, _| cities.contains(uid));
        self.city_names = language.cities;
    }

    fn city_name(&self, uid: Option<i32>) -> Option<String> {
        self.city_names.get(&uid?).cloned()
    }

    pub fn managed_humans(
        &self,
        summary: Option<&crate::SaveSummary>,
        row_ids: &[i32],
    ) -> Vec<ManagedHuman> {
        let wanted: HashSet<_> = row_ids.iter().copied().collect();
        let resolved: HashMap<_, _> = self
            .staff
            .identities
            .iter()
            .filter(|identity| wanted.contains(&identity.row_id))
            .map(|identity| (identity.row_id, identity))
            .collect();
        let summaries = summary.map_or(&[][..], |summary| summary.managers.as_slice());
        (0..summaries.len().max(row_ids.len()))
            .map(|i| {
                let row_id = row_ids.get(i).copied();
                let person = row_id.and_then(|id| resolved.get(&id).copied());
                let summary = summaries.get(i);
                let club_uid = person.and_then(|row| row.club_uid);
                ManagedHuman {
                    person_uid: person.map(|row| row.uid),
                    person_row_id: row_id,
                    manager_name: person
                        .and_then(|row| row.name.as_deref())
                        .and_then(nonempty)
                        .or_else(|| summary.and_then(|s| nonempty(&s.manager_name)))
                        .map(str::to_owned)
                        .unwrap_or_else(|| format!("Manager #{}", i + 1)),
                    club_uid,
                    club_name: club_uid
                        .and_then(|uid| self.organizations.club_name(uid))
                        .or_else(|| summary.and_then(|s| nonempty(&s.club_name)))
                        .unwrap_or("Unemployed")
                        .to_owned(),
                }
            })
            .collect()
    }

    fn rows(&self, kind: EntityKind) -> &[EntityIdentity] {
        match kind {
            EntityKind::Player => &self.players.identities,
            EntityKind::Staff => &self.staff.identities,
            kind => self.organizations.rows(kind),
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

pub(crate) fn supported_version(version: u16) -> bool {
    matches!(
        version,
        0x757 | 0x75f | 0x763 | 0x765 | 0x76e | 0x773 | 0x774
    )
}

struct NamedRecord {
    ids: RecordId,
    name: String,
}
struct RawPerson {
    ids: RecordId,
    name: RawPersonBiography,
    job: PersonJob,
    tag: i64,
    player: Option<PlayerBody>,
    staff: Option<StaffBody>,
}

#[derive(Default)]
struct IndexBuilder {
    table_counts: Vec<usize>,
    records: usize,
    text_bytes: usize,
    clubs: Vec<RawClub>,
    competitions: Vec<NamedRecord>,
    nations: Vec<ClubBase>,
    stadiums: Vec<RawStadium>,
    teams: Vec<RawTeam>,
    persons: Vec<RawPerson>,
    first_names: HashMap<i32, Arc<str>>,
    second_names: HashMap<i32, Arc<str>>,
    common_names: HashMap<i32, Arc<str>>,
    cities: Vec<RecordId>,
    playing_rows: HashMap<i32, [u8; 69]>,
    #[cfg(feature = "writer-candidate")]
    playing_offsets: Option<HashMap<i32, usize>>,
    personality_rows: HashMap<i32, [u8; 8]>,
    staff_rows: HashMap<i32, [u8; 41]>,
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
                check_identity_name(&name)?;
                self.account_text(name.len())?;
                r.skip(12)?;
                if names.insert(r.record()?.row_id, Arc::from(name)).is_some() {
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
                check_identity_name(&person.name.full_name)?;
                self.account_text(person.name.full_name.len())?;
                self.persons.push(person);
            }
        }
        r.table_footer()
    }

    fn read_person_data<const N: usize>(
        &mut self,
        r: &mut GameReader<'_>,
    ) -> Result<HashMap<i32, [u8; N]>, DecodeError> {
        let count = self.table_count(r)?;
        self.account_records(count)?;
        let mut rows = HashMap::new();
        for _ in 0..count {
            r.u8()?;
            #[cfg(feature = "writer-candidate")]
            let remaining = r.remaining_len();
            let bytes = r
                .take(N)?
                .try_into()
                .map_err(|_| DecodeError::CorruptDatabase)?;
            let row_id = r.record()?.row_id;
            #[cfg(feature = "writer-candidate")]
            if N == 69
                && let Some(offsets) = &mut self.playing_offsets
            {
                offsets.insert(row_id, remaining);
            }
            if rows.insert(row_id, bytes).is_some() {
                return Err(DecodeError::CorruptDatabase);
            }
        }
        r.table_footer()?;
        Ok(rows)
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
            if club_by_row
                .insert(club.base.ids.row_id, &club.base)
                .is_some()
            {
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
            if team_by_row
                .insert(team.ids.row_id, (team.ids.uid, club_uid, team.team_type))
                .is_some()
            {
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
        let mut organization_counts = OrganizationCounts::new(&self.teams);
        let mut nation_by_row = HashMap::new();
        for row in &self.nations {
            if nation_by_row.insert(row.ids.row_id, row.ids.uid).is_some() {
                return Err(DecodeError::CorruptDatabase);
            }
        }
        let mut city_by_row = HashMap::new();
        for row in self.cities.drain(..) {
            if city_by_row.insert(row.row_id, row.uid).is_some() {
                return Err(DecodeError::CorruptDatabase);
            }
        }
        // Join compact person facts by source row ID exactly once during open.
        for mut person in std::mem::take(&mut self.persons) {
            check_cancel()?;
            let (name, names) =
                person
                    .name
                    .resolve(&self.first_names, &self.second_names, &self.common_names);
            let team = (person.job.team_row_id >= 0)
                .then(|| team_by_row.get(&person.job.team_row_id))
                .flatten();
            let club_uid = team.and_then(|(_, club, _)| *club);
            let bio = Biography {
                person_tag: person.tag as u8,
                names: Arc::new(names),
                birth_date: person.name.birth_date,
                nation_uid: nation_by_row.get(&person.name.nation_row_id).copied(),
                birth_city_uid: (person.name.birth_city_row_id >= 0)
                    .then(|| city_by_row.get(&person.name.birth_city_row_id).copied())
                    .flatten(),
                team_uid: team.map(|(uid, _, _)| *uid),
                team_type: team.map(|(_, _, team_type)| *team_type),
            };
            check_identity_name(&name)?;
            let mut player = None;
            if let Some(body) = person.player
                && let Some(playing) = self.playing_rows.get(&body.playing_row_id)
            {
                let parent_club_uid = person
                    .job
                    .loan
                    .and(person.job.full)
                    .and_then(|contract| contract.team_row_id)
                    .and_then(|row_id| team_by_row.get(&row_id))
                    .and_then(|(_, club, _)| *club)
                    .filter(|uid| Some(*uid) != club_uid);
                let personality = (person.name.person_data_row_id >= 0)
                    .then(|| {
                        self.personality_rows
                            .get(&person.name.person_data_row_id)
                            .copied()
                    })
                    .flatten();
                player = Some(PlayerFacts {
                    source_order: u32::try_from(players.len())
                        .map_err(|_| DecodeError::SizeLimitExceeded)?,
                    biography: bio.clone(),
                    body,
                    playing: *playing,
                    personality,
                    contract: person.job.loan.or(person.job.full).or(person.job.first),
                    loaned: person.job.loan.is_some(),
                    parent_club_uid,
                    int_caps: person.job.int_caps,
                    int_goals: person.job.int_goals,
                });
            }
            let staff_facts = person.staff.map(|body| StaffFacts {
                biography: bio.clone(),
                body,
                attributes: (body.non_playing_row_id >= 0)
                    .then(|| self.staff_rows.get(&body.non_playing_row_id).copied())
                    .flatten(),
                contract: person.job.first,
                is_human: person.tag == 9,
            });
            let added = usize::from(player.is_some()) + usize::from(staff_facts.is_some());
            if players.len() + staff.len() + added > MAX_INDEX_RECORDS {
                return Err(DecodeError::SizeLimitExceeded);
            }
            self.account_text(
                name.len()
                    .checked_mul(added)
                    .ok_or(DecodeError::SizeLimitExceeded)?,
            )?;
            let row = identity(person.ids, Some(name), club_uid);
            if player.is_some() {
                organization_counts.add(&row, bio.nation_uid, true);
            }
            if staff_facts.is_some() {
                organization_counts.add(&row, bio.nation_uid, false);
            }
            match (player, staff_facts) {
                (Some(p), Some(s)) => {
                    players.push((row.clone(), p));
                    staff.push((row, s));
                }
                (Some(p), None) => players.push((row, p)),
                (None, Some(s)) => staff.push((row, s)),
                (None, None) => {}
            }
            if person.tag == 9 {
                humans += 1;
            }
        }
        // Release parse-only maps before final sorting and allocating ordered fact columns.
        self.playing_rows = HashMap::new();
        self.personality_rows = HashMap::new();
        self.staff_rows = HashMap::new();
        self.first_names = HashMap::new();
        self.second_names = HashMap::new();
        self.common_names = HashMap::new();
        let players = IndexedFacts::new(players)?;
        check_cancel()?;
        let staff = IndexedFacts::new(staff)?;
        for name in self
            .clubs
            .iter()
            .flat_map(|row| {
                [
                    &row.base.full_name,
                    &row.base.short_name,
                    &row.base.six_letter_name,
                    &row.nickname,
                ]
            })
            .chain(
                self.nations
                    .iter()
                    .flat_map(|row| [&row.full_name, &row.short_name]),
            )
            .chain(self.stadiums.iter().map(|row| &row.name))
            .chain(self.competitions.iter().map(|row| &row.name))
        {
            check_identity_name(name)?;
        }
        let organizations = OrganizationRows {
            clubs: self.clubs,
            teams: self.teams,
            stadiums: self.stadiums,
            nations: self.nations,
            competitions: self.competitions,
        }
        .finish(
            teams,
            organization_counts,
            &city_by_row,
            &nation_by_row,
            cancel,
        )?;
        let result = DatabaseIndex {
            effective_game_date: header_game_date.clone(),
            summary: DatabaseIndexSummary {
                game_db_version: version,
                header_game_date,
                checksum_verified,
                counts: EntityCounts {
                    players: players.identities.len(),
                    staff: staff.identities.len(),
                    humans,
                    clubs: organizations.rows(EntityKind::Club).len(),
                    teams: organizations.rows(EntityKind::Team).len(),
                    stadiums: organizations.rows(EntityKind::Stadium).len(),
                    nations: organizations.rows(EntityKind::Nation).len(),
                    competitions: organizations.rows(EntityKind::Competition).len(),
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
            organizations,
            city_names: HashMap::new(),
        };
        check_cancel()?;
        Ok(result)
    }
}

fn order_unique<T>(
    rows: &mut [T],
    identity: impl Fn(&T) -> &EntityIdentity,
) -> Result<(), DecodeError> {
    rows.sort_unstable_by_key(|row| identity(row).row_id);
    if rows
        .windows(2)
        .any(|p| identity(&p[0]).row_id == identity(&p[1]).row_id)
    {
        return Err(DecodeError::CorruptDatabase);
    }
    rows.sort_unstable_by_key(|row| identity(row).uid);
    if rows
        .windows(2)
        .any(|p| identity(&p[0]).uid == identity(&p[1]).uid)
    {
        return Err(DecodeError::CorruptDatabase);
    }
    Ok(())
}

fn ordered_facts<T>(
    mut rows: Vec<(EntityIdentity, T)>,
) -> Result<(Vec<EntityIdentity>, Vec<T>), DecodeError> {
    order_unique(&mut rows, |row| &row.0)?;
    Ok(rows.into_iter().unzip())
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

impl RawPersonBiography {
    fn resolve(
        &mut self,
        first_names: &HashMap<i32, Arc<str>>,
        second_names: &HashMap<i32, Arc<str>>,
        common_names: &HashMap<i32, Arc<str>>,
    ) -> (String, PersonNames) {
        let first = first_names.get(&(self.first_name_row_id as i32)).cloned();
        let last = second_names.get(&(self.second_name_row_id as i32)).cloned();
        let common = (self.common_name_row_id >= 0)
            .then(|| common_names.get(&(self.common_name_row_id as i32)))
            .flatten()
            .filter(|name| !name.trim().is_empty())
            .cloned();
        let display = if let Some(name) = &common {
            name.trim().to_owned()
        } else {
            let first = first.as_deref().unwrap_or("");
            let last = last.as_deref().unwrap_or("");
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
        };
        let full = (!self.full_name.is_empty() && self.full_name != display)
            .then(|| std::mem::take(&mut self.full_name));
        (
            display,
            PersonNames {
                first,
                last,
                common,
                full,
            },
        )
    }
}

/// Parse exactly the observed FM2013 table layouts and link compact identity and person facts.
/// A verified HMAC is conditional on supplying the signing key; structural-only remains explicit.
pub fn parse_game_db_index(
    bytes: &[u8],
    signing_key: Option<&[u8]>,
    cancel: &AtomicBool,
) -> Result<DatabaseIndex, DecodeError> {
    let (index, version, date) =
        parse_game_db_tables(bytes, signing_key, cancel, IndexBuilder::default())?;
    index.finish(version, date, signing_key.is_some(), cancel)
}

fn parse_game_db_tables(
    bytes: &[u8],
    signing_key: Option<&[u8]>,
    cancel: &AtomicBool,
    mut index: IndexBuilder,
) -> Result<(IndexBuilder, u16, Option<String>), DecodeError> {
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
    if !supported_version(version) {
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
    Ok((index, version, header_game_date))
}
