pub mod activity;
mod app_window;
mod commands;
mod engine;
mod export;
mod history;
mod recorder;
mod reminder;
pub mod scheduler;
mod settings;
mod stats;
mod status;
mod store;
mod tray;
mod tray_icon;
mod ui;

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
        // The native save dialog for the CSV export, called from Rust only.
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_today,
            app_window::take_requested_page,
            reminder::reminder_snooze,
            reminder::reminder_skip,
            reminder::reminder_state,
            commands::get_history,
            commands::get_settings,
            commands::set_settings,
            commands::restore_defaults,
            commands::set_start_with_windows,
            commands::export_csv,
            commands::delete_history,
            commands::finish_welcome,
            commands::take_break_now
        ])
        .setup(|app| {
            app.manage(app_window::RequestedPage::default());
            app.manage(reminder::CardWindow::default());
            app.manage(ui::UiQueue::default());
            app.manage(settings::SettingsState::default());
            tray::create(app.handle())?;
            let history = open_history(app.handle());
            app.manage(history::HistoryState(history.clone()));
            // Updates go to the tray and the card on the UI thread, in order (see ui.rs), and
            // to the history thread. Neither waits.
            let handle = app.handle().clone();
            let engine = engine::Engine::start(activity::SystemProbe, move |u| {
                ui::post(&handle, u);
                if let Some(h) = &history {
                    h.record(u);
                }
            });
            app.manage(engine);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Blink Assist failed to start")
        .run(|app, event| match event {
            // Closing the last window must not quit: the app lives in the tray.
            // Quit from the tray menu passes an exit code, so it is let through.
            tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } => api.prevent_exit(),
            // Save the open stretch of screen time before the process ends.
            tauri::RunEvent::Exit => {
                if let Some(h) = &app.state::<history::HistoryState>().0 {
                    h.flush(std::time::Duration::from_millis(500));
                }
            }
            _ => {}
        });
}

/// Opens `%LOCALAPPDATA%\BlinkAssist\blink.db`. If that fails the app still runs, without
/// history: the reminders matter more than the stats.
fn open_history(app: &tauri::AppHandle) -> Option<std::sync::Arc<history::History>> {
    let path = app
        .path()
        .local_data_dir()
        .ok()?
        .join("BlinkAssist")
        .join("blink.db");
    // The saved settings arrive from the history thread once the file is open. They are
    // applied on the UI thread, after setup has finished managing the engine.
    let ready = app.clone();
    let on_ready = move |s: settings::Settings| {
        let app = ready.clone();
        let _ = ready.run_on_main_thread(move || {
            let first_run = !s.welcomed;
            commands::apply_settings(&app, s, false);
            if first_run {
                // SPEC.md 4: Start with Windows is on unless the user turns it off.
                tray::set_autostart(&app, true);
                let _ = app_window::show_welcome(&app);
            }
        });
    };
    let handle = app.clone();
    let on_change = move |t: stats::DayTotals| {
        let line = history::today_line(&t);
        let h = handle.clone();
        let _ = handle.run_on_main_thread(move || tray::set_today(&h, line));
    };
    Some(std::sync::Arc::new(history::History::open(
        path, on_ready, on_change,
    )))
}
