//! Runs the scheduler on one background thread (SPEC.md 4): read the probe, tick, sleep.
//! It sleeps 5 s between ticks, and 250 ms only while a card is visible.

use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use crate::activity::Probe;
use crate::scheduler::{Config, Event, Sample, Scheduler};

struct Inner {
    scheduler: Scheduler,
    respect_fullscreen: bool,
    respect_dnd: bool,
}

/// Shared handle: the thread ticks it, commands read and steer it.
pub struct Engine {
    inner: Arc<Mutex<Inner>>,
    start: Instant,
}

fn lock(m: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    // A panic aborts the process in release builds, so a poisoned lock only matters in tests.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Engine {
    /// Starts the ticking thread. `on_event` runs on that thread for every Show/Hide.
    pub fn start<P, F>(probe: P, on_event: F) -> Self
    where
        P: Probe,
        F: Fn(Event) + Send + 'static,
    {
        let inner = Arc::new(Mutex::new(Inner {
            scheduler: Scheduler::new(Config::default()),
            respect_fullscreen: true,
            respect_dnd: true,
        }));
        let start = Instant::now();
        let shared = Arc::clone(&inner);
        thread::Builder::new()
            .name("scheduler".into())
            .spawn(move || loop {
                // Read the OS outside the lock so commands never wait on a system call.
                let idle_ms = probe.idle_ms();
                let quiet_state = probe.quiet_state();
                let now_ms = start.elapsed().as_millis() as u64;
                let (event, sleep_ms) = {
                    let mut g = lock(&shared);
                    let quiet = quiet_state.is_quiet(g.respect_fullscreen, g.respect_dnd);
                    let event = g.scheduler.tick(Sample {
                        now_ms,
                        idle_ms,
                        quiet,
                    });
                    (event, g.scheduler.next_tick_ms())
                };
                if let Some(e) = event {
                    on_event(e);
                }
                thread::sleep(Duration::from_millis(sleep_ms));
            })
            .expect("could not start the scheduler thread");
        Self { inner, start }
    }

    fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    pub fn next_break_in_ms(&self) -> Option<u64> {
        let now = self.now_ms();
        lock(&self.inner).scheduler.next_break_in_ms(now)
    }
}
