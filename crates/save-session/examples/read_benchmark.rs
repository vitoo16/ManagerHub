use managerhub_fm_save::Archive;
use managerhub_save_session::inspect_selected_path;
use std::{fs::File, io, path::PathBuf, sync::atomic::AtomicBool, time::Instant};

fn main() {
    let path = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("Pass a synthetic .fm fixture path"),
    )
    .canonicalize()
    .expect("Fixture path must exist");
    let start = Instant::now();
    let source = inspect_selected_path(&path, &AtomicBool::new(false)).expect("Inspect fixture");
    let inspection_ms = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    let mut file = File::open(&path).expect("Open read-only fixture");
    let archive = Archive::read(&mut file, source.size).expect("Read fixture archive");
    let bytes = archive
        .decode_member_into(&mut file, "game_db.dat", 200 * 1024 * 1024, io::sink())
        .expect("Stream database member")
        .expect("Fixture has game_db.dat");
    let stream_ms = start.elapsed().as_secs_f64() * 1000.0;
    println!(
        "inspection_ms={inspection_ms:.2} stream_ms={stream_ms:.2} source_bytes={} game_db_bytes={bytes}",
        source.size
    );
}
