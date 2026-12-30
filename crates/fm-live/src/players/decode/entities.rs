//! Entity and contract decoders for FM2013 live memory (Staff, Human Manager, Stadium, Nation, Competition, Team).
use super::*;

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

pub(super) fn observed_contracts_at(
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

pub(in crate::players) fn observed_contracts(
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
    let (club, team) = match contract_vector_at(read, contract_slot).and_then(|vector| {
        let first = *vector.slots.first()?;
        let fields = contract_fields(read, first)?;
        if fields.person != person {
            return None;
        }
        let team_ptr = pointer(fields.team)?;
        let club = club_from_team(read, team_ptr)?;
        let membership = team_membership_from_team(read, team_ptr);
        (contract_fields(read, first)? == fields).then_some((
            ClubLink {
                club,
                relation: ClubRelation::FirstContractTeam,
            },
            membership,
        ))
    }) {
        Some((c, t)) => (Some(c), t),
        None => (None, None),
    };
    let editor = if mode == ObservationMode::EditorPreview {
        Some(StaffEditorValues {
            birth_date: birth_date(read, person, &profile.biography),
            primary_nation: nation(read, person, &profile.biography),
            contracts: observed_contracts_at(read, contract_slot, person)
                .unwrap_or(ContractObservation::Unavailable),
            personality: personality(read, person),
            staff_data: crate::entities::decode_staff_ability_and_ratings(read, base),
            staff_roles: crate::staff_roles::decode_staff_roles(read, person),
            spoken_languages: Vec::new(),
            relations: Vec::new(),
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
        team,
        world: crate::FootballWorld::Men,
        board_role: crate::StaffBoardRole::FootballStaff,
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
    let mut type_byte = [0u8; 1];
    let team_type = object
        .checked_add(44)
        .and_then(|addr| read(addr, &mut type_byte).then_some(type_byte[0]));
    let mut repeat = [0u8; 36];
    if club_uid == 0 || club_uid > i32::MAX as u32 || !read(object, &mut repeat) || repeat != header
    {
        return None;
    }
    Some((
        ObservedTeam {
            uid,
            club_uid,
            team_type,
            max_age: None,
        },
        club_ptr,
    ))
}
