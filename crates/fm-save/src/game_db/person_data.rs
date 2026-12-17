use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

use super::{DatabaseIndex, EntityIdentity};

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct SaveDate {
    pub day: i16,
    pub year: u16,
}

impl SaveDate {
    pub(super) fn iso(self) -> Option<String> {
        crate::summary::date(u16::try_from(self.day).ok()?, self.year)
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Ability {
    pub home: i16,
    pub current: i16,
    pub world: i16,
    pub ca: i16,
    pub pa: i16,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct PlayerBody {
    pub ability: Ability,
    pub playing_row_id: i32,
    pub market_value: i32,
    pub morale: u8,
    pub weight: i16,
    pub height: i16,
}

impl PlayerBody {
    fn market_value(self) -> Option<i32> {
        (self.market_value >= 0).then_some(self.market_value)
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct StaffBody {
    pub ability: Ability,
    pub non_playing_row_id: i32,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct RawContract {
    pub tag: u8,
    pub wage: Option<i32>,
    pub expires: SaveDate,
    pub joined: SaveDate,
    pub team_row_id: Option<i32>,
    pub job_type: u8,
    pub squad_number: Option<u8>,
}

impl RawContract {
    fn expiry_for_person(self, birth_date: SaveDate) -> Option<String> {
        if self.expires.year <= 1900 {
            return None;
        }
        let expiry = self.expires.iso()?;
        let birth_date = birth_date.iso();
        birth_date
            .as_ref()
            .is_none_or(|birth| &expiry >= birth)
            .then_some(expiry)
    }
}

#[derive(Debug, Default)]
pub(super) struct PersonJob {
    pub team_row_id: i32,
    pub int_caps: u8,
    pub int_goals: u8,
    pub first: Option<RawContract>,
    pub loan: Option<RawContract>,
    pub full: Option<RawContract>,
}

impl PersonJob {
    pub(super) fn push(&mut self, contract: RawContract) {
        self.first.get_or_insert(contract);
        match contract.tag {
            1 => {
                self.loan.get_or_insert(contract);
            }
            0 | 2 | 3 | 6 => {
                self.full.get_or_insert(contract);
            }
            _ => {}
        }
    }
}

#[derive(Debug)]
pub(super) struct PersonNames {
    pub first: Option<Arc<str>>,
    pub last: Option<Arc<str>>,
    pub common: Option<Arc<str>>,
    pub full: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct Biography {
    pub person_tag: u8,
    pub names: Arc<PersonNames>,
    pub birth_date: SaveDate,
    pub nation_uid: Option<i32>,
    pub birth_city_uid: Option<i32>,
    pub team_uid: Option<i32>,
    pub team_type: Option<u8>,
}
#[derive(Debug)]
pub(super) struct PlayerFacts {
    pub source_order: u32,
    pub biography: Biography,
    pub body: PlayerBody,
    pub playing: [u8; 69],
    pub personality: Option<[u8; 8]>,
    pub contract: Option<RawContract>,
    pub loaned: bool,
    pub parent_club_uid: Option<i32>,
    pub int_caps: u8,
    pub int_goals: u8,
}

#[derive(Debug)]
pub(super) struct StaffFacts {
    pub biography: Biography,
    pub body: StaffBody,
    pub attributes: Option<[u8; 41]>,
    pub contract: Option<RawContract>,
    pub is_human: bool,
}

type Ratings = BTreeMap<&'static str, u8>;

fn rating(raw: u8) -> u8 {
    ((u16::from(raw) + 2) / 5).clamp(1, 20) as u8
}
fn staff_rating(raw: u8) -> u8 {
    ((i16::from(raw as i8) + 3).div_euclid(5)).clamp(1, 20) as u8
}
fn position(raw: u8) -> u8 {
    raw.clamp(1, 20)
}

fn ratings<const N: usize>(
    data: &[u8; N],
    fields: &[(&'static str, usize)],
    scale: fn(u8) -> u8,
) -> Ratings {
    fields
        .iter()
        .map(|&(name, offset)| (name, scale(data[offset])))
        .collect()
}

const POSITIONS: &[(&str, usize)] = &[
    ("GK", 0),
    ("SW", 1),
    ("DL", 2),
    ("DC", 3),
    ("DR", 4),
    ("DM", 5),
    ("ML", 6),
    ("MC", 7),
    ("MR", 8),
    ("AML", 9),
    ("AMC", 10),
    ("AMR", 11),
    ("ST", 12),
    ("WBL", 13),
    ("WBR", 14),
];
pub(super) const FINISHING_INDEX: usize = 17;
const PLAYING: &[(&str, usize)] = &[
    ("crossing", 15),
    ("dribbling", 16),
    ("finishing", FINISHING_INDEX),
    ("heading", 18),
    ("longShots", 19),
    ("marking", 20),
    ("offTheBall", 21),
    ("passing", 22),
    ("penaltyTaking", 23),
    ("tackling", 24),
    ("vision", 25),
    ("handling", 26),
    ("aerialReach", 27),
    ("commandOfArea", 28),
    ("communication", 29),
    ("kicking", 30),
    ("throwing", 31),
    ("anticipation", 32),
    ("decisions", 33),
    ("oneOnOnes", 34),
    ("positioning", 35),
    ("reflexes", 36),
    ("firstTouch", 37),
    ("technique", 38),
    ("flair", 41),
    ("corners", 42),
    ("teamwork", 43),
    ("workRate", 44),
    ("longThrows", 45),
    ("eccentricity", 46),
    ("rushingOut", 47),
    ("tendencyToPunch", 48),
    ("punching", 48),
    ("acceleration", 49),
    ("freeKickTaking", 50),
    ("strength", 51),
    ("stamina", 52),
    ("pace", 53),
    ("jumpingReach", 54),
    ("leadership", 55),
    ("balance", 57),
    ("bravery", 58),
    ("aggression", 60),
    ("agility", 61),
    ("naturalFitness", 65),
    ("determination", 66),
    ("composure", 67),
    ("concentration", 68),
];
const HIDDEN_PLAYING: &[(&str, usize)] = &[
    ("dirtiness", 56),
    ("consistency", 59),
    ("importantMatches", 62),
    ("injuryProneness", 63),
    ("versatility", 64),
];
const PERSONALITY: &[(&str, usize)] = &[
    ("adaptability", 0),
    ("ambition", 1),
    ("loyalty", 2),
    ("pressure", 3),
    ("professionalism", 4),
    ("sportsmanship", 5),
    ("temperament", 6),
    ("controversy", 7),
];
const STAFF_RAW: &[(&str, usize)] = &[
    ("adaptability", 2),
    ("levelOfDiscipline", 4),
    ("workingWithYoungsters", 12),
];
const STAFF_SCALED: &[(&str, usize)] = &[
    ("determination", 13),
    ("player", 26),
    ("goalkeepers", 27),
    ("judgingPlayerAbility", 28),
    ("judgingPlayerPotential", 29),
    ("manManagement", 30),
    ("motivating", 31),
    ("physiotherapy", 32),
    ("tacticalKnowledge", 33),
    ("attacking", 34),
    ("defending", 35),
    ("fitness", 36),
    ("mental", 37),
    ("technical", 38),
    ("tactical", 39),
];

pub fn position_summary(pos: impl Fn(&str) -> u8) -> String {
    if pos("GK") >= 15 {
        return "GK".into();
    }
    let mut parts = Vec::new();
    if pos("SW") >= 15 {
        parts.push("SW".to_owned());
    }
    let group = |prefix: &str, left: &str, center: Option<&str>, right: &str| {
        let mut sides = String::new();
        if pos(right) >= 15 {
            sides.push('R');
        }
        if pos(left) >= 15 {
            sides.push('L');
        }
        if center.is_some_and(|key| pos(key) >= 15) {
            sides.push('C');
        }
        (!sides.is_empty()).then(|| format!("{prefix} ({sides})"))
    };
    parts.extend(group("D", "DL", Some("DC"), "DR"));
    parts.extend(group("WB", "WBL", None, "WBR"));
    if pos("DM") >= 15 {
        parts.push("DM".to_owned());
    }
    parts.extend(group("M", "ML", Some("MC"), "MR"));
    parts.extend(group("AM", "AML", Some("AMC"), "AMR"));
    if pos("ST") >= 15 {
        parts.push("ST (C)".to_owned());
    }
    if !parts.is_empty() {
        return parts.join(", ");
    }
    let ranked = [
        ("GK", "GK"),
        ("D (C)", "DC"),
        ("D (L)", "DL"),
        ("D (R)", "DR"),
        ("WB (L)", "WBL"),
        ("WB (R)", "WBR"),
        ("DM", "DM"),
        ("M (C)", "MC"),
        ("M (L)", "ML"),
        ("M (R)", "MR"),
        ("AM (C)", "AMC"),
        ("AM (L)", "AML"),
        ("AM (R)", "AMR"),
        ("ST (C)", "ST"),
        ("SW", "SW"),
    ];
    let mut best = ranked[0];
    for candidate in ranked {
        if pos(candidate.1) > pos(best.1) {
            best = candidate;
        }
    }
    best.0.into()
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadMode {
    #[default]
    Realism,
    Editor,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonBiography {
    person_tag: u8,
    first_name: String,
    last_name: String,
    common_name: Option<String>,
    primary_nation_name: Option<String>,
    club_name: Option<String>,
    birth_date: Option<String>,
    calendar_age: Option<u16>,
    team_type: Option<u8>,
    primary_nation_uid: Option<i32>,
    birth_city_uid: Option<i32>,
    team_uid: Option<i32>,
}
fn calendar_age(birth: &str, date: &str) -> Option<u16> {
    // Both inputs are canonical ISO dates produced by the bounded SI date decoder.
    if date < birth {
        return None;
    }
    let years = date
        .get(..4)?
        .parse::<u16>()
        .ok()?
        .checked_sub(birth.get(..4)?.parse::<u16>().ok()?)?;
    years.checked_sub(u16::from(date.get(5..)? < birth.get(5..)?))
}

fn age_at(birth_date: Option<&str>, db: &DatabaseIndex) -> Option<u16> {
    birth_date
        .zip(db.effective_game_date.as_deref())
        .and_then(|(birth, date)| calendar_age(birth, date))
}

impl PersonBiography {
    fn project(value: &Biography, db: &DatabaseIndex, club_name: Option<&str>) -> Self {
        let birth_date = value.birth_date.iso();
        let calendar_age = age_at(birth_date.as_deref(), db);
        Self {
            person_tag: value.person_tag,
            first_name: value.names.first.as_deref().unwrap_or("").to_owned(),
            last_name: value.names.last.as_deref().unwrap_or("").to_owned(),
            common_name: value
                .names
                .common
                .as_deref()
                .map(|name| name.trim().to_owned()),
            primary_nation_name: value
                .nation_uid
                .and_then(|uid| db.organizations.nation_name(uid))
                .map(str::to_owned),
            club_name: club_name.map(str::to_owned),
            birth_date,
            calendar_age,
            team_type: value.team_type,
            primary_nation_uid: value.nation_uid,
            birth_city_uid: value.birth_city_uid,
            team_uid: value.team_uid,
        }
    }
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContractDetail {
    club_uid: Option<i32>,
    club_name: Option<String>,
    weekly_wage_gbp: Option<i32>,
    expires_at: Option<String>,
    joined_at: Option<String>,
    is_loan: bool,
    job_type: u8,
    squad_number: Option<u8>,
}
impl ContractDetail {
    fn project(
        raw: RawContract,
        birth_date: SaveDate,
        db: &DatabaseIndex,
        club_uid: Option<i32>,
    ) -> Self {
        Self {
            club_uid,
            club_name: club_uid
                .and_then(|uid| db.organizations.club_name(uid))
                .map(str::to_owned),
            weekly_wage_gbp: raw.wage,
            expires_at: raw.expiry_for_person(birth_date),
            joined_at: raw.joined.iso(),
            is_loan: raw.tag == 1,
            job_type: raw.job_type,
            squad_number: raw.squad_number,
        }
    }
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerPrivate {
    actual_ca: i16,
    potential_ability: i16,
    home_reputation: i16,
    current_reputation: i16,
    world_reputation: i16,
    hidden_playing: Ratings,
    personality: Option<Ratings>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffPrivate {
    staff_ca: i16,
    staff_pa: i16,
    home_reputation: i16,
    current_reputation: i16,
    world_reputation: i16,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerDetail {
    pub identity: EntityIdentity,
    full_name: String,
    club_short_name: Option<String>,
    parent_club_name: Option<String>,
    birth_city_name: Option<String>,
    #[serde(flatten)]
    biography: PersonBiography,
    pub positions: Ratings,
    position_summary: String,
    pub attributes: Ratings,
    pub left_foot: u8,
    pub right_foot: u8,
    height_cm: Option<i16>,
    weight_kg: Option<i16>,
    morale: u8,
    market_value_gbp: Option<i32>,
    int_caps: u8,
    int_goals: u8,
    is_loaned_in: bool,
    parent_club_uid: Option<i32>,
    contract: Option<ContractDetail>,
    // This member is absent from the native Realism response even for non-null source ability.
    #[serde(skip_serializing_if = "Option::is_none")]
    private: Option<PlayerPrivate>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffDetail {
    pub identity: EntityIdentity,
    #[serde(flatten)]
    biography: PersonBiography,
    is_human: bool,
    attributes: Option<Ratings>,
    contract: Option<ContractDetail>,
    #[serde(skip_serializing_if = "Option::is_none")]
    private: Option<StaffPrivate>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonListRow {
    pub identity: EntityIdentity,
    calendar_age: Option<u16>,
    primary_nation_uid: Option<i32>,
    primary_nation_name: Option<String>,
    club_name: Option<String>,
    weekly_wage_gbp: Option<i32>,
    contract_expires_at: Option<String>,
    #[serde(flatten)]
    facts: PersonListFacts,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "personKind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
enum PersonListFacts {
    Player {
        position_summary: String,
        market_value_gbp: Option<i32>,
        is_loaned_in: bool,
        parent_club_uid: Option<i32>,
        parent_club_name: Option<String>,
        squad_number: Option<u8>,
    },
    Staff {
        is_human: bool,
        job_type: Option<u8>,
    },
}

impl DatabaseIndex {
    /// Read-only, streaming scope for draft planning. Does not materialize a second roster.
    pub fn edit_candidates(
        &self,
        kind: super::EntityKind,
        search: String,
        club_uid: Option<i32>,
        maximum_age: Option<u16>,
    ) -> impl Iterator<Item = i32> + '_ {
        let needle = search.trim().to_lowercase();
        let rows = self.rows(kind);
        let order = club_uid.and_then(|uid| match kind {
            super::EntityKind::Player => Some(self.players.club_order(uid, false)),
            super::EntityKind::Staff => Some(self.staff.club_order(uid, false)),
            _ => None,
        });
        let len = order.map_or(rows.len(), |indices| indices.len());
        (0..len).filter_map(move |i| {
            let identity = &rows[order.map_or(i, |indices| indices[i] as usize)];
            if club_uid.is_some() && identity.club_uid != club_uid {
                return None;
            }
            if needle.is_empty() && maximum_age.is_none() {
                return Some(identity.uid);
            }
            let biography = match kind {
                super::EntityKind::Player => &self.players.get(identity.uid)?.1.biography,
                super::EntityKind::Staff => &self.staff.get(identity.uid)?.1.biography,
                super::EntityKind::Club => {
                    return self
                        .organizations
                        .club_edit_matches(identity.uid, &needle)
                        .then_some(identity.uid);
                }
                _ => return None,
            };
            if let Some(maximum) = maximum_age
                && age_at(biography.birth_date.iso().as_deref(), self)
                    .is_none_or(|age| age > maximum)
            {
                return None;
            }
            if needle.is_empty() {
                return Some(identity.uid);
            }
            let club = identity
                .club_uid
                .and_then(|uid| self.organizations.club_name(uid))
                .unwrap_or("");
            let nation = biography
                .nation_uid
                .and_then(|uid| self.organizations.nation_name(uid))
                .unwrap_or("");
            format!(
                "{} {} {} {}",
                identity.uid,
                identity.name.as_deref().unwrap_or(""),
                club,
                nation
            )
            .to_lowercase()
            .contains(&needle)
            .then_some(identity.uid)
        })
    }

    /// Minimal editor-only projection for large CA/morale scans, from the same decoded body
    /// used by player_detail. Never constructs the public or private profile maps.
    pub fn player_ca_morale(&self, uid: i32, mode: super::ReadMode) -> Option<(i16, u8)> {
        if mode != super::ReadMode::Editor {
            return None;
        }
        let (_, row) = self.players.get(uid)?;
        Some((row.body.ability.ca, row.body.morale))
    }

    pub fn game_date(&self) -> Option<&str> {
        self.effective_game_date.as_deref()
    }

    pub fn query_people(
        &self,
        kind: super::EntityKind,
        query: &super::IdentityQuery,
        offset: usize,
        limit: usize,
    ) -> Option<super::QueryPage<PersonListRow>> {
        if !matches!(kind, super::EntityKind::Player | super::EntityKind::Staff) {
            return None;
        }
        let page = self.query(kind, query, offset, limit)?;
        let records = page
            .records
            .into_iter()
            .map(|row| self.person_list_row(kind, row))
            .collect::<Option<Vec<_>>>()?;
        Some(super::QueryPage {
            total: page.total,
            records,
        })
    }

    /// A public, bounded list projection, independent of Editor permission.
    fn person_list_row(
        &self,
        kind: super::EntityKind,
        identity: EntityIdentity,
    ) -> Option<PersonListRow> {
        let (bio, contract, facts) = match kind {
            super::EntityKind::Player => {
                let (_, row) = self.players.get(identity.uid)?;
                (
                    &row.biography,
                    row.contract,
                    PersonListFacts::Player {
                        position_summary: position_summary(|key| {
                            public_position(&row.playing, key).expect("registered position")
                        }),
                        market_value_gbp: row.body.market_value(),
                        is_loaned_in: row.loaned,
                        parent_club_uid: row.parent_club_uid,
                        parent_club_name: row
                            .parent_club_uid
                            .and_then(|uid| self.organizations.club_name(uid))
                            .map(str::to_owned),
                        squad_number: row.contract.and_then(|contract| contract.squad_number),
                    },
                )
            }
            super::EntityKind::Staff => {
                let (_, row) = self.staff.get(identity.uid)?;
                (
                    &row.biography,
                    row.contract,
                    PersonListFacts::Staff {
                        is_human: row.is_human,
                        job_type: row.contract.map(|contract| contract.job_type),
                    },
                )
            }
            _ => return None,
        };
        let club_name = identity
            .club_uid
            .and_then(|uid| self.organizations.club_name(uid))
            .map(str::to_owned);
        Some(PersonListRow {
            identity,
            calendar_age: age_at(bio.birth_date.iso().as_deref(), self),
            primary_nation_uid: bio.nation_uid,
            primary_nation_name: bio
                .nation_uid
                .and_then(|uid| self.organizations.nation_name(uid))
                .map(str::to_owned),
            club_name,
            weekly_wage_gbp: contract.and_then(|contract| contract.wage),
            contract_expires_at: contract
                .and_then(|contract| contract.expiry_for_person(bio.birth_date)),
            facts,
        })
    }
}

// A small static field lookup per source schema, never a per-player map.
fn public_position(playing: &[u8; 69], key: &str) -> Option<u8> {
    POSITIONS
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, offset)| position(playing[*offset]))
}

/// Borrow one indexed public football record without allocating profile maps.
pub struct PublicFootball<'a> {
    pub source_order: u32,
    pub identity: &'a EntityIdentity,
    pub club_name: Option<&'a str>,
    playing: &'a [u8; 69],
}

impl PublicFootball<'_> {
    /// Attribute and position iteration in the decoded source projection order.
    pub fn attribute_keys() -> impl Iterator<Item = &'static str> {
        PLAYING.iter().map(|(key, _)| *key)
    }

    pub fn position_keys() -> impl Iterator<Item = &'static str> {
        POSITIONS.iter().map(|(key, _)| *key)
    }

    pub fn attribute(&self, key: &str) -> Option<u8> {
        static OFFSETS: OnceLock<BTreeMap<&'static str, usize>> = OnceLock::new();
        OFFSETS
            .get_or_init(|| PLAYING.iter().copied().collect())
            .get(key)
            .map(|&offset| rating(self.playing[offset]))
    }

    pub fn position(&self, key: &str) -> Option<u8> {
        public_position(self.playing, key)
    }
}

/// Compact contract projection from the indexed active player record.
pub struct PublicContract {
    pub wage: Option<i32>,
    pub expiry: Option<String>,
    pub loaned: bool,
}

impl DatabaseIndex {
    pub fn public_player_contract(&self, uid: i32) -> Option<PublicContract> {
        let (_, row) = self.players.get(uid)?;
        Some(PublicContract {
            wage: row.contract.and_then(|c| c.wage),
            expiry: row
                .contract
                .and_then(|contract| contract.expiry_for_person(row.biography.birth_date)),
            loaned: row.loaned,
        })
    }

    /// Does not decode or allocate a contract date during an indexed search.
    pub fn public_player_loaned(&self, uid: i32) -> Option<bool> {
        Some(self.players.get(uid)?.1.loaned)
    }

    pub fn public_player_attributes(&self, uid: i32) -> Option<BTreeMap<&'static str, u8>> {
        self.players
            .get(uid)
            .map(|(_, row)| ratings(&row.playing, PLAYING, rating))
    }

    pub fn public_player_birth_date(&self, uid: i32) -> Option<String> {
        self.players.get(uid)?.1.biography.birth_date.iso()
    }

    pub fn public_player_age(&self, uid: i32) -> Option<u16> {
        let (_, row) = self.players.get(uid)?;
        age_at(row.biography.birth_date.iso().as_deref(), self)
    }

    pub fn public_football(&self, uid: i32) -> Option<PublicFootball<'_>> {
        let (identity, row) = self.players.get(uid)?;
        Some(PublicFootball {
            source_order: row.source_order,
            identity,
            club_name: identity
                .club_uid
                .and_then(|uid| self.organizations.club_name(uid)),
            playing: &row.playing,
        })
    }

    pub fn player_detail(&self, uid: i32, mode: ReadMode) -> Option<PlayerDetail> {
        let (identity, row) = self.players.get(uid)?;
        let p = &row.playing;
        let b = row.body;
        let positions = ratings(p, POSITIONS, position);
        let a = b.ability;
        Some(PlayerDetail {
            identity: identity.clone(),
            birth_city_name: self.city_name(row.biography.birth_city_uid),
            biography: PersonBiography::project(
                &row.biography,
                self,
                identity
                    .club_uid
                    .and_then(|uid| self.organizations.club_full_name(uid)),
            ),
            full_name: row
                .biography
                .names
                .full
                .as_deref()
                .or(identity.name.as_deref())
                .unwrap_or("")
                .to_owned(),
            club_short_name: identity
                .club_uid
                .and_then(|uid| self.organizations.club_name(uid))
                .map(str::to_owned),
            parent_club_name: row
                .parent_club_uid
                .and_then(|uid| self.organizations.club_name(uid))
                .map(str::to_owned),
            position_summary: position_summary(|key| positions[key]),
            positions,
            attributes: ratings(p, PLAYING, rating),
            left_foot: rating(p[39]),
            right_foot: rating(p[40]),
            height_cm: (120..=230).contains(&b.height).then_some(b.height),
            weight_kg: (40..=140).contains(&b.weight).then_some(b.weight),
            morale: b.morale,
            market_value_gbp: b.market_value(),
            int_caps: row.int_caps,
            int_goals: row.int_goals,
            is_loaned_in: row.loaned,
            parent_club_uid: row.parent_club_uid,
            contract: row.contract.map(|raw| {
                ContractDetail::project(raw, row.biography.birth_date, self, identity.club_uid)
            }),
            private: (mode == ReadMode::Editor).then(|| PlayerPrivate {
                actual_ca: a.ca,
                potential_ability: a.pa,
                home_reputation: a.home,
                current_reputation: a.current,
                world_reputation: a.world,
                hidden_playing: ratings(p, HIDDEN_PLAYING, rating),
                personality: row
                    .personality
                    .map(|data| ratings(&data, PERSONALITY, |v| v)),
            }),
        })
    }
    pub fn staff_detail(&self, uid: i32, mode: ReadMode) -> Option<StaffDetail> {
        let (identity, row) = self.staff.get(uid)?;
        let a = row.body.ability;
        Some(StaffDetail {
            identity: identity.clone(),
            biography: PersonBiography::project(
                &row.biography,
                self,
                identity
                    .club_uid
                    .and_then(|uid| self.organizations.club_name(uid)),
            ),
            is_human: row.is_human,
            attributes: row.attributes.map(|data| {
                let mut values = ratings(&data, STAFF_RAW, position);
                values.extend(ratings(&data, STAFF_SCALED, staff_rating));
                values
            }),
            contract: row.contract.map(|raw| {
                ContractDetail::project(raw, row.biography.birth_date, self, identity.club_uid)
            }),
            private: (mode == ReadMode::Editor).then_some(StaffPrivate {
                staff_ca: a.ca,
                staff_pa: a.pa,
                home_reputation: a.home,
                current_reputation: a.current,
                world_reputation: a.world,
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{RawContract, SaveDate, calendar_age};

    #[test]
    fn contract_expiry_cannot_predate_birth() {
        let birth = SaveDate {
            day: 239,
            year: 1996,
        };
        let mut contract = RawContract {
            tag: 0,
            wage: Some(55),
            expires: SaveDate { day: 1, year: 1900 },
            joined: SaveDate::default(),
            team_row_id: None,
            job_type: 0,
            squad_number: None,
        };

        assert_eq!(contract.expiry_for_person(birth), None);
        // SI youth/unset contract sentinel (1900-01-02 / 1900-01-01) must remain unavailable
        // even when a person's birth date is absent.
        assert_eq!(contract.expiry_for_person(SaveDate::default()), None);
        contract.expires = SaveDate { day: 0, year: 1900 };
        assert_eq!(contract.expiry_for_person(SaveDate::default()), None);
        // Valid loan expiry (e.g. Chalobah 2013-01-02) is preserved.
        contract.tag = 1;
        contract.expires = SaveDate { day: 1, year: 2013 };
        assert_eq!(
            contract.expiry_for_person(birth).as_deref(),
            Some("2013-01-02")
        );
        contract.tag = 0;
        contract.expires = SaveDate {
            day: 180,
            year: 2014,
        };
        assert_eq!(
            contract.expiry_for_person(birth).as_deref(),
            Some("2014-06-30")
        );
        assert_eq!(
            contract.expiry_for_person(SaveDate::default()).as_deref(),
            Some("2014-06-30")
        );
    }

    #[test]
    fn completed_calendar_years_follow_leap_anniversary() {
        assert_eq!(calendar_age("1992-02-29", "2013-02-28"), Some(20));
        assert_eq!(calendar_age("1992-02-29", "2013-03-01"), Some(21));
        assert_eq!(calendar_age("2014-01-01", "2013-12-31"), None);
        assert_eq!(calendar_age("2013-12-31", "2013-12-31"), Some(0));
    }
}
