fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "pick_save",
            "selected_save",
            "query_native_identities",
            "query_native_detail",
            "close_selected",
            "cancel_selection",
        ]),
    ))
    .expect("ManagerHub desktop manifest must be valid");
}
