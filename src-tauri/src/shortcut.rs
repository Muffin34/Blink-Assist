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
                    .command(|s, _| s.take_break_now());
            }
        })
        .build()
}

/// Replaces the registered shortcut. An empty one just removes it.
#[cfg(windows)]
pub fn set(app: &AppHandle, shortcut: &str) -> Result<(), String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    if shortcut.is_empty() {
        return Ok(());
    }
    gs.register(to_hotkey(shortcut).as_str())
        .map_err(|_| refused(shortcut))
}

#[cfg(not(windows))]
pub fn set(_app: &AppHandle, _shortcut: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_becomes_super_and_nothing_else_changes() {
        assert_eq!(to_hotkey("Ctrl+Alt+B"), "Ctrl+Alt+B");
        assert_eq!(to_hotkey("Win+Ctrl+K"), "Super+Ctrl+K");
        assert_eq!(to_hotkey(""), "");
        assert!(refused("Ctrl+Alt+B").contains("Ctrl+Alt+B"));
    }
}
