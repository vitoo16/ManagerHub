use managerhub_save_session::{EntityKind, SelectionSession, open_selected_path};
use std::{path::PathBuf, sync::atomic::AtomicBool, time::Instant};

fn main() {
    let path = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("Pass a synthetic .fm fixture path"),
    )
    .canonicalize()
    .expect("Fixture path must exist");
    let start = Instant::now();
    let opened = open_selected_path(&path, &AtomicBool::new(false)).expect("Open fixture");
    let open_ms = start.elapsed().as_secs_f64() * 1000.0;
    let size = opened.source().size;
    let count = opened.source().database.counts.players;
    let mut session = SelectionSession::default();
    let id = session.select(opened).expect("Select fixture").id.clone();
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .page(&id, EntityKind::Player, count.saturating_sub(50), 50)
                .expect("Identity page"),
        );
    }
    let page_us = start.elapsed().as_secs_f64() * 1000.0;
    let uid = session
        .page(&id, EntityKind::Player, count.saturating_sub(1), 1)
        .expect("Final page")
        .records
        .first()
        .expect("At least one player")
        .uid;
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .entity_detail(&id, EntityKind::Player, uid)
                .expect("Public profile"),
        );
    }
    let detail_us = start.elapsed().as_secs_f64() * 1000.0;
    let club_uid = session
        .page(&id, EntityKind::Club, 0, 1)
        .expect("Club page")
        .records
        .first()
        .expect("At least one club")
        .uid;
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(
            session
                .entity_detail(&id, EntityKind::Club, club_uid)
                .expect("Club profile"),
        );
    }
    let club_detail_us = start.elapsed().as_secs_f64() * 1000.0;
    #[cfg(target_os = "linux")]
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status
            .lines()
            .filter(|line| line.starts_with("VmRSS:") || line.starts_with("VmHWM:"))
        {
            println!("{line}");
        }
    }
    println!(
        "open_ms={open_ms:.2} mean_50_record_page_us={page_us:.2} mean_public_profile_us={detail_us:.2} mean_club_profile_us={club_detail_us:.2} source_bytes={size} players={count}"
    );
}
