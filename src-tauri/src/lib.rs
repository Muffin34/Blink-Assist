pub mod activity;
mod app_window;
mod commands;
mod engine;
pub mod scheduler;
mod status;
mod tray;
mod tray_icon;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        // Must be first: a second launch just opens the dashboard of the running one.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = app_window::show_app(app, app_window::Page::Today);
        }))
        // Start with Windows: a per-user Run key, no admin rights.
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .invoke_handler(tauri::generate_handler![
            commands::get_today,
            app_window::take_requested_page
        ])
        .setup(|app| {
            app.manage(app_window::RequestedPage::default());
            tray::create(app.handle())?;
            // Updates are queued for the UI thread in order, never waited on (see tray::post).
            // The reminder card arrives in M4; until then only the tray follows the scheduler.
            let handle = app.handle().clone();
            app.manage(engine::Engine::start(activity::SystemProbe, move |u| {
                tray::post(&handle, u)
            }));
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
