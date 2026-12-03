//! Bounded compatibility codec for the Browser workbench v1 revision.
//! Only the exact public projection is hashed; never serialize a second database or expose it via IPC.
use super::workbench::WorkbenchRequest;
use super::{ActiveSelection, EntityKind, SessionError, squad::WorkingFootball};
use managerhub_domain::squad::slots;
use managerhub_fm_save::PublicFootball;
use serde::{Serialize, Serializer, ser::SerializeMap};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::{self, Write},
};

const MAX_PLAYERS: usize = 20_000;
const MAX_HASH_BYTES: usize = 24_000_000;
// Frozen v1 Browser column order; the rating map itself uses the reader's source order.
const COLUMNS: &[&str] = &[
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

#[derive(Default)]
struct HashWriter {
    hash: Sha256,
    bytes: usize,
}
impl Write for HashWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.bytes = self
            .bytes
            .checked_add(buf.len())
            .filter(|n| *n <= MAX_HASH_BYTES)
            .ok_or_else(|| io::Error::other("workbench revision limit"))?;
        self.hash.update(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl HashWriter {
    fn text(&mut self, bytes: &[u8]) -> Result<(), SessionError> {
        self.write_all(bytes)
            .map_err(|_| SessionError::InvalidQuery)
    }
    fn json(&mut self, value: &impl Serialize) -> Result<(), SessionError> {
        serde_json::to_writer(self, value).map_err(|_| SessionError::InvalidQuery)
    }
    fn finish(self) -> String {
        format!("{:x}", self.hash.finalize())
    }
}

struct Ratings<'a, 'b>(&'a WorkingFootball<'b>, bool);
impl Serialize for Ratings<'_, '_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        if self.1 {
            for key in PublicFootball::position_keys() {
                map.serialize_entry(
                    key,
                    &self
                        .0
                        .position(key)
                        .ok_or_else(|| serde::ser::Error::custom("missing position"))?,
                )?;
            }
        } else {
            for key in PublicFootball::attribute_keys() {
                map.serialize_entry(
                    key,
                    &self
                        .0
                        .attribute(key)
                        .ok_or_else(|| serde::ser::Error::custom("missing attribute"))?,
                )?;
            }
        }
        map.end()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Player<'a, 'b> {
    id: String,
    native_id: i32,
    name: &'a str,
    position: String,
    club: Option<&'a str>,
    attributes: Ratings<'a, 'b>,
    positions: Ratings<'a, 'b>,
}

impl ActiveSelection {
    pub(super) fn legacy_workbench_revision(
        &self,
        club: i32,
        request: &WorkbenchRequest,
        lineup: &BTreeMap<String, String>,
    ) -> Result<(String, String), SessionError> {
        let source = &self.selection.source;
        // Original Browser array order was the person-table traversal, not UID sort.
        let mut order = Vec::new();
        for uid in self
            .index
            .edit_candidates(EntityKind::Player, String::new(), Some(club), None)
        {
            if order.len() >= MAX_PLAYERS {
                return Err(SessionError::InvalidQuery);
            }
            let player = self
                .index
                .public_football(uid)
                .ok_or(SessionError::InvalidQuery)?;
            order.push((player.source_order, uid));
        }
        if order.is_empty() {
            return Err(SessionError::InvalidQuery);
        }
        order.sort_unstable_by_key(|&(ordinal, _)| ordinal);

        let mut roster = HashWriter::default();
        roster.text(br#"{"source":"decoded_save","saveId":"#)?;
        roster.json(&source.sha256)?;
        roster.text(br#","clubFilterUid":"#)?;
        roster.json(&club)?;
        roster.text(br#","attributeColumns":"#)?;
        roster.json(&COLUMNS)?;
        roster.text(br#","players":["#)?;
        for (i, &(_, uid)) in order.iter().enumerate() {
            if i != 0 {
                roster.text(b",")?;
            }
            let p = self.football(uid).ok_or(SessionError::InvalidQuery)?;
            roster.json(&Player {
                id: self.player_id(uid),
                native_id: uid,
                name: p
                    .source
                    .identity
                    .name
                    .as_deref()
                    .ok_or(SessionError::InvalidQuery)?,
                position: p.position_summary(),
                club: p.source.club_name,
                attributes: Ratings(&p, false),
                positions: Ratings(&p, true),
            })?;
        }
        roster.text(b"]}")?;
        let roster = roster.finish();
        let build = source
            .summary
            .as_ref()
            .map(|s| s.game_version.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("game_db-0x{:x}", source.database.game_db_version));
        let date = source
            .summary
            .as_ref()
            .and_then(|s| s.game_date.as_deref())
            .or(source.database.header_game_date.as_deref());
        let mut exclusions = request.plan.excluded_player_ids.clone();
        exclusions.sort();
        // All valid slot IDs are ASCII alphanumeric. BTreeMap order equals en locale order here.
        let locks: Vec<_> = request.plan.locked_slots.iter().collect();
        let assignments: Vec<_> = slots(request.plan.formation)
            .iter()
            .map(|slot| {
                lineup
                    .get(&slot.id)
                    .map(|player| (&slot.id, player))
                    .ok_or(SessionError::InvalidQuery)
            })
            .collect::<Result<_, _>>()?;

        let mut revision = HashWriter::default();
        revision.text(b"[")?;
        // Match JSON.stringify array layout exactly; stream the contract tuples separately.
        revision.json(&roster)?;
        revision.text(b",")?;
        revision.json(&"FM2013")?;
        revision.text(b",")?;
        revision.json(&build)?;
        revision.text(b",")?;
        revision.json(&date)?;
        revision.text(b",")?;
        revision.json(&request.active)?;
        revision.text(b",")?;
        revision.json(&request.plan.formation)?;
        revision.text(b",")?;
        revision.json(&locks)?;
        revision.text(b",")?;
        revision.json(&exclusions)?;
        revision.text(b",")?;
        revision.json(&assignments)?;
        revision.text(b",")?;
        revision.text(b"[")?;
        for (i, &(_, uid)) in order.iter().enumerate() {
            if i != 0 {
                revision.text(b",")?;
            }
            let contract = self
                .planning_contract(uid)
                .ok_or(SessionError::InvalidQuery)?;
            revision.json(&(
                self.player_id(uid),
                self.index.public_player_age(uid),
                self.index.public_player_birth_date(uid),
                contract.expiry,
                contract.wage,
                contract.loaned,
            ))?;
        }
        revision.text(b"]]")?;
        let mut scope = HashWriter::default();
        scope.json(&("decoded_save", &source.sha256, club, request.active))?;
        Ok((scope.finish(), revision.finish()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hash_writer_rejects_oversized_projection_without_buffering() {
        let mut writer = HashWriter::default();
        let chunk = [0; 1000];
        for _ in 0..MAX_HASH_BYTES / chunk.len() {
            writer.text(&chunk).unwrap();
        }
        assert_eq!(writer.bytes, MAX_HASH_BYTES);
        assert!(matches!(writer.text(b"x"), Err(SessionError::InvalidQuery)));
    }
}
