#![cfg(windows)]

use managerhub_fm_live::{
    Admission, ObservationCheck, ObservationMode, check_observation, discover, discover_with_mode,
};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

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
            for player in roster.players() {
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
                if let managerhub_fm_live::ContractObservation::Observed(rows) = editor.contracts()
                    && rows.iter().any(|c| c.weekly_wage_gbp().is_some())
                {
                    with_wage += 1;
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
    use std::collections::BTreeMap;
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

    fn tag_i32(xml: &str, tag: &str) -> Option<i32> {
        let open = format!("<{tag} Value=\"");
        let start = xml.find(&open)? + open.len();
        let end = start + xml[start..].find('"')?;
        xml[start..end].trim().parse::<i32>().ok()
    }

    let dir = std::env::var("MANAGERHUB_FMRTE_PXML_DIR")
        .expect("set MANAGERHUB_FMRTE_PXML_DIR to same-career FMRTE .pxml directory");
    let mut files = Vec::new();
    collect_pxml(Path::new(&dir), &mut files);
    assert!(!files.is_empty(), "no .pxml files found in {dir}");

    let mut fmrte: BTreeMap<u32, String> = BTreeMap::new();
    for path in files {
        if let Ok(xml) = fs::read_to_string(&path)
            && let Some(uid) = tag_i32(&xml, "UID").and_then(|v| u32::try_from(v).ok())
        {
            fmrte.entry(uid).or_insert(xml);
        }
    }

    let cancel = AtomicBool::new(false);
    let Admission::Observed(observation) =
        discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected exactly one running FM2013 process");
    };
    let roster = observation.roster();
    let mut matched_players = 0usize;
    let mut total_checks = 0usize;
    let mut mismatches = 0usize;
    let mut mismatch_fields: BTreeMap<&'static str, usize> = BTreeMap::new();

    for (uid, xml) in &fmrte {
        let Some(player) = roster.player(*uid) else {
            continue;
        };
        let editor = player.editor_values().expect("editor values");
        let ability = editor.ability().expect("ability");
        let hidden = editor.hidden().expect("hidden");
        let pers = editor.personality().expect("personality");
        let vitals = editor.vitals().expect("vitals");
        matched_players += 1;

        let checks: [(&'static str, i32); 24] = [
            ("CA", i32::from(ability.current_ability)),
            ("PA", i32::from(ability.potential_ability)),
            ("Consistency", i32::from(hidden.consistency)),
            ("Dirtiness", i32::from(hidden.dirtiness)),
            ("ImportantMatches", i32::from(hidden.important_matches)),
            ("InjuryProneness", i32::from(hidden.injury_proneness)),
            ("Versatility", i32::from(hidden.versatility)),
            ("Adaptability", i32::from(pers.adaptability)),
            ("Ambition", i32::from(pers.ambition)),
            ("Loyalty", i32::from(pers.loyalty)),
            ("Pressure", i32::from(pers.pressure)),
            ("Professionalism", i32::from(pers.professionalism)),
            ("Sportsmanship", i32::from(pers.sportsmanship)),
            ("Temperament", i32::from(pers.temperament)),
            ("Controversy", i32::from(pers.controversy)),
            ("Height", i32::from(vitals.height_cm)),
            ("Weight", i32::from(vitals.weight_kg)),
            ("HomeReputation", i32::from(vitals.home_reputation)),
            ("CurrentReputation", i32::from(vitals.current_reputation)),
            ("WorldReputation", i32::from(vitals.world_reputation)),
            ("IntCaps", i32::from(vitals.int_caps)),
            ("IntGoals", i32::from(vitals.int_goals)),
            ("U21Caps", i32::from(vitals.u21_caps)),
            ("U21Goals", i32::from(vitals.u21_goals)),
        ];
        for (tag, actual) in checks {
            if let Some(expected) = tag_i32(xml, tag) {
                total_checks += 1;
                if expected != actual {
                    mismatches += 1;
                    *mismatch_fields.entry(tag).or_insert(0) += 1;
                }
            }
        }
    }
    println!(
        "fmrte_unique_uids={} live_players={} matched_players={} total_field_checks={} mismatches={} mismatch_fields={:?}",
        fmrte.len(),
        roster.players().len(),
        matched_players,
        total_checks,
        mismatches,
        mismatch_fields
    );
    assert!(
        !fmrte.is_empty(),
        "no valid <UID Value=\"...\" /> parsed from {dir}"
    );
    assert_eq!(matched_players, fmrte.len(), "missing UIDs in live scan");
    assert!(total_checks > 0, "no fields compared");
    assert_eq!(
        mismatches, 0,
        "field parity mismatches: {mismatch_fields:?}"
    );
}
