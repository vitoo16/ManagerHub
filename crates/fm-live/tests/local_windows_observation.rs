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
