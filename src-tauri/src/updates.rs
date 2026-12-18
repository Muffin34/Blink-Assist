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
    if e.contains("signature") {
        "The download didn't match the project's signature, so it was not installed.".into()
    } else {
        "Couldn't reach the update server. Check your internet connection and try again.".into()
    }
}

#[cfg(windows)]
mod imp {
    use super::{plain, Available};
    use tauri::AppHandle;
    use tauri_plugin_updater::UpdaterExt;

    pub async fn check(app: &AppHandle) -> Result<Option<Available>, String> {
        let update = app.updater().map_err(plain)?.check().await.map_err(plain)?;
        Ok(update.map(|u| Available {
            version: u.version,
            notes: u.body,
        }))
    }

    pub async fn install(app: &AppHandle) -> Result<(), String> {
        let update = app.updater().map_err(plain)?.check().await.map_err(plain)?;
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
    }
}
