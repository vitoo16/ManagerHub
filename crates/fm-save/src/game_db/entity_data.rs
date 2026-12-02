use super::{
    DatabaseIndex, EntityIdentity, EntityKind, IndexedFacts, NamedRecord, first_nonempty, identity,
    layout::ClubBase, nonempty, reader::RecordId,
};
use crate::{DecodeError, LanguageDb};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FinanceType {
    Basic,
    Full,
    #[default]
    None,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finance {
    pub finance_type: FinanceType,
    pub balance_gbp: Option<i32>,
    pub transfer_budget_gbp: Option<i32>,
    pub transfer_budget_season_gbp: Option<i32>,
    pub weekly_wage_bill_gbp: Option<i32>,
    pub weekly_wage_budget_gbp: Option<i32>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ClubFacilities {
    training_facilities: Option<u8>,
    youth_facilities: Option<u8>,
    youth_coaching: Option<u8>,
    youth_recruitment: Option<u8>,
}

impl ClubFacilities {
    pub(super) fn new(training: u8, youth: u8, coaching: u8, recruitment: u8) -> Self {
        let rating = |n| (1..=20).contains(&n).then_some(n);
        Self {
            training_facilities: rating(training),
            youth_facilities: rating(youth),
            youth_coaching: rating(coaching),
            youth_recruitment: rating(recruitment),
        }
    }
}

pub(super) struct RawClub {
    pub base: ClubBase,
    pub nation_row_id: i32,
    pub city_row_id: i32,
    pub nickname: String,
    pub facilities: ClubFacilities,
    pub year_founded: Option<u16>,
    pub professional_status: u8,
    pub finance: Finance,
}

pub(super) struct RawTeam {
    pub ids: RecordId,
    pub owner_club_row_id: i32,
    pub is_national_team: bool,
    pub team_type: u8,
    pub reputation: i16,
    pub comp_row_id: i32,
    pub stadium_row_id: i32,
    pub manager_person_row_id: i32,
}

pub(super) struct RawStadium {
    pub ids: RecordId,
    pub name: String,
    pub owner_club_row_id: i32,
    pub city_row_id: i32,
    pub capacity: i32,
    pub seating_capacity: i32,
    pub expansion_capacity: i32,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

#[derive(Debug, Default, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct PeopleCounts {
    player_count: usize,
    staff_count: usize,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ClubFacts {
    short_name: String,
    six_letter_name: String,
    nickname: String,
    nation_uid: Option<i32>,
    city_uid: Option<i32>,
    year_founded: Option<u16>,
    #[serde(flatten)]
    facilities: ClubFacilities,
    professional_status: u8,
    #[serde(flatten)]
    finance: Finance,
    primary_stadium_uid: Option<i32>,
    primary_comp_uid: Option<i32>,
    first_team_reputation: Option<i16>,
    #[serde(flatten)]
    counts: PeopleCounts,
}

#[derive(Debug, Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
struct TeamFacts {
    is_national_team: bool,
    team_type: u8,
    reputation: i16,
    comp_uid: Option<i32>,
    stadium_uid: Option<i32>,
    manager_person_uid: Option<i32>,
}

#[derive(Debug, Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
struct StadiumFacts {
    #[serde(skip)]
    inline_name: bool,
    capacity: i32,
    seating_capacity: i32,
    expansion_capacity: i32,
    owner_club_uid: Option<i32>,
    city_uid: Option<i32>,
    latitude: Option<f64>,
    longitude: Option<f64>,
}

#[derive(Debug)]
struct NationFacts {
    short_name: String,
    club_count: usize,
    counts: PeopleCounts,
}

#[derive(Debug, Default)]
struct CompetitionFacts {
    inline_name: bool,
    short_name: Option<String>,
    team_count: usize,
    sample_clubs: Vec<i32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum NameProvenance {
    DecodedSave,
    LangDb,
    NotStoredInSave,
}

impl NameProvenance {
    fn of(identity: &EntityIdentity, inline: bool) -> Self {
        if inline {
            Self::DecodedSave
        } else if identity.name.is_some() {
            Self::LangDb
        } else {
            Self::NotStoredInSave
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClubDetail {
    identity: EntityIdentity,
    nation_name: Option<String>,
    city_name: Option<String>,
    #[serde(flatten)]
    facts: ClubFacts,
}

#[derive(Debug, Serialize)]
pub struct TeamDetail {
    identity: EntityIdentity,
    #[serde(flatten)]
    facts: TeamFacts,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StadiumDetail {
    identity: EntityIdentity,
    name_provenance: NameProvenance,
    owner_club_name: Option<String>,
    city_name: Option<String>,
    #[serde(flatten)]
    facts: StadiumFacts,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NationDetail {
    identity: EntityIdentity,
    short_name: String,
    club_count: usize,
    #[serde(flatten)]
    counts: PeopleCounts,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompetitionDetail {
    identity: EntityIdentity,
    name_provenance: NameProvenance,
    short_name: Option<String>,
    team_count: usize,
    sample_clubs: Vec<String>,
}

#[derive(Debug)]
pub(super) struct OrganizationIndex {
    clubs: IndexedFacts<ClubFacts>,
    teams: IndexedFacts<TeamFacts>,
    stadiums: IndexedFacts<StadiumFacts>,
    nations: IndexedFacts<NationFacts>,
    competitions: IndexedFacts<CompetitionFacts>,
}

impl OrganizationIndex {
    pub(super) fn rows(&self, kind: EntityKind) -> &[EntityIdentity] {
        match kind {
            EntityKind::Club => &self.clubs.identities,
            EntityKind::Team => &self.teams.identities,
            EntityKind::Stadium => &self.stadiums.identities,
            EntityKind::Nation => &self.nations.identities,
            EntityKind::Competition => &self.competitions.identities,
            EntityKind::Player | EntityKind::Staff => {
                unreachable!("person rows use the person index")
            }
        }
    }

    pub(super) fn name_order(&self, kind: EntityKind) -> &[u32] {
        match kind {
            EntityKind::Club => self.clubs.name_order(),
            EntityKind::Team => self.teams.name_order(),
            EntityKind::Stadium => self.stadiums.name_order(),
            EntityKind::Nation => self.nations.name_order(),
            EntityKind::Competition => self.competitions.name_order(),
            EntityKind::Player | EntityKind::Staff => {
                unreachable!("person rows use the person index")
            }
        }
    }

    pub(super) fn team_club_order(&self, uid: i32, by_name: bool) -> &[u32] {
        self.teams.club_order(uid, by_name)
    }

    pub(super) fn referenced_cities(&self) -> HashSet<i32> {
        self.clubs
            .facts
            .iter()
            .filter_map(|row| row.city_uid)
            .chain(self.stadiums.facts.iter().filter_map(|row| row.city_uid))
            .collect()
    }

    pub(super) fn apply_language_names(&mut self, language: &mut LanguageDb) {
        for (row, facts) in self
            .stadiums
            .identities
            .iter_mut()
            .zip(&self.stadiums.facts)
        {
            if !facts.inline_name {
                row.name = language.stadiums.remove(&row.uid);
            }
        }
        self.stadiums.name_order.take();
        for (row, facts) in self
            .competitions
            .identities
            .iter_mut()
            .zip(&mut self.competitions.facts)
        {
            if !facts.inline_name {
                if let Some(name) = language.competitions.remove(&row.uid) {
                    row.name = Some(name.full);
                    facts.short_name = Some(name.short);
                } else {
                    row.name = None;
                    facts.short_name = None;
                }
            }
        }
        self.competitions.name_order.take();
    }

    pub(super) fn club_edit_matches(&self, uid: i32, needle: &str) -> bool {
        let Some((identity, facts)) = self.clubs.get(uid) else {
            return false;
        };
        let nation = facts
            .nation_uid
            .and_then(|uid| self.nation_name(uid))
            .unwrap_or("");
        format!(
            "{} {} {} {}",
            uid,
            identity.name.as_deref().unwrap_or(""),
            facts.short_name,
            nation
        )
        .to_lowercase()
        .contains(needle)
    }

    pub(super) fn nation_name(&self, uid: i32) -> Option<&str> {
        let (identity, facts) = self.nations.get(uid)?;
        first_nonempty(&facts.short_name, identity.name.as_deref().unwrap_or(""))
    }

    pub(super) fn club_full_name(&self, uid: i32) -> Option<&str> {
        nonempty(self.clubs.get(uid)?.0.name.as_deref()?)
    }

    pub(super) fn club_name(&self, uid: i32) -> Option<&str> {
        let (identity, facts) = self.clubs.get(uid)?;
        first_nonempty(&facts.short_name, identity.name.as_deref().unwrap_or(""))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedClub {
    pub uid: i32,
    pub name: String,
    pub player_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentClub {
    pub uid: i32,
    pub full_name: String,
    pub short_name: String,
    pub player_count: usize,
}

impl DatabaseIndex {
    pub fn opponent_club(&self, uid: i32) -> Option<OpponentClub> {
        let (identity, facts) = self.organizations.clubs.get(uid)?;
        (facts.counts.player_count > 0).then(|| OpponentClub {
            uid,
            full_name: identity.name.clone().unwrap_or_default(),
            short_name: if facts.short_name.is_empty() {
                identity.name.clone().unwrap_or_default()
            } else {
                facts.short_name.clone()
            },
            player_count: facts.counts.player_count,
        })
    }

    /// UID-ordered bounded search over observed club names, not staffing/nationality.
    pub fn opponent_candidates(
        &self,
        managed: i32,
        needle: &str,
        limit: usize,
    ) -> Vec<OpponentClub> {
        self.rows(EntityKind::Club)
            .iter()
            .filter(|row| row.uid != managed)
            .filter_map(|row| {
                let (_, facts) = self.organizations.clubs.get(row.uid)?;
                if facts.counts.player_count == 0
                    || !(row
                        .name
                        .as_deref()
                        .is_some_and(|name| name.to_lowercase().contains(needle))
                        || facts.short_name.to_lowercase().contains(needle))
                {
                    return None;
                }
                self.opponent_club(row.uid)
            })
            .take(limit.min(24))
            .collect()
    }

    /// Match the global managed-club picker: only clubs with linked players are eligible.
    pub fn managed_club(&self, uid: i32) -> Option<ManagedClub> {
        let (_, facts) = self.organizations.clubs.get(uid)?;
        if facts.counts.player_count == 0 {
            return None;
        }
        Some(ManagedClub {
            uid,
            name: self.organizations.club_name(uid).unwrap_or("").to_owned(),
            player_count: facts.counts.player_count,
        })
    }

    pub fn club_full_name(&self, uid: i32) -> Option<&str> {
        self.organizations.club_full_name(uid)
    }

    /// Compact observed finances, without constructing the full club profile.
    pub fn club_finance(&self, uid: i32) -> Option<Finance> {
        Some(self.organizations.clubs.get(uid)?.1.finance)
    }

    pub fn club_detail(&self, uid: i32) -> Option<ClubDetail> {
        let (identity, facts) = self.organizations.clubs.get(uid)?;
        let mut facts = facts.clone();
        if facts.short_name.is_empty() {
            facts.short_name = identity.name.clone().unwrap_or_default();
        }
        let nation_name = facts
            .nation_uid
            .and_then(|uid| self.organizations.nation_name(uid))
            .map(str::to_owned);
        Some(ClubDetail {
            identity: identity.clone(),
            nation_name,
            city_name: self.city_name(facts.city_uid),
            facts,
        })
    }

    pub fn team_detail(&self, uid: i32) -> Option<TeamDetail> {
        let (identity, facts) = self.organizations.teams.get(uid)?;
        Some(TeamDetail {
            identity: identity.clone(),
            facts: *facts,
        })
    }

    pub fn stadium_detail(&self, uid: i32) -> Option<StadiumDetail> {
        let (identity, facts) = self.organizations.stadiums.get(uid)?;
        Some(StadiumDetail {
            identity: identity.clone(),
            name_provenance: NameProvenance::of(identity, facts.inline_name),
            owner_club_name: facts
                .owner_club_uid
                .and_then(|uid| self.organizations.club_name(uid))
                .map(str::to_owned),
            city_name: self.city_name(facts.city_uid),
            facts: *facts,
        })
    }

    pub fn nation_detail(&self, uid: i32) -> Option<NationDetail> {
        let (identity, facts) = self.organizations.nations.get(uid)?;
        Some(NationDetail {
            identity: identity.clone(),
            short_name: first_nonempty(&facts.short_name, identity.name.as_deref().unwrap_or(""))
                .unwrap_or("")
                .to_owned(),
            club_count: facts.club_count,
            counts: facts.counts,
        })
    }

    pub fn competition_detail(&self, uid: i32) -> Option<CompetitionDetail> {
        let (identity, facts) = self.organizations.competitions.get(uid)?;
        Some(CompetitionDetail {
            identity: identity.clone(),
            name_provenance: NameProvenance::of(identity, facts.inline_name),
            short_name: facts.short_name.clone(),
            team_count: facts.team_count,
            sample_clubs: facts
                .sample_clubs
                .iter()
                .map(|uid| self.organizations.club_name(*uid).unwrap_or("").to_owned())
                .collect(),
        })
    }
}

fn uid_by_row(ids: impl Iterator<Item = RecordId>) -> Result<HashMap<i32, i32>, DecodeError> {
    let mut result = HashMap::new();
    for id in ids {
        if result.insert(id.row_id, id.uid).is_some() {
            return Err(DecodeError::CorruptDatabase);
        }
    }
    Ok(result)
}

fn lookup(map: &HashMap<i32, i32>, row: i32) -> Option<i32> {
    (row >= 0).then(|| map.get(&row).copied()).flatten()
}

#[derive(Default)]
pub(super) struct OrganizationCounts {
    club_people: HashMap<i32, PeopleCounts>,
    nation_people: HashMap<i32, PeopleCounts>,
    manager_uids: HashMap<i32, Option<i32>>,
}

impl OrganizationCounts {
    pub(super) fn new(teams: &[RawTeam]) -> Self {
        Self {
            manager_uids: teams
                .iter()
                .filter(|team| team.manager_person_row_id >= 0)
                .map(|team| (team.manager_person_row_id, None))
                .collect(),
            ..Self::default()
        }
    }

    pub(super) fn add(&mut self, identity: &EntityIdentity, nation: Option<i32>, player: bool) {
        if let Some(manager) = self.manager_uids.get_mut(&identity.row_id) {
            *manager = Some(identity.uid);
        }
        for (key, map) in [
            (identity.club_uid, &mut self.club_people),
            (nation, &mut self.nation_people),
        ] {
            if let Some(uid) = key {
                let counts = map.entry(uid).or_default();
                if player {
                    counts.player_count += 1;
                } else {
                    counts.staff_count += 1;
                }
            }
        }
    }
}

pub(super) struct OrganizationRows {
    pub clubs: Vec<RawClub>,
    pub nations: Vec<ClubBase>,
    pub teams: Vec<RawTeam>,
    pub stadiums: Vec<RawStadium>,
    pub competitions: Vec<NamedRecord>,
}

impl OrganizationRows {
    pub(super) fn finish(
        self,
        team_identities: Vec<EntityIdentity>,
        counts: OrganizationCounts,
        city_by_row: &HashMap<i32, i32>,
        nation_by_row: &HashMap<i32, i32>,
        cancel: &AtomicBool,
    ) -> Result<OrganizationIndex, DecodeError> {
        let check = || {
            if cancel.load(Ordering::Relaxed) {
                Err(DecodeError::Cancelled)
            } else {
                Ok(())
            }
        };
        if team_identities.len() != self.teams.len() {
            return Err(DecodeError::CorruptDatabase);
        }
        let stadium_by_row = uid_by_row(self.stadiums.iter().map(|s| s.ids))?;
        let comp_by_row = uid_by_row(self.competitions.iter().map(|s| s.ids))?;
        let club_by_row = uid_by_row(self.clubs.iter().map(|c| c.base.ids))?;
        let clubs_by_uid: HashMap<_, _> = self
            .clubs
            .iter()
            .map(|c| (c.base.ids.uid, &c.base))
            .collect();
        let club_name = |uid| {
            clubs_by_uid
                .get(&uid)
                .and_then(|c| first_nonempty(&c.short_name, &c.full_name))
                .unwrap_or("")
        };
        let mut primary: HashMap<i32, TeamFacts> = HashMap::new();
        let mut competitions: HashMap<i32, CompetitionFacts> = HashMap::new();
        let mut team_rows = Vec::with_capacity(self.teams.len());
        for (team, identity) in self.teams.into_iter().zip(team_identities) {
            check()?;
            let facts = TeamFacts {
                is_national_team: team.is_national_team,
                team_type: team.team_type,
                reputation: team.reputation,
                comp_uid: lookup(&comp_by_row, team.comp_row_id),
                stadium_uid: lookup(&stadium_by_row, team.stadium_row_id),
                manager_person_uid: counts
                    .manager_uids
                    .get(&team.manager_person_row_id)
                    .copied()
                    .flatten(),
            };
            if !team.is_national_team && team.owner_club_row_id >= 0 {
                if let Some(uid) = identity.club_uid {
                    let entry = primary.entry(uid).or_insert(facts);
                    if facts.team_type < entry.team_type {
                        *entry = facts;
                    }
                }
                if let Some(comp_uid) = facts.comp_uid {
                    let comp = competitions.entry(comp_uid).or_default();
                    comp.team_count += 1;
                    if let Some(uid) = identity.club_uid
                        && comp.sample_clubs.len() < 6
                        && !comp
                            .sample_clubs
                            .iter()
                            .any(|other| club_name(*other) == club_name(uid))
                    {
                        comp.sample_clubs.push(uid);
                    }
                }
            }
            team_rows.push((identity, facts));
        }
        drop(clubs_by_uid);
        let mut nation_club_counts = HashMap::<i32, usize>::new();
        let mut club_rows = Vec::with_capacity(self.clubs.len());
        for club in self.clubs {
            check()?;
            let base = club.base;
            let nation_uid = lookup(nation_by_row, club.nation_row_id);
            if let Some(uid) = nation_uid {
                *nation_club_counts.entry(uid).or_default() += 1;
            }
            let team = primary.get(&base.ids.uid);
            let facts = ClubFacts {
                short_name: base.short_name,
                six_letter_name: base.six_letter_name,
                nickname: club.nickname,
                nation_uid,
                city_uid: lookup(city_by_row, club.city_row_id),
                year_founded: club.year_founded,
                facilities: club.facilities,
                professional_status: club.professional_status,
                finance: club.finance,
                primary_stadium_uid: team.and_then(|t| t.stadium_uid),
                primary_comp_uid: team.and_then(|t| t.comp_uid),
                first_team_reputation: team.map(|t| t.reputation),
                counts: counts
                    .club_people
                    .get(&base.ids.uid)
                    .copied()
                    .unwrap_or_default(),
            };
            club_rows.push((identity(base.ids, Some(base.full_name), None), facts));
        }
        let mut stadium_rows = Vec::with_capacity(self.stadiums.len());
        for stadium in self.stadiums {
            check()?;
            stadium_rows.push((
                identity(
                    stadium.ids,
                    nonempty(stadium.name.trim()).map(str::to_owned),
                    None,
                ),
                StadiumFacts {
                    inline_name: !stadium.name.trim().is_empty(),
                    capacity: stadium.capacity,
                    seating_capacity: stadium.seating_capacity,
                    expansion_capacity: stadium.expansion_capacity,
                    owner_club_uid: lookup(&club_by_row, stadium.owner_club_row_id),
                    city_uid: lookup(city_by_row, stadium.city_row_id),
                    latitude: stadium.latitude,
                    longitude: stadium.longitude,
                },
            ));
        }
        let mut nation_rows = Vec::with_capacity(self.nations.len());
        for nation in self.nations {
            check()?;
            nation_rows.push((
                identity(nation.ids, Some(nation.full_name), None),
                NationFacts {
                    short_name: nation.short_name,
                    club_count: nation_club_counts
                        .remove(&nation.ids.uid)
                        .unwrap_or_default(),
                    counts: counts
                        .nation_people
                        .get(&nation.ids.uid)
                        .copied()
                        .unwrap_or_default(),
                },
            ));
        }
        let mut comp_rows = Vec::with_capacity(self.competitions.len());
        for comp in self.competitions {
            check()?;
            let mut facts = competitions.remove(&comp.ids.uid).unwrap_or_default();
            facts.inline_name = !comp.name.trim().is_empty();
            comp_rows.push((
                identity(
                    comp.ids,
                    nonempty(comp.name.trim()).map(str::to_owned),
                    None,
                ),
                facts,
            ));
        }
        Ok(OrganizationIndex {
            clubs: IndexedFacts::new(club_rows)?,
            teams: IndexedFacts::new(team_rows)?,
            stadiums: IndexedFacts::new(stadium_rows)?,
            nations: IndexedFacts::new(nation_rows)?,
            competitions: IndexedFacts::new(comp_rows)?,
        })
    }
}
