fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "pick_save",
            "pick_language_db",
            "selected_save",
            "query_native_identities",
            "query_native_people",
            "query_native_role_fits",
            "query_native_detail",
            "set_native_context",
            "close_selected",
            "cancel_selection",
        ]),
    ))
    .expect("ManagerHub desktop manifest must be valid");
}
