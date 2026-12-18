//! Saves history on its own thread, so the scheduler never waits on the disk (SPEC.md 7).
//!
//! The engine hands every update to [`History::record`], which only queues it. The thread
//! turns updates into rows with the [`Recorder`] and writes them; the Today page and the
//! tray read totals back through [`History::today`].

use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::engine::Update;
use crate::recorder::{Recorder, Write};
use crate::stats::{self, DayTotals};
use crate::store::{self, Store};

const DAY_MS: u64 = 24 * 60 * 60 * 1000;

enum Msg {
    Update(Update, u64),
    Flush(SyncSender<()>),
}

/// The open stretch: its row id and its newest end, which is saved only every few minutes.
#[derive(Debug, Clone, Copy, Default)]
struct Live {
    id: Option<i64>,
    end: u64,
}

struct Shared {
    store: Mutex<Store>,
    live: Mutex<Live>,
}

/// Managed by the app; `None` when the database could not be opened.
pub struct HistoryState(pub Option<Arc<History>>);

pub struct History {
    tx: Mutex<Sender<Msg>>,
    shared: Arc<Shared>,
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

/// The tray's line for today.
pub fn today_line(t: &DayTotals) -> String {
    if t.due == 0 {
        "Today: no breaks yet".into()
    } else {
        let s = if t.due == 1 { "" } else { "s" };
        format!("Today: {} of {} break{s} taken", t.taken, t.due)
    }
}

impl History {
    /// Opens the database at `path`, deletes rows past the retention, and starts the writer
    /// thread. `on_change` is called (on that thread) with today's totals whenever a break
    /// is saved, and once at start.
    pub fn open(
        path: &Path,
        on_change: impl Fn(DayTotals) + Send + 'static,
    ) -> Result<Self, store::OpenError> {
        let store = Store::open(path)?;
        let _ = store.prune(wall_now_ms().saturating_sub(store::RETENTION_MS));
        Ok(Self::start(store, system_clock, on_change))
    }

    fn start(store: Store, clock: Clock, on_change: impl Fn(DayTotals) + Send + 'static) -> Self {
        let shared = Arc::new(Shared {
            store: Mutex::new(store),
            live: Mutex::new(Live::default()),
        });
        let (tx, rx) = mpsc::channel();
        let worker = Arc::clone(&shared);
        thread::Builder::new()
            .name("history".into())
            .spawn(move || run(&worker, &rx, clock, &on_change))
            .expect("could not start the history thread");
        Self {
            tx: Mutex::new(tx),
            shared,
        }
    }

    /// Queues an update. Never blocks, so the engine can call it with its lock held.
    pub fn record(&self, u: Update) {
        let _ = lock(&self.tx).send(Msg::Update(u, wall_now_ms()));
    }

    /// Saves the open stretch's end and waits (up to `timeout`) until every queued write
    /// is done. Called when the app quits.
    pub fn flush(&self, timeout: Duration) {
        let (done_tx, done_rx) = mpsc::sync_channel(1);
        if lock(&self.tx).send(Msg::Flush(done_tx)).is_ok() {
            let _ = done_rx.recv_timeout(timeout);
        }
    }

    /// Totals for the local day containing `wall`.
    pub fn today(&self, wall: u64, ms_since_midnight: u64) -> DayTotals {
        totals(&self.shared, wall, ms_since_midnight)
    }
}

fn totals(shared: &Shared, wall: u64, ms_since_midnight: u64) -> DayTotals {
    let (from, to) = day_bounds(wall, ms_since_midnight);
    let live = *lock(&shared.live);
    let store = lock(&shared.store);
    let breaks = store.breaks_between(from, to).unwrap_or_default();
    let spans: Vec<_> = store
        .spans_between(from, to)
        .unwrap_or_default()
        .into_iter()
        .map(|(id, mut s)| {
            // The open stretch's end on disk lags by up to 5 minutes; use the live one.
            if Some(id) == live.id {
                s.end = s.end.max(live.end);
            }
            s
        })
        .collect();
    drop(store);
    // A stretch still open, whose start is before today, is clipped by `day_totals`.
    stats::day_totals(from, to, &breaks, &spans)
}

/// The wall clock and the local time of day, read together. A parameter so tests can fix it.
type Clock = fn() -> (u64, u64);

fn system_clock() -> (u64, u64) {
    (wall_now_ms(), crate::status::local_ms_since_midnight())
}

fn run(shared: &Shared, rx: &Receiver<Msg>, clock: Clock, on_change: &dyn Fn(DayTotals)) {
    let report = || {
        let (wall, since_midnight) = clock();
        on_change(totals(shared, wall, since_midnight));
    };
    report();
    let mut rec = Recorder::default();
    while let Ok(msg) = rx.recv() {
        let (writes, done) = match msg {
            Msg::Update(u, wall) => (rec.on_update(&u, wall), None),
            Msg::Flush(done) => (rec.flush(), Some(done)),
        };
        let mut saved_break = false;
        for w in writes {
            saved_break |= matches!(w, Write::Break(_));
            apply(shared, w);
        }
        if let Some(end) = rec.live_span_end() {
            lock(&shared.live).end = end;
        }
        if saved_break {
            report();
        }
        if let Some(done) = done {
            let _ = done.send(());
        }
    }
}

/// Writes one row. A failed write is dropped: history is a convenience and must never stop
/// the reminders.
fn apply(shared: &Shared, w: Write) {
    let store = lock(&shared.store);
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
        }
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
        let h = History::start(Store::open_in_memory().unwrap(), clock, move |t| {
            let _ = tx.send(t);
        });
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
}
