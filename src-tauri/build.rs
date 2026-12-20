fn main() {
    // Declaring the app's commands lets capabilities grant them per window
    // (see capabilities/*.json) instead of every window getting every command.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "get_today",
            "take_requested_page",
            "reminder_snooze",
            "reminder_skip",
            "reminder_state",
            "get_history",
            "get_settings",
            "set_settings",
            "restore_defaults",
            "set_start_with_windows",
            "export_csv",
            "delete_history",
            "finish_welcome",
            "take_break_now",
            "play_test_sound",
            "check_for_update",
            "install_update",
            "get_progress",
            "get_wrapped",
            "save_image",
        ]),
    ))
    .expect("failed to run tauri-build");
}
