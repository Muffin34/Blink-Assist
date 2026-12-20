//! Runs the scheduler on one background thread (SPEC.md 4): read the probe, tick, sleep.
//! It sleeps 5 s between ticks, and 250 ms only while a card is visible.
//!
//! After every tick and every command it hands out an [`Update`]: the event, if any, plus a
//! snapshot for the tray. Updates are handed out while the lock is held, so they arrive in the
//! order the state changed. The receiver must not block (the app posts them to the UI thread),
//! otherwise the engine and the UI thread could wait on each other. Commands also wake the
//! thread, so a card started by "Take a break now" gets 250 ms ticks at once.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use crate::activity::{self, Probe};
use crate::scheduler::{BreakInfo, Config, Event, Sample, Scheduler, State};

/// What the tray (and, from M4, the card) needs after each change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Update {
    pub event: Option<Event>,
    pub state: State,
    pub active_ms: u64,
    pub config: Config,
    pub now_ms: u64,
    /// Time since the last input, as of the latest tick.
    pub idle_ms: u64,
    /// Watching a video at the latest tick (counts as screen time).
    pub watching: bool,
    /// The break on screen, or the last one.
    pub break_info: BreakInfo,
}

type Sink = Box<dyn Fn(Update) + Send>;

struct Inner {
    scheduler: Scheduler,
    respect_fullscreen: bool,
    on_update: Sink,
    last_idle_ms: u64,
    last_watching: bool,
    /// Set by commands so the thread re-plans its sleep immediately.
    wake: bool,
}

impl Inner {
    fn snapshot(&self, event: Option<Event>, now_ms: u64) -> Update {
        Update {
            event,
            state: self.scheduler.state(),
            active_ms: self.scheduler.active_ms(),
            config: self.scheduler.config(),
            now_ms,
            idle_ms: self.last_idle_ms,
            watching: self.last_watching,
            break_info: self.scheduler.current_break(),
        }
    }

    fn emit(&self, event: Option<Event>, now_ms: u64) {
        (self.on_update)(self.snapshot(event, now_ms));
    }
}

struct Shared {
    inner: Mutex<Inner>,
    wake: Condvar,
}

fn lock(m: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    // A panic aborts the process in release builds, so a poisoned lock only matters in tests.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Shared handle: the thread ticks it, commands read and steer it.
pub struct Engine {
    shared: Arc<Shared>,
}

impl Engine {
    /// Starts the ticking thread. `on_update` must not block: it runs with the engine locked.
    pub fn start<P, F>(probe: P, on_update: F) -> Self
    where
        P: Probe,
        F: Fn(Update) + Send + 'static,
    {
        let shared = Arc::new(Shared {
            inner: Mutex::new(Inner {
                scheduler: Scheduler::new(Config::default()),
                respect_fullscreen: true,
                on_update: Box::new(on_update),
                last_idle_ms: u64::MAX,
                last_watching: false,
                wake: false,
            }),
            wake: Condvar::new(),
        });
        let worker = Arc::clone(&shared);
        thread::Builder::new()
            .name("scheduler".into())
            .spawn(move || run(&worker, &probe))
            .expect("could not start the scheduler thread");
        Self { shared }
    }

    /// The current state, for windows that load after an update was sent.
    pub fn snapshot(&self) -> Update {
        lock(&self.shared.inner).snapshot(None, activity::now_ms())
    }

    pub fn next_break_in_ms(&self) -> Option<u64> {
        lock(&self.shared.inner)
            .scheduler
            .next_break_in_ms(activity::now_ms())
    }

    /// Turns the fullscreen / game / presentation quiet rule on or off.
    pub fn set_respect_fullscreen(&self, on: bool) {
        lock(&self.shared.inner).respect_fullscreen = on;
    }

    /// Runs a scheduler command, hands out its update and wakes the thread.
    pub fn command(&self, f: impl FnOnce(&mut Scheduler, u64) -> Option<Event>) {
        let mut g = lock(&self.shared.inner);
        let now = activity::now_ms();
        let event = f(&mut g.scheduler, now);
        g.emit(event, now);
        g.wake = true;
        self.shared.wake.notify_one();
    }
}

fn run(shared: &Shared, probe: &impl Probe) {
    loop {
        // Read the OS outside the lock so commands never wait on a system call. The quiet
        // state is a call to Explorer, so it is read only when a break could need it.
        let idle_ms = probe.idle_ms();
        let presence = probe.presence();
        let now_ms = activity::now_ms();
        let (needs_quiet, respect) = {
            let g = lock(&shared.inner);
            (
                g.scheduler.needs_quiet(now_ms, idle_ms),
                g.respect_fullscreen,
            )
        };
        let quiet = needs_quiet && respect && probe.quiet_state().is_quiet(respect);

        let mut g = lock(&shared.inner);
        if (!needs_quiet && g.scheduler.needs_quiet(now_ms, idle_ms))
            || (needs_quiet && g.respect_fullscreen != respect)
        {
            // A command or a setting changed while the lock was free: read again.
            continue;
        }
        g.last_idle_ms = idle_ms;
        g.last_watching = presence.watching && g.scheduler.config().count_watching;
        let event = g.scheduler.tick(Sample {
            now_ms,
            idle_ms,
            quiet,
            watching: presence.watching,
            gone: presence.gone,
        });
        g.emit(event, now_ms);
        let sleep = Duration::from_millis(g.scheduler.next_tick_ms(now_ms));
        let (mut g, _) = shared
            .wake
            .wait_timeout_while(g, sleep, |i| !i.wake)
            .unwrap_or_else(|e| e.into_inner());
        g.wake = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::QuietState;
    use crate::scheduler::Outcome;
    use std::sync::mpsc;

    struct Typing;
    impl Probe for Typing {
        fn idle_ms(&self) -> u64 {
            0
        }
        fn quiet_state(&self) -> QuietState {
            QuietState::None
        }
    }

    #[test]
    fn commands_deliver_events_in_order_and_wake_the_thread() {
        let (tx, rx) = mpsc::channel();
        let engine = Engine::start(Typing, move |u: Update| {
            if let Some(e) = u.event {
                tx.send(e).unwrap();
            }
        });
        engine.command(|s, _| s.take_break_now());
        engine.command(|s, now| s.pause(Some(now + 60_000)));
        let got: Vec<_> = rx.iter().take(2).collect();
        assert_eq!(got, [Event::Show, Event::Hide(Outcome::Interrupted)]);
        assert_eq!(engine.next_break_in_ms(), None);
    }

    #[test]
    fn every_tick_hands_out_a_snapshot() {
        let (tx, rx) = mpsc::channel();
        let _engine = Engine::start(Typing, move |u: Update| tx.send(u).unwrap());
        let first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(first.event, None);
        assert_eq!(first.state, crate::scheduler::State::Counting);
        assert_eq!(first.config.interval_ms, 20 * 60_000);
    }

    #[test]
    fn a_card_switches_the_thread_to_fast_ticks_at_once() {
        let engine = Engine::start(Typing, |_| {});
        // Let the thread start its 5 s sleep, then start a card.
        thread::sleep(Duration::from_millis(50));
        engine.command(|s, _| s.take_break_now());
        thread::sleep(Duration::from_millis(600));
        let g = lock(&engine.shared.inner);
        // The thread woke and ticked at least once while the user kept typing: the input run
        // grew, the countdown held. Without the wake-up it would still be asleep.
        match g.scheduler.state() {
            crate::scheduler::State::Breaking {
                remaining_ms,
                input_run_ms,
                ..
            } => {
                assert_eq!(remaining_ms, 20_000);
                assert!(input_run_ms > 0, "thread never ticked");
            }
            other => panic!("unexpected state {other:?}"),
        }
    }
}
