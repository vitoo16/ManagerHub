fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "pick_save",
            "selected_save",
            "close_selected",
            "cancel_selection",
        ]),
    ))
    .expect("ManagerHub desktop manifest must be valid");
}
