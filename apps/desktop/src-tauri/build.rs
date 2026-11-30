fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "pick_save",
            "pick_language_db",
            "selected_save",
            "query_native_identities",
            "query_native_people",
            "query_native_role_fits",
            "query_native_ability_budget",
            "query_native_squad",
            "query_native_squad_candidates",
            "query_native_development_source",
            "query_native_development",
            "query_native_detail",
            "query_native_draft_fields",
            "query_native_draft_changes",
            "preview_native_draft",
            "preview_native_batch_draft",
            "apply_native_draft",
            "act_native_draft",
            "set_native_context",
            "close_selected",
            "cancel_selection",
        ]),
    ))
    .expect("ManagerHub desktop manifest must be valid");
}
