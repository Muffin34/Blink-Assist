use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub const APP_LABEL: &str = "app";

/// The dashboard page to open on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Today,
    Settings,
}

impl Page {
    fn id(self) -> &'static str {
        match self {
            Page::Today => "today",
            Page::Settings => "settings",
        }
    }
}

/// Shows the dashboard on `page`. Focuses the existing window if there is one, so it is never
/// opened twice. The window is destroyed when closed, which releases the WebView's memory.
pub fn show_app(app: &AppHandle, page: Page) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(APP_LABEL) {
        window.emit_to(APP_LABEL, "navigate", page.id())?;
        window.unminimize()?;
        window.show()?;
        window.set_focus()?;
        return Ok(());
    }
    let url = format!("src/windows/app/index.html#{}", page.id());
    WebviewWindowBuilder::new(app, APP_LABEL, WebviewUrl::App(url.into()))
        .title("Blink Assist")
        .inner_size(1072.0, 712.0)
        .min_inner_size(880.0, 600.0)
        .decorations(false)
        .center()
        .build()?;
    Ok(())
}
