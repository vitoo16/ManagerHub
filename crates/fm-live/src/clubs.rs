//! Club index built once from retained player-to-club observations.
//! It is neither a complete club database nor a team/squad membership claim.

#[cfg(any(windows, test, feature = "test-fixtures"))]
use crate::{CandidatePlayer, ClubRelation};
use crate::{ClubDetails, LinkedObject};
#[cfg(any(windows, test, feature = "test-fixtures"))]
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedClub {
    club: LinkedObject,
    player_uids: Vec<u32>,
    direct_team_links: usize,
    first_contract_links: usize,
    details: Option<ClubDetails>,
}

impl ObservedClub {
    pub fn club(&self) -> &LinkedObject {
        &self.club
    }

    pub fn details(&self) -> Option<&ClubDetails> {
        self.details.as_ref()
    }

    pub fn observed_links(&self) -> usize {
        self.player_uids.len()
    }

    pub fn direct_team_links(&self) -> usize {
        self.direct_team_links
    }

    pub fn first_contract_links(&self) -> usize {
        self.first_contract_links
    }

    pub fn player_uids(&self) -> &[u32] {
        &self.player_uids
    }

    #[cfg(feature = "test-fixtures")]
    pub fn synthetic_for_tests(uid: u32, name: &str, player_uids: Vec<u32>) -> Self {
        let len = player_uids.len();
        Self {
            club: LinkedObject {
                uid,
                name: name.to_owned(),
            },
            player_uids,
            direct_team_links: len,
            first_contract_links: 0,
            details: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClubIndex {
    rows: Vec<ObservedClub>,
    unknown_player_links: usize,
    conflicted_club_uids: usize,
    conflicted_player_links: usize,
}

pub struct ClubPage<'a> {
    pub rows: Vec<&'a ObservedClub>,
    pub offset: usize,
    pub total: usize,
}

impl ClubIndex {
    #[cfg(any(test, feature = "test-fixtures"))]
    pub(crate) fn build(players: &[CandidatePlayer]) -> Self {
        Self::build_with_details(players, BTreeMap::new())
    }

    #[cfg(any(windows, test, feature = "test-fixtures"))]
    pub(crate) fn build_with_details(
        players: &[CandidatePlayer],
        mut club_details: BTreeMap<u32, ClubDetails>,
    ) -> Self {
        let mut index = Self::default();
        let mut rows = BTreeMap::<u32, ObservedClub>::new();
        let mut conflicts = BTreeSet::new();
        for player in players {
            let Some(link) = player.club() else {
                index.unknown_player_links += 1;
                continue;
            };
            let uid = link.club().uid();
            if conflicts.contains(&uid) {
                index.conflicted_player_links += 1;
                continue;
            }
            if rows.get(&uid).is_some_and(|row| &row.club != link.club()) {
                if let Some(removed) = rows.remove(&uid) {
                    index.conflicted_player_links += removed.observed_links() + 1;
                }
                conflicts.insert(uid);
                continue;
            }
            let row = rows.entry(uid).or_insert_with(|| ObservedClub {
                club: link.club().clone(),
                player_uids: Vec::new(),
                direct_team_links: 0,
                first_contract_links: 0,
                details: club_details.remove(&uid),
            });
            row.player_uids.push(player.uid());
            match link.relation() {
                ClubRelation::PlayerTeam => row.direct_team_links += 1,
                ClubRelation::FirstContractTeam => row.first_contract_links += 1,
            }
        }
        index.conflicted_club_uids = conflicts.len();
        index.rows = rows.into_values().collect();
        index
    }

    pub fn rows(&self) -> &[ObservedClub] {
        &self.rows
    }

    pub fn club(&self, uid: u32) -> Option<&ObservedClub> {
        self.rows
            .binary_search_by_key(&uid, |row| row.club.uid())
            .ok()
            .map(|i| &self.rows[i])
    }

    pub fn unknown_player_links(&self) -> usize {
        self.unknown_player_links
    }

    pub fn conflicted_club_uids(&self) -> usize {
        self.conflicted_club_uids
    }

    pub fn conflicted_player_links(&self) -> usize {
        self.conflicted_player_links
    }

    pub fn browse(&self, query: &str, offset: usize, limit: usize) -> Option<ClubPage<'_>> {
        if query.len() > 512 || limit == 0 || limit > 100 {
            return None;
        }
        let query = query.trim().to_lowercase();
        let uid = query.parse::<u32>().ok();
        let matches = |row: &&ObservedClub| {
            query.is_empty()
                || uid == Some(row.club.uid())
                || row.club.name().to_lowercase().contains(&query)
        };
        let total = self.rows.iter().filter(matches).count();
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let rows = self
            .rows
            .iter()
            .filter(matches)
            .skip(offset)
            .take(limit)
            .collect();
        Some(ClubPage {
            rows,
            offset,
            total,
        })
    }
}
