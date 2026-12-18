pub mod activity;
mod app_window;
/// True when `BLINK_PERF` is set: the app then prints timings to stderr for the
/// performance check (scripts/perf_windows.py). Read once; nothing else changes.
/// WebView2 switches, the same for every window (they share one browser process, which
/// refuses a window that asks for different ones). Keeps wry's own defaults.
pub(crate) fn browser_args() -> String {
    const DEFAULT: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";
    // EXPERIMENT (M7): variants measured in CI; removed once one is chosen.
    match std::env::var("BLINK_PERF_WEBVIEW") {
        Ok(v) if v == "net-in-process" => format!(
            "{DEFAULT} --enable-features=NetworkServiceInProcess,NetworkServiceInProcess2"
        ),
        Ok(v) if v == "net-and-no-gpu" => format!(
            "{DEFAULT} --enable-features=NetworkServiceInProcess,NetworkServiceInProcess2 --disable-gpu"
        ),
        _ => DEFAULT.to_string(),
    }
}

pub(crate) fn perf_log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("BLINK_PERF").is_some())
}

mod chime;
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
        // No raw mouse and keyboard events: the idle time comes from GetLastInputInfo, and
        // raw input would wake the UI thread on every mouse move (SPEC.md 7).
        .device_event_filter(tauri::DeviceEventFilter::Always)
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
    let on_ready = move |r: history::Ready| {
        let app = ready.clone();
        let _ = ready.run_on_main_thread(move || {
            if r.first_run {
                // Saved as welcomed straight away, so the Welcome is shown once however
                // its window is closed.
                let settings = settings::Settings {
                    welcomed: true,
                    ..r.settings
                };
                commands::apply_settings(&app, settings, true);
                // SPEC.md 4: Start with Windows is on unless the user turns it off.
                tray::set_autostart(&app, true);
                let _ = app_window::show_welcome(&app);
            } else {
                commands::apply_settings(&app, r.settings, false);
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

#[cfg(test)]
mod capability_tests {
    /// Each window gets only the commands its page uses (SPEC.md 8): the card and the
    /// Welcome can never reach history or change settings.
    #[test]
    fn windows_get_least_privilege() {
        let read = |name: &str| -> serde_json::Value {
            let path = format!("{}/capabilities/{name}", env!("CARGO_MANIFEST_DIR"));
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        };
        let perms = |v: &serde_json::Value| -> Vec<String> {
            v["permissions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p.as_str().unwrap().to_string())
                .collect()
        };
        let welcome = read("welcome.json");
        let reminder = read("reminder.json");
        assert_eq!(welcome["windows"], serde_json::json!(["welcome"]));
        assert_eq!(read("app.json")["windows"], serde_json::json!(["app"]));
        for p in perms(&welcome).iter().chain(perms(&reminder).iter()) {
            for banned in [
                "delete-history",
                "export-csv",
                "set-settings",
                "restore-defaults",
                "get-history",
            ] {
                assert!(!p.contains(banned), "{p}");
            }
        }
    }
}
