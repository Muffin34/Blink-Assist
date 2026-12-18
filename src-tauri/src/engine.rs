//! Runs the scheduler on one background thread (SPEC.md 4): read the probe, tick, sleep.
//! It sleeps 5 s between ticks, and 250 ms only while a card is visible.
//!
//! Events are delivered while the lock is held, so Show and Hide always arrive in the order
//! the state changed, whether a tick or a command (snooze, pause...) caused them. Commands
//! also wake the thread, so a card started by "Take a break now" gets 250 ms ticks at once.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use crate::activity::{self, Probe};
use crate::scheduler::{Config, Event, Sample, Scheduler};

type Sink = Box<dyn Fn(Event) + Send>;

struct Inner {
    scheduler: Scheduler,
    respect_fullscreen: bool,
    on_event: Sink,
    /// Set by commands so the thread re-plans its sleep immediately.
    wake: bool,
}

impl Inner {
    fn emit(&self, event: Option<Event>) {
        if let Some(e) = event {
            (self.on_event)(e);
        }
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
    /// Starts the ticking thread. `on_event` must be quick: it runs with the engine locked.
    pub fn start<P, F>(probe: P, on_event: F) -> Self
    where
        P: Probe,
        F: Fn(Event) + Send + 'static,
    {
        let shared = Arc::new(Shared {
            inner: Mutex::new(Inner {
                scheduler: Scheduler::new(Config::default()),
                respect_fullscreen: true,
                on_event: Box::new(on_event),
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

    pub fn next_break_in_ms(&self) -> Option<u64> {
        lock(&self.shared.inner)
            .scheduler
            .next_break_in_ms(activity::now_ms())
    }

    /// Runs a scheduler command, delivers its event and wakes the thread. Used by the tray
    /// and the reminder card from M3/M4.
    #[allow(dead_code)]
    pub fn command(&self, f: impl FnOnce(&mut Scheduler, u64) -> Option<Event>) {
        let mut g = lock(&self.shared.inner);
        let event = f(&mut g.scheduler, activity::now_ms());
        g.emit(event);
        g.wake = true;
        self.shared.wake.notify_one();
    }
}

fn run(shared: &Shared, probe: &impl Probe) {
    loop {
        // Read the OS outside the lock so commands never wait on a system call.
        let idle_ms = probe.idle_ms();
        let quiet_state = probe.quiet_state();
        let now_ms = activity::now_ms();

        let mut g = lock(&shared.inner);
        let quiet = quiet_state.is_quiet(g.respect_fullscreen);
        let event = g.scheduler.tick(Sample {
            now_ms,
            idle_ms,
            quiet,
        });
        g.emit(event);
        let sleep = Duration::from_millis(g.scheduler.next_tick_ms());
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
        let engine = Engine::start(Typing, move |e| tx.send(e).unwrap());
        engine.command(|s, _| s.take_break_now());
        engine.command(|s, now| s.pause(Some(now + 60_000)));
        let got: Vec<_> = rx.iter().take(2).collect();
        assert_eq!(got, [Event::Show, Event::Hide(Outcome::Interrupted)]);
        assert_eq!(engine.next_break_in_ms(), None);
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
            } => {
                assert_eq!(remaining_ms, 20_000);
                assert!(input_run_ms > 0, "thread never ticked");
            }
            other => panic!("unexpected state {other:?}"),
        }
    }
}
