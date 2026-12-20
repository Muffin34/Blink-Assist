//! Saves history on its own thread, so the scheduler never waits on the disk (SPEC.md 7).
//!
//! The engine hands every update to [`History::record`], which only queues it. The thread
//! turns updates into rows with the [`Recorder`] and writes them; the Today page and the
//! tray read totals back through [`History::today`].

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::engine::Update;
use crate::export;
use crate::recorder::{Recorder, Write, FLUSH_MS};
use crate::settings::Settings;
use crate::stats::DAY_MS;
use crate::stats::{self, BreakRec, DayTotals, SpanRec};
use crate::store::Store;

enum Msg {
    Update(Update, u64),
    Flush(SyncSender<()>),
    SaveSettings(Settings),
    Delete(SyncSender<bool>),
    Export(PathBuf, SyncSender<Result<(), String>>),
}

/// The key the settings are saved under.
const SETTINGS_KEY: &str = "app";

/// How long the window waits for the history thread before giving up.
const REPLY_TIMEOUT: Duration = Duration::from_secs(20);

/// The open stretch: its row id and its newest end, which is saved only every few minutes.
#[derive(Debug, Clone, Copy, Default)]
struct Live {
    id: Option<i64>,
    end: u64,
}

struct Shared {
    /// `None` until the thread has opened the file, and for good if it could not.
    store: Mutex<Option<Store>>,
    live: Mutex<Live>,
}

/// Managed by the app; `None` when the database could not be opened.
pub struct HistoryState(pub Option<Arc<History>>);

pub struct History {
    tx: Mutex<Sender<Msg>>,
    gate: Mutex<Gate>,
    shared: Arc<Shared>,
}

/// How often a steady update (same state, same activity) still reaches the history thread.
/// Well inside the recorder's join gap, so stretches stay whole, and the tray line still
/// turns over within half a minute of midnight.
const STEADY_MS: u64 = 30_000;

/// Lets through only the updates that change something, so the history thread sleeps
/// through steady counting instead of waking on every engine tick (SPEC.md 7).
#[derive(Default)]
struct Gate {
    /// The last update sent: its state kind, whether you were active, and when.
    sent: Option<(std::mem::Discriminant<crate::scheduler::State>, bool, u64)>,
    /// The newest update held back, with its wall time. Sent before the next one that
    /// goes through, so a stretch ends at your last active tick, not 30 s before it.
    held: Option<(Update, u64)>,
}

impl Gate {
    /// The updates to send now, oldest first: none, the new one, or the held one and then
    /// the new one.
    fn pass(&mut self, u: Update, wall: u64) -> Vec<(Update, u64)> {
        use crate::scheduler::State;
        let kind = std::mem::discriminant(&u.state);
        let active = u.idle_ms < crate::recorder::ACTIVE_MS || u.watching;
        let urgent =
            u.event.is_some() || matches!(u.state, State::Held { .. } | State::Breaking { .. });
        let send = urgent
            || match self.sent {
                None => true,
                // While you are away nothing is being recorded, so there is no steady
                // send: the held tick goes with the next change. (The tray line's midnight
                // refresh waits for you too: reaching the tray is input.)
                Some((k, a, at)) => {
                    k != kind || a != active || (active && wall.abs_diff(at) >= STEADY_MS)
                }
            };
        if !send {
            self.held = Some((u, wall));
            return Vec::new();
        }
        self.sent = Some((kind, active, wall));
        let mut out: Vec<_> = self.held.take().into_iter().collect();
        out.push((u, wall));
        out
    }

    /// The held update, if any, so a flush saves the newest end.
    fn drain(&mut self) -> Option<(Update, u64)> {
        self.held.take()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The wall clock in unix milliseconds.
pub fn wall_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Start and end of the local day that contains `wall`.
pub fn day_bounds(wall: u64, ms_since_midnight: u64) -> (u64, u64) {
    let start = wall.saturating_sub(ms_since_midnight.min(DAY_MS));
    (start, start + DAY_MS)
}

/// The local midnights starting the last `n` days, oldest first, then the end of today.
/// A past day's midnight is shifted by how much the UTC offset differed then, so days
/// before a daylight-saving change still start at midnight, not an hour off.
pub fn day_starts(today_start: u64, n: usize, offset: impl Fn(u64) -> i64) -> Vec<u64> {
    let now_offset = offset(today_start);
    let mut v: Vec<u64> = (1..n.max(1) as u64)
        .rev()
        .map(|k| {
            let guess = today_start.saturating_sub(k * DAY_MS);
            (guess as i64 + now_offset - offset(guess)).max(0) as u64
        })
        .collect();
    v.push(today_start);
    v.push(today_start + DAY_MS);
    v
}

/// The tray's line for today.
pub fn today_line(t: &DayTotals) -> String {
    if t.due == 0 {
        "Today: no breaks yet".into()
    } else {
        let s = if t.due == 1 { "" } else { "s" };
        format!("Today: {} of {} break{s} taken", t.taken, t.due)
    }
}

/// What the app learns once the file is open.
#[derive(Debug, Clone, PartialEq)]
pub struct Ready {
    pub settings: Settings,
    /// A brand-new file: no settings saved and no history. Only then is the Welcome shown
    /// and Start with Windows switched on. A file that could not be opened is not a first
    /// run, so a locked file never undoes the user's choices.
    pub first_run: bool,
}

fn ready_from(store: &Store) -> Ready {
    let saved = store.setting(SETTINGS_KEY).ok().flatten();
    let first_run = saved.is_none() && matches!(store.newest_ms(), Ok(None));
    Ready {
        settings: saved.map_or_else(Settings::default, |s| Settings::from_json(&s)),
        first_run,
    }
}

impl History {
    /// Starts the history thread, which opens the database at `path` (off the UI thread),
    /// deletes rows past the retention, then saves updates. If the file cannot be opened
    /// the app keeps running without history. `on_change` is called (on that thread) with
    /// today's totals at start, whenever a break is saved, and when the day changes.
    ///
    /// `on_ready` gets the saved settings once the file is open (the defaults if it could
    /// not be), so the app can apply them; until then it runs on the defaults.
    pub fn open(
        path: PathBuf,
        on_ready: impl FnOnce(Ready) + Send + 'static,
        on_change: impl Fn(DayTotals) + Send + 'static,
    ) -> Self {
        Self::start(
            move || {
                let Ok(store) = Store::open(&path) else {
                    on_ready(Ready {
                        settings: Settings::default(),
                        first_run: false,
                    });
                    return None;
                };
                let ready = ready_from(&store);
                if let Some(keep) = ready.settings.retention.ms() {
                    let _ = store.prune_old(wall_now_ms(), keep);
                }
                on_ready(ready);
                Some(store)
            },
            system_clock,
            on_change,
        )
    }

    fn start(
        open: impl FnOnce() -> Option<Store> + Send + 'static,
        clock: Clock,
        on_change: impl Fn(DayTotals) + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Shared {
            store: Mutex::new(None),
            live: Mutex::new(Live::default()),
        });
        let (tx, rx) = mpsc::channel();
        let worker = Arc::clone(&shared);
        thread::Builder::new()
            .name("history".into())
            .spawn(move || {
                *lock(&worker.store) = open();
                run(&worker, &rx, clock, &on_change);
            })
            .expect("could not start the history thread");
        Self {
            tx: Mutex::new(tx),
            gate: Mutex::new(Gate::default()),
            shared,
        }
    }

    /// Queues an update. Never blocks, so the engine can call it with its lock held.
    pub fn record(&self, u: Update) {
        // The gate stays locked until the sends are queued, so updates keep their order
        // against `send_after`. Always gate, then tx.
        let mut gate = lock(&self.gate);
        let tx = lock(&self.tx);
        for (u, wall) in gate.pass(u, wall_now_ms()) {
            let _ = tx.send(Msg::Update(u, wall));
        }
    }

    /// Queues `msg` behind the update the gate is holding back, or, with `keep_held`
    /// false, drops that update (it predates a delete). True if the thread is there.
    fn send_after(&self, msg: Msg, keep_held: bool) -> bool {
        let mut gate = lock(&self.gate);
        let tx = lock(&self.tx);
        if let Some((u, wall)) = gate.drain() {
            if keep_held {
                let _ = tx.send(Msg::Update(u, wall));
            }
        }
        tx.send(msg).is_ok()
    }

    /// Saves the open stretch's end and waits (up to `timeout`) until every queued write
    /// is done. Called when the app quits.
    pub fn flush(&self, timeout: Duration) {
        let (done_tx, done_rx) = mpsc::sync_channel(1);
        if self.send_after(Msg::Flush(done_tx), true) {
            let _ = done_rx.recv_timeout(timeout);
        }
    }

    /// Totals for the local day containing `wall`.
    #[cfg(test)]
    pub fn today(&self, wall: u64, ms_since_midnight: u64) -> DayTotals {
        totals(&self.shared, wall, ms_since_midnight)
    }

    /// Today's rows, for the day timeline: the day's start, its breaks and its stretches.
    pub fn today_rows(
        &self,
        wall: u64,
        ms_since_midnight: u64,
    ) -> (u64, Vec<BreakRec>, Vec<SpanRec>) {
        let (from, to) = day_bounds(wall, ms_since_midnight);
        let (breaks, spans) = rows(&self.shared, from, to);
        (from, breaks, spans)
    }

    /// What was earned and kept (best streak, badges), and the breaks taken in pruned history.
    pub fn kept(&self) -> (crate::progress::Kept, u32) {
        let guard = lock(&self.shared.store);
        let Some(store) = guard.as_ref() else {
            return Default::default();
        };
        let kept = store
            .setting(crate::store::KEPT_PROGRESS_KEY)
            .ok()
            .flatten()
            .map(|v| crate::progress::Kept::from_json(&v))
            .unwrap_or_default();
        (kept, store.earlier_taken().unwrap_or(0))
    }

    /// Saves `new` in place of `read` (what `kept` returned), unless the saved value changed
    /// in between, e.g. because history was deleted.
    pub fn keep(&self, read: &crate::progress::Kept, new: &crate::progress::Kept) {
        let guard = lock(&self.shared.store);
        let Some(store) = guard.as_ref() else {
            return;
        };
        let now = store
            .setting(crate::store::KEPT_PROGRESS_KEY)
            .ok()
            .flatten()
            .map(|v| crate::progress::Kept::from_json(&v))
            .unwrap_or_default();
        if &now == read {
            if let Ok(json) = serde_json::to_string(new) {
                let _ = store.set_setting(crate::store::KEPT_PROGRESS_KEY, &json);
            }
        }
    }

    /// Totals for the last `n` local days, oldest first; the last is today.
    pub fn days(&self, wall: u64, ms_since_midnight: u64, n: usize) -> Vec<DayTotals> {
        let today = day_bounds(wall, ms_since_midnight).0;
        let starts = day_starts(today, n, crate::status::local_offset_ms);
        let (breaks, spans) = rows(
            &self.shared,
            starts[0].saturating_sub(DAY_MS),
            today + DAY_MS,
        );
        stats::per_day(&starts, &breaks, &spans)
    }

    /// The last `n` local days, oldest first, with each one's weekday (Monday 0).
    pub fn days_with_weekdays(
        &self,
        wall: u64,
        ms_since_midnight: u64,
        n: usize,
    ) -> (Vec<DayTotals>, Vec<crate::progress::Weekday>) {
        let days = self.days(wall, ms_since_midnight, n);
        let today = crate::progress::weekday_at(wall, crate::status::local_offset_ms(wall));
        let wd = crate::progress::weekdays(days.len(), today);
        (days, wd)
    }

    /// Screen time per local hour over the days `range` of the last `n` days (oldest first).
    pub fn screen_by_hour(
        &self,
        wall: u64,
        ms_since_midnight: u64,
        n: usize,
        range: std::ops::Range<usize>,
    ) -> [u64; 24] {
        let today = day_bounds(wall, ms_since_midnight).0;
        let starts = day_starts(today, n, crate::status::local_offset_ms);
        let Some(starts) = starts.get(range.start..=range.end) else {
            return [0; 24];
        };
        let (_, spans) = rows(&self.shared, starts[0], starts[starts.len() - 1]);
        stats::screen_by_hour(starts, &spans, crate::status::local_offset_ms)
    }

    /// Saves the settings (and prunes now if the retention got shorter). Never blocks.
    pub fn save_settings(&self, s: Settings) {
        let _ = lock(&self.tx).send(Msg::SaveSettings(s));
    }

    /// Deletes all history. True once it is gone.
    pub fn delete_all(&self) -> bool {
        let (tx, rx) = mpsc::sync_channel(1);
        self.send_after(Msg::Delete(tx), false) && rx.recv_timeout(REPLY_TIMEOUT).unwrap_or(false)
    }

    /// Writes every row as CSV to `path` (chosen by the user in the save dialog).
    pub fn export(&self, path: PathBuf) -> Result<(), String> {
        let (tx, rx) = mpsc::sync_channel(1);
        if !self.send_after(Msg::Export(path, tx), true) {
            return Err("History isn't available.".to_string());
        }
        rx.recv_timeout(REPLY_TIMEOUT)
            .map_err(|_| "Saving took too long.".to_string())?
    }
}

/// The rows overlapping `[from, to)`, with the open stretch's live end merged in.
fn rows(shared: &Shared, from: u64, to: u64) -> (Vec<BreakRec>, Vec<SpanRec>) {
    let live = *lock(&shared.live);
    let guard = lock(&shared.store);
    let Some(store) = guard.as_ref() else {
        return (Vec::new(), Vec::new());
    };
    let breaks = store.breaks_between(from, to).unwrap_or_default();
    // The open stretch's saved end can lag its live end by up to 5 minutes, so look back
    // that far: a stretch running past midnight still counts towards the new day.
    let spans = store
        .spans_between(from.saturating_sub(2 * FLUSH_MS), to)
        .unwrap_or_default()
        .into_iter()
        .map(|(id, mut s)| {
            if Some(id) == live.id {
                s.end = s.end.max(live.end);
            }
            s
        })
        .collect();
    (breaks, spans)
}

fn totals(shared: &Shared, wall: u64, ms_since_midnight: u64) -> DayTotals {
    let (from, to) = day_bounds(wall, ms_since_midnight);
    let (breaks, spans) = rows(shared, from, to);
    // A stretch still open, whose start is before today, is clipped by `day_totals`.
    stats::day_totals(from, to, &breaks, &spans)
}

/// The wall clock and the local time of day, read together. A parameter so tests can fix it.
type Clock = fn() -> (u64, u64);

fn system_clock() -> (u64, u64) {
    (wall_now_ms(), crate::status::local_ms_since_midnight())
}

fn run(shared: &Shared, rx: &Receiver<Msg>, clock: Clock, on_change: &dyn Fn(DayTotals)) {
    // The day the tray line was last computed for, so it is refreshed after midnight.
    let mut shown_day = 0;
    let mut report = |force: bool| {
        let (wall, since_midnight) = clock();
        let day = day_bounds(wall, since_midnight).0;
        // Two clock reads can differ by a few ms; only a real day change counts.
        if force || day.abs_diff(shown_day) > DAY_MS / 2 {
            shown_day = day;
            on_change(totals(shared, wall, since_midnight));
        }
    };
    report(true);
    let mut rec = Recorder::default();
    while let Ok(msg) = rx.recv() {
        let (writes, done) = match msg {
            Msg::Update(u, wall) => (rec.on_update(&u, wall), None),
            Msg::Flush(done) => (rec.flush(), Some(done)),
            Msg::SaveSettings(settings) => {
                save_settings(shared, &settings);
                continue;
            }
            Msg::Delete(done) => {
                // Forget the open stretch too, so nothing deleted is written back.
                rec = Recorder::default();
                *lock(&shared.live) = Live::default();
                let ok = lock(&shared.store)
                    .as_mut()
                    .is_some_and(|s| s.delete_history().is_ok());
                report(true);
                let _ = done.send(ok);
                continue;
            }
            Msg::Export(path, done) => {
                // Save the open stretch first so the file includes it.
                for w in rec.flush() {
                    apply(shared, w);
                }
                let _ = done.send(export_to(shared, &path));
                continue;
            }
        };
        let mut saved_break = false;
        for w in writes {
            saved_break |= matches!(w, Write::Break(_));
            apply(shared, w);
        }
        if let Some(end) = rec.live_span_end() {
            lock(&shared.live).end = end;
        }
        report(saved_break);
        if let Some(done) = done {
            // Quitting: fold the journal into the main file so it is complete on its own.
            if let Some(store) = lock(&shared.store).as_ref() {
                let _ = store.checkpoint();
            }
            let _ = done.send(());
        }
    }
}

fn save_settings(shared: &Shared, settings: &Settings) {
    let guard = lock(&shared.store);
    let Some(store) = guard.as_ref() else {
        return;
    };
    let _ = store.set_setting(SETTINGS_KEY, &settings.to_json());
    if let Some(keep) = settings.retention.ms() {
        let _ = store.prune_old(wall_now_ms(), keep);
    }
}

fn export_to(shared: &Shared, path: &std::path::Path) -> Result<(), String> {
    let text = {
        let guard = lock(&shared.store);
        let store = guard.as_ref().ok_or("History isn't available.")?;
        let breaks = store.all_breaks().map_err(|e| e.to_string())?;
        let spans: Vec<SpanRec> = store
            .spans_between(0, i64::MAX as u64)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(_, s)| s)
            .collect();
        export::csv(&breaks, &spans)
    };
    std::fs::write(path, text).map_err(|e| format!("Couldn't save the file: {e}"))
}

/// Writes one row. A failed write is dropped: history is a convenience and must never stop
/// the reminders.
fn apply(shared: &Shared, w: Write) {
    let guard = lock(&shared.store);
    let Some(store) = guard.as_ref() else {
        return;
    };
    match w {
        Write::Break(row) => {
            let _ = store.insert_break(&row);
        }
        Write::SpanStart { start, end } => {
            let id = store.insert_span(start, end).ok();
            *lock(&shared.live) = Live { id, end };
        }
        Write::SpanEnd { end } => {
            if let Some(id) = lock(&shared.live).id {
                let _ = store.set_span_end(id, end);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduler::{Config, Event, Outcome, State, MIN, SEC};

    fn update(state: State, event: Option<Event>, idle_ms: u64) -> Update {
        Update {
            event,
            state,
            active_ms: 0,
            config: Config::default(),
            now_ms: 0,
            idle_ms,
            watching: false,
            break_info: Default::default(),
        }
    }

    #[test]
    fn steady_counting_is_sent_every_30_seconds_and_the_last_tick_is_kept() {
        let mut g = Gate::default();
        let at = |n: u64| 1_000_000 + n * 5_000;
        assert_eq!(g.pass(update(State::Counting, None, 0), at(0)).len(), 1);
        for n in 1..6 {
            assert!(g.pass(update(State::Counting, None, 0), at(n)).is_empty());
        }
        // 30 s on: the held tick goes first, then this one.
        let sent = g.pass(update(State::Counting, None, 0), at(6));
        assert_eq!(sent.iter().map(|s| s.1).collect::<Vec<_>>(), [at(5), at(6)]);
        // Going idle goes straight through, after your last active tick.
        assert!(g.pass(update(State::Counting, None, 0), at(7)).is_empty());
        let sent = g.pass(update(State::Counting, None, 61_000), at(8));
        assert_eq!(sent.iter().map(|s| s.1).collect::<Vec<_>>(), [at(7), at(8)]);
    }

    #[test]
    fn nothing_is_sent_while_you_are_away_until_something_changes() {
        let mut g = Gate::default();
        let away = 120_000;
        assert_eq!(g.pass(update(State::Idle, None, away), 0).len(), 1);
        for n in 1..=100 {
            assert!(g
                .pass(update(State::Idle, None, away), n * 5_000)
                .is_empty());
        }
        // Back: the last away tick goes first, so the old stretch is closed at its end.
        let sent = g.pass(update(State::Counting, None, 0), 505_000);
        assert_eq!(
            sent.iter().map(|s| s.1).collect::<Vec<_>>(),
            [500_000, 505_000]
        );
    }

    #[test]
    fn events_and_due_breaks_always_go_through() {
        let mut g = Gate::default();
        assert_eq!(g.pass(update(State::Counting, None, 0), 0).len(), 1);
        let held = State::Held {
            quiet_ended_at: None,
        };
        assert_eq!(g.pass(update(held, None, 0), 10).len(), 1);
        assert_eq!(g.pass(update(held, None, 0), 20).len(), 1);
        let shown = State::Breaking {
            remaining_ms: 20_000,
            input_run_ms: 0,
            paused: false,
        };
        assert_eq!(g.pass(update(shown, Some(Event::Show), 0), 30).len(), 1);
        assert_eq!(g.pass(update(shown, None, 0), 40).len(), 1);
        assert_eq!(
            g.pass(
                update(State::Counting, Some(Event::Hide(Outcome::Taken)), 0),
                50
            )
            .len(),
            1
        );
        assert!(g.pass(update(State::Counting, None, 0), 60).is_empty());
        assert_eq!(g.drain().map(|d| d.1), Some(60));
    }

    #[test]
    fn a_flush_saves_the_held_back_end() {
        let (tx, _rx) = mpsc::channel();
        let clock: Clock = || (100 * DAY_MS, 0);
        let h = History::start(
            || Store::open_in_memory().ok(),
            clock,
            move |t| {
                let _ = tx.send(t);
            },
        );
        h.record(update(State::Counting, None, 0));
        std::thread::sleep(Duration::from_millis(30));
        h.record(update(State::Counting, None, 0));
        h.flush(Duration::from_secs(5));
        let live = *lock(&h.shared.live);
        let rows = lock(&h.shared.store)
            .as_ref()
            .unwrap()
            .spans_between(0, u64::MAX)
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].1.end > rows[0].1.start, "{rows:?} {live:?}");
    }

    #[test]
    fn past_days_start_at_their_own_midnight_across_daylight_saving() {
        const H: i64 = 3_600_000;
        let today = 100 * DAY_MS;
        // Same offset throughout: plain 24-hour steps.
        assert_eq!(
            day_starts(today, 3, |_| H),
            [98 * DAY_MS, 99 * DAY_MS, today, today + DAY_MS]
        );
        // Summer (UTC+2) until day 99, winter (UTC+1) now: earlier midnights come an hour
        // sooner in UTC, and day 99 is 25 hours long.
        let summer_until = 99 * DAY_MS + 2 * H as u64;
        let off = |t: u64| if t < summer_until { 2 * H } else { H };
        let s = day_starts(today, 3, off);
        assert_eq!(
            s,
            [
                98 * DAY_MS - H as u64,
                99 * DAY_MS - H as u64,
                today,
                today + DAY_MS
            ]
        );
        assert_eq!(s[2] - s[1], DAY_MS + H as u64);
        assert_eq!(day_starts(today, 1, off), [today, today + DAY_MS]);
    }

    #[test]
    fn day_bounds_start_at_local_midnight() {
        assert_eq!(
            day_bounds(10 * DAY_MS + 5_000, 5_000),
            (10 * DAY_MS, 11 * DAY_MS)
        );
        // A wrong clock reading cannot push the day start back more than a day.
        assert_eq!(day_bounds(10 * DAY_MS, u64::MAX).0, 9 * DAY_MS);
    }

    #[test]
    fn without_a_database_totals_are_zero_and_nothing_panics() {
        let (tx, rx) = mpsc::channel();
        let clock: Clock = || (100 * DAY_MS, 0);
        let h = History::start(
            || None,
            clock,
            move |t| {
                let _ = tx.send(t);
            },
        );
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            DayTotals::default()
        );
        h.record(update(State::Counting, None, 0));
        h.flush(Duration::from_secs(5));
        assert_eq!(h.today(100 * DAY_MS, 0), DayTotals::default());
    }

    #[test]
    fn a_stretch_running_past_midnight_counts_for_the_new_day() {
        let (tx, _rx) = mpsc::channel();
        let clock: Clock = || (100 * DAY_MS, 0);
        let h = History::start(
            || Store::open_in_memory().ok(),
            clock,
            move |t| {
                let _ = tx.send(t);
            },
        );
        // Work from 23:50 to 00:03, ticking every 5 s.
        let start = 100 * DAY_MS - 10 * MIN;
        for at in (0..13 * MIN).step_by(5_000) {
            let _ = lock(&h.tx).send(Msg::Update(update(State::Counting, None, 0), start + at));
        }
        // Wait for the queue to drain without saving the end (no flush).
        let (done_tx, done_rx) = mpsc::sync_channel(1);
        let _ = lock(&h.tx).send(Msg::Flush(done_tx));
        done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let t = h.today(100 * DAY_MS + 3 * MIN, 3 * MIN);
        assert!(t.screen_ms >= 2 * MIN, "screen time {}", t.screen_ms);
    }

    #[test]
    fn the_tray_line_reads_naturally() {
        let t = |taken, due| DayTotals {
            taken,
            due,
            ..DayTotals::default()
        };
        assert_eq!(today_line(&t(0, 0)), "Today: no breaks yet");
        assert_eq!(today_line(&t(1, 1)), "Today: 1 of 1 break taken");
        assert_eq!(today_line(&t(3, 4)), "Today: 3 of 4 breaks taken");
    }

    #[test]
    fn updates_become_rows_and_totals() {
        let (tx, rx) = mpsc::channel();
        // A fixed clock: 09:30 on day 100.
        let clock: Clock = || {
            (
                100 * DAY_MS + 9 * 60 * MIN + 30 * MIN,
                9 * 60 * MIN + 30 * MIN,
            )
        };
        let h = History::start(
            || Store::open_in_memory().ok(),
            clock,
            move |t| {
                let _ = tx.send(t);
            },
        );
        // The first report comes at start.
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap().due, 0);

        let base = 100 * DAY_MS + 9 * 60 * MIN; // 09:00
        let send = |at: u64, u: Update| {
            let _ = lock(&h.tx).send(Msg::Update(u, base + at));
        };
        let counting = State::Counting;
        let breaking = State::Breaking {
            remaining_ms: 20 * SEC,
            input_run_ms: 0,
            paused: false,
        };
        // The engine ticks every 5 s while the user works.
        for at in (0..20 * MIN).step_by(5_000) {
            send(at, update(counting, None, 0));
        }
        send(20 * MIN, update(breaking, Some(Event::Show), 0));
        send(
            20 * MIN + 20 * SEC,
            update(counting, Some(Event::Hide(Outcome::Taken)), 30 * SEC),
        );

        let t = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((t.taken, t.due), (1, 1));

        h.flush(Duration::from_secs(5));
        let t = h.today(base + 21 * MIN, 9 * 60 * MIN + 21 * MIN);
        assert_eq!((t.taken, t.due), (1, 1));
        assert!(t.screen_ms >= 20 * MIN, "screen time {}", t.screen_ms);
    }

    #[test]
    fn only_a_brand_new_file_is_a_first_run() {
        let s = Store::open_in_memory().unwrap();
        assert!(ready_from(&s).first_run);

        // Upgrading from a version without settings: history exists, so not a first run.
        s.insert_span(1_000, 2_000).unwrap();
        assert!(!ready_from(&s).first_run);

        let s = Store::open_in_memory().unwrap();
        let saved = Settings {
            sounds: false,
            ..Settings::default()
        };
        s.set_setting(SETTINGS_KEY, &saved.to_json()).unwrap();
        let r = ready_from(&s);
        assert!(!r.first_run);
        assert_eq!(r.settings, saved);
    }
}
