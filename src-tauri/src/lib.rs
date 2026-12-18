pub mod activity;
mod app_window;
mod commands;
mod engine;
pub mod scheduler;
mod tray;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![commands::get_today])
        .setup(|app| {
            // The reminder card arrives in M4; until then the scheduler runs without showing it.
            app.manage(engine::Engine::start(activity::SystemProbe, |_event| {}));
            tray::create(app.handle())?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Blink Assist failed to start")
        .run(|_app, event| {
            // Closing the last window must not quit: the app lives in the tray.
            // Quit from the tray menu passes an exit code, so it is let through.
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                api.prevent_exit();
            }
        });
}
