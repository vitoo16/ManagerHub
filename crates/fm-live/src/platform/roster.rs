//! Bounded candidate scan of the selected FM process. Never opens another handle.
use super::region_cache::RegionCache;
use super::*;
use crate::players::{
    self, COMP_DECORATED_NAME, COMP_MARKER_RVA, DUAL_MARKER_RVA, HUMAN_DECORATED_NAME,
    HUMAN_MARKER_RVA, HUMAN_PERSON_OFFSET, NATION_DECORATED_NAME, NATION_MARKER_RVA,
    PLAYER_MARKER_RVA, STADIUM_DECORATED_NAME, STADIUM_MARKER_RVA, STAFF_DECORATED_NAME,
    STAFF_MARKER_RVA, STAFF_PERSON_OFFSET, TEAM_DECORATED_NAME, TEAM_MARKER_RVA,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};
use windows_sys::Win32::System::Memory::MEM_PRIVATE;

// Stay at 64 KiB so Windows `ReadProcessMemory` stays on the fast `MiDoPoolCopy` path
// (larger buffers such as 1 MiB trigger `MiDoMappedCopy` + cross-core TLB shootdowns).
const CHUNK: usize = 64 * 1024;
const END: u64 = 1u64 << 32;
const MAX_HUMAN_RECORDS: usize = 64;
const MAX_STAFF_RECORDS: usize = 16_384;
const MAX_STADIUM_RECORDS: usize = 32_768;
const MAX_NATION_RECORDS: usize = 1_024;
const MAX_COMP_RECORDS: usize = 8_192;
const MAX_TEAM_RECORDS: usize = 131_072;
// Live identity storage is independent of the historical export format.
const MAX_PLAYER_IDENTITIES: usize = 160_000;
const MAX_DUAL_IDENTITIES: usize = 16_384;

fn in_image(
    process: &OwnedHandle,
    base: usize,
    image_size: u32,
    address: u32,
    bytes: &mut [u8],
    executable: bool,
) -> bool {
    let address = address as usize;
    if address < base
        || address
            .checked_add(bytes.len())
            .is_none_or(|end| end > base + image_size as usize)
    {
        return false;
    }
    let Some(region) = query_region(process, address) else {
        return false;
    };
    if region.Type != MEM_IMAGE
        || region.AllocationBase as usize != base
        || (executable
            && !matches!(
                region.Protect,
                PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY
            ))
    {
        return false;
    }
    read_in_region(process, address, bytes, &region)
}

/// Validate the rebased marker's x86 RTTI locator and type name in the mapped
/// game image. This is a narrow structural check, not full image authentication.
fn verified_marker(
    process: &OwnedHandle,
    base: usize,
    size: u32,
    rva: u32,
    subobject_offset: u32,
    ctor_disp: u32,
    decorated_name: &str,
) -> Option<u32> {
    let marker = u32::try_from(base.checked_add(rva as usize)?).ok()?;
    let mut read = |address, bytes: &mut [u8]| in_image(process, base, size, address, bytes, false);
    let locator = players::pointer(players::word(&mut read, marker.checked_sub(4)?)?)?;
    if players::word(&mut read, locator)? != 0
        || players::word(&mut read, locator.checked_add(4)?)? != subobject_offset
        || players::word(&mut read, locator.checked_add(8)?)? != ctor_disp
    {
        return None;
    }
    let descriptor = players::pointer(players::word(&mut read, locator.checked_add(12)?)?)?;
    let hierarchy = players::pointer(players::word(&mut read, locator.checked_add(16)?)?)?;
    let mut header = [0; 16];
    if !read(hierarchy, &mut header) {
        return None;
    }
    let len = decorated_name.len() + 1;
    let mut name = [0; 64];
    if len > name.len()
        || !read(descriptor.checked_add(8)?, &mut name[..len])
        || &name[..len - 1] != decorated_name.as_bytes()
        || name[len - 1] != 0
    {
        return None;
    }
    for offset in [0, 4, 8] {
        let function = players::word(&mut read, marker.checked_add(offset)?)?;
        if !in_image(process, base, size, function, &mut [0], true) {
            return None;
        }
    }
    Some(marker)
}

struct Stage<'a>(&'a mut Duration, Instant);

impl Drop for Stage<'_> {
    fn drop(&mut self) {
        *self.0 += self.1.elapsed();
    }
}

pub(super) fn scan(
    process: &OwnedHandle,
    base: usize,
    profile: &Profile,
    mode: ObservationMode,
    cancel: &AtomicBool,
) -> Result<
    (
        RosterObservation,
        Vec<ObjectAnchor>,
        crate::entities::EntityAnchors,
        ScanTiming,
    ),
    LiveError,
> {
    let markers_started = Instant::now();
    let types = [
        (
            CandidateKind::Player,
            &profile.native_kinds.player,
            PLAYER_MARKER_RVA,
        ),
        (
            CandidateKind::PlayerStaff,
            &profile.native_kinds.player_staff,
            DUAL_MARKER_RVA,
        ),
    ];
    let mut markers = [0; 2];
    for (i, (_, layout, rva)) in types.iter().enumerate() {
        check_cancel(cancel)?;
        markers[i] = verified_marker(
            process,
            base,
            profile.game_date.image_size,
            *rva,
            layout.person_offset,
            4,
            &layout.decorated_name,
        )
        .ok_or(LiveError::MemoryUnavailable)?;
    }
    check_cancel(cancel)?;
    let human_marker = verified_marker(
        process,
        base,
        profile.game_date.image_size,
        HUMAN_MARKER_RVA,
        HUMAN_PERSON_OFFSET,
        4,
        HUMAN_DECORATED_NAME,
    );
    check_cancel(cancel)?;
    let staff_marker = verified_marker(
        process,
        base,
        profile.game_date.image_size,
        STAFF_MARKER_RVA,
        STAFF_PERSON_OFFSET,
        4,
        STAFF_DECORATED_NAME,
    );
    check_cancel(cancel)?;
    let stadium_marker = verified_marker(
        process,
        base,
        profile.game_date.image_size,
        STADIUM_MARKER_RVA,
        0,
        0,
        STADIUM_DECORATED_NAME,
    );
    check_cancel(cancel)?;
    let nation_marker = verified_marker(
        process,
        base,
        profile.game_date.image_size,
        NATION_MARKER_RVA,
        0,
        0,
        NATION_DECORATED_NAME,
    );
    check_cancel(cancel)?;
    let comp_marker = verified_marker(
        process,
        base,
        profile.game_date.image_size,
        COMP_MARKER_RVA,
        0,
        0,
        COMP_DECORATED_NAME,
    );
    check_cancel(cancel)?;
    let team_marker = verified_marker(
        process,
        base,
        profile.game_date.image_size,
        TEAM_MARKER_RVA,
        0,
        0,
        TEAM_DECORATED_NAME,
    );

    let limits = &profile.limits;
    let started = Instant::now();
    let mut timing = ScanTiming {
        markers: markers_started.elapsed(),
        ..Default::default()
    };
    // Allow up to 45 s safety ceiling when FM2013 pages were trimmed to Windows pagefile;
    // still instantly cancellable every chunk via `cancel`.
    let duration = Duration::from_millis(limits.max_duration_ms.max(45_000));
    let mut result = RosterObservation {
        players: std::sync::Arc::default(),
        projection: None,
        human_managers: Vec::new(),
        standalone_staff: Vec::new(),
        stadiums: Vec::new(),
        nations: Vec::new(),
        competitions: Vec::new(),
        teams: Vec::new(),
        clubs: ClubIndex::default(),
        diagnostics: GraphDiagnostics::default(),
        mode,
        attributes: if mode == ObservationMode::EditorPreview {
            profile.attributes.clone()
        } else {
            Vec::new()
        },
        positions: if mode == ObservationMode::EditorPreview {
            profile.positions.clone()
        } else {
            Vec::new()
        },
        attempted_bytes: 0,
        matches: 0,
        rejected: 0,
        duplicate_records: 0,
        read_faults: 0,
        stop: ScanStop::SelectedMappingsExhausted,
    };
    result.diagnostics.standalone_staff.marker_unavailable = staff_marker.is_none();
    result.diagnostics.stadium.marker_unavailable = stadium_marker.is_none();
    result.diagnostics.nation.marker_unavailable = nation_marker.is_none();
    result.diagnostics.competition.marker_unavailable = comp_marker.is_none();
    result.diagnostics.team.marker_unavailable = team_marker.is_none();
    let mut records = BTreeMap::new();
    let mut duplicates = BTreeSet::new();
    let mut human_records = BTreeMap::new();
    let mut human_duplicates = BTreeSet::new();
    let mut staff_records = BTreeMap::new();
    let mut staff_duplicates = BTreeSet::new();
    let mut stadium_records = BTreeMap::new();
    let mut stadium_duplicates = BTreeSet::new();
    let mut nation_records = BTreeMap::new();
    let mut nation_duplicates = BTreeSet::new();
    let mut comp_records = BTreeMap::new();
    let mut comp_duplicates = BTreeSet::new();
    let mut team_records = BTreeMap::new();
    let mut team_duplicates = BTreeSet::new();
    let mut club_details = BTreeMap::new();
    let mut club_ptrs_seen = BTreeSet::new();
    let mut entity_anchors = crate::entities::EntityAnchors::default();
    let mut region_cache = RegionCache::new();
    let mut buffer = vec![0; CHUNK];
    let mut cursor = 0x10000u64;
    let mut discovered_per_kind = [0; 2];
    let marker_min = base as u32;
    let marker_end = marker_min.saturating_add(profile.game_date.image_size);
    let known_markers: Vec<_> = [
        Some(markers[0]),
        Some(markers[1]),
        human_marker,
        staff_marker,
        stadium_marker,
        nation_marker,
        comp_marker,
        team_marker,
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut pending = Vec::with_capacity(1024);

    'regions: while cursor < END {
        check_cancel(cancel)?;
        if started.elapsed() >= duration {
            result.stop = ScanStop::TimeLimit;
            break;
        }
        if result.attempted_bytes >= limits.max_bytes {
            result.stop = ScanStop::ByteLimit;
            break;
        }
        let region = {
            let _stage = Stage(&mut timing.region_discovery, Instant::now());
            query_region(process, cursor as usize)
        };
        let Some(region) = region else {
            // A failed query is not evidence of exhausted mappings.
            result.stop = ScanStop::QueryFailed;
            break;
        };
        let region_start = region.BaseAddress as u64;
        let region_end = region_start
            .saturating_add(region.RegionSize as u64)
            .min(END);
        if region_start > cursor || region_end <= cursor {
            result.stop = ScanStop::QueryFailed;
            break;
        }
        if region.State != MEM_COMMIT
            || region.Type != MEM_PRIVATE
            || region.Protect != PAGE_READWRITE
        {
            cursor = region_end;
            continue;
        }
        // Scan only aligned x86 pointer slots. Windows region boundaries are page
        // aligned, so 64 KiB chunks cannot split a candidate marker.
        cursor = (cursor + 3) & !3;
        while cursor + 4 <= region_end {
            check_cancel(cancel)?;
            if started.elapsed() >= duration {
                result.stop = ScanStop::TimeLimit;
                break 'regions;
            }
            let len = (region_end - cursor)
                .min(CHUNK as u64)
                .min(limits.max_bytes - result.attempted_bytes) as usize
                & !3;
            if len < 4 {
                result.stop = ScanStop::ByteLimit;
                break 'regions;
            }
            result.attempted_bytes += len as u64;
            // The region may have been remapped while processing a previous chunk.
            let fresh = {
                let _stage = Stage(&mut timing.region_discovery, Instant::now());
                query_region(process, cursor as usize)
            };
            let read_started = Instant::now();
            let readable = fresh.as_ref().is_some_and(|current| {
                current.State == MEM_COMMIT
                    && current.Type == MEM_PRIVATE
                    && current.Protect == PAGE_READWRITE
                    && read_in_region(process, cursor as usize, &mut buffer[..len], current)
            });
            timing.mapping_reads += read_started.elapsed();
            if !readable {
                result.read_faults += 1;
                cursor += len as u64;
                continue;
            }
            // Gather possible objects from the local mapping buffer first. Only
            // this bounded set triggers reads to validate identities and links.
            let search_started = Instant::now();
            pending.clear();
            pending.extend(
                buffer[..len]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .enumerate()
                    .filter_map(|(index, bytes)| {
                        let value = u32::from_le_bytes(*bytes);
                        ((marker_min..marker_end).contains(&value)
                            && known_markers.contains(&value))
                        .then_some((index, value))
                    }),
            );
            timing.marker_search += search_started.elapsed();
            let chunk_start = cursor as usize;
            let chunk_slice = &buffer[..len];
            for &(index, value) in &pending {
                if human_marker == Some(value) {
                    let _stage = Stage(&mut timing.other_families, Instant::now());
                    if human_records.len() >= MAX_HUMAN_RECORDS {
                        continue;
                    }
                    check_cancel(cancel)?;
                    if started.elapsed() >= duration {
                        result.stop = ScanStop::TimeLimit;
                        break 'regions;
                    }
                    let person = (cursor + index as u64 * 4) as u32;
                    if let Some(human) = players::human_manager(
                        &mut |address, bytes| {
                            if cancel.load(Ordering::Acquire) || started.elapsed() >= duration {
                                return false;
                            }
                            region_cache.read_scan_cached(
                                process,
                                chunk_start,
                                chunk_slice,
                                address as usize,
                                bytes,
                            )
                        },
                        person,
                        value,
                        profile,
                        mode,
                    ) {
                        let uid = human.uid();
                        if !human_duplicates.contains(&uid) {
                            if human_records.remove(&uid).is_some() {
                                human_duplicates.insert(uid);
                                entity_anchors.staff.remove(&uid);
                            } else {
                                human_records.insert(uid, human);
                                if let Some(staff_base) = person.checked_sub(HUMAN_PERSON_OFFSET) {
                                    entity_anchors.staff.insert(
                                        uid,
                                        crate::entities::StaffAnchor {
                                            person,
                                            staff_base,
                                            marker: value,
                                            uid,
                                        },
                                    );
                                }
                            }
                        }
                    }
                    continue;
                }
                if staff_marker == Some(value) {
                    let _stage = Stage(&mut timing.other_families, Instant::now());
                    result.diagnostics.standalone_staff.encountered += 1;
                    if staff_records.len() >= MAX_STAFF_RECORDS {
                        result.diagnostics.standalone_staff.limit_reached = true;
                        continue;
                    }
                    check_cancel(cancel)?;
                    if started.elapsed() >= duration {
                        result.stop = ScanStop::TimeLimit;
                        break 'regions;
                    }
                    let person = (cursor + index as u64 * 4) as u32;
                    if let Some(staff) = players::standalone_staff(
                        &mut |address, bytes| {
                            if cancel.load(Ordering::Acquire) || started.elapsed() >= duration {
                                return false;
                            }
                            region_cache.read_scan_cached(
                                process,
                                chunk_start,
                                chunk_slice,
                                address as usize,
                                bytes,
                            )
                        },
                        person,
                        value,
                        profile,
                        mode,
                    ) {
                        let uid = staff.uid();
                        if staff_duplicates.contains(&uid) {
                            result.diagnostics.standalone_staff.duplicates += 1;
                        } else if staff_records.remove(&uid).is_some() {
                            staff_duplicates.insert(uid);
                            entity_anchors.staff.remove(&uid);
                            result.diagnostics.standalone_staff.duplicates += 2;
                        } else {
                            staff_records.insert(uid, staff);
                            if let Some(staff_base) = person.checked_sub(STAFF_PERSON_OFFSET) {
                                entity_anchors.staff.insert(
                                    uid,
                                    crate::entities::StaffAnchor {
                                        person,
                                        staff_base,
                                        marker: value,
                                        uid,
                                    },
                                );
                            }
                        }
                    } else {
                        result.diagnostics.standalone_staff.rejected += 1;
                    }
                    continue;
                }
                if stadium_marker == Some(value) {
                    let _stage = Stage(&mut timing.other_families, Instant::now());
                    result.diagnostics.stadium.encountered += 1;
                    if stadium_records.len() >= MAX_STADIUM_RECORDS {
                        result.diagnostics.stadium.limit_reached = true;
                        continue;
                    }
                    check_cancel(cancel)?;
                    if started.elapsed() >= duration {
                        result.stop = ScanStop::TimeLimit;
                        break 'regions;
                    }
                    let object = (cursor + index as u64 * 4) as u32;
                    if let Some(stadium) = players::stadium(
                        &mut |address, bytes| {
                            if cancel.load(Ordering::Acquire) || started.elapsed() >= duration {
                                return false;
                            }
                            region_cache.read_scan_cached(
                                process,
                                chunk_start,
                                chunk_slice,
                                address as usize,
                                bytes,
                            )
                        },
                        object,
                        value,
                    ) {
                        let uid = stadium.uid();
                        if stadium_duplicates.contains(&uid) {
                            result.diagnostics.stadium.duplicates += 1;
                        } else if stadium_records.remove(&uid).is_some() {
                            stadium_duplicates.insert(uid);
                            entity_anchors.stadiums.remove(&uid);
                            result.diagnostics.stadium.duplicates += 2;
                        } else {
                            stadium_records.insert(uid, stadium);
                            entity_anchors.stadiums.insert(
                                uid,
                                crate::entities::StadiumAnchor {
                                    object,
                                    marker: value,
                                    uid,
                                },
                            );
                        }
                    } else {
                        result.diagnostics.stadium.rejected += 1;
                    }
                    continue;
                }
                if nation_marker == Some(value) {
                    let _stage = Stage(&mut timing.other_families, Instant::now());
                    result.diagnostics.nation.encountered += 1;
                    if nation_records.len() >= MAX_NATION_RECORDS {
                        result.diagnostics.nation.limit_reached = true;
                        continue;
                    }
                    check_cancel(cancel)?;
                    if started.elapsed() >= duration {
                        result.stop = ScanStop::TimeLimit;
                        break 'regions;
                    }
                    let object = (cursor + index as u64 * 4) as u32;
                    if let Some(nation) = players::nation_record(
                        &mut |address, bytes| {
                            if cancel.load(Ordering::Acquire) || started.elapsed() >= duration {
                                return false;
                            }
                            region_cache.read_scan_cached(
                                process,
                                chunk_start,
                                chunk_slice,
                                address as usize,
                                bytes,
                            )
                        },
                        object,
                        value,
                    ) {
                        let uid = nation.uid();
                        if nation_duplicates.contains(&uid) {
                            result.diagnostics.nation.duplicates += 1;
                        } else if nation_records.remove(&uid).is_some() {
                            nation_duplicates.insert(uid);
                            entity_anchors.nations.remove(&uid);
                            result.diagnostics.nation.duplicates += 2;
                        } else {
                            nation_records.insert(uid, nation);
                            entity_anchors.nations.insert(
                                uid,
                                crate::entities::NationAnchor {
                                    object,
                                    marker: value,
                                    uid,
                                },
                            );
                        }
                    } else {
                        result.diagnostics.nation.rejected += 1;
                    }
                    continue;
                }
                if comp_marker == Some(value) {
                    let _stage = Stage(&mut timing.other_families, Instant::now());
                    result.diagnostics.competition.encountered += 1;
                    if comp_records.len() >= MAX_COMP_RECORDS {
                        result.diagnostics.competition.limit_reached = true;
                        continue;
                    }
                    check_cancel(cancel)?;
                    if started.elapsed() >= duration {
                        result.stop = ScanStop::TimeLimit;
                        break 'regions;
                    }
                    let object = (cursor + index as u64 * 4) as u32;
                    if let Some(comp) = players::competition_record(
                        &mut |address, bytes| {
                            if cancel.load(Ordering::Acquire) || started.elapsed() >= duration {
                                return false;
                            }
                            region_cache.read_scan_cached(
                                process,
                                chunk_start,
                                chunk_slice,
                                address as usize,
                                bytes,
                            )
                        },
                        object,
                        value,
                        nation_marker,
                    ) {
                        let uid = comp.uid();
                        if comp_duplicates.contains(&uid) {
                            result.diagnostics.competition.duplicates += 1;
                        } else if comp_records.remove(&uid).is_some() {
                            comp_duplicates.insert(uid);
                            entity_anchors.competitions.remove(&uid);
                            result.diagnostics.competition.duplicates += 2;
                        } else {
                            comp_records.insert(uid, comp);
                            entity_anchors.competitions.insert(
                                uid,
                                crate::entities::CompetitionAnchor {
                                    object,
                                    marker: value,
                                    uid,
                                },
                            );
                        }
                    } else {
                        result.diagnostics.competition.rejected += 1;
                    }
                    continue;
                }
                if team_marker == Some(value) {
                    let _stage = Stage(&mut timing.other_families, Instant::now());
                    result.diagnostics.team.encountered += 1;
                    if team_records.len() >= MAX_TEAM_RECORDS {
                        result.diagnostics.team.limit_reached = true;
                        continue;
                    }
                    check_cancel(cancel)?;
                    if started.elapsed() >= duration {
                        result.stop = ScanStop::TimeLimit;
                        break 'regions;
                    }
                    let object = (cursor + index as u64 * 4) as u32;
                    if let Some((team, club_ptr)) = players::team_record_with_club_ptr(
                        &mut |address, bytes| {
                            if cancel.load(Ordering::Acquire) || started.elapsed() >= duration {
                                return false;
                            }
                            region_cache.read_scan_cached(
                                process,
                                chunk_start,
                                chunk_slice,
                                address as usize,
                                bytes,
                            )
                        },
                        object,
                        value,
                    ) {
                        let c_uid = team.club_uid();
                        if club_ptrs_seen.insert(c_uid)
                            && let Some((details, c_anchor)) =
                                crate::entities::decode_club_details_with_anchor(
                                    &mut |address, bytes| {
                                        if cancel.load(Ordering::Acquire)
                                            || started.elapsed() >= duration
                                        {
                                            return false;
                                        }
                                        region_cache.read_scan_cached(
                                            process,
                                            chunk_start,
                                            chunk_slice,
                                            address as usize,
                                            bytes,
                                        )
                                    },
                                    club_ptr,
                                    c_uid,
                                    mode,
                                )
                        {
                            club_details.insert(c_uid, details);
                            entity_anchors.clubs.insert(c_uid, c_anchor);
                        }
                        let uid = team.uid();
                        if team_duplicates.contains(&uid) {
                            result.diagnostics.team.duplicates += 1;
                        } else if team_records.remove(&uid).is_some() {
                            team_duplicates.insert(uid);
                            result.diagnostics.team.duplicates += 2;
                        } else {
                            team_records.insert(uid, team);
                        }
                    } else {
                        result.diagnostics.team.rejected += 1;
                    }
                    continue;
                }
                let Some(i) = markers.iter().position(|marker| *marker == value) else {
                    continue;
                };
                check_cancel(cancel)?;
                if started.elapsed() >= duration {
                    result.stop = ScanStop::TimeLimit;
                    break 'regions;
                }
                result.matches += 1;
                let person = (cursor + index as u64 * 4) as u32;
                let (kind, _, _) = types[i];
                let fam = match kind {
                    CandidateKind::Player => &mut result.diagnostics.player,
                    CandidateKind::PlayerStaff => &mut result.diagnostics.player_staff,
                };
                fam.encountered += 1;
                let max_identities = [MAX_PLAYER_IDENTITIES, MAX_DUAL_IDENTITIES][i];
                if fam.encountered > max_identities * 4 {
                    fam.limit_reached = true;
                    continue;
                }
                let validation_started = Instant::now();
                let record = players::candidate_profiled(
                    &mut |address, bytes| {
                        if cancel.load(Ordering::Acquire) || started.elapsed() >= duration {
                            return false;
                        }
                        // No local dereference or guard/noaccess region reads.
                        region_cache.read_scan_cached(
                            process,
                            chunk_start,
                            chunk_slice,
                            address as usize,
                            bytes,
                        )
                    },
                    person,
                    value,
                    kind,
                    profile,
                    mode,
                    (PlayerFields::IDENTITY, Some(&mut timing)),
                );
                timing.player_validation += validation_started.elapsed();
                check_cancel(cancel)?;
                if started.elapsed() >= duration {
                    result.rejected += 1;
                    match kind {
                        CandidateKind::Player => result.diagnostics.player.rejected += 1,
                        CandidateKind::PlayerStaff => result.diagnostics.player_staff.rejected += 1,
                    }
                    result.stop = ScanStop::TimeLimit;
                    break 'regions;
                }
                let Some((record, anchor)) = record else {
                    result.rejected += 1;
                    match kind {
                        CandidateKind::Player => result.diagnostics.player.rejected += 1,
                        CandidateKind::PlayerStaff => result.diagnostics.player_staff.rejected += 1,
                    }
                    continue;
                };
                let already_seen =
                    records.contains_key(&record.uid()) || duplicates.contains(&record.uid());
                if !already_seen {
                    if discovered_per_kind[i] >= max_identities {
                        fam.limit_reached = true;
                        continue;
                    }
                    discovered_per_kind[i] += 1;
                }
                players::insert_player_with_dedup(
                    &mut records,
                    &mut duplicates,
                    &mut result.diagnostics,
                    &mut result.duplicate_records,
                    record,
                    anchor,
                );
            }
            cursor += len as u64;
        }
        cursor = region_end;
    }
    check_cancel(cancel)?;
    require_running(process)?;
    let index_started = Instant::now();
    let mut all_anchors = Vec::with_capacity(records.len());
    let mut identities = Vec::with_capacity(records.len());
    for (player, anchor) in records.into_values() {
        if staff_records.remove(&player.uid()).is_some() {
            entity_anchors.staff.remove(&player.uid());
            result.diagnostics.standalone_staff.duplicates += 1;
        }
        match player.kind() {
            CandidateKind::Player => result.diagnostics.player.accepted += 1,
            CandidateKind::PlayerStaff => {
                result.diagnostics.player_staff.accepted += 1;
                if let Some(staff_base) = anchor.base.checked_add(352) {
                    entity_anchors.staff.insert(
                        anchor.uid,
                        crate::entities::StaffAnchor {
                            person: anchor.person,
                            staff_base,
                            marker: anchor.marker,
                            uid: anchor.uid,
                        },
                    );
                }
            }
        }
        if player.club().is_none() {
            result.diagnostics.unresolved_player_clubs += 1;
        }
        identities.push(player);
        all_anchors.push(anchor);
    }
    result.players = identities.into();
    result.human_managers = human_records.into_values().collect();
    result.standalone_staff = staff_records.into_values().collect();
    result.stadiums = stadium_records.into_values().collect();
    result.nations = nation_records.into_values().collect();
    result.competitions = comp_records.into_values().collect();
    result.teams = team_records.into_values().collect();
    result.diagnostics.standalone_staff.accepted = result.standalone_staff.len();
    result.diagnostics.stadium.accepted = result.stadiums.len();
    result.diagnostics.nation.accepted = result.nations.len();
    result.diagnostics.competition.accepted = result.competitions.len();
    result.diagnostics.team.accepted = result.teams.len();
    result.diagnostics.unresolved_staff_clubs = result
        .standalone_staff
        .iter()
        .filter(|s| s.club().is_none())
        .count();
    result.diagnostics.unresolved_comp_nations = result
        .competitions
        .iter()
        .filter(|c| c.nation_uid().is_none())
        .count();
    result.clubs = ClubIndex::build_with_details(&result.players, club_details);
    result.diagnostics.clubs_indexed = result.clubs.rows().len();
    result.diagnostics.clubs_conflicted = result.clubs.conflicted_club_uids();
    result.diagnostics.player_links_unknown = result.clubs.unknown_player_links();
    result.diagnostics.player_links_conflicted = result.clubs.conflicted_player_links();
    result.diagnostics.comp_nation_targets_missing = result
        .competitions
        .iter()
        .filter_map(|c| c.nation_uid())
        .filter(|&n_uid| {
            result
                .nations
                .binary_search_by_key(&n_uid, ObservedNation::uid)
                .is_err()
        })
        .count();
    result.diagnostics.team_club_targets_missing = result
        .teams
        .iter()
        .filter(|team| result.clubs.club(team.club_uid()).is_none())
        .count();
    timing.index_construction = index_started.elapsed();
    Ok((result, all_anchors, entity_anchors, timing))
}

pub(super) fn project(
    process: &OwnedHandle,
    job: &PlayerProjectionJob,
    profile: &Profile,
    cached: bool,
    cancel: &AtomicBool,
) -> Result<Vec<CandidatePlayer>, LiveError> {
    let started = Instant::now();
    let mut regions = RegionCache::new();
    let mut read = |address: u32, bytes: &mut [u8]| {
        !cancel.load(Ordering::Acquire)
            && started.elapsed() < Duration::from_secs(2)
            && !job.ticket.expired()
            && regions.read(process, address as usize, bytes)
    };
    let mut rows = Vec::with_capacity(job.targets.len());
    for (anchor, indexed) in &job.targets {
        check_cancel(cancel)?;
        if !verify_object_anchor(&mut read, anchor) {
            check_cancel(cancel)?;
            return Err(LiveError::MemoryUnavailable);
        }
        let candidate = players::candidate_with_anchor(
            &mut read,
            anchor.person,
            anchor.marker,
            indexed.kind(),
            profile,
            job.ticket.mode(),
            if cached {
                PlayerFields::IDENTITY
            } else {
                job.fields
            },
        );
        check_cancel(cancel)?;
        let (row, current) = candidate.ok_or(LiveError::MemoryUnavailable)?;
        if current != *anchor || row.name() != indexed.name() || row.club() != indexed.club() {
            return Err(LiveError::CareerChanged);
        }
        if !cached {
            rows.push(row);
        }
    }
    for (anchor, _) in &job.targets {
        if !verify_object_anchor(&mut read, anchor) {
            check_cancel(cancel)?;
            return Err(LiveError::MemoryUnavailable);
        }
    }
    Ok(rows)
}
