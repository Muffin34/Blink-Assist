//! The "Take a break now" keyboard shortcut (Settings, General). One shortcut at most is
//! registered with Windows, from Rust; no window can register or read shortcuts.

use tauri::AppHandle;

/// The plugin's spelling of a shortcut from the settings: "Win" is "Super" there.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn to_hotkey(s: &str) -> String {
    s.split('+')
        .map(|t| if t == "Win" { "Super" } else { t })
        .collect::<Vec<_>>()
        .join("+")
}

/// What to tell the user when Windows refuses a shortcut.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn refused(s: &str) -> String {
    format!("Windows wouldn't take {s}. Another app may be using it, so try another.")
}

/// The plugin, calling "Take a break now" whenever the registered shortcut is pressed.
#[cfg(windows)]
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    use tauri::Manager;
    use tauri_plugin_global_shortcut::{Builder, ShortcutState};
    Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                app.state::<crate::engine::Engine>()
                    .command(|s, now| s.take_break_now(now));
            }
        })
        .build()
}

/// The shortcut Windows has now, if any.
static REGISTERED: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Whether `shortcut` is the one Windows has (an empty one always is).
pub fn is_registered(shortcut: &str) -> bool {
    shortcut.is_empty()
        || REGISTERED
            .lock()
            .map(|r| r.as_deref() == Some(shortcut))
            .unwrap_or(false)
}

/// Replaces the registered shortcut; an empty one just removes it. Must run on the main
/// thread, where the plugin works inline and its key handler runs too, so a key press
/// during a change can't deadlock with it.
#[cfg(windows)]
pub fn set_on_main(app: &AppHandle, shortcut: &str) -> Result<(), String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let gs = app.global_shortcut();
    let Ok(mut reg) = REGISTERED.lock() else {
        return Err(refused(shortcut));
    };
    if let Some(old) = reg.take() {
        let _ = gs.unregister(to_hotkey(&old).as_str());
    }
    if shortcut.is_empty() {
        return Ok(());
    }
    gs.register(to_hotkey(shortcut).as_str())
        .map_err(|_| refused(shortcut))?;
    *reg = Some(shortcut.to_owned());
    Ok(())
}

#[cfg(not(windows))]
pub fn set_on_main(_app: &AppHandle, _shortcut: &str) -> Result<(), String> {
    Ok(())
}

/// `set_on_main` from any other thread (a command): waits for the main thread to do it.
pub fn set(app: &AppHandle, shortcut: &str) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (a, s) = (app.clone(), shortcut.to_owned());
    app.run_on_main_thread(move || {
        let _ = tx.send(set_on_main(&a, &s));
    })
    .map_err(|_| refused(shortcut))?;
    rx.recv().unwrap_or_else(|_| Err(refused(shortcut)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_becomes_super_and_nothing_else_changes() {
        assert_eq!(to_hotkey("Ctrl+Alt+Shift+B"), "Ctrl+Alt+Shift+B");
        assert_eq!(to_hotkey("Win+Ctrl+K"), "Super+Ctrl+K");
        assert_eq!(to_hotkey(""), "");
        assert!(refused("Ctrl+Alt+Shift+B").contains("Ctrl+Alt+Shift+B"));
        assert!(is_registered(""));
        assert!(!is_registered("Ctrl+Alt+Shift+B"));
    }
}
