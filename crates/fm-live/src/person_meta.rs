//! Verified FM2013 (`13.3.3f359652`) live read-only decoders for:
//! - Active player bans / suspensions (`*(base + 236) -> *(inj_box + 40)`)
//! - Spoken languages & fluency (`person + 188`)
//! - Person relations (favoured/disliked personnel & clubs, rivals, second nationalities,
//!   homegrown/trained status via `*(person + 116)`).
//!
//! Every reader uses checked 32-bit pointer arithmetic and double-read stability checks,
//! failing closed on torn reads or out-of-range pointers. Zero `unsafe` code.

#[cfg(any(windows, test))]
use crate::players::{header_name, person_full_name, pointer, word};

/// Maximum spoken languages decoded per person (bounded memory guard).
#[cfg(any(windows, test))]
const MAX_SPOKEN_LANGUAGES: u32 = 16;
/// Maximum raw relation entries inspected per person.
#[cfg(any(windows, test))]
const MAX_RELATIONS: u32 = 64;
/// Maximum active ban entries decoded per player.
#[cfg(any(windows, test))]
const MAX_ACTIVE_BANS: u32 = 32;

/// Native offset of the spoken languages `std::vector<LanguageSpoken*>` inside `PERSON`.
#[cfg(any(windows, test))]
pub(crate) const PERSON_LANGUAGES_OFFSET: u32 = 188;
/// Native offset of the `Relations` container pointer inside `PERSON`.
#[cfg(any(windows, test))]
pub(crate) const PERSON_RELATIONS_PTR_OFFSET: u32 = 116;
/// Native offset of the bans `std::vector<PlayerBan*>` inside the player injury container.
#[cfg(any(windows, test))]
pub(crate) const INJURY_BOX_BANS_OFFSET: u32 = 40;

/// One spoken language decoded from `person + 188`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpokenLanguage {
    /// Zero-based index inside the person's native language vector.
    pub index: u8,
    /// Native FM2013 language UID (`*(lang + 20)`).
    pub language_id: u32,
    /// Human-readable language name (`*(lang + 32)`).
    pub name: String,
    /// Native fluency byte (`*(lang_spoken + 4)`, `1..=10` in FM2013: 10 = Fluent, 1–9 = Basic).
    pub fluency: u8,
}

impl SpokenLanguage {
    pub const fn is_fluent(&self) -> bool {
        self.fluency >= 10
    }
}

/// High-level semantic category of a FM2013 `PERSON` relation entry (`entry + 6` / `entry + 7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RelationKind {
    FavouredPersonnel,
    DislikedPersonnel,
    FavouredClub,
    DislikedClub,
    RivalClub,
    SecondNationality,
    TrainedAtClub,
    TrainedInNation,
    RetiredInternational,
    Other(u8),
}

impl RelationKind {
    /// Whether this relation represents a personal affinity/rivalry that carries a `1..=100`
    /// editable strength byte at `entry + 7`.
    pub const fn has_strength_score(self) -> bool {
        matches!(
            self,
            Self::FavouredPersonnel
                | Self::DislikedPersonnel
                | Self::FavouredClub
                | Self::DislikedClub
                | Self::RivalClub
        )
    }

    pub const fn is_positive(self) -> bool {
        matches!(
            self,
            Self::FavouredPersonnel
                | Self::FavouredClub
                | Self::SecondNationality
                | Self::TrainedAtClub
                | Self::TrainedInNation
        )
    }

    pub const fn is_negative(self) -> bool {
        matches!(
            self,
            Self::DislikedPersonnel | Self::DislikedClub | Self::RivalClub
        )
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::FavouredPersonnel => "Favoured Personnel",
            Self::DislikedPersonnel => "Disliked Personnel",
            Self::FavouredClub => "Favoured Club",
            Self::DislikedClub => "Disliked Club",
            Self::RivalClub => "Rival Club",
            Self::SecondNationality => "Second Nationality",
            Self::TrainedAtClub => "Trained at Club",
            Self::TrainedInNation => "Trained in Nation",
            Self::RetiredInternational => "Retired (Intl)",
            Self::Other(_) => "Relation",
        }
    }

    pub const fn label_vi(self) -> &'static str {
        match self {
            Self::FavouredPersonnel => "Người yêu thích",
            Self::DislikedPersonnel => "Người không ưa",
            Self::FavouredClub => "CLB yêu thích",
            Self::DislikedClub => "CLB không ưa",
            Self::RivalClub => "CLB kình địch",
            Self::SecondNationality => "Quốc tịch thứ 2",
            Self::TrainedAtClub => "Đào tạo tại CLB",
            Self::TrainedInNation => "Đào tạo tại QG",
            Self::RetiredInternational => "Giã từ ĐTQG",
            Self::Other(_) => "Quan hệ",
        }
    }
}

/// Target entity family referenced by a FM2013 `Relation` (`entry + 4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RelationObjectKind {
    Club,
    Nation,
    Person,
    Team,
    Other(u8),
}

/// One decoded human-meaningful relation entry from `*(person + 116)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonRelation {
    /// Exact zero-based slot index inside the native 12-byte relation vector (for safe CAS writes).
    pub raw_index: u8,
    pub kind: RelationKind,
    pub target_kind: RelationObjectKind,
    /// Native UID of the referenced Club, Nation, or Person (when resolved safely).
    pub target_uid: Option<u32>,
    /// Human-readable name of the referenced Club, Nation, or Person.
    pub target_name: String,
    /// Native strength / sub-value byte (`entry + 7`, `1..=100` for affinities/rivalries).
    pub value: u8,
}

/// Combined lazy person metadata (spoken languages & human-meaningful relations).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonMeta {
    pub spoken_languages: Vec<SpokenLanguage>,
    pub relations: Vec<PersonRelation>,
}

/// One active suspension/ban entry observed in `*(base + 236) -> *(inj_box + 40)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveBan {
    /// Zero-based index inside the native ban pointer vector.
    pub index: u8,
    /// Competition name if a competition pointer was resolved, otherwise `None`.
    pub competition_name: Option<String>,
    /// Remaining banned matches if observed in a valid range (`1..=99`), otherwise `None`.
    pub matches_remaining: Option<u16>,
    /// Raw ban flags/type byte for diagnostics.
    pub ban_type: u8,
}

#[cfg(any(windows, test))]
fn classify_relation(info_type: u8) -> Option<RelationKind> {
    match info_type {
        1 => Some(RelationKind::FavouredPersonnel),
        2 => Some(RelationKind::DislikedPersonnel),
        3 => Some(RelationKind::FavouredClub),
        4 => Some(RelationKind::DislikedClub),
        5 => Some(RelationKind::RivalClub),
        9 => Some(RelationKind::SecondNationality),
        10 => Some(RelationKind::RetiredInternational),
        70 => Some(RelationKind::TrainedInNation),
        72 => Some(RelationKind::TrainedAtClub),
        _ => None, // Omit internal competition registration / games-played bookkeeping rows.
    }
}

#[cfg(any(windows, test))]
fn resolve_object_name_and_uid(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    target_ptr: u32,
    obj_type: RelationObjectKind,
) -> Option<(Option<u32>, String)> {
    let target = pointer(target_ptr)?;
    match obj_type {
        RelationObjectKind::Club | RelationObjectKind::Nation => {
            let uid = word(read, target.checked_add(20)?)?;
            let header = pointer(word(read, target.checked_add(32)?)?)?;
            let name = header_name(read, header, 128)?;
            if uid == 0
                || uid > i32::MAX as u32
                || word(read, target.checked_add(20)?)? != uid
                || word(read, target.checked_add(32)?)? != header
            {
                return None;
            }
            Some((Some(uid), name))
        }
        RelationObjectKind::Team => {
            let club = pointer(word(read, target.checked_add(32)?)?)?;
            resolve_object_name_and_uid(read, club, RelationObjectKind::Club)
        }
        RelationObjectKind::Person => {
            let uid = word(read, target.checked_add(20)?)?;
            let uid2 = word(read, target.checked_add(28)?)?;
            if uid == 0 || uid > i32::MAX as u32 || uid != uid2 {
                return None;
            }
            let full = person_full_name(read, target)?;
            if word(read, target.checked_add(20)?)? != uid {
                return None;
            }
            Some((Some(uid), full))
        }
        RelationObjectKind::Other(_) => None,
    }
}

/// Decodes spoken languages and fluency (`1..=20`) from `person + 188`.
/// Uses double-read stability on every slot and vector header; fails closed to empty Vec.
#[cfg(any(windows, test))]
pub(crate) fn decode_spoken_languages(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
) -> Vec<SpokenLanguage> {
    let Some(slot) = person.checked_add(PERSON_LANGUAGES_OFFSET) else {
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
    if bytes == 0 || !bytes.is_multiple_of(4) || bytes / 4 > MAX_SPOKEN_LANGUAGES {
        return Vec::new();
    }
    let count = bytes / 4;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let Some(entry_ptr) = begin
            .checked_add(i * 4)
            .and_then(|s| word(read, s))
            .and_then(pointer)
        else {
            continue;
        };
        let mut r1 = [0u8; 8];
        let mut r2 = [0u8; 8];
        if !read(entry_ptr, &mut r1) || !read(entry_ptr, &mut r2) || r1 != r2 {
            continue;
        }
        let lang_ptr = u32::from_le_bytes([r1[0], r1[1], r1[2], r1[3]]);
        let fluency = r1[4];
        if fluency > 20 {
            continue;
        }
        let Some(lang) = pointer(lang_ptr) else {
            continue;
        };
        let Some(language_id) = lang.checked_add(20).and_then(|a| word(read, a)) else {
            continue;
        };
        let Some(name_hdr) = lang
            .checked_add(32)
            .and_then(|a| word(read, a))
            .and_then(pointer)
        else {
            continue;
        };
        let Some(name) = header_name(read, name_hdr, 64) else {
            continue;
        };
        out.push(SpokenLanguage {
            index: i as u8,
            language_id,
            name,
            fluency,
        });
    }
    if word(read, slot) != Some(begin)
        || slot.checked_add(4).and_then(|s| word(read, s)) != Some(end)
    {
        return Vec::new();
    }
    out
}

/// Decodes human-meaningful `PERSON` relations from `*(person + 116)`.
/// Omits internal competition registration / games-played bookkeeping rows.
#[cfg(any(windows, test))]
pub(crate) fn decode_person_relations(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    person: u32,
) -> Vec<PersonRelation> {
    let Some(ptr_slot) = person.checked_add(PERSON_RELATIONS_PTR_OFFSET) else {
        return Vec::new();
    };
    let Some(rel_box) = word(read, ptr_slot).and_then(pointer) else {
        return Vec::new();
    };
    let Some(begin) = word(read, rel_box).and_then(pointer) else {
        return Vec::new();
    };
    let Some(end) = rel_box
        .checked_add(4)
        .and_then(|s| word(read, s))
        .and_then(pointer)
    else {
        return Vec::new();
    };
    let Some(bytes) = end.checked_sub(begin) else {
        return Vec::new();
    };
    if bytes == 0 || !bytes.is_multiple_of(12) || bytes / 12 > MAX_RELATIONS {
        return Vec::new();
    }
    let count = bytes / 12;
    let mut out = Vec::new();
    for i in 0..count {
        let Some(entry_addr) = begin.checked_add(i * 12) else {
            continue;
        };
        let mut r1 = [0u8; 12];
        let mut r2 = [0u8; 12];
        if !read(entry_addr, &mut r1) || !read(entry_addr, &mut r2) || r1 != r2 {
            continue;
        }
        let Some(kind) = classify_relation(r1[6]) else {
            continue;
        };
        let target_ptr = u32::from_le_bytes([r1[0], r1[1], r1[2], r1[3]]);
        let target_kind = match r1[4] {
            1 | 4 => RelationObjectKind::Club,
            2 => RelationObjectKind::Nation,
            3 => RelationObjectKind::Person,
            5 => RelationObjectKind::Team,
            other => RelationObjectKind::Other(other),
        };
        let value = r1[7];
        if kind.has_strength_score() && value > 100 {
            continue;
        }
        let (target_uid, target_name) =
            match resolve_object_name_and_uid(read, target_ptr, target_kind) {
                Some(resolved) => resolved,
                None if kind == RelationKind::RetiredInternational => {
                    (None, "International Football".to_owned())
                }
                None => continue,
            };
        out.push(PersonRelation {
            raw_index: i as u8,
            kind,
            target_kind,
            target_uid,
            target_name,
            value,
        });
    }
    if word(read, ptr_slot) != Some(rel_box)
        || word(read, rel_box) != Some(begin)
        || rel_box.checked_add(4).and_then(|s| word(read, s)) != Some(end)
    {
        return Vec::new();
    }
    out
}

/// Decodes active player bans from `*(base + 236) -> *(inj_box + 40)`.
#[cfg(any(windows, test))]
pub(crate) fn decode_player_bans(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    base: u32,
) -> Vec<ActiveBan> {
    let Some(inj_ptr) = base
        .checked_add(236)
        .and_then(|slot| word(read, slot))
        .and_then(pointer)
    else {
        return Vec::new();
    };
    let Some(ban_slot) = inj_ptr.checked_add(INJURY_BOX_BANS_OFFSET) else {
        return Vec::new();
    };
    let Some(begin) = word(read, ban_slot).and_then(pointer) else {
        return Vec::new();
    };
    let Some(end) = ban_slot
        .checked_add(4)
        .and_then(|s| word(read, s))
        .and_then(pointer)
    else {
        return Vec::new();
    };
    let Some(bytes) = end.checked_sub(begin) else {
        return Vec::new();
    };
    if bytes == 0 || !bytes.is_multiple_of(4) || bytes / 4 > MAX_ACTIVE_BANS {
        return Vec::new();
    }
    let count = bytes / 4;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let Some(ban_ptr) = begin
            .checked_add(i * 4)
            .and_then(|s| word(read, s))
            .and_then(pointer)
        else {
            continue;
        };
        let mut r1 = [0u8; 24];
        let mut r2 = [0u8; 24];
        if !read(ban_ptr, &mut r1) || !read(ban_ptr, &mut r2) || r1 != r2 {
            continue;
        }
        // Attempt to read competition/context name if a pointer sits at +0 or +4 or +8.
        let mut competition_name = None;
        for off in [0usize, 4, 8] {
            let cand = u32::from_le_bytes([r1[off], r1[off + 1], r1[off + 2], r1[off + 3]]);
            if let Some(p) = pointer(cand)
                && let Some(hdr) = p
                    .checked_add(32)
                    .and_then(|a| word(read, a))
                    .and_then(pointer)
                && let Some(name) = header_name(read, hdr, 96)
            {
                competition_name = Some(name);
                break;
            }
        }
        let matches_remaining = (1..=99)
            .contains(&u16::from(r1[12]))
            .then(|| u16::from(r1[12]));
        out.push(ActiveBan {
            index: i as u8,
            competition_name,
            matches_remaining,
            ban_type: r1[13],
        });
    }
    if word(read, ban_slot) != Some(begin)
        || ban_slot.checked_add(4).and_then(|s| word(read, s)) != Some(end)
    {
        return Vec::new();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{
        PersonRelation, RelationKind, RelationObjectKind, SpokenLanguage, decode_person_relations,
        decode_spoken_languages,
    };
    use std::collections::BTreeMap;

    struct FakeMem(BTreeMap<u32, Vec<u8>>);

    impl FakeMem {
        fn new() -> Self {
            Self(BTreeMap::new())
        }
        fn put(&mut self, addr: u32, bytes: &[u8]) {
            self.0.insert(addr, bytes.to_vec());
        }
        fn put_u32(&mut self, addr: u32, v: u32) {
            self.put(addr, &v.to_le_bytes());
        }
        fn put_si_str(&mut self, header_addr: u32, s: &str) {
            let units: Vec<u16> = s.encode_utf16().collect();
            let mut buf = vec![1u8, units.len() as u8, 0, 0];
            for u in units {
                buf.extend_from_slice(&u.to_le_bytes());
            }
            self.put(header_addr, &buf);
        }
        fn read(&self, addr: u32, out: &mut [u8]) -> bool {
            for (&base, data) in &self.0 {
                if addr >= base {
                    let off = (addr - base) as usize;
                    if off + out.len() <= data.len() {
                        out.copy_from_slice(&data[off..off + out.len()]);
                        return true;
                    }
                }
            }
            false
        }
    }

    #[test]
    fn decodes_spoken_languages_and_person_relations_cleanly() {
        let mut mem = FakeMem::new();
        let person = 0x0010_0000;

        // Spoken Languages: person + 188 -> [begin, end]
        let lang_vec = 0x0011_0000;
        let ls0 = 0x0011_1000;
        let lang_en = 0x0011_2000u32;
        let lang_en_hdr = 0x0011_3000;
        mem.put_u32(person + 188, lang_vec);
        mem.put_u32(person + 192, lang_vec + 4);
        mem.put_u32(lang_vec, ls0);
        let mut ls_bytes = [0u8; 8];
        ls_bytes[0..4].copy_from_slice(&lang_en.to_le_bytes());
        ls_bytes[4] = 10; // Fluent
        mem.put(ls0, &ls_bytes);
        mem.put_u32(lang_en + 20, 1000013);
        mem.put_u32(lang_en + 32, lang_en_hdr);
        mem.put_si_str(lang_en_hdr, "English");

        let langs = decode_spoken_languages(&mut |a, b| mem.read(a, b), person);
        assert_eq!(
            langs,
            vec![SpokenLanguage {
                index: 0,
                language_id: 1000013,
                name: "English".into(),
                fluency: 10,
            }]
        );
        assert!(langs[0].is_fluent());

        // Relations: *(person + 116) -> rel_box -> [begin, end] (12-byte inline entries)
        let rel_box = 0x0012_0000;
        let rel_buf = 0x0012_1000;
        let club = 0x0012_2000u32;
        let club_hdr = 0x0012_3000;
        mem.put_u32(person + 116, rel_box);
        mem.put_u32(rel_box, rel_buf);
        mem.put_u32(rel_box + 4, rel_buf + 24); // 2 entries
        let mut e0 = [0u8; 12];
        e0[0..4].copy_from_slice(&club.to_le_bytes());
        e0[4] = 1; // Club
        e0[6] = 3; // LikesClub
        e0[7] = 85; // strength 85/100
        let mut e1 = [0u8; 12];
        e1[4] = 1;
        e1[6] = 25; // CompetitionRegistration -> should be filtered out
        let mut buf = Vec::new();
        buf.extend_from_slice(&e0);
        buf.extend_from_slice(&e1);
        mem.put(rel_buf, &buf);
        mem.put_u32(club + 20, 732);
        mem.put_u32(club + 32, club_hdr);
        mem.put_si_str(club_hdr, "Watford");

        let rels = decode_person_relations(&mut |a, b| mem.read(a, b), person);
        assert_eq!(
            rels,
            vec![PersonRelation {
                raw_index: 0,
                kind: RelationKind::FavouredClub,
                target_kind: RelationObjectKind::Club,
                target_uid: Some(732),
                target_name: "Watford".into(),
                value: 85,
            }]
        );
    }
}
