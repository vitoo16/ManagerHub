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
            println!(
                "build={} date={} players={} staff={} stadiums={} nations={} comps={} teams={} scan_stop={:?} heartbeat_us={}",
                observation.build(),
                observation.candidate_game_date(),
                roster.players().len(),
                roster.staff_count(),
                roster.stadiums().len(),
                roster.nations().len(),
                roster.competitions().len(),
                roster.teams().len(),
                roster.stop(),
                hb_us,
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
            }
            let hb_start = Instant::now();
            assert_eq!(
                check_observation(observation.ticket(), &cancel),
                ObservationCheck::Matched
            );
            let hb_us = hb_start.elapsed().as_micros();
            println!(
                "total={total} ability={with_ability} hidden={with_hidden} personality={with_personality} vitals={with_vitals} elapsed_ms={elapsed_ms} heartbeat_us={hb_us}"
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
