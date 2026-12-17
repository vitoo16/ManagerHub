//! Three distinct specialists per routine, maximizing observed assignments then fit.
use crate::roles::{RoleEvidence, score};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

#[derive(Deserialize)]
struct Role {
    title: String,
    demands: Vec<(String, u8)>,
}

#[derive(Deserialize)]
struct Routine {
    label: String,
    roles: [String; 3],
}

#[derive(Deserialize)]
struct Catalogue {
    roles: BTreeMap<String, Role>,
    routines: BTreeMap<String, Routine>,
}

fn catalogue() -> &'static Catalogue {
    static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();
    CATALOGUE.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../packages/domain/src/set-piece-roles.json"
        ))
        .expect("Embedded specialist catalogue must be valid")
    })
}

pub fn routine_choices() -> impl Iterator<Item = (&'static str, &'static str)> {
    catalogue()
        .routines
        .iter()
        .map(|(id, routine)| (id.as_str(), routine.label.as_str()))
}
pub fn role_title(id: &str) -> Option<&'static str> {
    catalogue().roles.get(id).map(|role| role.title.as_str())
}
pub fn role_ids(routine: &str) -> Option<&'static [String; 3]> {
    Some(&catalogue().routines.get(routine)?.roles)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub player_id: String,
    pub name: String,
    pub score: u8,
    pub evidence: Vec<RoleEvidence<'static>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RolePlan {
    pub role_id: &'static str,
    pub candidates: Vec<Candidate>,
    pub assignment_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub complete: bool,
    pub roles: [RolePlan; 3],
}

/// Score at most the ten outfield members of a validated XI. Callers supply
/// borrowed public attribute accessors; no career roster or hidden fields.
pub fn plan<F: Fn(&str) -> Option<u8>>(
    routine: &str,
    preferences: &BTreeMap<String, String>,
    players: &[(&str, &str, F)],
) -> Option<Report> {
    let ids = role_ids(routine)?;
    if players.len() != 10
        || players.iter().map(|p| p.0).collect::<BTreeSet<_>>().len() != 10
        || preferences.keys().any(|id| !ids.contains(id))
        || preferences
            .values()
            .any(|id| !players.iter().any(|p| p.0 == id))
        || preferences.values().collect::<BTreeSet<_>>().len() != preferences.len()
    {
        return None;
    }

    let mut roles = ids.each_ref().map(|id| {
        let role = &catalogue().roles[id];
        let mut candidates: Vec<_> = players
            .iter()
            .filter_map(|(player_id, name, value)| {
                let fit = score(
                    id,
                    &role.title,
                    "SP",
                    role.demands
                        .iter()
                        .map(|(key, weight)| (key.as_str(), *weight)),
                    value,
                );
                (fit.coverage == 1.0).then(|| Candidate {
                    player_id: (*player_id).to_owned(),
                    name: (*name).to_owned(),
                    score: fit.score.expect("complete role evidence"),
                    evidence: fit.evidence,
                })
            })
            .collect();
        candidates.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.player_id.cmp(&b.player_id))
        });
        RolePlan {
            role_id: id,
            candidates,
            assignment_id: None,
        }
    });
    // Reserve an explicitly selected, eligible player for their chosen role.
    // An ineligible explicit choice remains unfilled rather than silently replaced.
    let reserved: BTreeMap<_, _> = roles
        .iter()
        .filter_map(|role| {
            let id = preferences.get(role.role_id)?;
            role.candidates
                .iter()
                .any(|c| &c.player_id == id)
                .then_some((id.as_str(), role.role_id))
        })
        .collect();
    let choices = roles.each_ref().map(|role| {
        role.candidates
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let preferred = preferences
                    .get(role.role_id)
                    .is_none_or(|id| id == &c.player_id);
                let available = reserved
                    .get(c.player_id.as_str())
                    .is_none_or(|id| *id == role.role_id);
                (preferred && available).then_some(Some(i))
            })
            .chain(std::iter::once(None))
            .collect::<Vec<_>>()
    });

    // Only three roles, each with <= 10 candidates. Iterate in stable candidate
    // order; the first maximum matches the browser reference's tie policy.
    let mut best = (0, 0);
    let mut selected = [None; 3];
    for &a in &choices[0] {
        for &b in &choices[1] {
            for &c in &choices[2] {
                let indices = [a, b, c];
                let picked =
                    std::array::from_fn::<_, 3, _>(|i| indices[i].map(|j| &roles[i].candidates[j]));
                let duplicate = |i: usize, j: usize| {
                    picked[i]
                        .zip(picked[j])
                        .is_some_and(|(a, b)| a.player_id == b.player_id)
                };
                if duplicate(0, 1) || duplicate(0, 2) || duplicate(1, 2) {
                    continue;
                }
                let filled = picked.iter().flatten().count();
                let total = picked.iter().flatten().map(|c| u16::from(c.score)).sum();
                if (filled, total) > best {
                    best = (filled, total);
                    selected = indices;
                }
            }
        }
    }
    for (role, index) in roles.iter_mut().zip(selected) {
        role.assignment_id = index.map(|i| role.candidates[i].player_id.clone());
    }
    Some(Report {
        complete: best.0 == roles.len(),
        roles,
    })
}
