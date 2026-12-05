//! Hypothetical planning on observed exports, not the decoded career.
use super::{OpenRoster, Player, text, valid_id};
use crate::SessionError;
use managerhub_domain::{
    recruitment::{ClubScenario, Contribution, club_scenario, contribution},
    squad::{Formation, Optimizer, Plan, Solution, declared_positions},
};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "result", rename_all = "camelCase")]
pub enum RosterAnalysis {
    Contribution(Contribution),
    ClubTrial(ClubScenario),
}

fn solve<'a>(
    players: impl Iterator<Item = &'a Player>,
    formation: Formation,
    excluded: Option<&str>,
) -> Solution {
    let plan = Plan {
        formation,
        locked_slots: Default::default(),
        excluded_player_ids: excluded.into_iter().map(str::to_owned).collect(),
    };
    let mut optimizer = Optimizer::new(&plan);
    for player in players {
        let positions = declared_positions(player.position.as_deref().unwrap_or_default());
        optimizer.add(player.id.clone(), &player.name, &positions, |key| {
            player.attributes.get(key).copied()
        });
    }
    optimizer.finish()
}

impl OpenRoster {
    /// Explicit same-export sensitivity. Both solves reuse the existing roster by
    /// reference and run sequentially; there is no second decoded player store.
    /// Club membership is the exact observed string, never a native club UID.
    pub fn analyze_planning(
        &self,
        candidate: &str,
        formation: Formation,
        observed_club: Option<&str>,
    ) -> Result<RosterAnalysis, SessionError> {
        if !valid_id(candidate) || observed_club.is_some_and(|club| !text(club, 4096)) {
            return Err(SessionError::InvalidQuery);
        }
        let players = &self.data.players;
        let player = players.iter().find(|p| p.id == candidate);
        let Some(club) = observed_club else {
            let solutions = player.map(|_| {
                let baseline = solve(players.iter(), formation, None);
                let without = solve(players.iter(), formation, Some(candidate));
                (baseline, without)
            });
            return Ok(RosterAnalysis::Contribution(contribution(
                formation, candidate, solutions,
            )));
        };
        let club_players = || players.iter().filter(|p| p.club.as_deref() == Some(club));
        let count = club_players().count();
        let status = match player {
            None => "candidate-not-found",
            Some(_) if count == 0 => "club-not-found",
            Some(p) if p.club.is_none() => "candidate-club-unknown",
            Some(p) if p.club.as_deref() == Some(club) => "already-in-club",
            Some(p) => {
                let before = solve(club_players(), formation, None);
                let after = solve(club_players().chain(std::iter::once(p)), formation, None);
                return Ok(RosterAnalysis::ClubTrial(club_scenario(
                    count,
                    candidate,
                    "incomplete-xi",
                    Some((before, after)),
                )));
            }
        };
        Ok(RosterAnalysis::ClubTrial(club_scenario(
            count, candidate, status, None,
        )))
    }
}
