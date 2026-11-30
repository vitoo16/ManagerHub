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

pub struct QueryPage {
    pub total: usize,
    pub records: Vec<EntityIdentity>,
}

impl<T> IndexedFacts<T> {
    pub(super) fn name_order(&self) -> &[u32] {
        self.name_order.get_or_init(|| {
            let mut order: Vec<u32> = (0..self.identities.len() as u32).collect();
            order.sort_unstable_by(|&a, &b| {
                let a = &self.identities[a as usize];
                let b = &self.identities[b as usize];
                compare_names(
                    a.name.as_deref().unwrap_or(""),
                    b.name.as_deref().unwrap_or(""),
                )
                .then_with(|| a.uid.cmp(&b.uid))
            });
            order
        })
    }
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

    /// Query only public identity fields. No full entity list or private filter is exported.
    pub fn query(
        &self,
        kind: EntityKind,
        query: &IdentityQuery,
        offset: usize,
        limit: usize,
    ) -> Option<QueryPage> {
        if !(1..=MAX_IDENTITY_PAGE).contains(&limit)
            || query.search.len() > 512
            || query.club_uid.is_some()
                && !matches!(
                    kind,
                    EntityKind::Player | EntityKind::Staff | EntityKind::Team
                )
        {
            return None;
        }
        let rows = self.rows(kind);
        if offset > rows.len() {
            return None;
        }
        let search = query.search.trim().to_lowercase();
        let uid = search.parse::<i32>().ok();
        let filtered = !search.is_empty() || query.club_uid.is_some();
        let name_order = matches!(query.sort, IdentitySort::NameAsc | IdentitySort::NameDesc)
            .then(|| self.name_order(kind));
        let desc = matches!(query.sort, IdentitySort::UidDesc | IdentitySort::NameDesc);
        let row_at = |index: usize| {
            let index = if desc { rows.len() - 1 - index } else { index };
            &rows[name_order.map_or(index, |order| order[index] as usize)]
        };
        if !filtered {
            return Some(QueryPage {
                total: rows.len(),
                records: (offset..offset.saturating_add(limit).min(rows.len()))
                    .map(|i| row_at(i).clone())
                    .collect(),
            });
        }

        let mut total = 0;
        let mut records = Vec::with_capacity(limit);
        for index in 0..rows.len() {
            let row = row_at(index);
            if query.club_uid.is_some() && row.club_uid != query.club_uid {
                continue;
            }
            if !search.is_empty()
                && uid != Some(row.uid)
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
