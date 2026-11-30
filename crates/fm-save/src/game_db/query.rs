use super::{DatabaseIndex, EntityIdentity, EntityKind, IndexedFacts, MAX_IDENTITY_PAGE};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentitySort {
    #[default]
    UidAsc,
    UidDesc,
    NameAsc,
    NameDesc,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdentityQuery {
    pub search: String,
    pub club_uid: Option<i32>,
    pub sort: IdentitySort,
}

pub struct QueryPage<T = EntityIdentity> {
    pub total: usize,
    pub records: Vec<T>,
}

impl<T> IndexedFacts<T> {
    pub(super) fn name_order(&self) -> &[u32] {
        self.name_order.get_or_init(|| {
            let mut order: Vec<u32> = (0..self.identities.len() as u32).collect();
            order.sort_unstable_by(|&a, &b| {
                let a = &self.identities[a as usize];
                let b = &self.identities[b as usize];
                compare_identity_names(a, b)
            });
            order
        })
    }

    /// At most one row index per linked entity for each supported order.
    /// Unknown club UIDs never allocate cache entries.
    pub(super) fn club_order(&self, club_uid: i32, by_name: bool) -> &[u32] {
        let order = if by_name {
            &self.club_name_order
        } else {
            &self.club_uid_order
        };
        let indices = order.get_or_init(|| {
            let mut indices: Vec<u32> = self
                .identities
                .iter()
                .enumerate()
                .filter_map(|(i, row)| row.club_uid.map(|_| i as u32))
                .collect();
            indices.sort_unstable_by(|&a, &b| {
                let a = &self.identities[a as usize];
                let b = &self.identities[b as usize];
                a.club_uid.cmp(&b.club_uid).then_with(|| {
                    if by_name {
                        compare_identity_names(a, b)
                    } else {
                        a.uid.cmp(&b.uid)
                    }
                })
            });
            indices
        });
        let key = |i: u32| self.identities[i as usize].club_uid;
        let start = indices.partition_point(|&i| key(i) < Some(club_uid));
        let end = indices.partition_point(|&i| key(i) <= Some(club_uid));
        &indices[start..end]
    }
}

fn compare_identity_names(a: &EntityIdentity, b: &EntityIdentity) -> Ordering {
    compare_names(
        a.name.as_deref().unwrap_or(""),
        b.name.as_deref().unwrap_or(""),
    )
    .then_with(|| a.uid.cmp(&b.uid))
}

fn compare_names(a: &str, b: &str) -> Ordering {
    if a.is_ascii() && b.is_ascii() {
        a.bytes()
            .map(|b| b.to_ascii_lowercase())
            .cmp(b.bytes().map(|b| b.to_ascii_lowercase()))
    } else {
        a.chars()
            .flat_map(char::to_lowercase)
            .cmp(b.chars().flat_map(char::to_lowercase))
    }
}

fn contains_lowercase(name: &str, needle: &str) -> bool {
    if name.is_ascii() && needle.is_ascii() {
        name.as_bytes()
            .windows(needle.len())
            .any(|part| part.eq_ignore_ascii_case(needle.as_bytes()))
    } else {
        name.to_lowercase().contains(needle)
    }
}

impl DatabaseIndex {
    fn name_order(&self, kind: EntityKind) -> &[u32] {
        match kind {
            EntityKind::Player => self.players.name_order(),
            EntityKind::Staff => self.staff.name_order(),
            kind => self.organizations.name_order(kind),
        }
    }

    fn club_order(&self, kind: EntityKind, uid: i32, by_name: bool) -> Option<&[u32]> {
        match kind {
            EntityKind::Player => Some(self.players.club_order(uid, by_name)),
            EntityKind::Staff => Some(self.staff.club_order(uid, by_name)),
            EntityKind::Team => Some(self.organizations.team_club_order(uid, by_name)),
            _ => None,
        }
    }

    /// Query only public identity fields. No full entity list or private filter is exported.
    pub fn query(
        &self,
        kind: EntityKind,
        query: &IdentityQuery,
        offset: usize,
        limit: usize,
    ) -> Option<QueryPage> {
        if !(1..=MAX_IDENTITY_PAGE).contains(&limit) || query.search.len() > 512 {
            return None;
        }
        let rows = self.rows(kind);
        let search = query.search.trim().to_lowercase();
        let uid = search.parse::<i32>().ok();
        let by_name = matches!(query.sort, IdentitySort::NameAsc | IdentitySort::NameDesc);
        let order = match query.club_uid {
            Some(uid) => Some(self.club_order(kind, uid, by_name)?),
            None => by_name.then(|| self.name_order(kind)),
        };
        let len = order.map_or(rows.len(), <[u32]>::len);
        if offset > len {
            return None;
        }
        let desc = matches!(query.sort, IdentitySort::UidDesc | IdentitySort::NameDesc);
        let row_at = |index: usize| {
            let index = if desc { len - 1 - index } else { index };
            &rows[order.map_or(index, |indices| indices[index] as usize)]
        };
        if search.is_empty() {
            return Some(QueryPage {
                total: len,
                records: (offset..offset.saturating_add(limit).min(len))
                    .map(|i| row_at(i).clone())
                    .collect(),
            });
        }

        let mut total = 0;
        let mut records = Vec::with_capacity(limit);
        for index in 0..len {
            let row = row_at(index);
            if uid != Some(row.uid)
                && !row
                    .name
                    .as_deref()
                    .is_some_and(|name| contains_lowercase(name, &search))
            {
                continue;
            }
            if total >= offset && records.len() < limit {
                records.push(row.clone());
            }
            total += 1;
        }
        (offset <= total).then_some(QueryPage { total, records })
    }
}
