use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

pub const APP_LABEL: &str = "app";
pub const WELCOME_LABEL: &str = "welcome";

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

/// The page the tray asked for most recently, kept until the dashboard collects it. An event
/// alone can be lost if the window is still loading and not listening yet.
#[derive(Default)]
pub struct RequestedPage(Mutex<Option<Page>>);

/// Called once by the dashboard when it is ready; returns the page to show, if any.
#[tauri::command]
pub fn take_requested_page(requested: State<'_, RequestedPage>) -> Option<&'static str> {
    requested
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .map(Page::id)
}

/// Shows the dashboard on `page`. Focuses the existing window if there is one, so it is never
/// opened twice. The window is destroyed when closed, which releases the WebView's memory.
pub fn show_app(app: &AppHandle, page: Page) -> tauri::Result<()> {
    *app.state::<RequestedPage>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(page);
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
        .additional_browser_args(&crate::browser_args())
        .build()?;
    Ok(())
}

/// The first-run Welcome (SPEC.md 4): a small window, shown once.
pub fn show_welcome(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(WELCOME_LABEL) {
        window.set_focus()?;
        return Ok(());
    }
    WebviewWindowBuilder::new(
        app,
        WELCOME_LABEL,
        WebviewUrl::App("src/windows/app/index.html#welcome".into()),
    )
    .title("Welcome to Blink Assist")
    .inner_size(480.0, 500.0)
    .resizable(false)
    .decorations(false)
    .center()
    .additional_browser_args(&crate::browser_args())
    .build()?;
    Ok(())
}
