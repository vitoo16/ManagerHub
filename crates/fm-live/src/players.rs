//! Candidate identification only. No heap address or attribute value leaves this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateKind {
    Player,
    PlayerStaff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidatePlayer {
    uid: u32,
    name: String,
    kind: CandidateKind,
}

impl CandidatePlayer {
    pub fn uid(&self) -> u32 {
        self.uid
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn kind(&self) -> CandidateKind {
        self.kind
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanStop {
    SelectedMappingsExhausted,
    ByteLimit,
    TimeLimit,
    RecordLimit,
    MatchLimit,
    QueryFailed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterObservation {
    pub(crate) players: Vec<CandidatePlayer>,
    pub(crate) attempted_bytes: u64,
    pub(crate) matches: usize,
    pub(crate) rejected: usize,
    pub(crate) duplicate_records: usize,
    pub(crate) read_faults: usize,
    pub(crate) stop: ScanStop,
}

impl RosterObservation {
    pub fn players(&self) -> &[CandidatePlayer] {
        &self.players
    }

    pub fn attempted_bytes(&self) -> u64 {
        self.attempted_bytes
    }

    pub fn matches(&self) -> usize {
        self.matches
    }

    pub fn rejected(&self) -> usize {
        self.rejected
    }

    pub fn duplicate_records(&self) -> usize {
        self.duplicate_records
    }

    pub fn read_faults(&self) -> usize {
        self.read_faults
    }

    pub fn stop(&self) -> ScanStop {
        self.stop
    }
}

#[cfg(any(windows, test))]
mod decode {
    use super::*;
    use serde::Deserialize;

    // Exact-build coordinates corroborated by the prior file-derived RTTI discovery.
    pub(crate) const PLAYER_MARKER_RVA: u32 = 34_118_796;
    pub(crate) const DUAL_MARKER_RVA: u32 = 34_449_828;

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
        pub max_records: usize,
        pub max_matches: usize,
    }

    #[derive(Deserialize)]
    pub(crate) struct Field {
        offset: u32,
    }

    pub(crate) fn valid_layout(
        kinds: &NativeKinds,
        limits: &ScanLimits,
        attributes: &[Field],
        positions: &[Field],
        image_size: u32,
    ) -> bool {
        let unique_offsets = |fields: &[Field], start: u32, end: u32, count: usize| {
            fields.len() == count
                && fields.iter().all(|f| (start..=end).contains(&f.offset))
                && fields
                    .iter()
                    .map(|f| f.offset)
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
            && (1..=10_000).contains(&limits.max_records)
            && (limits.max_records..=20_000).contains(&limits.max_matches)
            && unique_offsets(attributes, 47, 100, 49)
            && unique_offsets(positions, 32, 46, 15)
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
        let mut prefix = [0; 4];
        if !read(header, &mut prefix) || prefix[0] != 1 || !(1..=64).contains(&prefix[1]) {
            return None;
        }
        let mut bytes = [0; 128];
        let len = usize::from(prefix[1]) * 2;
        if !read(header.checked_add(4)?, &mut bytes[..len]) {
            return None;
        }
        let mut repeat = [0; 4];
        if !read(header, &mut repeat) || prefix != repeat {
            return None;
        }
        let units: Vec<_> = bytes[..len]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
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

    fn identity(read: &mut impl FnMut(u32, &mut [u8]) -> bool, person: u32) -> Option<Identity> {
        let uid = word(read, person.checked_add(20)?)?;
        let sid = word(read, person.checked_add(24)?)?;
        if uid == 0 || uid > i32::MAX as u32 || sid > i32::MAX as u32
            || word(read, person.checked_add(28)?)? != uid
        {
            return None;
        }
        Some(Identity {
            uid,
            sid,
            first: name(read, person.checked_add(92)?)?,
            last: name(read, person.checked_add(96)?)?,
        })
    }

    /// Checks the complete object, both identities and the selected public attribute/position
    /// bytes twice. Values are structural corroboration only; no CA/PA or attributes are exported.
    pub(crate) fn candidate(
        read: &mut impl FnMut(u32, &mut [u8]) -> bool,
        person: u32,
        marker: u32,
        kind: CandidateKind,
        layout: &NativeKind,
        attributes: &[Field],
        positions: &[Field],
    ) -> Option<CandidatePlayer> {
        let person = pointer(person)?;
        let base = pointer(person.checked_sub(layout.person_offset)?)?;
        if word(read, person)? != marker {
            return None;
        }
        let before = identity(read, person)?;
        let attr_slot = base.checked_add(228)?;
        let attr = pointer(word(read, attr_slot)?)?;
        let mut first = [0u8; 69];
        let mut second = [0u8; 69];
        let start = attr.checked_add(32)?;
        if !read(start, &mut first) || !read(start, &mut second) {
            return None;
        }
        if !attributes.iter().chain(positions).all(|field| {
            let index = (field.offset - 32) as usize;
            first[index] == second[index] && first[index] <= 100
        }) || before != identity(read, person)?
            || word(read, attr_slot)? != attr
            || word(read, person)? != marker
        {
            return None;
        }
        Some(CandidatePlayer {
            uid: before.uid,
            name: format!("{} {}", before.first, before.last),
            kind,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::collections::BTreeMap;

        fn put(memory: &mut BTreeMap<u32, u8>, address: u32, bytes: &[u8]) {
            for (i, byte) in bytes.iter().enumerate() {
                memory.insert(address + i as u32, *byte);
            }
        }

        fn put_word(memory: &mut BTreeMap<u32, u8>, address: u32, value: u32) {
            put(memory, address, &value.to_le_bytes());
        }

        #[test]
        fn both_kinds_require_stable_positive_identity_and_attributes() {
            let profile = crate::profile().unwrap();
            for (kind, layout) in [
                (CandidateKind::Player, &profile.native_kinds.player),
                (CandidateKind::PlayerStaff, &profile.native_kinds.player_staff),
            ] {
                let mut memory = BTreeMap::new();
                let base = 0x20000;
                let person = base + layout.person_offset;
                let marker = 0x50000;
                for (address, value) in [
                    (person, marker),
                    (person + 20, 42),
                    (person + 24, 0),
                    (person + 28, 42),
                    (person + 92, 0x30000),
                    (person + 96, 0x31000),
                    (0x30000 + 40, 0x32000),
                    (0x31000 + 40, 0x33000),
                    (base + 228, 0x40000),
                ] {
                    put_word(&mut memory, address, value);
                }
                put(&mut memory, 0x32000, &[1, 1, 0, 0, b'A', 0]);
                put(&mut memory, 0x33000, &[1, 1, 0, 0, b'B', 0]);
                put(&mut memory, 0x40000 + 32, &[0; 69]);
                let observe = |memory: &BTreeMap<u32, u8>, change_attributes: bool| {
                    let mut attr_reads = 0;
                    candidate(
                        &mut |address, out| {
                            for (i, byte) in out.iter_mut().enumerate() {
                                let Some(value) = memory.get(&(address + i as u32)) else {
                                    return false;
                                };
                                *byte = *value;
                            }
                            if address == 0x40000 + 32 {
                                attr_reads += 1;
                                if change_attributes && attr_reads == 2 {
                                    out[22] = 1;
                                }
                            }
                            true
                        },
                        person,
                        marker,
                        kind,
                        layout,
                        &profile.attributes,
                        &profile.positions,
                    )
                };
                let result = observe(&memory, false).unwrap();
                assert_eq!((result.uid(), result.name(), result.kind()), (42, "A B", kind));
                assert!(observe(&memory, true).is_none());
                put(&mut memory, 0x40000 + 54, &[127]);
                assert!(observe(&memory, false).is_none());
                put(&mut memory, 0x40000 + 54, &[100]);
                put_word(&mut memory, person + 28, 43);
                assert!(observe(&memory, false).is_none());
            }
        }

        #[test]
        fn bad_pointers_are_rejected() {
            for address in [0, 0xffff, 0x10001, u32::MAX] {
                assert!(pointer(address).is_none());
            }
        }
    }
}

#[cfg(any(windows, test))]
pub(crate) use decode::*;
