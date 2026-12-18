use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const APP_LABEL: &str = "app";

/// Shows the dashboard. Focuses the existing window if there is one, so it is never opened
/// twice. The window is destroyed when closed, which releases the WebView's memory.
pub fn show_app(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(APP_LABEL) {
        window.unminimize()?;
        window.show()?;
        window.set_focus()?;
        return Ok(());
    }
    WebviewWindowBuilder::new(
        app,
        APP_LABEL,
        WebviewUrl::App("src/windows/app/index.html".into()),
    )
    .title("Blink Assist")
    .inner_size(1072.0, 712.0)
    .min_inner_size(880.0, 600.0)
    .decorations(false)
    .center()
    .build()?;
    Ok(())
}
