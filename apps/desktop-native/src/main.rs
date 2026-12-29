#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod draft_ui;
#[cfg(any(windows, test))]
mod imported_squad_drafts;
#[cfg(any(windows, test))]
mod live_review;
#[cfg(any(windows, test))]
mod profile;
#[cfg(any(windows, test))]
mod squad_rotation;
#[cfg(any(windows, test))]
mod studio_settings;
#[cfg(windows)]
mod theme;
#[cfg(windows)]
mod ui;
#[cfg(any(windows, test))]
mod workspace;

#[cfg(windows)]
fn main() {
    ui::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("ManagerHub native desktop targets Windows.");
}
