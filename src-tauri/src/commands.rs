//! The app window's commands (SPEC.md 6, "IPC commands"). Every input is checked here; the
//! window can only call what its capability file lists.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::app_window;
use crate::engine::Engine;
use crate::history::{self, HistoryState};
use crate::scheduler::MIN;
use crate::settings::{Settings, SettingsState};
use crate::stats::{self, BreakRec, DayTotals, SpanRec};
use crate::status;
use crate::tray;

/// The most days the History page can ask for.
pub const MAX_DAYS: u32 = 366;

/// A break on the day timeline. `minute` is minutes since local midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TimelineBreak {
    pub minute: u32,
    pub outcome: &'static str,
}

/// Today's totals for the Today page. JSON field names match `src/lib/api/types.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodaySummary {
    pub breaks_taken: u32,
    pub breaks_due: u32,
    pub screen_minutes: u32,
    pub longest_stretch_minutes: u32,
    pub next_break_in_minutes: Option<u32>,
    /// Stretches of screen time as [start, end] minutes since local midnight.
    pub spans: Vec<[u32; 2]>,
    pub breaks: Vec<TimelineBreak>,
    /// Good days in a row (three in four breaks taken).
    pub streak_days: u32,
}

/// One day on the History page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DaySummary {
    pub taken: u32,
    pub due: u32,
    pub screen_minutes: u32,
}

/// The Settings page's view: the saved settings plus Start with Windows, which lives in
/// the Windows registry rather than the database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub settings: Settings,
    pub start_with_windows: bool,
}

fn now() -> (u64, u64) {
    (history::wall_now_ms(), status::local_ms_since_midnight())
}

fn hist(app: &AppHandle) -> Option<std::sync::Arc<history::History>> {
    app.state::<HistoryState>().0.clone()
}

/// Async, so the database read runs off the UI thread.
#[tauri::command]
pub async fn get_today(app: AppHandle) -> TodaySummary {
    let next = app.state::<Engine>().next_break_in_ms();
    let (wall, since) = now();
    let Some(h) = hist(&app) else {
        return today(&DayTotals::default(), next, 0, &[], &[], 0);
    };
    let (day_start, breaks, spans) = h.today_rows(wall, since);
    let totals = stats::day_totals(day_start, day_start + stats::DAY_MS, &breaks, &spans);
    let streak = stats::streak(&h.days(wall, since, MAX_DAYS as usize));
    today(&totals, next, day_start, &breaks, &spans, streak)
}

fn today(
    t: &DayTotals,
    next_break_in_ms: Option<u64>,
    day_start: u64,
    breaks: &[BreakRec],
    spans: &[SpanRec],
    streak_days: u32,
) -> TodaySummary {
    let day_end = day_start + stats::DAY_MS;
    let minute = |ms: u64| {
        (ms.clamp(day_start, day_end) - day_start)
            .div_ceil(MIN)
            .min(1440) as u32
    };
    let minute_floor = |ms: u64| ((ms.clamp(day_start, day_end) - day_start) / MIN) as u32;
    TodaySummary {
        breaks_taken: t.taken,
        breaks_due: t.due,
        screen_minutes: t.screen_minutes(),
        longest_stretch_minutes: t.longest_stretch_minutes(),
        // Rounded up, so "1 min" shows until the card appears rather than "0 min".
        next_break_in_minutes: next_break_in_ms.map(|ms| ms.div_ceil(60_000) as u32),
        spans: spans
            .iter()
            .filter(|s| s.end > day_start && s.start < day_end)
            .map(|s| [minute_floor(s.start), minute(s.end)])
            .collect(),
        breaks: breaks
            .iter()
            .filter(|b| b.due_at >= day_start && b.due_at < day_end)
            .map(|b| TimelineBreak {
                minute: minute_floor(b.due_at),
                outcome: b.outcome.as_str(),
            })
            .collect(),
        streak_days,
    }
}

/// The last `days` days (1 to 366), oldest first; the last one is today.
#[tauri::command]
pub async fn get_history(app: AppHandle, days: u32) -> Result<Vec<DaySummary>, String> {
    if !(1..=MAX_DAYS).contains(&days) {
        return Err(format!("days must be between 1 and {MAX_DAYS}"));
    }
    let (wall, since) = now();
    let totals = hist(&app).map_or_else(
        || vec![DayTotals::default(); days as usize],
        |h| h.days(wall, since, days as usize),
    );
    Ok(totals.iter().map(day_summary).collect())
}

fn day_summary(t: &DayTotals) -> DaySummary {
    DaySummary {
        taken: t.taken,
        due: t.due,
        screen_minutes: t.screen_minutes(),
    }
}

#[tauri::command]
pub async fn get_settings(app: AppHandle) -> SettingsView {
    SettingsView {
        settings: app.state::<SettingsState>().get(),
        start_with_windows: crate::autostart::is_on(),
    }
}

/// Validates and applies new settings. Returns what is now in use.
#[tauri::command]
pub async fn set_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    settings.validate()?;
    let old = app.state::<SettingsState>().get();
    // Whether the Welcome was seen is only changed by finishing it.
    let settings = Settings {
        welcomed: old.welcomed,
        ..settings
    };
    // A new shortcut must be taken by Windows before it is saved; otherwise the old one stays.
    if settings.shortcut != old.shortcut {
        if let Err(e) = crate::shortcut::set(&app, &settings.shortcut) {
            let _ = crate::shortcut::set(&app, &old.shortcut);
            return Err(e);
        }
    }
    apply_settings(&app, settings.clone(), true);
    Ok(settings)
}

/// "Restore 20-20-20 defaults": the reminder timings and quiet rule, nothing else.
#[tauri::command]
pub async fn restore_defaults(app: AppHandle) -> Settings {
    let settings = app.state::<SettingsState>().get().with_reminder_defaults();
    apply_settings(&app, settings.clone(), true);
    settings
}

#[tauri::command]
pub async fn set_start_with_windows(app: AppHandle, on: bool) -> bool {
    tray::set_autostart(&app, on)
}

/// Uses the settings everywhere: the engine, the history thread (which saves them), and
/// any open window (so the Day/Night choice follows at once).
pub fn apply_settings(app: &AppHandle, settings: Settings, save: bool) {
    let engine = app.state::<Engine>();
    let s = settings.clone();
    engine.command(move |sch, _| {
        #[allow(unused_mut)]
        let mut c = s.config(sch.config());
        // Debug builds only: BLINK_DEBUG_INTERVAL_S=10 makes a card come every 10 s of use,
        // for trying the card without waiting 20 minutes. Release builds ignore it.
        #[cfg(debug_assertions)]
        if let Some(secs) = std::env::var("BLINK_DEBUG_INTERVAL_S")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
        {
            c.interval_ms = secs.max(1) * 1000;
        }
        sch.set_config(c);
        None
    });
    engine.set_respect_fullscreen(settings.respect_fullscreen);
    app.state::<SettingsState>().set(settings.clone());
    if save {
        if let Some(h) = hist(app) {
            h.save_settings(settings.clone());
        }
    }
    let _ = app.emit_to(app_window::APP_LABEL, "settings", &settings);
    let _ = app.emit_to(app_window::WELCOME_LABEL, "settings", &settings);
}

/// Shows the save dialog and writes the CSV. `Ok(None)` when the user cancels.
#[tauri::command]
pub async fn export_csv(app: AppHandle) -> Result<Option<String>, String> {
    let h = hist(&app).ok_or("History isn't available on this PC.")?;
    let Some(picked) = app
        .dialog()
        .file()
        .set_title("Save your history")
        .add_filter("CSV file", &["csv"])
        .set_file_name("blink-assist-history.csv")
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    h.export(path.clone())?;
    Ok(Some(
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    ))
}

/// Deletes all breaks and screen time. The window asks the user to confirm first.
#[tauri::command]
pub async fn delete_history(app: AppHandle) -> Result<(), String> {
    let h = hist(&app).ok_or("History isn't available on this PC.")?;
    if h.delete_all() {
        Ok(())
    } else {
        Err("History couldn't be deleted. Try again.".into())
    }
}

/// The Welcome window was closed with "Got it": never show it again.
#[tauri::command]
pub async fn finish_welcome(app: AppHandle) {
    let settings = Settings {
        welcomed: true,
        ..app.state::<SettingsState>().get()
    };
    apply_settings(&app, settings, true);
}

/// "Show me a reminder" on the Welcome window, and the dashboard's take-a-break button.
#[tauri::command]
pub async fn take_break_now(app: AppHandle) {
    app.state::<Engine>().command(|s, _| s.take_break_now());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recorder::BreakOutcome;

    fn empty() -> TodaySummary {
        today(&DayTotals::default(), None, 0, &[], &[], 0)
    }

    #[test]
    fn today_serialises_with_the_frontend_field_names() {
        let json = serde_json::to_value(empty()).unwrap();
        let mut keys: Vec<_> = json.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "breaks",
                "breaksDue",
                "breaksTaken",
                "longestStretchMinutes",
                "nextBreakInMinutes",
                "screenMinutes",
                "spans",
                "streakDays"
            ]
        );
        assert_eq!(json["nextBreakInMinutes"], serde_json::Value::Null);
    }

    #[test]
    fn next_break_rounds_up_to_whole_minutes() {
        let mins =
            |ms| today(&DayTotals::default(), Some(ms), 0, &[], &[], 0).next_break_in_minutes;
        assert_eq!(mins(0), Some(0));
        assert_eq!(mins(1), Some(1));
        assert_eq!(mins(60_000), Some(1));
        assert_eq!(mins(60_001), Some(2));
        assert_eq!(mins(20 * 60_000), Some(20));
    }

    #[test]
    fn the_timeline_is_in_minutes_since_midnight_and_clipped_to_today() {
        let day = 100 * stats::DAY_MS;
        let spans = [
            // From yesterday 23:50 to 00:10.
            SpanRec {
                start: day - 10 * MIN,
                end: day + 10 * MIN,
            },
            SpanRec {
                start: day + 9 * 60 * MIN,
                end: day + 9 * 60 * MIN + 30 * 1000,
            },
        ];
        let breaks = [
            BreakRec {
                due_at: day - MIN,
                ended_at: day,
                outcome: BreakOutcome::Taken,
            },
            BreakRec {
                due_at: day + 61 * MIN,
                ended_at: day + 62 * MIN,
                outcome: BreakOutcome::Snoozed,
            },
        ];
        let t = today(&DayTotals::default(), None, day, &breaks, &spans, 3);
        assert_eq!(t.spans, [[0, 10], [540, 541]]);
        assert_eq!(
            t.breaks,
            [TimelineBreak {
                minute: 61,
                outcome: "snoozed"
            }]
        );
        assert_eq!(t.streak_days, 3);
    }

    #[test]
    fn day_summaries_use_the_frontend_names() {
        let json = serde_json::to_value(day_summary(&DayTotals::default())).unwrap();
        assert!(json.get("screenMinutes").is_some());
    }
}
