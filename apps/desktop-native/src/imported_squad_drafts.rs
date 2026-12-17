//! One whole-export and one temporary observed-club draft pair; no roster copy.
use managerhub_domain::squad::{Formation, Plan};
use std::collections::BTreeMap;

fn empty_plan(formation: Formation) -> Plan {
    Plan {
        formation,
        locked_slots: BTreeMap::new(),
        excluded_player_ids: Vec::new(),
    }
}

pub(crate) struct Drafts {
    pub(crate) plans: [Plan; 2],
    pub(crate) names: [BTreeMap<String, String>; 2],
    pub(crate) active: usize,
}
impl Default for Drafts {
    fn default() -> Self {
        Self {
            plans: [
                empty_plan(Formation::FourThreeThree),
                empty_plan(Formation::FourThreeThree),
            ],
            names: Default::default(),
            active: 0,
        }
    }
}

#[derive(Default)]
pub(crate) struct ScopeDrafts {
    pub(crate) drafts: Drafts,
    pub(crate) club: Option<String>,
    parked_export: Option<Drafts>,
    pub(crate) parked_club: Option<(String, Drafts)>,
}

impl ScopeDrafts {
    // Park one set of whole-export drafts and at most one observed-club pair.
    // Switching to a different club is explicit; no saved preferences change.
    pub(crate) fn select_scope(&mut self, club: Option<String>) -> bool {
        if self.club == club {
            return false;
        }
        let previous = std::mem::take(&mut self.drafts);
        if let Some(old) = self.club.take() {
            self.parked_club = Some((old, previous));
        } else {
            self.parked_export = Some(previous);
        }
        self.drafts = if let Some(club) = &club {
            self.parked_club
                .take()
                .filter(|(old, _)| old == club)
                .map(|(_, drafts)| drafts)
                .unwrap_or_default()
        } else {
            self.parked_export.take().unwrap_or_default()
        };
        self.club = club;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_switches_isolate_drafts_and_keep_only_the_latest_club() {
        let mut state = ScopeDrafts::default();
        let a = &mut state.drafts;
        a.plans[0].locked_slots.insert("st".into(), "all-st".into());
        a.names[0].insert("all-st".into(), "Whole export striker".into());
        a.active = 1;
        a.plans[1].formation = Formation::FourTwoThreeOne;
        a.plans[1].excluded_player_ids.push("all-gk".into());
        a.names[1].insert("all-gk".into(), "Whole export goalkeeper".into());
        let whole = a.plans.clone();
        assert!(state.select_scope(Some("Hải Phòng".into())));
        assert_eq!(state.drafts.active, 0);
        assert!(
            state
                .drafts
                .plans
                .iter()
                .all(|p| p.locked_slots.is_empty() && p.excluded_player_ids.is_empty())
        );
        state.drafts.plans[0]
            .locked_slots
            .insert("st".into(), "club-st".into());
        state.drafts.names[0].insert("club-st".into(), "Club striker".into());
        state.drafts.active = 1;
        state.drafts.plans[1]
            .excluded_player_ids
            .push("club-gk".into());
        state.drafts.names[1].insert("club-gk".into(), "Club goalkeeper".into());
        let club = state.drafts.plans.clone();
        assert!(!state.select_scope(Some("Hải Phòng".into())));
        assert_eq!(state.drafts.plans, club);
        assert!(state.select_scope(None));
        assert_eq!(state.drafts.plans, whole);
        assert_eq!(state.drafts.active, 1);
        assert_eq!(state.drafts.names[1]["all-gk"], "Whole export goalkeeper");
        assert!(state.select_scope(Some("Hải Phòng".into())));
        assert_eq!(state.drafts.plans, club);
        assert_eq!(state.drafts.active, 1);
        assert_eq!(state.drafts.names[1]["club-gk"], "Club goalkeeper");
        assert!(state.select_scope(Some("Away".into())));
        assert!(
            state
                .drafts
                .plans
                .iter()
                .all(|p| p.locked_slots.is_empty() && p.excluded_player_ids.is_empty())
        );
        assert!(state.select_scope(None));
        assert_eq!(state.drafts.plans, whole);
        assert_eq!(state.parked_club.as_ref().unwrap().0, "Away");
    }
}
