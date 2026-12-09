#![cfg(windows)]

use managerhub_fm_live::{Admission, discover};
use std::sync::atomic::AtomicBool;

#[test]
#[ignore = "requires a running supported FM2013 executable with a loaded career on Windows"]
fn reads_the_running_fm2013_candidate() {
    match discover(&AtomicBool::new(false)) {
        Admission::Observed(observation) => {
            let roster = observation.roster();
            assert!(!roster.players().is_empty(), "no player candidates read");
            println!(
                "build={} date={} players={} scan_stop={:?}",
                observation.build(),
                observation.candidate_game_date(),
                roster.players().len(),
                roster.stop(),
            );
        }
        Admission::Rejected(error) => panic!("Load Game rejected: {error:?}"),
        _ => panic!("expected exactly one FM2013 process"),
    }
}
