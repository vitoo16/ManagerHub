#![cfg(windows)]

use managerhub_fm_live::{
    Admission, MAX_PLAYER_PROJECTIONS, ObservationCheck, ObservationMode, PlayerFields,
    check_observation, discover, discover_with_mode,
};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

#[test]
#[ignore = "requires the requested disposable FM2013 career and the expected Nathan trial state"]
fn projects_nathan_trial_state_beyond_legacy_limit() {
    use managerhub_fm_live::ContractObservation;

    let cancel = AtomicBool::new(false);
    let expected = std::env::var("MANAGERHUB_NATHAN_TRIAL").unwrap();
    let started = Instant::now();
    let Admission::Observed(observation) =
        discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected a loaded FM2013 career");
    };
    let indexed_ms = started.elapsed().as_millis();
    let timing = observation.acquisition_timing();
    println!("acquisition_stages={timing:?}");
    let roster = observation.roster();
    let identities = roster.players().len();
    assert!(identities > 10_000, "retained only {identities} identities");
    let uid = 28011399;
    let identity = roster
        .player(uid)
        .expect("Nathan UID absent from the observed index");
    assert!(identity.editor_values().is_none() && identity.season_stats().is_none());
    let first_page = roster.browse("", 0, 25).unwrap();
    assert_eq!(first_page.total, identities);
    let first_page_ms = started.elapsed().as_millis();
    let cold = Instant::now();
    let selected = observation
        .prepare_players(&[uid], PlayerFields::CONTRACTS)
        .unwrap()
        .read(&cancel)
        .unwrap();
    let cold_us = cold.elapsed().as_micros();
    let warm = Instant::now();
    let cached = observation
        .prepare_players(&[uid], PlayerFields::CONTRACTS)
        .unwrap()
        .read_cached(Some(selected.clone()), &cancel)
        .unwrap();
    let cached_us = warm.elapsed().as_micros();
    assert_eq!(cached, selected);
    let player = selected.player(uid).unwrap();
    assert_eq!(player.name(), "Nathan Eccleston");
    let contract = player.editor_values().unwrap().contracts();
    let contract_state = match contract {
        ContractObservation::Unavailable => "unavailable",
        ContractObservation::EmptyVector => "empty",
        ContractObservation::Observed(_) => "observed",
    };
    println!(
        "date={} identities={identities} stop={:?} bytes={} faults={} admission_ms={indexed_ms} first_page_ms={first_page_ms} connection_ms={} indexing_ms={} validation_ms={} cold_us={cold_us} cached_us={cached_us} contract={contract_state} linked={}",
        observation.candidate_game_date(),
        roster.stop(),
        roster.attempted_bytes(),
        roster.read_faults(),
        timing.connection.as_millis(),
        timing.indexing.as_millis(),
        timing.validation.as_millis(),
        player.club().is_some()
    );
    match expected.as_str() {
        "before" => {
            assert_eq!(observation.candidate_game_date().to_string(), "2014-10-21");
            let ContractObservation::Observed(rows) = contract else {
                panic!("expected the observed trial contract");
            };
            assert!(rows.iter().any(|slot| {
                slot.expiry_date()
                    .is_some_and(|date| date.to_string() == "2014-10-27")
                    && slot.weekly_wage_gbp() == Some(0)
            }));
        }
        "after" => {
            assert_eq!(observation.candidate_game_date().to_string(), "2014-11-20");
            assert!(player.club().is_none());
            assert!(matches!(contract, ContractObservation::EmptyVector));
        }
        _ => panic!("use MANAGERHUB_NATHAN_TRIAL=before or after"),
    }
}

#[test]
#[ignore = "requires a running supported FM2013 executable with a loaded career on Windows"]
fn reads_the_running_fm2013_candidate() {
    match discover(&AtomicBool::new(false)) {
        Admission::Observed(observation) => {
            let roster = observation.roster();
            assert!(!roster.players().is_empty(), "no player candidates read");
            assert!(roster.staff_count() > 0, "no staff candidates read");
            assert!(!roster.stadiums().is_empty(), "no stadium candidates read");
            assert!(!roster.nations().is_empty(), "no nation candidates read");
            assert!(
                !roster.competitions().is_empty(),
                "no competition candidates read"
            );
            assert!(!roster.teams().is_empty(), "no team candidates read");
            let hb_start = Instant::now();
            let check = check_observation(observation.ticket(), &AtomicBool::new(false));
            let hb_us = hb_start.elapsed().as_micros();
            assert_eq!(check, ObservationCheck::Matched);
            let d = roster.diagnostics();
            assert_eq!(
                d.unique_persons(),
                roster.players().len() + d.standalone_staff.accepted
            );
            println!(
                "build={} date={} players={} staff={} stadiums={} nations={} comps={} teams={} unique_persons={} scan_stop={:?} heartbeat_us={}",
                observation.build(),
                observation.candidate_game_date(),
                roster.players().len(),
                roster.staff_count(),
                roster.stadiums().len(),
                roster.nations().len(),
                roster.competitions().len(),
                roster.teams().len(),
                d.unique_persons(),
                roster.stop(),
                hb_us,
            );
            println!(
                "diag player={:?} dual={:?} staff={:?} team={:?} stadium={:?} nation={:?} comp={:?} unresolved_clubs=({},{}) unresolved_comp_nations={}",
                d.player,
                d.player_staff,
                d.standalone_staff,
                d.team,
                d.stadium,
                d.nation,
                d.competition,
                d.unresolved_player_clubs,
                d.unresolved_staff_clubs,
                d.unresolved_comp_nations,
            );
            let bench = |name: &str, mut f: Box<dyn FnMut() -> usize>| {
                let mut samples = Vec::with_capacity(50);
                let mut total = 0usize;
                for _ in 0..50 {
                    let t = Instant::now();
                    total = f();
                    samples.push(t.elapsed().as_micros());
                }
                samples.sort_unstable();
                println!(
                    "bench {name}: matches={total} median_us={} p95_us={} max_us={}",
                    samples[25], samples[47], samples[49]
                );
            };
            bench(
                "browse_players(\"a\")",
                Box::new(|| roster.browse("a", 0, 25).unwrap().total),
            );
            bench(
                "browse_staff(\"a\")",
                Box::new(|| roster.browse_staff("a", 0, 25).unwrap().total),
            );
            bench(
                "browse_stadiums(\"arena\")",
                Box::new(|| roster.browse_stadiums("arena", 0, 25).unwrap().total),
            );
            bench(
                "browse_teams(\"fc\")",
                Box::new(|| roster.browse_teams("fc", 0, 25).unwrap().total),
            );
        }
        Admission::Rejected(error) => panic!("Load Game rejected: {error:?}"),
        _ => panic!("expected exactly one FM2013 process"),
    }
}

#[test]
#[ignore = "requires a running supported FM2013 executable with a loaded career on Windows"]
fn reads_editor_preview_ability_hidden_personality_and_vitals() {
    let cancel = AtomicBool::new(false);
    let started = Instant::now();
    match discover_with_mode(ObservationMode::EditorPreview, &cancel) {
        Admission::Observed(observation) => {
            let elapsed_ms = started.elapsed().as_millis();
            let roster = observation.roster();
            let total = roster.players().len();
            assert!(total > 0, "no player candidates read");
            let mut with_ability = 0usize;
            let mut with_hidden = 0usize;
            let mut with_personality = 0usize;
            let mut with_vitals = 0usize;
            let mut with_season_stats = 0usize;
            let mut with_comp_apps = 0usize;
            let mut with_goals = 0usize;
            let mut with_assists = 0usize;
            let mut with_clean_sheets = 0usize;
            let mut with_wage = 0usize;
            let identities: Vec<_> = roster.players().iter().map(|p| p.uid()).collect();
            for chunk in identities.chunks(MAX_PLAYER_PROJECTIONS) {
                let projection = observation
                    .prepare_players(chunk, PlayerFields::ALL)
                    .unwrap()
                    .read(&cancel)
                    .unwrap();
                for player in projection.rows() {
                    let editor = player.editor_values().expect("editor values missing");
                    if editor.ability().is_some() {
                        with_ability += 1;
                    }
                    if editor.hidden().is_some() {
                        with_hidden += 1;
                    }
                    if editor.personality().is_some() {
                        with_personality += 1;
                    }
                    if editor.vitals().is_some() {
                        with_vitals += 1;
                    }
                    if let Some(stats) = player.season_stats() {
                        with_season_stats += 1;
                        if let Some(comp) = stats.competitive {
                            if comp.appearances() > 0 {
                                with_comp_apps += 1;
                            }
                            if comp.goals > 0 {
                                with_goals += 1;
                            }
                            if comp.assists > 0 {
                                with_assists += 1;
                            }
                            if comp.clean_sheets > 0 {
                                with_clean_sheets += 1;
                            }
                        }
                    }
                    if let managerhub_fm_live::ContractObservation::Observed(rows) =
                        editor.contracts()
                        && rows.iter().any(|c| c.weekly_wage_gbp().is_some())
                    {
                        with_wage += 1;
                    }
                }
            }
            let hb_start = Instant::now();
            assert_eq!(
                check_observation(observation.ticket(), &cancel),
                ObservationCheck::Matched
            );
            let hb_us = hb_start.elapsed().as_micros();
            println!(
                "total={total} ability={with_ability} hidden={with_hidden} personality={with_personality} vitals={with_vitals} season_stats={with_season_stats} comp_apps={with_comp_apps} goals_nz={with_goals} assists_nz={with_assists} cs_nz={with_clean_sheets} wage={with_wage} elapsed_ms={elapsed_ms} heartbeat_us={hb_us}"
            );
            assert_eq!(with_ability, total);
            assert_eq!(with_hidden, total);
            assert_eq!(with_personality, total);
            assert_eq!(with_vitals, total);
        }
        Admission::Rejected(error) => panic!("EditorPreview Load Game rejected: {error:?}"),
        _ => panic!("expected exactly one FM2013 process"),
    }
}

#[test]
#[ignore = "requires a running FM2013 career and MANAGERHUB_FMRTE_PXML_DIR pointing to same-career FMRTE .pxml exports"]
fn compares_expanded_editor_preview_fields_against_fmrte_pxml_dir() {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fs;
    use std::path::{Path, PathBuf};

    fn collect_pxml(dir: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    collect_pxml(&path, out);
                } else if path.extension().and_then(|e| e.to_str()) == Some("pxml") {
                    out.push(path);
                }
            }
        }
    }

    fn tag_str<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
        let open = format!("<{tag} Value=\"");
        let start = xml.find(&open)? + open.len();
        let end = start + xml[start..].find('"')?;
        Some(xml[start..end].trim())
    }

    fn tag_i32(xml: &str, tag: &str) -> Option<i32> {
        tag_str(xml, tag)?.parse::<i32>().ok()
    }

    fn parse_fmrte_date(raw: &str) -> Option<chrono::NaiveDate> {
        let mut parts = raw.split('/');
        let day: u32 = parts.next()?.parse().ok()?;
        let month: u32 = parts.next()?.parse().ok()?;
        let year: i32 = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        chrono::NaiveDate::from_ymd_opt(year, month, day)
    }

    const FIELD_SPECS: [(&str, &str); 24] = [
        ("CA", "CA"),
        ("PA", "PA"),
        ("Consistency", "Consistency"),
        ("Dirtiness", "Dirtiness"),
        ("ImportantMatches", "ImportantMatches"),
        ("InjuryProneness", "InjuryProness"),
        ("Versatility", "Versatility"),
        ("Adaptability", "Adaptability"),
        ("Ambition", "Ambition"),
        ("Loyalty", "Loyalty"),
        ("Pressure", "Pressure"),
        ("Professionalism", "Professional"),
        ("Sportsmanship", "Sportsmanship"),
        ("Temperament", "Temperament"),
        ("Controversy", "Controversy"),
        ("Height", "Height"),
        ("Weight", "Weight"),
        ("HomeReputation", "HomeReputation"),
        ("CurrentReputation", "CurrentReputation"),
        ("WorldReputation", "WorldReputation"),
        ("IntCaps", "IntCaps"),
        ("IntGoals", "IntGoals"),
        ("U21Caps", "U21Caps"),
        ("U21Goals", "U21Goals"),
    ];

    let dir = std::env::var("MANAGERHUB_FMRTE_PXML_DIR")
        .expect("set MANAGERHUB_FMRTE_PXML_DIR to same-career FMRTE .pxml directory");
    let mut files = Vec::new();
    collect_pxml(Path::new(&dir), &mut files);
    assert!(!files.is_empty(), "no .pxml files found in {dir}");

    let mut fmrte: BTreeMap<u32, BTreeMap<&'static str, Option<i32>>> = BTreeMap::new();
    let mut malformed_files = 0usize;
    let mut invalid_uids = 0usize;
    let mut reference_dates = BTreeMap::new();
    let mut duplicate_files = 0usize;
    let mut conflicting_duplicates = 0usize;

    for path in &files {
        let Ok(xml) = fs::read_to_string(path) else {
            malformed_files += 1;
            continue;
        };
        let Some(uid_raw) = tag_i32(&xml, "UID") else {
            malformed_files += 1;
            continue;
        };
        let Ok(uid) = u32::try_from(uid_raw) else {
            invalid_uids += 1;
            continue;
        };
        if uid == 0 {
            invalid_uids += 1;
            continue;
        }
        let date = tag_str(&xml, "GameDate").and_then(parse_fmrte_date);
        *reference_dates.entry(date).or_insert(0_usize) += 1;
        let mut parsed = BTreeMap::new();
        for &(label, xml_tag) in &FIELD_SPECS {
            parsed.insert(label, tag_i32(&xml, xml_tag));
        }
        if let Some(existing) = fmrte.get(&uid) {
            duplicate_files += 1;
            if existing != &parsed {
                conflicting_duplicates += 1;
            }
        } else {
            fmrte.insert(uid, parsed);
        }
    }

    // File preparation is independent of the live source's expiry window.
    let cancel = AtomicBool::new(false);
    let Admission::Observed(observation) =
        discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected exactly one running FM2013 process");
    };
    let live_date = observation.candidate_game_date();
    let roster = observation.roster();
    let date_mismatches: usize = reference_dates
        .iter()
        .filter(|(date, _)| **date != Some(live_date))
        .map(|(_, count)| count)
        .sum();
    assert_eq!(date_mismatches, 0, "GameDate provenance mismatches");

    let fmrte_uids: BTreeSet<u32> = fmrte.keys().copied().collect();
    let live_uids: BTreeSet<u32> = roster.players().iter().map(|p| p.uid()).collect();
    let missing_in_live: Vec<u32> = fmrte_uids.difference(&live_uids).copied().collect();
    let unexpected_in_live: Vec<u32> = live_uids.difference(&fmrte_uids).copied().collect();

    #[derive(Default)]
    struct FieldStats {
        expected: usize,
        ref_avail: usize,
        native_avail: usize,
        compared: usize,
        matched: usize,
        mismatched: usize,
        missing: usize,
    }
    let mut per_field: BTreeMap<&'static str, FieldStats> = BTreeMap::new();
    for &(label, _) in &FIELD_SPECS {
        per_field.insert(label, FieldStats::default());
    }

    let uids = fmrte.keys().copied().collect::<Vec<_>>();
    let fields = PlayerFields::ABILITY.with(PlayerFields::PERSONALITY);
    for batch in uids.chunks(MAX_PLAYER_PROJECTIONS) {
        let indexed = batch
            .iter()
            .copied()
            .filter(|&uid| roster.player(uid).is_some())
            .collect::<Vec<_>>();
        let projection = if indexed.is_empty() {
            None
        } else {
            Some(
                observation
                    .prepare_players(&indexed, fields)
                    .expect("the unchanged career must remain within the observation window")
                    .read(&cancel)
                    .unwrap(),
            )
        };
        for &uid in batch {
            let ref_fields = &fmrte[&uid];
            let player = projection.as_ref().and_then(|rows| rows.player(uid));
            let editor = player.and_then(|p| p.editor_values());
            let ability = editor.and_then(|e| e.ability());
            let hidden = editor.and_then(|e| e.hidden());
            let pers = editor.and_then(|e| e.personality());
            let vitals = editor.and_then(|e| e.vitals());

            let native_vals: [(&'static str, Option<i32>); 24] = [
                ("CA", ability.map(|a| i32::from(a.current_ability))),
                ("PA", ability.map(|a| i32::from(a.potential_ability))),
                ("Consistency", hidden.map(|h| i32::from(h.consistency))),
                ("Dirtiness", hidden.map(|h| i32::from(h.dirtiness))),
                (
                    "ImportantMatches",
                    hidden.map(|h| i32::from(h.important_matches)),
                ),
                (
                    "InjuryProneness",
                    hidden.map(|h| i32::from(h.injury_proneness)),
                ),
                ("Versatility", hidden.map(|h| i32::from(h.versatility))),
                ("Adaptability", pers.map(|p| i32::from(p.adaptability))),
                ("Ambition", pers.map(|p| i32::from(p.ambition))),
                ("Loyalty", pers.map(|p| i32::from(p.loyalty))),
                ("Pressure", pers.map(|p| i32::from(p.pressure))),
                (
                    "Professionalism",
                    pers.map(|p| i32::from(p.professionalism)),
                ),
                ("Sportsmanship", pers.map(|p| i32::from(p.sportsmanship))),
                ("Temperament", pers.map(|p| i32::from(p.temperament))),
                ("Controversy", pers.map(|p| i32::from(p.controversy))),
                ("Height", vitals.map(|v| i32::from(v.height_cm))),
                ("Weight", vitals.map(|v| i32::from(v.weight_kg))),
                (
                    "HomeReputation",
                    vitals.map(|v| i32::from(v.home_reputation)),
                ),
                (
                    "CurrentReputation",
                    vitals.map(|v| i32::from(v.current_reputation)),
                ),
                (
                    "WorldReputation",
                    vitals.map(|v| i32::from(v.world_reputation)),
                ),
                ("IntCaps", vitals.map(|v| i32::from(v.int_caps))),
                ("IntGoals", vitals.map(|v| i32::from(v.int_goals))),
                ("U21Caps", vitals.map(|v| i32::from(v.u21_caps))),
                ("U21Goals", vitals.map(|v| i32::from(v.u21_goals))),
            ];
            for (label, native) in native_vals {
                let st = per_field.get_mut(label).unwrap();
                st.expected += 1;
                let ref_val = ref_fields.get(label).copied().flatten();
                if ref_val.is_some() {
                    st.ref_avail += 1;
                }
                if native.is_some() {
                    st.native_avail += 1;
                }
                match (ref_val, native) {
                    (Some(r), Some(n)) => {
                        st.compared += 1;
                        if r == n {
                            st.matched += 1;
                        } else {
                            st.mismatched += 1;
                        }
                    }
                    _ => st.missing += 1,
                }
            }
        }
    }
    let total_expected: usize = per_field.values().map(|s| s.expected).sum();
    let total_compared: usize = per_field.values().map(|s| s.compared).sum();
    let total_matched: usize = per_field.values().map(|s| s.matched).sum();
    let total_mismatched: usize = per_field.values().map(|s| s.mismatched).sum();
    let total_missing: usize = per_field.values().map(|s| s.missing).sum();

    println!(
        "provenance build={} date={} files={} unique_fmrte={} live_players={} missing_in_live={} unexpected_in_live={} malformed={} invalid_uids={} date_mismatches={} dup_files={} conflicting_dups={}",
        observation.build(),
        live_date,
        files.len(),
        fmrte.len(),
        roster.players().len(),
        missing_in_live.len(),
        unexpected_in_live.len(),
        malformed_files,
        invalid_uids,
        date_mismatches,
        duplicate_files,
        conflicting_duplicates,
    );
    for (label, st) in &per_field {
        println!(
            "  {label:<18} expected={} ref={} native={} compared={} matched={} mismatch={} missing={}",
            st.expected,
            st.ref_avail,
            st.native_avail,
            st.compared,
            st.matched,
            st.mismatched,
            st.missing
        );
    }
    println!(
        "TOTAL expected={total_expected} compared={total_compared} matched={total_matched} mismatch={total_mismatched} missing={total_missing}"
    );

    assert!(!fmrte.is_empty(), "no valid .pxml records parsed");
    assert_eq!(malformed_files, 0, "malformed .pxml files");
    assert_eq!(invalid_uids, 0, "invalid UIDs in .pxml files");
    assert_eq!(
        conflicting_duplicates, 0,
        "conflicting duplicate .pxml files"
    );
    assert!(missing_in_live.is_empty(), "UIDs missing in live scan");
    assert!(
        unexpected_in_live.is_empty(),
        "unexpected UIDs in live scan (up to ten): {:?}",
        unexpected_in_live.iter().take(10).collect::<Vec<_>>()
    );
    assert_eq!(total_missing, 0, "untested/missing field cells");
    assert_eq!(total_mismatched, 0, "field parity mismatches");
    assert_eq!(total_matched, total_expected);
}

#[test]
#[ignore = "requires a running supported FM2013 career on Windows (read-only)"]
fn reads_human_manager_profile() {
    let cancel = AtomicBool::new(false);
    let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected a loaded FM2013 career");
    };
    let humans = obs.roster().human_managers();
    println!("human_managers count={}", humans.len());
    for h in humans {
        let facet = obs.roster().staff(h.uid());
        let club = h
            .club()
            .map(|c| format!("{} (UID {})", c.club().name(), c.club().uid()));
        let dob = facet.as_ref().and_then(|f| f.birth_date());
        let nation = facet
            .as_ref()
            .and_then(|f| f.primary_nation())
            .map(|n| format!("{} (UID {})", n.name(), n.uid()));
        let pers = facet.as_ref().and_then(|f| f.personality());
        println!(
            "  Human UID={} name='{}' club={club:?} dob={dob:?} nation={nation:?} personality={pers:?}",
            h.uid(),
            h.name()
        );
    }
    assert!(!humans.is_empty(), "expected at least one human manager");
}

#[test]
#[ignore = "requires a running supported FM2013 career on Windows (read-only)"]
fn verifies_all_four_extended_entity_groups_live() {
    let cancel = AtomicBool::new(false);
    let obs = match discover_with_mode(ObservationMode::EditorPreview, &cancel) {
        Admission::Observed(obs) => obs,
        Admission::Choose(candidates) => candidates
            .into_iter()
            .find_map(|c| {
                println!("trying candidate pid={}", c.pid());
                match managerhub_fm_live::observe(c, &cancel) {
                    Admission::Observed(obs) => Some(obs),
                    other => {
                        println!("  candidate pid={} -> {:?}", c.pid(), other);
                        None
                    }
                }
            })
            .expect("expected one supported FM2013 candidate"),
        other => panic!("expected a loaded FM2013 career, got {other:?}"),
    };
    let roster = obs.roster();

    // 1. Clubs: Finance, Facilities, Reputation, Stadium link
    let clubs = roster.clubs().rows();
    let clubs_with_details = clubs.iter().filter(|c| c.details().is_some()).count();
    let clubs_with_fin = clubs
        .iter()
        .filter(|c| c.details().and_then(|d| d.finance).is_some())
        .count();
    let clubs_with_fac = clubs
        .iter()
        .filter(|c| c.details().and_then(|d| d.facilities).is_some())
        .count();
    let clubs_with_rep = clubs
        .iter()
        .filter(|c| c.details().and_then(|d| d.reputation).is_some())
        .count();
    println!(
        "CLUBS total={} details={} finance={} facilities={} rep={}",
        clubs.len(),
        clubs_with_details,
        clubs_with_fin,
        clubs_with_fac,
        clubs_with_rep
    );
    for uid in [732u32, 680, 602, 630] {
        if let Some(c) = roster.clubs().club(uid) {
            println!("  Club {} ({}): {:?}", c.club().name(), uid, c.details());
        }
    }

    // 2. Stadiums: Capacity, Seating, Expansion, Pitch
    let stadiums = roster.stadiums();
    let stadiums_with_details = stadiums.iter().filter(|s| s.details().is_some()).count();
    println!(
        "STADIUMS total={} details={}",
        stadiums.len(),
        stadiums_with_details
    );
    for s in stadiums
        .iter()
        .filter(|s| s.details().is_some_and(|d| d.capacity > 15_000))
        .take(5)
    {
        println!("  Stadium {} ({}): {:?}", s.name(), s.uid(), s.details());
    }

    // 3. Staff (Standalone + Human + Dual PlayerStaff): 18 Coaching/Mental/Medical + CA/PA
    let staff_page = roster.browse_staff("", 0, 100).unwrap();
    let standalone_with_data = staff_page
        .rows
        .iter()
        .filter(|f| f.ability_and_ratings().is_some())
        .count();
    println!(
        "STAFF total={} sampled_page={} with_ability_and_18_attrs={}",
        staff_page.total,
        staff_page.rows.len(),
        standalone_with_data
    );
    for f in staff_page.rows.iter().take(4) {
        if let Some(d) = f.ability_and_ratings() {
            println!(
                "  Staff {} ({}, {:?}): CA={} PA={} Rep={}/{}/{} Att={} Def={} Fit={} GK={} Tac={} Tec={} Man={} Mot={} Det={} JPA={} JPP={} Phys={} Disc={} Young={}",
                f.name(),
                f.uid(),
                f.kind(),
                d.current_ability,
                d.potential_ability,
                d.home_reputation,
                d.current_reputation,
                d.world_reputation,
                d.attacking,
                d.defending,
                d.fitness,
                d.goalkeepers,
                d.tactical,
                d.technical,
                d.man_management,
                d.motivating,
                d.determination,
                d.judging_player_ability,
                d.judging_player_potential,
                d.physiotherapy,
                d.level_of_discipline,
                d.working_with_youngsters
            );
        }
    }
    for h in roster.human_managers() {
        let d = roster.staff(h.uid()).and_then(|f| f.ability_and_ratings());
        println!("  Human {} ({}): staff_data={d:?}", h.name(), h.uid());
    }

    // 4. Players: Dynamic Condition %, Sharpness %, Jadedness, Morale, Value, Injuries + Dual Staff + Contract Squad#
    let sample_uids: Vec<u32> = roster
        .players()
        .iter()
        .filter(|p| p.club().is_some_and(|c| c.club().uid() == 732))
        .take(25)
        .map(|p| p.uid())
        .collect();
    let proj = obs
        .prepare_players(&sample_uids, PlayerFields::ALL)
        .unwrap()
        .read(&cancel)
        .unwrap();
    let mut dyn_ok = 0usize;
    let mut injured_seen = 0usize;
    let mut squad_num_seen = 0usize;
    for uid in &sample_uids {
        if let Some(p) = proj.player(*uid)
            && let Some(ev) = p.editor_values()
        {
            if let Some(d) = ev.dynamic() {
                dyn_ok += 1;
                if d.injury_count > 0 {
                    injured_seen += 1;
                }
                if dyn_ok <= 6 {
                    let num = match ev.contracts() {
                        managerhub_fm_live::ContractObservation::Observed(rows) => {
                            rows.first().and_then(|r| r.squad_number())
                        }
                        _ => None,
                    };
                    println!(
                        "  Player {} ({}): Cond={:.1}% Sharp={:.1}% Jade={} Morale={} Val=£{} Ask={:?} Inj={} Ban={} #={:?}",
                        p.name(),
                        p.uid(),
                        d.condition_percent(),
                        d.sharpness_percent(),
                        d.jadedness,
                        d.morale,
                        d.market_value_gbp,
                        d.asking_price_gbp,
                        d.injury_count,
                        d.ban_count,
                        num
                    );
                }
            }
            if let managerhub_fm_live::ContractObservation::Observed(rows) = ev.contracts()
                && rows.iter().any(|r| r.squad_number().is_some())
            {
                squad_num_seen += 1;
            }
        }
    }
    println!(
        "WATFORD PLAYERS sampled={} dynamic_decoded={} injured_seen={} squad_num_seen={}",
        sample_uids.len(),
        dyn_ok,
        injured_seen,
        squad_num_seen
    );
    // Also check a dual PlayerStaff
    if let Some(dual) = roster
        .players()
        .iter()
        .find(|p| p.kind() == managerhub_fm_live::CandidateKind::PlayerStaff)
    {
        let dual_proj = obs
            .prepare_players(&[dual.uid()], PlayerFields::ALL)
            .unwrap()
            .read(&cancel)
            .unwrap();
        let dp = dual_proj.player(dual.uid()).unwrap();
        println!(
            "  Dual PlayerStaff {} ({}): staff_data={:?}",
            dp.name(),
            dp.uid(),
            dp.editor_values().and_then(|e| e.staff_data())
        );
    }

    assert!(clubs_with_fin > 0, "expected decoded live club finances");
    assert!(clubs_with_fac > 0, "expected decoded live club facilities");
    assert!(
        stadiums_with_details > 0,
        "expected decoded live stadium details"
    );
    assert!(
        standalone_with_data > 0,
        "expected decoded live staff attributes"
    );
    assert!(dyn_ok > 0, "expected decoded live player dynamic state");
}
