//! Checking for and installing a new version (SPEC.md 8). Nothing happens on its own: the
//! app goes online only when you click "Check for updates" or "Install", and only to the
//! project's GitHub releases. The installer is checked against the public key built into
//! the app before it runs, so a changed or swapped file is refused.

use serde::Serialize;
use tauri::AppHandle;

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Available {
    pub version: String,
    pub notes: Option<String>,
}

/// The newer version, if there is one.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<Option<Available>, String> {
    imp::check(&app).await
}

/// Downloads the newer version, checks its signature and installs it. The installer closes
/// the app, keeps your history and settings, and opens the app again.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    imp::install(&app).await
}

/// What to show when a check or download fails: short, and about what you can do.
#[cfg_attr(not(windows), allow(dead_code))]
fn plain(e: impl std::fmt::Display) -> String {
    let e = e.to_string().to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| e.contains(w));
    if says(&["signature", "signed", "different key"]) {
        "The download didn't match the project's signature, so it was not installed.".into()
    } else if says(&["release json"]) {
        "No update is published yet. Try again later.".into()
    } else if says(&["timed out", "timeout"]) {
        "The update server took too long to answer. Try again later.".into()
    } else if says(&["install", "binary format"]) {
        "The update downloaded but couldn't be installed. Try again later.".into()
    } else {
        "Couldn't reach the update server. Check your internet connection and try again.".into()
    }
}

#[cfg(windows)]
mod imp {
    use super::{plain, Available};
    use std::time::Duration;
    use tauri::{AppHandle, Manager};
    use tauri_plugin_updater::{Updater, UpdaterExt};

    /// A stalled connection gives up instead of leaving the button spinning.
    fn updater(app: &AppHandle, timeout: Duration) -> Result<Updater, String> {
        let app2 = app.clone();
        app.updater_builder()
            .timeout(timeout)
            // The installer ends this process without the normal exit, so save the open
            // stretch of screen time and take the tray icon away first.
            .on_before_exit(move || {
                if let Some(h) = &app2.state::<crate::history::HistoryState>().0 {
                    h.flush(Duration::from_millis(500));
                }
                let _ = app2.remove_tray_by_id(crate::tray::TRAY_ID);
            })
            .build()
            .map_err(plain)
    }

    pub async fn check(app: &AppHandle) -> Result<Option<Available>, String> {
        let update = updater(app, Duration::from_secs(20))?
            .check()
            .await
            .map_err(plain)?;
        Ok(update.map(|u| Available {
            version: u.version,
            notes: u.body,
        }))
    }

    pub async fn install(app: &AppHandle) -> Result<(), String> {
        let update = updater(app, Duration::from_secs(180))?
            .check()
            .await
            .map_err(plain)?;
        let Some(update) = update else {
            return Err("You already have the latest version.".into());
        };
        update
            .download_and_install(|_, _| {}, || {})
            .await
            .map_err(plain)?;
        // Normally not reached: the installer has closed the app by now.
        app.restart();
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Available;
    use tauri::AppHandle;

    pub async fn check(_app: &AppHandle) -> Result<Option<Available>, String> {
        Err("Updates are only available on Windows.".into())
    }

    pub async fn install(_app: &AppHandle) -> Result<(), String> {
        Err("Updates are only available on Windows.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_read_as_what_to_do() {
        assert!(plain("Signature verification failed").contains("not installed"));
        assert!(plain("error sending request").contains("try again"));
        assert!(plain("The update was signed for version 0.2.0 but the update endpoint announced version 9.0.0").contains("not installed"));
        assert!(
            plain("Could not fetch a valid release JSON from the remote")
                .contains("No update is published")
        );
        assert!(plain("operation timed out").contains("too long"));
        assert!(plain("invalid updater binary format").contains("couldn't be installed"));
    }

    #[test]
    fn updates_are_signed_https_and_version_bound() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let u = &conf["plugins"]["updater"];
        assert_eq!(u["requireSignedVersion"], true);
        assert!(u["pubkey"].as_str().is_some_and(|k| k.len() > 100));
        assert_eq!(
            u["endpoints"],
            serde_json::json!([
                "https://github.com/muffin34/blink-assist/releases/latest/download/latest.json"
            ])
        );
    }
}
