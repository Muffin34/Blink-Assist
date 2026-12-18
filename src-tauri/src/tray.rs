//! The tray icon, its tooltip and its native menu (drawn by Windows, so it costs nothing at
//! rest). Updates arrive from the engine on the UI thread; anything unchanged is skipped, so
//! in practice the icon changes at most once a minute.

use std::collections::VecDeque;
use std::sync::Mutex;

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_autostart::ManagerExt;

use crate::app_window::{self, Page};
use crate::engine::{Engine, Update};
use crate::scheduler::{State, MIN};
use crate::status::{self, TrayView};
use crate::tray_icon::{self, Icon};

const TRAY_ID: &str = "main";

/// What the tray currently shows, so unchanged updates cost nothing.
#[derive(Default)]
pub struct TrayState {
    shown: Mutex<Option<Shown>>,
    /// Updates waiting for the UI thread, oldest first.
    queue: Mutex<VecDeque<Update>>,
}

struct Shown {
    view: TrayView,
    dark: bool,
    status_item: MenuItem<Wry>,
    autostart_item: CheckMenuItem<Wry>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    app.manage(TrayState::default());
    let first = status::view(State::Idle, 0, 20 * MIN, 0);
    let dark = !tray_icon::taskbar_is_light();
    let (menu, status_item, autostart_item) = build_menu(app, &first)?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon_image(first.icon, dark))
        .tooltip(&first.status)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| on_menu(app, event.id.as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = app_window::show_app(tray.app_handle(), Page::Today);
            }
        })
        .build(app)?;

    *app.state::<TrayState>().shown.lock().unwrap() = Some(Shown {
        view: first,
        dark,
        status_item,
        autostart_item,
    });
    Ok(())
}

/// Called by the engine with its lock held: queue the update (so the queue order is the order
/// the state changed) and ask the UI thread to drain it. Never waits on the UI thread.
pub fn post(app: &AppHandle, u: Update) {
    let state = app.state::<TrayState>();
    state
        .queue
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push_back(u);
    let h = app.clone();
    let _ = app.run_on_main_thread(move || drain(&h));
}

/// Applies every queued update in order. If a menu click runs this straight away, it still
/// applies any older tick first, so a stale update can never land after a newer one.
fn drain(app: &AppHandle) {
    let state = app.state::<TrayState>();
    loop {
        let next = state
            .queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pop_front();
        match next {
            Some(u) => apply(app, u),
            None => break,
        }
    }
}

/// Applies one engine update. Runs on the UI thread.
fn apply(app: &AppHandle, u: Update) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let view = status::view(u.state, u.active_ms, u.interval_ms, u.now_ms);
    let dark = !tray_icon::taskbar_is_light();
    let state = app.state::<TrayState>();
    let mut guard = state.shown.lock().unwrap_or_else(|e| e.into_inner());
    let Some(shown) = guard.as_mut() else {
        return;
    };

    if shown.view.icon != view.icon || shown.dark != dark {
        let _ = tray.set_icon(Some(icon_image(view.icon, dark)));
    }
    if shown.view.status != view.status {
        let _ = tray.set_tooltip(Some(&view.status));
    }
    if shown.view.paused != view.paused {
        // Pause items swap for "Resume reminders": rebuild the (tiny) menu.
        if let Ok((menu, status_item, autostart_item)) = build_menu(app, &view) {
            let _ = tray.set_menu(Some(menu));
            shown.status_item = status_item;
            shown.autostart_item = autostart_item;
        }
    } else if shown.view.status != view.status {
        let _ = shown.status_item.set_text(&view.status);
    }
    shown.view = view;
    shown.dark = dark;
}

fn icon_image(icon: Icon, dark: bool) -> Image<'static> {
    Image::new_owned(
        tray_icon::render(icon, dark),
        tray_icon::SIZE,
        tray_icon::SIZE,
    )
}

type Built = (Menu<Wry>, MenuItem<Wry>, CheckMenuItem<Wry>);

fn build_menu(app: &AppHandle, view: &TrayView) -> tauri::Result<Built> {
    let status = MenuItem::with_id(app, "status", &view.status, false, None::<&str>)?;
    let autostart_on = app.autolaunch().is_enabled().unwrap_or(false);
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        "Start with Windows",
        true,
        autostart_on,
        None::<&str>,
    )?;
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let sep = || PredefinedMenuItem::separator(app);

    let menu = Menu::new(app)?;
    menu.append(&status)?;
    menu.append(&sep()?)?;
    if view.paused {
        menu.append(&item("resume", "Resume reminders")?)?;
    } else {
        menu.append(&item("pause30", "Pause for 30 minutes")?)?;
        menu.append(&item("pause60", "Pause for 1 hour")?)?;
        menu.append(&item("pause_tomorrow", "Pause until tomorrow")?)?;
    }
    menu.append(&sep()?)?;
    menu.append(&item("open", "Open dashboard")?)?;
    menu.append(&item("settings", "Settings")?)?;
    menu.append(&autostart)?;
    menu.append(&sep()?)?;
    menu.append(&item("quit", "Quit Blink Assist")?)?;
    Ok((menu, status, autostart))
}

fn on_menu(app: &AppHandle, id: &str) {
    let engine = app.state::<Engine>();
    match id {
        "pause30" => engine.command(|s, now| s.pause(Some(now + 30 * MIN))),
        "pause60" => engine.command(|s, now| s.pause(Some(now + 60 * MIN))),
        "pause_tomorrow" => {
            let left = status::ms_until_tomorrow(status::local_ms_since_midnight());
            engine.command(move |s, now| s.pause(Some(now + left)));
        }
        "resume" => engine.command(|s, _| {
            s.resume();
            None
        }),
        "open" => {
            let _ = app_window::show_app(app, Page::Today);
        }
        "settings" => {
            let _ = app_window::show_app(app, Page::Settings);
        }
        "autostart" => toggle_autostart(app),
        "quit" => app.exit(0),
        _ => {}
    }
}

/// Writes or removes the per-user Run key (no admin rights), then shows the real result.
fn toggle_autostart(app: &AppHandle) {
    let launcher = app.autolaunch();
    let on = launcher.is_enabled().unwrap_or(false);
    let _ = if on {
        launcher.disable()
    } else {
        launcher.enable()
    };
    let now_on = launcher.is_enabled().unwrap_or(false);
    let state = app.state::<TrayState>();
    let guard = state.shown.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(shown) = guard.as_ref() {
        let _ = shown.autostart_item.set_checked(now_on);
    }
}
