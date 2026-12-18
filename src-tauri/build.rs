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
        ]),
    ))
    .expect("failed to run tauri-build");
}
