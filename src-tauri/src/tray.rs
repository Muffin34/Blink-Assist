//! The tray icon, its tooltip and its native menu (drawn by Windows, so it costs nothing at
//! rest). Updates arrive from the engine on the UI thread; anything unchanged is skipped, so
//! in practice the icon changes at most once a minute.

use std::sync::Mutex;

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::app_window::{self, Page};
use crate::engine::Engine;
use crate::scheduler::{State, MIN};
use crate::status::{self, TrayView};
use crate::tray_icon::{self, Icon};

pub(crate) const TRAY_ID: &str = "main";

/// What the tray currently shows, so unchanged updates cost nothing.
#[derive(Default)]
pub struct TrayState {
    shown: Mutex<Option<Shown>>,
}

struct Shown {
    view: TrayView,
    dark: bool,
    /// When the taskbar colour was last read: it's re-read at most once a minute.
    dark_read_ms: u64,
    status_item: MenuItem<Wry>,
    autostart_item: CheckMenuItem<Wry>,
    today: String,
    today_item: MenuItem<Wry>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    app.manage(TrayState::default());
    let first = status::view(State::Idle, 0, 20 * MIN, 0);
    let dark = !tray_icon::taskbar_is_light();
    let today = String::from("Today: no breaks yet");
    let (menu, status_item, autostart_item, today_item) = build_menu(app, &first, &today)?;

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
        dark_read_ms: 0,
        status_item,
        autostart_item,
        today,
        today_item,
    });
    Ok(())
}

/// Applies the tray view of one engine update. Runs on the UI thread, up to four times a
/// second while a card is up, so the taskbar colour (a registry read) is checked once a
/// minute at most.
pub fn apply(app: &AppHandle, view: TrayView, now_ms: u64) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let state = app.state::<TrayState>();
    let mut guard = state.shown.lock().unwrap_or_else(|e| e.into_inner());
    let Some(shown) = guard.as_mut() else {
        return;
    };
    let dark = if now_ms.saturating_sub(shown.dark_read_ms) >= MIN || now_ms < shown.dark_read_ms {
        shown.dark_read_ms = now_ms;
        !tray_icon::taskbar_is_light()
    } else {
        shown.dark
    };

    if shown.view.icon != view.icon || shown.dark != dark {
        let _ = tray.set_icon(Some(icon_image(view.icon, dark)));
    }
    if shown.view.status != view.status {
        let _ = tray.set_tooltip(Some(&view.status));
    }
    if shown.view.paused != view.paused {
        // Pause items swap for "Resume reminders": rebuild the (tiny) menu.
        if let Ok((menu, status_item, autostart_item, today_item)) =
            build_menu(app, &view, &shown.today)
        {
            let _ = tray.set_menu(Some(menu));
            shown.status_item = status_item;
            shown.autostart_item = autostart_item;
            shown.today_item = today_item;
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

/// Sets the "Today: N of M breaks taken" line. Runs on the UI thread.
pub fn set_today(app: &AppHandle, text: String) {
    let state = app.state::<TrayState>();
    let mut guard = state.shown.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(shown) = guard.as_mut() {
        if shown.today != text {
            let _ = shown.today_item.set_text(&text);
            shown.today = text;
        }
    }
}

type Built = (Menu<Wry>, MenuItem<Wry>, CheckMenuItem<Wry>, MenuItem<Wry>);

fn build_menu(app: &AppHandle, view: &TrayView, today: &str) -> tauri::Result<Built> {
    let status = MenuItem::with_id(app, "status", &view.status, false, None::<&str>)?;
    let today_item = MenuItem::with_id(app, "today", today, false, None::<&str>)?;
    let autostart_on = crate::autostart::is_on();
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
    menu.append(&today_item)?;
    menu.append(&sep()?)?;
    if !view.paused {
        menu.append(&item("break_now", "Take a break now")?)?;
    }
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
    Ok((menu, status, autostart, today_item))
}

fn on_menu(app: &AppHandle, id: &str) {
    let engine = app.state::<Engine>();
    match id {
        "break_now" => engine.command(|s, now| s.take_break_now(now)),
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
    set_autostart(app, !crate::autostart::is_on());
}

/// Turns Start with Windows on or off, ticks the menu to match, and returns the real state.
pub fn set_autostart(app: &AppHandle, on: bool) -> bool {
    crate::autostart::set(on);
    let now_on = crate::autostart::is_on();
    let state = app.state::<TrayState>();
    let guard = state.shown.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(shown) = guard.as_ref() {
        let _ = shown.autostart_item.set_checked(now_on);
    }
    now_on
}
