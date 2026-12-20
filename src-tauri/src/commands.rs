//! The app window's commands (SPEC.md 6, "IPC commands"). Every input is checked here; the
//! window can only call what its capability file lists.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::app_window;
use crate::engine::Engine;
use crate::history::{self, HistoryState};
use crate::progress;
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
    /// Good days in a row (three in four breaks taken, one free miss a week).
    pub streak_days: u32,
}

/// Streak and badges for the Specs page and the Today flame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressView {
    pub streak: progress::Streak,
    /// Earned badges, in the order the Specs page shows them.
    pub badges: Vec<&'static str>,
    pub total_taken: u32,
    pub records: progress::Records,
}

/// The week for the Wrapped card (Monday to Sunday): the one still going on a Sunday, so it
/// lands as a Sunday recap, and otherwise the last full week.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WrappedView {
    /// How many days ago that Monday was.
    pub starts_days_ago: u32,
    pub taken: u32,
    pub due: u32,
    /// Days with at least 3 breaks due and three in four taken.
    pub good_days: u32,
    /// Time spent looking away: breaks taken times the break length.
    pub rest_minutes: u32,
    pub screen_minutes: u32,
    /// The longest streak up to the end of that week.
    pub best_streak: u32,
    /// The weekday (Monday 0) with the most breaks taken, and how many; none without any.
    pub best_day: Option<u8>,
    pub best_day_taken: u32,
    /// The longest stretch of screen time without a break that week.
    pub longest_stretch_minutes: u32,
    /// More breaks taken than in any other week this PC remembers.
    pub best_week_ever: bool,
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
    /// False when Windows wouldn't take the saved shortcut (another app has it).
    pub shortcut_works: bool,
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
    let (days, wd) = h.days_with_weekdays(wall, since, MAX_DAYS as usize);
    let streak = progress::streak(&days, &wd).current;
    today(&totals, next, day_start, &breaks, &spans, streak)
}

#[tauri::command]
pub async fn get_progress(app: AppHandle) -> ProgressView {
    let Some(h) = hist(&app) else {
        return progress_view(&[], &[], &mut progress::Kept::default(), 0);
    };
    let (read, earlier) = h.kept();
    let (wall, since) = now();
    let (days, wd) = h.days_with_weekdays(wall, since, MAX_DAYS as usize);
    let mut kept = read.clone();
    let view = progress_view(&days, &wd, &mut kept, earlier);
    if kept != read {
        h.keep(&read, &kept);
    }
    view
}

/// Works out the streak and badges, adds them to what was kept (pruned history can't take
/// them away), and shows the two together.
fn progress_view(
    days: &[DayTotals],
    wd: &[progress::Weekday],
    kept: &mut progress::Kept,
    earlier_taken: u32,
) -> ProgressView {
    let mut streak = progress::streak(days, wd);
    streak.best = streak.best.max(kept.best);
    let badges = progress::badges(days, wd, streak.best, earlier_taken);
    kept.merge(streak.best, &badges);
    kept.merge_records(progress::records(days, wd));
    ProgressView {
        records: progress::Records {
            best_day: kept.best_day,
            best_week: kept.best_week,
            best_streak: streak.best,
        },
        streak,
        badges: kept.badges(),
        total_taken: days.iter().map(|d| d.taken).sum::<u32>() + earlier_taken,
    }
}

#[tauri::command]
pub async fn get_wrapped(app: AppHandle) -> WrappedView {
    let break_sec = app.state::<SettingsState>().get().break_sec;
    let Some(h) = hist(&app) else {
        return wrapped(&[], &[], break_sec, 0);
    };
    let kept_best_week = h.kept().0.best_week;
    let (wall, since) = now();
    let n = MAX_DAYS as usize;
    let (days, wd) = h.days_with_weekdays(wall, since, n);
    wrapped(&days, &wd, break_sec, kept_best_week)
}

/// The index just after the Wrapped week: today on a Sunday, otherwise last Sunday.
fn last_week_end(wd: &[progress::Weekday]) -> usize {
    match wd.last().copied() {
        Some(6) => wd.len(),
        today => wd.len().saturating_sub(usize::from(today.unwrap_or(0)) + 1),
    }
}

fn wrapped(
    days: &[DayTotals],
    wd: &[progress::Weekday],
    break_sec: u32,
    kept_best_week: u32,
) -> WrappedView {
    let end = last_week_end(wd);
    let start = end.saturating_sub(7);
    let week = days.get(start..end).unwrap_or(&[]);
    let taken: u32 = week.iter().map(|d| d.taken).sum();
    let best = week
        .iter()
        .enumerate()
        .max_by_key(|&(i, d)| (d.taken, std::cmp::Reverse(i)))
        .filter(|(_, d)| d.taken > 0);
    let ever = progress::records(days, wd).best_week.max(kept_best_week);
    WrappedView {
        best_day: best.and_then(|(i, _)| wd.get(start + i).copied()),
        best_day_taken: best.map_or(0, |(_, d)| d.taken),
        longest_stretch_minutes: week
            .iter()
            .map(|d| d.longest_stretch_minutes())
            .max()
            .unwrap_or(0),
        // A first week is trivially the best: it needs an earlier week to beat. (The kept
        // record may already hold this very week.)
        best_week_ever: taken > 0
            && taken >= ever
            && (days[..start].iter().any(|d| d.taken > 0)
                // History starts with this week: only the kept record knows what came before.
                || (start == 0 && kept_best_week > 0)),
        starts_days_ago: (days.len() - start).saturating_sub(1) as u32,
        taken,
        due: week.iter().map(|d| d.due).sum(),
        good_days: week
            .iter()
            .filter(|d| d.due >= progress::MIN_DUE && d.is_good())
            .count() as u32,
        rest_minutes: (u64::from(taken) * u64::from(break_sec)).div_ceil(60) as u32,
        screen_minutes: week.iter().map(|d| d.screen_minutes()).sum(),
        best_streak: progress::streak(&days[..end.min(days.len())], &wd[..end.min(wd.len())]).best,
    }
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
    let settings = app.state::<SettingsState>().get();
    SettingsView {
        shortcut_works: crate::shortcut::is_registered(&settings.shortcut),
        start_with_windows: crate::autostart::is_on(),
        settings,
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
    // The same one is tried again if Windows refused it earlier (another app may have let go).
    if settings.shortcut != old.shortcut {
        if let Err(e) = crate::shortcut::set(&app, &settings.shortcut) {
            let _ = crate::shortcut::set(&app, &old.shortcut);
            return Err(e);
        }
    } else if !crate::shortcut::is_registered(&settings.shortcut) {
        let _ = crate::shortcut::set(&app, &settings.shortcut);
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

/// The largest image the Wrapped card may save; its PNG is a few hundred KB.
const IMAGE_MAX: usize = 8 * 1024 * 1024;
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Whether bytes are a PNG of an allowed size: the only thing `save_image` writes.
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.len() <= IMAGE_MAX && bytes.len() > PNG_MAGIC.len() && bytes.starts_with(PNG_MAGIC)
}

/// Saves the Wrapped image the window drew, as a PNG, where the user picks. `Ok(None)` when
/// the user cancels. The bytes arrive raw, and anything but a PNG is refused.
#[tauri::command]
pub async fn save_image(
    app: AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<Option<String>, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("That image couldn't be saved.".into());
    };
    if !is_png(bytes) {
        return Err("That image couldn't be saved.".into());
    }
    let Some(picked) = app
        .dialog()
        .file()
        .set_title("Save your week")
        .add_filter("PNG image", &["png"])
        .set_file_name("blink-assist-wrapped.png")
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes)
        .map_err(|_| "The image couldn't be saved there. Try another folder.".to_string())?;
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
        // Streaks and badges start over, so Specs takes off what they unlocked.
        let s = app.state::<SettingsState>().get();
        if s.outfit != crate::settings::Outfit::default() {
            let settings = Settings {
                outfit: crate::settings::Outfit::default(),
                ..s
            };
            apply_settings(&app, settings, true);
        }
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

/// Settings' "Play test sound": the card's sound, now, even with Sounds off. False when
/// Windows could not play it.
#[tauri::command]
pub fn play_test_sound() -> bool {
    crate::sounds::play(crate::sounds::Cue::Appear)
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

    fn day(taken: u32, due: u32) -> DayTotals {
        DayTotals {
            taken,
            due,
            screen_ms: 60 * MIN,
            ..DayTotals::default()
        }
    }

    #[test]
    fn only_png_images_are_saved() {
        let mut png = PNG_MAGIC.to_vec();
        png.extend_from_slice(&[0; 32]);
        assert!(is_png(&png));
        assert!(!is_png(PNG_MAGIC));
        assert!(!is_png(b"GIF89a................"));
        assert!(!is_png(b"<svg onload=alert(1)>"));
        let mut huge = png.clone();
        huge.resize(IMAGE_MAX + 1, 0);
        assert!(!is_png(&huge));
    }

    #[test]
    fn wrapped_covers_last_monday_to_sunday() {
        // Ten days ending on a Wednesday: last week is days 0..7, this week 7..10.
        let mut days = vec![day(0, 0); 10];
        for d in &mut days[0..7] {
            *d = day(4, 4);
        }
        days[2] = day(1, 4);
        days[8] = day(9, 9); // this week, not in last week
        days[3].longest_stretch_ms = 60 * MIN;
        let wd = progress::weekdays(10, 2);
        assert_eq!((wd[0], wd[7]), (0, 0));
        let w = wrapped(&days, &wd, 20, 0);
        assert_eq!(w.starts_days_ago, 9);
        assert_eq!((w.taken, w.due, w.good_days), (25, 28, 6));
        assert_eq!(w.rest_minutes, 9); // 25 x 20 s = 8 min 20 s, rounded up
        assert_eq!(w.screen_minutes, 7 * 60);
        assert_eq!(w.best_streak, 6);
        // Monday took four, first among the days that tied.
        assert_eq!((w.best_day, w.best_day_taken), (Some(0), 4));
        assert_eq!(w.longest_stretch_minutes, 60);
        // Nothing before that week to beat yet.
        assert!(!w.best_week_ever);
        assert!(wrapped(&days, &wd, 20, 20).best_week_ever);
        assert!(!wrapped(&days, &wd, 20, 26).best_week_ever);
    }

    #[test]
    fn on_a_sunday_wrapped_is_the_week_still_going() {
        let mut days = vec![day(4, 4); 9];
        days[8] = day(7, 7);
        // Nine days ending on a Sunday: this week is days 2..9.
        let wd = progress::weekdays(9, 6);
        let w = wrapped(&days, &wd, 20, 0);
        assert_eq!(w.starts_days_ago, 6);
        assert_eq!(w.taken, 6 * 4 + 7);
        assert_eq!((w.best_day, w.best_day_taken), (Some(6), 7));
    }

    #[test]
    fn wrapped_and_progress_are_empty_without_history() {
        let w = wrapped(&[], &[], 20, 0);
        assert_eq!(
            (w.taken, w.due, w.rest_minutes, w.best_day),
            (0, 0, 0, None)
        );
        assert!(!w.best_week_ever);
        let p = progress_view(&[], &[], &mut progress::Kept::default(), 0);
        assert_eq!(p.streak, progress::Streak::default());
        assert!(p.badges.is_empty());
        // With the history pruned, what was earned and the breaks taken stay.
        let mut kept = progress::Kept {
            best: 12,
            badges: vec!["week-one".into()],
            best_day: 15,
            best_week: 70,
        };
        let p2 = progress_view(&[], &[], &mut kept, 150);
        assert_eq!(p2.streak.best, 12);
        assert_eq!(
            (
                p2.records.best_day,
                p2.records.best_week,
                p2.records.best_streak
            ),
            (15, 70, 12)
        );
        assert_eq!(p2.total_taken, 150);
        assert_eq!(
            p2.badges,
            ["first-blink", "warming-up", "week-one", "hundred-club"]
        );
        assert!(kept.badges.contains(&"hundred-club".to_string()));
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v["streak"]["bandaged"], false);
        assert!(v.get("totalTaken").is_some());
        let v = serde_json::to_value(&w).unwrap();
        assert!(v.get("bestDay").unwrap().is_null());
        assert!(v.get("startsDaysAgo").is_some());
    }
}
