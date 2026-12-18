pub mod activity;
mod app_window;
mod commands;
mod engine;
mod history;
mod recorder;
mod reminder;
pub mod scheduler;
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
        .invoke_handler(tauri::generate_handler![
            commands::get_today,
            app_window::take_requested_page,
            reminder::reminder_snooze,
            reminder::reminder_skip,
            reminder::reminder_state
        ])
        .setup(|app| {
            app.manage(app_window::RequestedPage::default());
            app.manage(reminder::CardWindow::default());
            app.manage(ui::UiQueue::default());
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
            // Debug builds only: BLINK_DEBUG_INTERVAL_S=10 makes a card come every 10 s of use,
            // for trying the card without waiting 20 minutes. Release builds ignore it.
            #[cfg(debug_assertions)]
            if let Some(secs) = std::env::var("BLINK_DEBUG_INTERVAL_S")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
            {
                engine.command(|s, _| {
                    let mut c = s.config();
                    c.interval_ms = secs.max(1) * 1000;
                    s.set_config(c);
                    None
                });
            }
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
    let handle = app.clone();
    let on_change = move |t: stats::DayTotals| {
        let line = history::today_line(&t);
        let h = handle.clone();
        let _ = handle.run_on_main_thread(move || tray::set_today(&h, line));
    };
    history::History::open(&path, on_change)
        .ok()
        .map(std::sync::Arc::new)
}
