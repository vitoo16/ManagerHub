//! Exact-build FM2013 binary memory codecs for players, staff, contracts, and season stats.
use super::model::*;
use crate::ObservationMode;
use chrono::NaiveDate;
use serde::Deserialize;

// Exact-build coordinates corroborated by the prior file-derived RTTI discovery.
pub(crate) const PLAYER_MARKER_RVA: u32 = 34_118_796;
pub(crate) const DUAL_MARKER_RVA: u32 = 34_449_828;
pub(crate) const STAFF_MARKER_RVA: u32 = 34_078_900;
pub(crate) const STAFF_PERSON_OFFSET: u32 = 100;
pub(crate) const STAFF_DECORATED_NAME: &str = ".?AVACTUAL_NON_PLAYER@@";
pub(crate) const HUMAN_MARKER_RVA: u32 = 34_009_644;
pub(crate) const HUMAN_PERSON_OFFSET: u32 = 1644;
pub(crate) const HUMAN_DECORATED_NAME: &str = ".?AVHUMAN_NON_PLAYER@@";
pub(crate) const STADIUM_MARKER_RVA: u32 = 34_368_020;
pub(crate) const STADIUM_DECORATED_NAME: &str = ".?AVSTADIUM@@";
pub(crate) const NATION_MARKER_RVA: u32 = 34_123_580;
pub(crate) const NATION_DECORATED_NAME: &str = ".?AVNATION@@";
pub(crate) const COMP_MARKER_RVA: u32 = 33_348_804;
pub(crate) const COMP_DECORATED_NAME: &str = ".?AVCOMP@@";
pub(crate) const TEAM_MARKER_RVA: u32 = 34_116_580;
pub(crate) const TEAM_DECORATED_NAME: &str = ".?AVTEAM@@";
const PLAYER_STATS_INFO_VTABLE_RVA: u32 = 0x01FC_DBB8;
const PLAYER_STATS_VTABLE_RVA: u32 = 0x01FC_DBA0;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NativeKind {
    pub decorated_name: String,
    pub person_offset: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NativeKinds {
    pub player: NativeKind,
    pub player_staff: NativeKind,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScanLimits {
    pub max_bytes: u64,
    pub max_duration_ms: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BiographyLayout {
    birth_date_offset: u32,
    primary_nation_offset: u32,
    nation_id_offset: u32,
    nation_name_pointer_offset: u32,
}

impl BiographyLayout {
    pub(crate) fn valid(&self) -> bool {
        self.birth_date_offset == 80
            && self.primary_nation_offset == 108
            && self.nation_id_offset == 20
            && self.nation_name_pointer_offset == 32
    }
}

pub(crate) fn valid_layout(
    kinds: &NativeKinds,
    limits: &ScanLimits,
    attributes: &[AttributeDefinition],
    positions: &[PositionDefinition],
    image_size: u32,
) -> bool {
    let unique_offsets = |offsets: Vec<u32>, start: u32, end: u32, count: usize| {
        offsets.len() == count
            && offsets.iter().all(|offset| (start..=end).contains(offset))
            && offsets
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == count
    };
    let unique_keys = |keys: Vec<&str>, count| {
        keys.len() == count
            && keys.iter().all(|k| !k.is_empty() && k.len() <= 64)
            && keys
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == count
    };
    kinds.player.person_offset == 356
        && kinds.player.decorated_name == ".?AVACTUAL_PLAYER@@"
        && kinds.player_staff.person_offset == 452
        && kinds.player_staff.decorated_name == ".?AVACTUAL_PLAYER_AND_NON_PLAYER@@"
        && PLAYER_MARKER_RVA + 12 <= image_size
        && DUAL_MARKER_RVA + 12 <= image_size
        && (4..=1_073_741_824).contains(&limits.max_bytes)
        && (1..=20_000).contains(&limits.max_duration_ms)
        && unique_offsets(attributes.iter().map(|f| f.offset).collect(), 47, 100, 49)
        && unique_offsets(positions.iter().map(|f| f.offset).collect(), 32, 46, 15)
        && unique_keys(attributes.iter().map(|f| f.key.as_str()).collect(), 49)
        && unique_keys(positions.iter().map(|f| f.key.as_str()).collect(), 15)
        && attributes
            .iter()
            .all(|f| !f.source_name.is_empty() && f.source_name.len() <= 64)
        && positions
            .iter()
            .all(|f| !f.native_code.is_empty() && f.native_code.len() <= 4)
}

pub(crate) fn pointer(value: u32) -> Option<u32> {
    ((0x10000..=0xfffff000).contains(&value) && value.is_multiple_of(4)).then_some(value)
}

pub(crate) fn word(read: &mut impl FnMut(u32, &mut [u8]) -> bool, address: u32) -> Option<u32> {
    let mut buf = [0; 4];
    read(address, &mut buf).then(|| u32::from_le_bytes(buf))
}

fn name(read: &mut impl FnMut(u32, &mut [u8]) -> bool, slot: u32) -> Option<String> {
    let object = pointer(word(read, slot)?)?;
    let header = pointer(word(read, object.checked_add(40)?)?)?;
    let value = header_name(read, header, 64)?;
    if word(read, slot)? != object || word(read, object.checked_add(40)?)? != header {
        return None;
    }
    Some(value)
}

pub(crate) fn header_name(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    header: u32,
    maximum: u8,
) -> Option<String> {
    let header = pointer(header)?;
    let mut prefix = [0; 4];
    if !read(header, &mut prefix) || prefix[0] != 1 || !(1..=maximum).contains(&prefix[1]) {
        return None;
    }
    let mut bytes = [0; 256];
    let len = usize::from(prefix[1]) * 2;
    if !read(header.checked_add(4)?, &mut bytes[..len]) {
        return None;
    }
    let mut repeat = [0; 4];
    if !read(header, &mut repeat) || prefix != repeat {
        return None;
    }
    let units: Vec<_> = bytes[..len]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let result = String::from_utf16(&units).ok()?;
    (!result.trim().is_empty() && !result.chars().any(char::is_control)).then_some(result)
}

#[derive(PartialEq, Eq)]
struct Identity {
    uid: u32,
    sid: u32,
    first: String,
    last: String,
}

fn timed<T>(elapsed: Option<&mut std::time::Duration>, work: impl FnOnce() -> T) -> T {
    if let Some(elapsed) = elapsed {
        let start = std::time::Instant::now();
        let result = work();
        *elapsed += start.elapsed();
        result
    } else {
        work()
    }
}

fn identity(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    names: Option<&mut std::time::Duration>,
) -> Option<Identity> {
    let uid = word(read, person.checked_add(20)?)?;
    let sid = word(read, person.checked_add(24)?)?;
    if uid == 0
        || uid > i32::MAX as u32
        || sid > i32::MAX as u32
        || word(read, person.checked_add(28)?)? != uid
    {
        return None;
    }
    let (first, last) = timed(names, || {
        Some((
            name(read, person.checked_add(92)?)?,
            name(read, person.checked_add(96)?)?,
        ))
    })?;
    Some(Identity {
        uid,
        sid,
        first,
        last,
    })
}

fn linked_object(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    object: u32,
    id_offset: u32,
    name_offset: u32,
) -> Option<LinkedObject> {
    let id_slot = object.checked_add(id_offset)?;
    let name_slot = object.checked_add(name_offset)?;
    let uid = word(read, id_slot)?;
    let header = pointer(word(read, name_slot)?)?;
    let name = header_name(read, header, 128)?;
    if uid == 0
        || uid > i32::MAX as u32
        || word(read, id_slot)? != uid
        || word(read, name_slot)? != header
        || header_name(read, header, 128)? != name
    {
        return None;
    }
    Some(LinkedObject { uid, name })
}

fn team_pointer(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    base: u32,
    person: u32,
    kind: CandidateKind,
) -> Option<u32> {
    match kind {
        CandidateKind::Player => pointer(word(read, base.checked_add(664)?)?),
        CandidateKind::PlayerStaff => {
            let slot = base.checked_add(608)?;
            let begin = pointer(word(read, slot)?)?;
            let end = pointer(word(read, slot.checked_add(4)?)?)?;
            if !matches!(end.checked_sub(begin)?, 4 | 8 | 12 | 16) {
                return None;
            }
            let contract = pointer(word(read, begin)?)?;
            if word(read, contract.checked_add(4)?)? != person {
                return None;
            }
            let team = pointer(word(read, contract.checked_add(8)?)?)?;
            if word(read, slot)? != begin
                || word(read, slot.checked_add(4)?)? != end
                || word(read, begin)? != contract
                || word(read, contract.checked_add(4)?)? != person
                || word(read, contract.checked_add(8)?)? != team
            {
                return None;
            }
            Some(team)
        }
    }
}

fn club_from_team(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    team: u32,
) -> Option<LinkedObject> {
    let slot = team.checked_add(32)?;
    let club = pointer(word(read, slot)?)?;
    let value = linked_object(read, club, 20, 32)?;
    (word(read, slot)? == club).then_some(value)
}

fn club_link(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    base: u32,
    person: u32,
    kind: CandidateKind,
) -> Option<ClubLink> {
    let team = team_pointer(read, base, person, kind)?;
    let value = club_from_team(read, team)?;
    if team_pointer(read, base, person, kind)? != team {
        return None;
    }
    Some(ClubLink {
        club: value,
        relation: match kind {
            CandidateKind::Player => ClubRelation::PlayerTeam,
            CandidateKind::PlayerStaff => ClubRelation::FirstContractTeam,
        },
    })
}

// Bounded vector from the exact-build static layout (dual first slot
// corroborated in the prior reference study). No guessed team UID,
// salary units, employer type or active/expired/loan classification.
#[derive(PartialEq, Eq)]
struct ContractVector {
    begin: u32,
    end: u32,
    slots: Vec<u32>,
}

fn contract_vector_at(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    slot: u32,
) -> Option<ContractVector> {
    let begin = word(read, slot)?;
    let end = word(read, slot.checked_add(4)?)?;
    let count = if begin == 0 && end == 0 {
        0
    } else {
        pointer(begin)?;
        pointer(end)?;
        let bytes = end.checked_sub(begin)?;
        if bytes > 16 || !bytes.is_multiple_of(4) {
            return None;
        }
        bytes / 4
    };
    let mut slots = Vec::with_capacity(count as usize);
    for i in 0..count {
        let address = pointer(word(read, begin.checked_add(i * 4)?)?)?;
        if slots.contains(&address) {
            return None;
        }
        slots.push(address);
    }
    if word(read, slot)? != begin || word(read, slot.checked_add(4)?)? != end {
        return None;
    }
    Some(ContractVector { begin, end, slots })
}

#[derive(PartialEq, Eq)]
struct ContractFields {
    person: u32,
    team: u32,
    weekly_wage_gbp: Option<i32>,
    start: Option<[u8; 4]>,
    expiry: Option<[u8; 4]>,
    squad_number: Option<u8>,
    job_type: Option<u8>,
    team_status: Option<u8>,
    happiness: Option<i8>,
    clauses: Vec<ContractClause>,
}

fn decode_contract_clauses(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    contract_addr: u32,
) -> Vec<ContractClause> {
    let Some(slot) = contract_addr.checked_add(84) else {
        return Vec::new();
    };
    let Some(begin) = word(read, slot).and_then(pointer) else {
        return Vec::new();
    };
    let Some(end) = slot
        .checked_add(4)
        .and_then(|s| word(read, s))
        .and_then(pointer)
    else {
        return Vec::new();
    };
    let Some(bytes) = end.checked_sub(begin) else {
        return Vec::new();
    };
    if bytes == 0 || !bytes.is_multiple_of(12) || bytes / 12 > 16 {
        return Vec::new();
    }
    let count = bytes / 12;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let Some(entry_addr) = begin.checked_add(i * 12) else {
            continue;
        };
        let mut r1 = [0u8; 12];
        let mut r2 = [0u8; 12];
        if !read(entry_addr, &mut r1) || !read(entry_addr, &mut r2) || r1 != r2 {
            continue;
        }
        let value = i32::from_le_bytes([r1[4], r1[5], r1[6], r1[7]]);
        if !(-1..=2_000_000_000).contains(&value) {
            continue;
        }
        out.push(ContractClause {
            clause_type: r1[8],
            value,
            extra: r1[9],
        });
    }
    if word(read, slot) != Some(begin)
        || slot.checked_add(4).and_then(|s| word(read, s)) != Some(end)
    {
        return Vec::new();
    }
    out
}

fn contract_fields(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    address: u32,
) -> Option<ContractFields> {
    let person = word(read, address.checked_add(4)?)?;
    let team = word(read, address.checked_add(8)?)?;
    let raw_wage = word(read, address.checked_add(16)?).map(|w| w as i32);
    let weekly_wage_gbp = raw_wage.filter(|w| (0..=5_000_000).contains(w));
    let mut read_date = |offset| {
        let mut bytes = [0; 4];
        read(address.checked_add(offset)?, &mut bytes).then_some(bytes)
    };
    let start = read_date(32);
    let expiry = read_date(40);
    let mut job_byte = [0u8; 1];
    let job_type = address
        .checked_add(12)
        .and_then(|a| read(a, &mut job_byte).then_some(job_byte[0]));
    let mut extra = [0u8; 5]; // +57..+62 (team_status=57, happiness=60, squad_number=61)
    let (team_status, happiness, squad_number) = address
        .checked_add(57)
        .and_then(|a| read(a, &mut extra).then_some(extra))
        .map_or((None, None, None), |b| {
            let num = b[4] as i8;
            (
                Some(b[0]),
                Some(b[3] as i8),
                (1..=99).contains(&num).then_some(num as u8),
            )
        });
    let clauses = decode_contract_clauses(read, address);
    Some(ContractFields {
        person,
        team,
        weekly_wage_gbp,
        start,
        expiry,
        squad_number,
        job_type,
        team_status,
        happiness,
        clauses,
    })
}

fn observed_contracts_at(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    slot: u32,
    person: u32,
) -> Option<ContractObservation> {
    let vector = contract_vector_at(read, slot)?;
    let mut rows = Vec::with_capacity(vector.slots.len());
    for &address in &vector.slots {
        let before = contract_fields(read, address)?;
        if before.person != person {
            return None;
        }
        let club = pointer(before.team).and_then(|team| club_from_team(read, team));
        let after = contract_fields(read, address)?;
        if before != after {
            return None;
        }
        rows.push(ObservedContract {
            club,
            start_date: before
                .start
                .and_then(|bytes| crate::decode_date(bytes).ok()),
            expiry_date: before
                .expiry
                .and_then(|bytes| crate::decode_date(bytes).ok()),
            weekly_wage_gbp: before.weekly_wage_gbp,
            squad_number: before.squad_number,
            job_type: before.job_type,
            team_status: before.team_status,
            happiness: before.happiness,
            clauses: before.clauses,
        });
    }
    if vector != contract_vector_at(read, slot)? {
        return None;
    }
    Some(if rows.is_empty() {
        ContractObservation::EmptyVector
    } else {
        ContractObservation::Observed(rows)
    })
}

pub(super) fn observed_contracts(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    base: u32,
    person: u32,
    kind: CandidateKind,
) -> Option<ContractObservation> {
    let offset = match kind {
        CandidateKind::Player => 512,
        CandidateKind::PlayerStaff => 608,
    };
    observed_contracts_at(read, base.checked_add(offset)?, person)
}

fn non_player_person(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    marker: u32,
    person_offset: u32,
    profile: &crate::Profile,
    mode: ObservationMode,
) -> Option<ObservedStaff> {
    let person = pointer(person)?;
    let base = pointer(person.checked_sub(person_offset)?)?;
    if word(read, person)? != marker {
        return None;
    }
    let before = identity(read, person, None)?;
    let contract_slot = person.checked_add(156)?;
    let club = contract_vector_at(read, contract_slot).and_then(|vector| {
        let first = *vector.slots.first()?;
        let fields = contract_fields(read, first)?;
        if fields.person != person {
            return None;
        }
        let team = pointer(fields.team)?;
        let club = club_from_team(read, team)?;
        (contract_fields(read, first)? == fields).then_some(ClubLink {
            club,
            relation: ClubRelation::FirstContractTeam,
        })
    });
    let editor = if mode == ObservationMode::EditorPreview {
        Some(StaffEditorValues {
            birth_date: birth_date(read, person, &profile.biography),
            primary_nation: nation(read, person, &profile.biography),
            contracts: observed_contracts_at(read, contract_slot, person)
                .unwrap_or(ContractObservation::Unavailable),
            personality: personality(read, person),
            staff_data: crate::entities::decode_staff_ability_and_ratings(read, base),
        })
    } else {
        None
    };
    if before != identity(read, person, None)? || word(read, person)? != marker {
        return None;
    }
    Some(ObservedStaff {
        uid: before.uid,
        name: format!("{} {}", before.first, before.last),
        club,
        editor,
    })
}

pub(crate) fn standalone_staff(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    marker: u32,
    profile: &crate::Profile,
    mode: ObservationMode,
) -> Option<ObservedStaff> {
    non_player_person(read, person, marker, STAFF_PERSON_OFFSET, profile, mode)
}

pub(crate) fn human_manager(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    marker: u32,
    profile: &crate::Profile,
    mode: ObservationMode,
) -> Option<ObservedStaff> {
    non_player_person(read, person, marker, HUMAN_PERSON_OFFSET, profile, mode)
}

pub(crate) fn stadium(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    object: u32,
    marker: u32,
) -> Option<ObservedStadium> {
    let object = pointer(object)?;
    if word(read, object)? != marker {
        return None;
    }
    let uid = word(read, object.checked_add(20)?)?;
    let uid2 = word(read, object.checked_add(28)?)?;
    if uid == 0 || uid > i32::MAX as u32 || uid != uid2 {
        return None;
    }
    let name_slot = object.checked_add(32)?;
    let header = pointer(word(read, name_slot)?)?;
    let name = header_name(read, header, 128)?;
    let details = crate::entities::decode_stadium_details(read, object);
    if word(read, object)? != marker
        || word(read, object.checked_add(20)?)? != uid
        || word(read, object.checked_add(28)?)? != uid
        || word(read, name_slot)? != header
        || header_name(read, header, 128)? != name
    {
        return None;
    }
    Some(ObservedStadium { uid, name, details })
}

pub(crate) fn nation_record(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    object: u32,
    marker: u32,
) -> Option<ObservedNation> {
    let object = pointer(object)?;
    if word(read, object)? != marker {
        return None;
    }
    let uid = word(read, object.checked_add(20)?)?;
    let uid2 = word(read, object.checked_add(28)?)?;
    if uid == 0 || uid > i32::MAX as u32 || uid != uid2 {
        return None;
    }
    let name_slot = object.checked_add(32)?;
    let header = pointer(word(read, name_slot)?)?;
    let name = header_name(read, header, 128)?;
    let details = crate::entities::decode_nation_details(read, object);
    if word(read, object)? != marker
        || word(read, object.checked_add(20)?)? != uid
        || word(read, object.checked_add(28)?)? != uid
        || word(read, name_slot)? != header
        || header_name(read, header, 128)? != name
    {
        return None;
    }
    Some(ObservedNation { uid, name, details })
}

pub(crate) fn competition_record(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    object: u32,
    marker: u32,
    nation_marker: Option<u32>,
) -> Option<ObservedCompetition> {
    let object = pointer(object)?;
    if word(read, object)? != marker {
        return None;
    }
    let uid = word(read, object.checked_add(20)?)?;
    let uid2 = word(read, object.checked_add(28)?)?;
    if uid == 0 || uid > i32::MAX as u32 || uid != uid2 {
        return None;
    }
    let full_hdr = pointer(word(read, object.checked_add(88)?)?);
    let short_hdr = pointer(word(read, object.checked_add(96)?)?);
    let full_name = full_hdr.and_then(|hdr| header_name(read, hdr, 128));
    let short_name = short_hdr.and_then(|hdr| header_name(read, hdr, 128));
    let name = full_name.or_else(|| short_name.clone())?;
    let nation_uid = nation_marker.and_then(|nm| {
        let ptr = pointer(word(read, object.checked_add(112)?)?)?;
        if word(read, ptr)? != nm {
            return None;
        }
        let n_uid = word(read, ptr.checked_add(20)?)?;
        (n_uid > 0 && n_uid <= i32::MAX as u32 && word(read, ptr.checked_add(28)?)? == n_uid)
            .then_some(n_uid)
    });
    let details = crate::entities::decode_competition_details(read, object);
    if word(read, object)? != marker
        || word(read, object.checked_add(20)?)? != uid
        || word(read, object.checked_add(28)?)? != uid
    {
        return None;
    }
    Some(ObservedCompetition {
        uid,
        name,
        short_name,
        nation_uid,
        details,
    })
}

pub(crate) fn team_record_with_club_ptr(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    object: u32,
    marker: u32,
) -> Option<(ObservedTeam, u32)> {
    let object = pointer(object)?;
    let mut header = [0u8; 36];
    if !read(object, &mut header) {
        return None;
    }
    let observed_marker = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let uid = u32::from_le_bytes([header[20], header[21], header[22], header[23]]);
    let uid2 = u32::from_le_bytes([header[28], header[29], header[30], header[31]]);
    let club_ptr = pointer(u32::from_le_bytes([
        header[32], header[33], header[34], header[35],
    ]))?;
    if observed_marker != marker || uid == 0 || uid > i32::MAX as u32 || uid != uid2 {
        return None;
    }
    let club_uid = word(read, club_ptr.checked_add(20)?)?;
    let mut repeat = [0u8; 36];
    if club_uid == 0 || club_uid > i32::MAX as u32 || !read(object, &mut repeat) || repeat != header
    {
        return None;
    }
    Some((ObservedTeam { uid, club_uid }, club_ptr))
}

pub(crate) const HIDDEN_OFFSETS: [u32; 5] = [88, 91, 94, 95, 96];

pub(crate) const REPUTATION_HOME_OFFSET: u32 = 330;
pub(crate) const REPUTATION_CURRENT_OFFSET: u32 = 332;
pub(crate) const REPUTATION_WORLD_OFFSET: u32 = 334;
pub(crate) const CA_OFFSET: u32 = 336;
pub(crate) const PA_OFFSET: u32 = 338;
pub(crate) const WEIGHT_OFFSET: u32 = 340;
pub(crate) const HEIGHT_OFFSET: u32 = 342;
pub(crate) const CAPS_OFFSET: u32 = 328;
pub(crate) const PREFERRED_MOVES_OFFSET: u32 = 276;
pub(crate) const PERSONALITY_PTR_OFFSET: u32 = 112;
pub(crate) const PERSONALITY_BLOCK_OFFSET: u32 = 32;

pub(crate) fn decode_ca_mode3(raw: u16, eff_addr: u32) -> i16 {
    let shift = eff_addr & 15;
    let step1 = !raw.rotate_left(shift);
    let step2 = step1.rotate_right(12) ^ 47_114;
    step2.rotate_left(shift) as i16
}

pub(crate) fn decode_pa_mode3(raw: u16, eff_addr: u32) -> i16 {
    let shift = eff_addr & 15;
    let step1 = !(raw ^ 51_768);
    let step2 = step1.rotate_right(14) ^ 20_102;
    step2.rotate_left(shift) as i16
}

pub(crate) fn encode_ca_mode3(ca: i16, eff_addr: u32) -> u16 {
    let shift = eff_addr & 15;
    let step1 = (ca as u16).rotate_right(shift) ^ 47_114;
    let step2 = !step1.rotate_left(12);
    step2.rotate_right(shift)
}

pub(crate) fn encode_pa_mode3(pa: i16, eff_addr: u32) -> u16 {
    let shift = eff_addr & 15;
    let step1 = (pa as u16).rotate_right(shift) ^ 20_102;
    let step2 = !step1.rotate_left(14);
    step2 ^ 51_768
}

fn ability_and_vitals(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    base: u32,
    person: u32,
) -> (Option<AbilitySummary>, Option<PlayerVitals>) {
    let Some(block_addr) = base.checked_add(330) else {
        return (None, None);
    };
    let mut before = [0u8; 14];
    let mut after = [0u8; 14];
    if !read(block_addr, &mut before) || !read(block_addr, &mut after) || before != after {
        return (None, None);
    }
    let home_reputation = i16::from_le_bytes([before[0], before[1]]);
    let current_reputation = i16::from_le_bytes([before[2], before[3]]);
    let world_reputation = i16::from_le_bytes([before[4], before[5]]);
    let ca_raw = u16::from_le_bytes([before[6], before[7]]);
    let pa_raw = u16::from_le_bytes([before[8], before[9]]);
    let weight_kg = i16::from_le_bytes([before[10], before[11]]);
    let height_cm = i16::from_le_bytes([before[12], before[13]]);

    let ability =
        base.checked_add(336)
            .zip(base.checked_add(338))
            .and_then(|(ca_addr, pa_addr)| {
                let ca = decode_ca_mode3(ca_raw, ca_addr);
                let pa = decode_pa_mode3(pa_raw, pa_addr);
                let ca_ok = (0..=200).contains(&ca);
                let pa_ok = (0..=200).contains(&pa) || (-10..=-1).contains(&pa);
                (ca_ok && pa_ok).then_some(AbilitySummary {
                    current_ability: ca,
                    potential_ability: pa,
                })
            });

    let caps = person.checked_add(328).and_then(|caps_addr| {
        let mut c1 = [0u8; 4];
        let mut c2 = [0u8; 4];
        (read(caps_addr, &mut c1) && read(caps_addr, &mut c2) && c1 == c2).then_some(c1)
    });
    let preferred_moves = person
        .checked_add(PREFERRED_MOVES_OFFSET)
        .and_then(|ppm_addr| {
            let mut p1 = [0u8; 8];
            let mut p2 = [0u8; 8];
            (read(ppm_addr, &mut p1) && read(ppm_addr, &mut p2) && p1 == p2)
                .then(|| u64::from_le_bytes(p1))
        })
        .unwrap_or(0);
    let vitals = caps.and_then(|c| {
        let reps_ok = (0..=10_000).contains(&home_reputation)
            && (0..=10_000).contains(&current_reputation)
            && (0..=10_000).contains(&world_reputation);
        let body_ok = (0..=250).contains(&height_cm) && (0..=200).contains(&weight_kg);
        (reps_ok && body_ok).then_some(PlayerVitals {
            height_cm,
            weight_kg,
            home_reputation,
            current_reputation,
            world_reputation,
            int_caps: c[0],
            u21_caps: c[1],
            int_goals: c[2],
            u21_goals: c[3],
            preferred_moves,
        })
    });
    (ability, vitals)
}

fn hidden_attributes(first: &[u8; 69]) -> Option<HiddenAttributes> {
    let mut decoded = [0u8; 5];
    for (i, &offset) in HIDDEN_OFFSETS.iter().enumerate() {
        let raw = first[(offset - 32) as usize];
        if raw > 100 {
            return None;
        }
        decoded[i] = ((raw + 2) / 5).max(1);
    }
    Some(HiddenAttributes {
        dirtiness: decoded[0],
        consistency: decoded[1],
        important_matches: decoded[2],
        injury_proneness: decoded[3],
        versatility: decoded[4],
    })
}

fn personality(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
) -> Option<PersonalityAttributes> {
    let slot = person.checked_add(112)?;
    let ptr = pointer(word(read, slot)?)?;
    let start = ptr.checked_add(32)?;
    let mut before = [0u8; 8];
    let mut after = [0u8; 8];
    if !read(start, &mut before)
        || !read(start, &mut after)
        || before != after
        || word(read, slot)? != ptr
        || !before.iter().all(|&v| (1..=20).contains(&v))
    {
        return None;
    }
    Some(PersonalityAttributes {
        adaptability: before[0],
        ambition: before[1],
        loyalty: before[2],
        pressure: before[3],
        professionalism: before[4],
        sportsmanship: before[5],
        temperament: before[6],
        controversy: before[7],
    })
}

fn birth_date(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    layout: &BiographyLayout,
) -> Option<NaiveDate> {
    let slot = person.checked_add(layout.birth_date_offset)?;
    let mut before = [0; 4];
    let mut after = [0; 4];
    if !read(slot, &mut before) || !read(slot, &mut after) {
        return None;
    }
    crate::stable_date(before, after).ok()
}

fn nation(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    layout: &BiographyLayout,
) -> Option<LinkedObject> {
    let slot = person.checked_add(layout.primary_nation_offset)?;
    let object = pointer(word(read, slot)?)?;
    let value = linked_object(
        read,
        object,
        layout.nation_id_offset,
        layout.nation_name_pointer_offset,
    )?;
    (word(read, slot)? == object).then_some(value)
}

fn decode_season_stat_line(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    ptr: u32,
    stats_vtable: u32,
) -> Option<SeasonStatLine> {
    let ptr = pointer(ptr)?;
    let mut first = [0u8; 0x68];
    let mut second = [0u8; 0x68];
    if !read(ptr, &mut first) || !read(ptr, &mut second) || first != second {
        return None;
    }
    let vt = u32::from_le_bytes(first[0..4].try_into().ok()?);
    if vt != stats_vtable {
        return None;
    }
    let u16_at = |off: usize| u16::from_le_bytes([first[off], first[off + 1]]);
    let penalties_taken = u16_at(0x14);
    let penalties_scored = u16_at(0x16);
    if penalties_scored > penalties_taken {
        return None;
    }
    Some(SeasonStatLine {
        starts: u16_at(0x0C),
        subs: u16_at(0x0E),
        goals: u16_at(0x10),
        goals_conceded: u16_at(0x12),
        penalties_taken,
        penalties_scored,
        assists: u16_at(0x18),
        yellow_cards: u16_at(0x22),
        red_cards: u16_at(0x24),
        player_of_match: u16_at(0x26),
        minutes: u16_at(0x3E),
        rating_sum_x10: u16_at(0x40),
        clean_sheets: u16_at(0x42),
        rated_appearances: u16_at(0x54),
    })
}

fn decode_season_stats(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    base: u32,
    marker: u32,
    kind: CandidateKind,
    competitive_only: bool,
) -> Option<PlayerSeasonStats> {
    let marker_rva = match kind {
        CandidateKind::Player => PLAYER_MARKER_RVA,
        CandidateKind::PlayerStaff => DUAL_MARKER_RVA,
    };
    let image_base = marker.checked_sub(marker_rva)?;
    let info_vt = image_base.checked_add(PLAYER_STATS_INFO_VTABLE_RVA)?;
    let stats_vt = image_base.checked_add(PLAYER_STATS_VTABLE_RVA)?;
    let info_slot = base.checked_add(252)?;
    let info_ptr = pointer(word(read, info_slot)?)?;
    let mut first = [0u8; 0x4C];
    let mut second = [0u8; 0x4C];
    if !read(info_ptr, &mut first) || !read(info_ptr, &mut second) || first != second {
        return None;
    }
    let vt = u32::from_le_bytes(first[0..4].try_into().ok()?);
    if vt != info_vt {
        return None;
    }
    let scope = |read: &mut dyn FnMut(u32, &mut [u8]) -> bool,
                 off: usize|
     -> Option<Option<SeasonStatLine>> {
        let ptr = u32::from_le_bytes(first[off..off + 4].try_into().ok()?);
        if ptr == 0 {
            return Some(None);
        }
        decode_season_stat_line(&mut |a, b| read(a, b), ptr, stats_vt).map(Some)
    };
    let mut stats = PlayerSeasonStats {
        competitive: scope(read, 0x40)?,
        ..PlayerSeasonStats::default()
    };
    if !competitive_only {
        stats.friendlies = scope(read, 0x2C)?;
        stats.league = scope(read, 0x30)?;
        stats.cup = scope(read, 0x34)?;
        stats.continental = scope(read, 0x38)?;
        stats.international = scope(read, 0x3C)?;
    }
    // Revalidate both container slot and all scope pointers after decoding.
    let mut after = [0u8; 0x4C];
    (word(read, info_slot)? == info_ptr && read(info_ptr, &mut after) && after == first)
        .then_some(stats)
}

/// Identity and field stability checks precede projection. In public mode
/// restricted exact ratings, biography and nation never enter the output.
#[cfg(test)]
pub(crate) fn candidate(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    marker: u32,
    kind: CandidateKind,
    profile: &crate::Profile,
    mode: ObservationMode,
) -> Option<CandidatePlayer> {
    candidate_with_anchor(read, person, marker, kind, profile, mode, PlayerFields::ALL)
        .map(|(player, _)| player)
}

pub(crate) fn candidate_with_anchor(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    marker: u32,
    kind: CandidateKind,
    profile: &crate::Profile,
    mode: ObservationMode,
    fields: PlayerFields,
) -> Option<(CandidatePlayer, crate::ObjectAnchor)> {
    candidate_profiled(read, person, marker, kind, profile, mode, (fields, None))
}

pub(crate) fn candidate_profiled(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
    marker: u32,
    kind: CandidateKind,
    profile: &crate::Profile,
    mode: ObservationMode,
    (fields, mut timing): (PlayerFields, Option<&mut crate::ScanTiming>),
) -> Option<(CandidatePlayer, crate::ObjectAnchor)> {
    let layout = match kind {
        CandidateKind::Player => &profile.native_kinds.player,
        CandidateKind::PlayerStaff => &profile.native_kinds.player_staff,
    };
    let person = pointer(person)?;
    let base = pointer(person.checked_sub(layout.person_offset)?)?;
    if word(read, person)? != marker {
        return None;
    }
    let first_name_ptr = pointer(word(read, person.checked_add(92)?)?)?;
    let last_name_ptr = pointer(word(read, person.checked_add(96)?)?)?;
    let before = identity(
        read,
        person,
        timing.as_deref_mut().map(|scan| &mut scan.player_names),
    )?;
    let attr_slot = base.checked_add(228)?;
    let attr = pointer(word(read, attr_slot)?)?;
    let mut first = [0u8; 69];
    let mut second = [0u8; 69];
    let start = attr.checked_add(32)?;
    if !read(start, &mut first) {
        return None;
    }
    let fields = fields.for_mode(mode);
    let club = timed(
        timing
            .as_deref_mut()
            .map(|scan| &mut scan.player_club_links),
        || club_link(read, base, person, kind),
    );
    let season = fields.contains(PlayerFields::SEASON);
    let season_stats = if season || fields.contains(PlayerFields::COMPETITIVE) {
        decode_season_stats(read, base, marker, kind, !season).map(Box::new)
    } else {
        None
    };
    let editor = if fields.has_private_groups() {
        let mut ratings = [0; 49];
        let mut positions = [0; 15];
        if fields.contains(PlayerFields::RATINGS) {
            for (rating, f) in ratings.iter_mut().zip(&profile.attributes) {
                let raw = first[(f.offset - 32) as usize];
                // Candidate scale from the independent reference comparison.
                if raw > 100 {
                    return None;
                }
                *rating = ((raw + 2) / 5).max(1);
            }
            for (position, f) in positions.iter_mut().zip(&profile.positions) {
                *position = first[(f.offset - 32) as usize];
            }
        }
        let (ability, vitals) = if fields.contains(PlayerFields::ABILITY) {
            ability_and_vitals(read, base, person)
        } else {
            (None, None)
        };
        let (dynamic, active_injuries) = if fields.contains(PlayerFields::ABILITY) {
            (
                crate::entities::decode_player_dynamic(read, base),
                crate::entities::decode_player_injuries(read, base),
            )
        } else {
            (None, Vec::new())
        };
        let staff_data = if kind == CandidateKind::PlayerStaff
            && (fields.contains(PlayerFields::ABILITY)
                || fields.contains(PlayerFields::PERSONALITY))
        {
            base.checked_add(352)
                .and_then(|sb| crate::entities::decode_staff_ability_and_ratings(read, sb))
        } else {
            None
        };
        let biography = fields.contains(PlayerFields::BIOGRAPHY);
        let personality_requested = fields.contains(PlayerFields::PERSONALITY);
        let ratings_fingerprint = fields.contains(PlayerFields::RATINGS).then(|| {
            use sha2::{Digest, Sha256};
            let mut hash = Sha256::new();
            for field in &profile.attributes {
                hash.update([first[(field.offset - 32) as usize]]);
            }
            hash.update(positions);
            hash.finalize().into()
        });
        Some(Box::new(EditorValues {
            ratings_fingerprint,
            ratings,
            positions,
            ability,
            hidden: personality_requested
                .then(|| hidden_attributes(&first))
                .flatten(),
            personality: personality_requested
                .then(|| personality(read, person))
                .flatten(),
            vitals,
            dynamic,
            active_injuries,
            staff_data,
            birth_date: biography
                .then(|| birth_date(read, person, &profile.biography))
                .flatten(),
            primary_nation: biography
                .then(|| nation(read, person, &profile.biography))
                .flatten(),
            contracts: fields
                .contains(PlayerFields::CONTRACTS)
                .then(|| observed_contracts(read, base, person, kind))
                .flatten()
                .unwrap_or(ContractObservation::Unavailable),
        }))
    } else {
        None
    };
    if !read(start, &mut second)
        || !profile.attributes.iter().all(|f| {
            let index = (f.offset - 32) as usize;
            first[index] == second[index] && first[index] <= 100
        })
        || !profile.positions.iter().all(|f| {
            let index = (f.offset - 32) as usize;
            first[index] == second[index] && first[index] <= 20
        })
        || (mode == ObservationMode::EditorPreview
            && !HIDDEN_OFFSETS.iter().all(|&offset| {
                let index = (offset - 32) as usize;
                first[index] == second[index] && first[index] <= 100
            }))
        || before != identity(read, person, timing.map(|scan| &mut scan.player_names))?
        || word(read, person.checked_add(92)?)? != first_name_ptr
        || word(read, person.checked_add(96)?)? != last_name_ptr
        || word(read, attr_slot)? != attr
        || word(read, person)? != marker
    {
        return None;
    }
    let anchor = crate::ObjectAnchor {
        person,
        base,
        marker,
        uid: before.uid,
        sid: before.sid,
        attr,
        first_name: first_name_ptr,
        last_name: last_name_ptr,
    };
    Some((
        CandidatePlayer {
            uid: before.uid,
            name: format!("{} {}", before.first, before.last),
            kind,
            club,
            season_stats,
            editor,
        },
        anchor,
    ))
}
