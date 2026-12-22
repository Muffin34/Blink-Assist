pub mod activity;
mod app_window;
mod autostart;
// A plain `cargo build --release` skips the CLI's production feature: that build loads the
// dev server's address with the looser dev CSP. Ship only what `tauri build` makes.
#[cfg(all(dev, not(debug_assertions)))]
compile_error!("Build releases with `npx tauri build`, not `cargo build --release`.");

/// WebView2 switches, the same for every window (they share one browser process, which
/// refuses a window asking for different ones). Wry's own defaults, plus no autofill
/// lookups, no background requests and no link-audit pings: nothing leaves the computer.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,AutofillServerCommunication --disable-background-networking --no-pings";

/// Whether a window may load `url`: only the app's own pages (SPEC.md 8).
pub(crate) fn allowed_page(url: &tauri::Url) -> bool {
    // On Windows the pages are served only for URLs starting `http://tauri.`; an https or
    // user@ form of the same host would go to whatever listens on loopback instead.
    let own = (cfg!(not(windows)) && url.scheme() == "tauri")
        || (url.scheme() == "http"
            && url.username().is_empty()
            && url.password().is_none()
            && url.host_str() == Some("tauri.localhost"));
    let dev_server = cfg!(dev)
        && url.scheme() == "http"
        && url.host_str() == Some("localhost")
        && url.port() == Some(5173);
    own || dev_server
}

/// The settings every window shares: its own pages only, no browser keys (reload, print,
/// find), no autofill, and the switches above.
pub(crate) trait Hardened {
    fn hardened(self) -> Self;
}

impl<'a, R: tauri::Runtime, M: tauri::Manager<R>> Hardened
    for tauri::WebviewWindowBuilder<'a, R, M>
{
    fn hardened(self) -> Self {
        self.on_navigation(allowed_page)
            .browser_accelerator_keys(false)
            .general_autofill_enabled(false)
            .additional_browser_args(BROWSER_ARGS)
    }
}

/// True when `BLINK_PERF` is set: the app then prints timings to stderr for the
/// performance check (scripts/perf_windows.py). Read once; nothing else changes.
pub(crate) fn perf_log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("BLINK_PERF").is_some())
}

mod commands;
mod engine;
mod export;
mod history;
mod progress;
mod recorder;
mod reminder;
pub mod scheduler;
mod settings;
mod shortcut;
mod sounds;
mod stats;
mod status;
mod store;
mod tray;
mod tray_icon;
mod ui;
mod updates;
mod watching;

use tauri::Manager;

pub fn run() {
    let builder = tauri::Builder::default()
        // No raw mouse and keyboard events: the idle time comes from GetLastInputInfo, and
        // raw input would wake the UI thread on every mouse move (SPEC.md 7).
        .device_event_filter(tauri::DeviceEventFilter::Always)
        // Must be first: a second launch just opens the dashboard of the running one.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = app_window::show_app(app, app_window::Page::Today);
        }))
        // The native save dialog for the CSV export, called from Rust only.
        .plugin(tauri_plugin_dialog::init());
    // Updates come from the project's signed GitHub releases, fetched only when asked.
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    #[cfg(windows)]
    let builder = builder.plugin(shortcut::plugin());
    builder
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
            commands::take_break_now,
            commands::play_test_sound,
            commands::get_progress,
            commands::get_wrapped,
            commands::save_image,
            updates::check_for_update,
            updates::install_update
        ])
        .setup(|app| {
            app.manage(app_window::RequestedPage::default());
            app.manage(reminder::CardWindow::default());
            app.manage(ui::UiQueue::default());
            app.manage(settings::SettingsState::default());
            tray::create(app.handle())?;
            let history = open_history(app.handle());
            if history.is_none() {
                // Without a history file the defaults are in use, shortcut included.
                // Setup runs on the main thread, so this works inline.
                let _ =
                    shortcut::set_on_main(app.handle(), &settings::Settings::default().shortcut);
            }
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
                let _ = shortcut::set_on_main(&app, &settings.shortcut);
                commands::apply_settings(&app, settings, true);
                // SPEC.md 4: Start with Windows is on unless the user turns it off.
                tray::set_autostart(&app, true);
                let _ = app_window::show_welcome(&app);
            } else {
                // A shortcut Windows refuses now (another app took it) stays unregistered;
                // Settings says so, and saving settings tries it again.
                let _ = shortcut::set_on_main(&app, &r.settings.shortcut);
                commands::apply_settings(&app, r.settings, false);
            }
        });
    };
    let handle = app.clone();
    let on_change = move |t: stats::DayTotals| {
        reminder::set_day(t.taken, t.due);
        let line = history::today_line(&t);
        let h = handle.clone();
        let _ = handle.run_on_main_thread(move || tray::set_today(&h, line));
    };
    Some(std::sync::Arc::new(history::History::open(
        path, on_ready, on_change,
    )))
}

#[cfg(test)]
mod hardening_tests {
    use super::allowed_page;

    #[test]
    fn windows_load_only_the_apps_own_pages() {
        for ok in [
            "http://tauri.localhost/src/windows/app/index.html#today",
            "http://tauri.localhost:8080/src/windows/reminder/index.html",
        ] {
            assert!(allowed_page(&ok.parse().unwrap()), "{ok}");
        }
        let tauri_scheme: tauri::Url = "tauri://localhost/index.html".parse().unwrap();
        assert_eq!(allowed_page(&tauri_scheme), cfg!(not(windows)));
        for bad in [
            "https://example.com/",
            "http://tauri.localhost.example.com/",
            "http://evil.com/?tauri.localhost",
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "data:text/html,hi",
            "http://localhost:8080/",
            "https://tauri.localhost/src/windows/reminder/index.html",
            "http://x@tauri.localhost/",
            "http://x:y@tauri.localhost/",
        ] {
            assert!(!allowed_page(&bad.parse().unwrap()), "{bad}");
        }
    }
}

#[cfg(test)]
mod version_tests {
    /// The installer and the app's file details take the version from package.json
    /// (tauri.conf.json points there); the Rust crate must say the same.
    #[test]
    fn one_version_everywhere() {
        let read = |rel: &str| -> serde_json::Value {
            let path = format!("{}/{rel}", env!("CARGO_MANIFEST_DIR"));
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        };
        assert_eq!(read("tauri.conf.json")["version"], "../package.json");
        assert_eq!(
            read("../package.json")["version"],
            env!("CARGO_PKG_VERSION")
        );
    }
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
        // Only the dashboard may check for or install updates, and only through the app's
        // own two commands: no window gets the updater plugin's permissions.
        for name in ["app.json", "welcome.json", "reminder.json"] {
            for p in perms(&read(name)) {
                assert!(!p.starts_with("updater:"), "{name}: {p}");
                // The shortcut is registered from Rust only.
                assert!(!p.starts_with("global-shortcut:"), "{name}: {p}");
            }
        }
        for p in perms(&welcome).iter().chain(perms(&reminder).iter()) {
            for banned in [
                "delete-history",
                "export-csv",
                "set-settings",
                "restore-defaults",
                "get-history",
                "update",
                "updater",
            ] {
                assert!(!p.contains(banned), "{p}");
            }
        }
    }
}
