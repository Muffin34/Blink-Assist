//! The reminder card window (SPEC.md 4): top-right of the monitor that holds the cursor,
//! inside the work area, always on top, never in the taskbar, and never focused
//! (`focusable(false)` makes Windows give it `WS_EX_NOACTIVATE`), so typing keeps going to
//! the app you were in.
//!
//! The window is created a few seconds before it is due, hidden, so it appears at once, and it
//! is destroyed when the break ends, which releases the WebView's memory.

use crate::Hardened;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl,
    WebviewWindowBuilder,
};

use crate::engine::{Engine, Update};
use crate::scheduler::{Config, Event, Outcome, State as SchedState, MIN};
use crate::settings::{Outfit, SettingsState, Voice};
use crate::sounds::Cue;
use crate::status;

/// Card windows are labelled "reminder-1", "reminder-2"... (see `Card::label`).
const LABEL: &str = "reminder";
/// The window: the 360 px card plus 8 px around it for its shadow (see reminder.css).
const WIN_W: f64 = 376.0;
const WIN_H: f64 = 296.0;
/// 8 px here plus the 8 px shadow margin puts the card 16 px from the screen edges.
const EDGE_GAP: f64 = 8.0;
/// Pre-create the hidden window when the card is this close (one 5 s tick plus margin).
const PRECREATE_MS: u64 = 8_000;
/// How long the "Break taken" pill stays before the window closes.
const PILL_MS: u64 = 2_500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Run,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CardOutcome {
    Taken,
    Snoozed,
    Skipped,
}

/// What the card shows. Matches `CardState` in `src/windows/reminder/card.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardState {
    pub phase: Phase,
    pub remaining_ms: u64,
    pub break_ms: u64,
    pub paused: bool,
    pub outcome: Option<CardOutcome>,
    pub next_minutes: u64,
    /// The Snooze button's length, in minutes.
    pub snooze_minutes: u64,
    /// Day or night from the Appearance setting; `None` follows Windows.
    pub night: Option<bool>,
    /// The words the card speaks in.
    pub voice: Voice,
    /// Whether to show the breathing ring.
    pub breathing: bool,
    /// What Specs wears.
    pub outfit: Outfit,
    /// A plain eye break, or the longer stand-up break.
    pub kind: BreakKind,
    /// How long reminders were held (fullscreen, a game) before this card; 0 if not.
    pub held_minutes: u64,
    /// Mix eye exercises into the breaks.
    pub exercises: bool,
    /// Show an eye fact on the card.
    pub facts: bool,
    /// This card's place in the exercise and eye-fact rotation. Kept here rather than in
    /// the card's own storage, which would start another WebView2 process.
    pub number: u64,
    /// Strict breaks: how many times input started this card's countdown again.
    pub restarts: u32,
    /// The first card since you came back from being away.
    pub back: bool,
    /// Today so far: breaks taken, and breaks that came due (taken, skipped or missed).
    pub day_taken: u32,
    pub day_due: u32,
    /// Which way the pointer is from Specs, as a unit vector times 100 (x right, y down),
    /// while you are using it; `None` otherwise. Specs' eyes follow it.
    pub gaze: Option<[i8; 2]>,
}

/// Today's totals, kept up to date by the history thread for the next card.
static DAY_TAKEN: AtomicU32 = AtomicU32::new(0);
static DAY_DUE: AtomicU32 = AtomicU32::new(0);

/// Called whenever today's totals change.
pub fn set_day(taken: u32, due: u32) {
    DAY_TAKEN.store(taken, Ordering::Relaxed);
    DAY_DUE.store(due, Ordering::Relaxed);
}

/// Adds today's totals, for Specs' greeting.
fn with_day(s: CardState) -> CardState {
    CardState {
        day_taken: DAY_TAKEN.load(Ordering::Relaxed),
        day_due: DAY_DUE.load(Ordering::Relaxed),
        ..s
    }
}

/// Where Specs sits in the card window, in logical pixels from its top-left corner.
const SPECS_AT: (f64, f64) = (52.0, 50.0);

/// The pointer's direction from Specs on the card. Read only while you are using the mouse
/// or keyboard during a break, four times a second at most.
fn gaze(app: &AppHandle, w: &tauri::WebviewWindow) -> Option<[i8; 2]> {
    let c = app.cursor_position().ok()?;
    let p = w.outer_position().ok()?;
    let scale = w.scale_factor().ok()?;
    let dx = c.x - (f64::from(p.x) + SPECS_AT.0 * scale);
    let dy = c.y - (f64::from(p.y) + SPECS_AT.1 * scale);
    let len = dx.hypot(dy);
    if len < 1.0 {
        return None;
    }
    let unit = |v: f64| (v / len * 100.0).round().clamp(-100.0, 100.0) as i8;
    Some([unit(dx), unit(dy)])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BreakKind {
    #[default]
    Eyes,
    Standup,
}

/// The running card, if a break is on.
pub fn running(u: &Update) -> Option<CardState> {
    match u.state {
        SchedState::Breaking {
            remaining_ms,
            paused,
            ..
        } => Some(CardState {
            phase: Phase::Run,
            remaining_ms,
            break_ms: if u.break_info.standup {
                u.config.standup_ms
            } else {
                u.config.break_ms
            },
            paused,
            outcome: None,
            next_minutes: u.config.interval_ms.div_ceil(MIN),
            snooze_minutes: u.config.snooze_ms.div_ceil(MIN),
            night: None,
            voice: Voice::default(),
            breathing: false,
            outfit: Outfit::default(),
            kind: if u.break_info.standup {
                BreakKind::Standup
            } else {
                BreakKind::Eyes
            },
            held_minutes: u.break_info.held_ms / MIN,
            exercises: true,
            facts: true,
            number: 0,
            restarts: u.break_info.restarts,
            back: u.break_info.back,
            day_taken: 0,
            day_due: 0,
            gaze: None,
        }),
        _ => None,
    }
}

/// The closing pill, or `None` when the card should just disappear (missed, or hidden
/// because of fullscreen or a pause).
pub fn finished(outcome: Outcome, config: &Config) -> Option<CardState> {
    let (o, next) = match outcome {
        Outcome::Taken => (CardOutcome::Taken, config.interval_ms),
        Outcome::Skipped => (CardOutcome::Skipped, config.interval_ms),
        Outcome::Snoozed => (CardOutcome::Snoozed, config.snooze_ms),
        Outcome::Missed | Outcome::Interrupted => return None,
    };
    Some(CardState {
        phase: Phase::Done,
        remaining_ms: 0,
        break_ms: config.break_ms,
        paused: false,
        outcome: Some(o),
        next_minutes: next.div_ceil(MIN),
        snooze_minutes: config.snooze_ms.div_ceil(MIN),
        night: None,
        voice: Voice::default(),
        breathing: false,
        outfit: Outfit::default(),
        kind: BreakKind::Eyes,
        held_minutes: 0,
        exercises: true,
        facts: true,
        number: 0,
        restarts: 0,
        back: false,
        day_taken: 0,
        day_due: 0,
        gaze: None,
    })
}

/// Whether the card is due within a few seconds, so the window should exist (hidden) already.
pub fn near_due(u: &Update) -> bool {
    match u.state {
        SchedState::Counting => u.config.interval_ms.saturating_sub(u.active_ms) <= PRECREATE_MS,
        SchedState::Snoozed { until } => until.saturating_sub(u.now_ms) <= PRECREATE_MS,
        // Quiet has ended and the card shows after the short grace period.
        SchedState::Held {
            quiet_ended_at: Some(_),
        } => true,
        _ => false,
    }
}

/// Top-right corner of a work area (physical pixels), `gap` from its top and right edges.
pub fn place(work_pos: (i32, i32), work_size: (u32, u32), win: (u32, u32), gap: u32) -> (i32, i32) {
    let right = work_pos.0 + work_size.0 as i32;
    let x = (right - win.0 as i32 - gap as i32).max(work_pos.0);
    (x, work_pos.1 + gap as i32)
}

/// Card window bookkeeping, only touched on the UI thread.
#[derive(Default)]
pub struct CardWindow(Mutex<Card>);

#[derive(Default)]
struct Card {
    /// Set while the closing pill is up.
    done: Option<CardState>,
    /// Bumped on every show and hide, so a late "close after the pill" for an old card never
    /// closes a newer one.
    generation: u64,
    /// The current card window. Every card gets a fresh label ("reminder-3"), because closing
    /// a window is not instant: reusing a label could show a card in a window that is about
    /// to be destroyed.
    label: Option<String>,
    windows_made: u64,
    /// When the current card appeared, and whether its countdown has started: the
    /// "look away" cue plays once, when you stop typing, if that comes after the card.
    shown_at: u64,
    counting: bool,
    /// The rotation number of the card on screen; 0 before the first card.
    number: u64,
    /// Strict-break restarts already answered with Specs' "uh-oh".
    restarts: u32,
}

/// Where the rotation starts when the app starts: a spot that changes from minute to
/// minute, so a restart doesn't always begin with the same fact.
fn first_number() -> u64 {
    crate::history::wall_now_ms() / MIN % 100_000 + 1
}

/// The countdown starting this soon after the card appeared is covered by the card's own
/// sound: a second cue would cut it off.
const LOOK_AWAY_CUE_AFTER_MS: u64 = 1_500;

/// The sound for a card's ending: a done break says "look back", a choice you made gets a
/// soft click, and a card that just goes (missed, fullscreen, paused) stays silent.
pub fn ending_cue(outcome: Outcome) -> Option<Cue> {
    match outcome {
        Outcome::Taken => Some(Cue::LookBack),
        Outcome::Snoozed | Outcome::Skipped => Some(Cue::Dismiss),
        Outcome::Missed | Outcome::Interrupted => None,
    }
}

/// Whether the countdown's first step, `since_shown` ms after the card appeared, gets the
/// "look away" cue.
pub fn look_away_cue(since_shown: u64) -> bool {
    since_shown >= LOOK_AWAY_CUE_AFTER_MS
}

fn sound(app: &AppHandle, cue: Cue) {
    let s = app.state::<SettingsState>().get();
    if s.sounds {
        let _ = crate::sounds::play(cue, s.volume);
    }
}

pub fn apply(app: &AppHandle, u: Update) {
    let state = app.state::<CardWindow>();
    let mut card = state.0.lock().unwrap_or_else(|e| e.into_inner());
    match u.event {
        Some(Event::Show) => {
            card.generation += 1;
            card.done = None;
            card.number = match card.number {
                0 => first_number(),
                n => n + 1,
            };
            let prepared = current(app, &card).is_some();
            if let Err(e) = show(app, &mut card) {
                eprintln!("reminder card could not be shown: {e}");
            }
            send(app, &card, running(&u));
            if crate::perf_log() {
                // From the tick that found the break due (it is timed to land on the due
                // time) to the call that shows the window returning.
                let ms = crate::activity::now_ms().saturating_sub(u.now_ms);
                eprintln!("perf card_shown_ms={ms} prepared={prepared}");
            }
            card.shown_at = crate::activity::now_ms();
            card.counting = false;
            card.restarts = 0;
            sound(app, Cue::Appear);
        }
        Some(Event::Hide(outcome)) => {
            card.generation += 1;
            if let Some(cue) = ending_cue(outcome) {
                sound(app, cue);
            }
            match finished(outcome, &u.config) {
                Some(pill) => {
                    card.done = Some(pill);
                    send(app, &card, Some(pill));
                    // Only the small pill is drawn now: let clicks reach whatever is under
                    // the rest of the (transparent) window.
                    if let Some(w) = current(app, &card) {
                        let _ = w.set_ignore_cursor_events(true);
                    }
                    close_later(app, card.generation);
                }
                None => {
                    card.done = None;
                    close(app, &mut card);
                }
            }
        }
        None => {
            if let Some(running) = running(&u) {
                if running.restarts > card.restarts {
                    card.restarts = running.restarts;
                    sound(app, Cue::Caught);
                }
                if !card.counting && running.remaining_ms < running.break_ms {
                    card.counting = true;
                    if look_away_cue(crate::activity::now_ms().saturating_sub(card.shown_at)) {
                        sound(app, Cue::LookAway);
                    }
                }
                send(app, &card, Some(running));
            } else if card.done.is_none() {
                if near_due(&u) {
                    let _ = create_hidden(app, &mut card);
                } else {
                    // A pre-created card that is no longer due (you stepped away, or paused).
                    close(app, &mut card);
                }
            }
        }
    }
}

fn current(app: &AppHandle, card: &Card) -> Option<tauri::WebviewWindow> {
    card.label
        .as_deref()
        .and_then(|l| app.get_webview_window(l))
}

fn send(app: &AppHandle, card: &Card, state: Option<CardState>) {
    if let (Some(s), Some(label)) = (state, card.label.as_deref()) {
        let gaze = if s.paused {
            app.get_webview_window(label).and_then(|w| gaze(app, &w))
        } else {
            None
        };
        let s = with_day(CardState {
            number: card.number,
            gaze,
            ..s
        });
        let _ = app.emit_to(label, "reminder", with_look(app, s));
    }
}

/// Adds the look the user chose (SPEC.md 10: the card follows the Appearance setting).
fn with_look(app: &AppHandle, s: CardState) -> CardState {
    let settings = app.state::<SettingsState>().get();
    CardState {
        night: settings.night(status::local_ms_since_midnight()),
        voice: settings.voice,
        breathing: settings.breathing,
        outfit: settings.outfit,
        exercises: settings.exercises,
        facts: settings.facts,
        ..s
    }
}

fn create_hidden(app: &AppHandle, card: &mut Card) -> tauri::Result<tauri::WebviewWindow> {
    if let Some(w) = current(app, card) {
        return Ok(w);
    }
    card.windows_made += 1;
    let label = format!("{LABEL}-{}", card.windows_made);
    let w = WebviewWindowBuilder::new(
        app,
        &label,
        WebviewUrl::App("src/windows/reminder/index.html".into()),
    )
    .title("Look away")
    .inner_size(WIN_W, WIN_H)
    .resizable(false)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .focusable(false)
    .focused(false)
    .visible(false)
    .hardened()
    .build()?;
    card.label = Some(label);
    Ok(w)
}

/// Moves the card to the top-right of the monitor under the cursor, then shows it without
/// taking focus.
fn show(app: &AppHandle, card: &mut Card) -> tauri::Result<()> {
    let w = create_hidden(app, card)?;
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(m) = monitor {
        let scale = m.scale_factor();
        let size = PhysicalSize::new(
            (WIN_W * scale).round() as u32,
            (WIN_H * scale).round() as u32,
        );
        let area = m.work_area();
        let pos = place(
            (area.position.x, area.position.y),
            (area.size.width, area.size.height),
            (size.width, size.height),
            (EDGE_GAP * scale).round() as u32,
        );
        let pos = PhysicalPosition::new(pos.0, pos.1);
        // Move first: crossing to a monitor with another scale makes Windows rescale the
        // window. Then set the size for this monitor, then settle the position again.
        w.set_position(pos)?;
        w.set_size(size)?;
        w.set_position(pos)?;
    }
    let _ = w.set_ignore_cursor_events(false);
    show_without_focus(&w)
}

/// `focused(false)` only applies at creation, and a plain show can still activate the window
/// (for example right after a tray click). Windows' own "show, don't activate" never does.
#[cfg(windows)]
fn show_without_focus(w: &tauri::WebviewWindow) -> tauri::Result<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};
    let hwnd = w.hwnd()?;
    // SAFETY: `hwnd` is this live window's handle, read on the UI thread that owns it.
    unsafe { ShowWindow(hwnd.0 as _, SW_SHOWNOACTIVATE) };
    Ok(())
}

#[cfg(not(windows))]
fn show_without_focus(w: &tauri::WebviewWindow) -> tauri::Result<()> {
    w.show()
}

fn close(app: &AppHandle, card: &mut Card) {
    if let Some(w) = current(app, card) {
        let _ = w.close();
        if crate::perf_log() {
            eprintln!("perf card_closed");
        }
    }
    card.label = None;
}

fn close_later(app: &AppHandle, generation: u64) {
    let h = app.clone();
    let spawned = thread::Builder::new()
        .name("card-close".into())
        .spawn(move || {
            thread::sleep(Duration::from_millis(PILL_MS));
            close_on_main(&h, generation);
        });
    if spawned.is_err() {
        // No thread for the delay: close now rather than leave the pill up.
        close_on_main(app, generation);
    }
}

fn close_on_main(app: &AppHandle, generation: u64) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        let state = h.state::<CardWindow>();
        let mut card = state.0.lock().unwrap_or_else(|e| e.into_inner());
        if card.generation == generation {
            card.done = None;
            close(&h, &mut card);
        }
    });
}

// Commands for the card window only (capabilities/reminder.json). Async, so they run off the
// UI thread and the engine's update is posted there rather than applied inside the call.

#[tauri::command]
pub async fn reminder_snooze(engine: State<'_, Engine>) -> Result<(), ()> {
    engine.command(|s, now| s.snooze(now));
    Ok(())
}

#[tauri::command]
pub async fn reminder_skip(engine: State<'_, Engine>) -> Result<(), ()> {
    engine.command(|s, _| s.skip());
    Ok(())
}

/// The current card, for a window that has just loaded and may have missed an update.
#[tauri::command]
pub async fn reminder_state(
    app: AppHandle,
    engine: State<'_, Engine>,
    card: State<'_, CardWindow>,
) -> Result<Option<CardState>, ()> {
    let (done, number) = {
        let c = card.0.lock().unwrap_or_else(|e| e.into_inner());
        (c.done, c.number)
    };
    Ok(done
        .or_else(|| running(&engine.snapshot()))
        .map(|s| with_look(&app, with_day(CardState { number, ..s }))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduler::SEC;

    #[test]
    fn each_moment_has_its_sound() {
        assert_eq!(ending_cue(Outcome::Taken), Some(Cue::LookBack));
        assert_eq!(ending_cue(Outcome::Snoozed), Some(Cue::Dismiss));
        assert_eq!(ending_cue(Outcome::Skipped), Some(Cue::Dismiss));
        // A card you ignored, or one hidden by fullscreen or a pause, goes quietly.
        assert_eq!(ending_cue(Outcome::Missed), None);
        assert_eq!(ending_cue(Outcome::Interrupted), None);
        // The countdown starting with the card is covered by the card's own sound.
        assert!(!look_away_cue(250));
        assert!(look_away_cue(4_000));
    }

    fn update(state: SchedState, active_ms: u64, now_ms: u64) -> Update {
        Update {
            event: None,
            state,
            active_ms,
            config: Config::default(),
            now_ms,
            idle_ms: 0,
            watching: false,
            break_info: Default::default(),
        }
    }

    #[test]
    fn places_the_card_top_right_inside_the_work_area() {
        // 1920x1040 work area (taskbar at the bottom), 100 % scale.
        assert_eq!(place((0, 0), (1920, 1040), (376, 258), 8), (1536, 8));
        // A second monitor to the left, at 150 %.
        assert_eq!(place((-2880, 0), (2880, 1620), (564, 387), 12), (-576, 12));
        // Taskbar on the top or left: the work area starts lower or further right.
        assert_eq!(place((0, 48), (1920, 1032), (376, 258), 8), (1536, 56));
        // Never past the left edge on a tiny screen.
        assert_eq!(place((100, 0), (300, 600), (376, 258), 8), (100, 8));
    }

    #[test]
    fn running_card_reports_the_countdown() {
        let u = update(
            SchedState::Breaking {
                remaining_ms: 12 * SEC,
                input_run_ms: 0,
                paused: true,
            },
            0,
            0,
        );
        let c = running(&u).unwrap();
        assert_eq!(c.phase, Phase::Run);
        assert_eq!(c.remaining_ms, 12 * SEC);
        assert_eq!(c.break_ms, 20 * SEC);
        assert!(c.paused);
        assert_eq!(running(&update(SchedState::Counting, 0, 0)), None);
    }

    #[test]
    fn pills_say_when_the_next_card_comes() {
        let c = Config::default();
        assert_eq!(
            finished(Outcome::Taken, &c).map(|p| (p.outcome, p.next_minutes)),
            Some((Some(CardOutcome::Taken), 20))
        );
        assert_eq!(
            finished(Outcome::Snoozed, &c).map(|p| (p.outcome, p.next_minutes)),
            Some((Some(CardOutcome::Snoozed), 5))
        );
        assert_eq!(
            finished(Outcome::Skipped, &c).map(|p| p.outcome),
            Some(Some(CardOutcome::Skipped))
        );
        assert_eq!(finished(Outcome::Missed, &c), None);
        assert_eq!(finished(Outcome::Interrupted, &c), None);
    }

    #[test]
    fn pre_creates_only_just_before_the_card() {
        let i = 20 * MIN;
        assert!(!near_due(&update(SchedState::Counting, i - 10 * SEC, 0)));
        assert!(near_due(&update(SchedState::Counting, i - 5 * SEC, 0)));
        assert!(near_due(&update(
            SchedState::Snoozed { until: 60 * SEC },
            0,
            55 * SEC
        )));
        assert!(!near_due(&update(
            SchedState::Snoozed { until: 5 * MIN },
            0,
            0
        )));
        assert!(near_due(&update(
            SchedState::Held {
                quiet_ended_at: Some(0)
            },
            i,
            0
        )));
        assert!(!near_due(&update(
            SchedState::Held {
                quiet_ended_at: None
            },
            i,
            0
        )));
        assert!(!near_due(&update(SchedState::Idle, 0, 0)));
        assert!(!near_due(&update(SchedState::Paused { until: None }, 0, 0)));
    }

    #[test]
    fn card_state_uses_the_frontend_field_names() {
        let json = serde_json::to_value(finished(Outcome::Taken, &Config::default())).unwrap();
        let mut keys: Vec<_> = json.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "back",
                "breakMs",
                "breathing",
                "dayDue",
                "dayTaken",
                "exercises",
                "facts",
                "gaze",
                "heldMinutes",
                "kind",
                "nextMinutes",
                "night",
                "number",
                "outcome",
                "outfit",
                "paused",
                "phase",
                "remainingMs",
                "restarts",
                "snoozeMinutes",
                "voice",
            ]
        );
        assert_eq!(json["phase"], "done");
        assert_eq!(json["outcome"], "taken");
    }
}
