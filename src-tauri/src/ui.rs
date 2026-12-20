//! Hands engine updates to the UI thread in order (SPEC.md 4, "UI thread rule").
//!
//! The engine calls [`post`] with its lock held, so the queue order is the order the state
//! changed. `post` never waits: it asks the UI thread to drain the queue. If a menu click runs
//! the drain straight away, any older tick still in the queue is applied first, so a stale
//! update can never land after a newer one.
//!
//! Most 5 s ticks change nothing on screen (the tray moves once a minute), so those are not
//! posted at all and the UI thread stays asleep. A card, an event or any change to the tray
//! is always posted, and so is one tick a minute, which picks up a taskbar colour change.

use std::collections::VecDeque;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::engine::Update;
use crate::scheduler::MIN;
use crate::status::{self, TrayView};
use crate::{reminder, tray};

/// What the UI shows for an update. Two updates with the same look need only one post.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    tray: TrayView,
    card_running: bool,
    card_near: bool,
}

impl Look {
    pub fn of(u: &Update) -> Self {
        Self {
            tray: status::view(u.state, u.active_ms, u.config.interval_ms, u.now_ms),
            card_running: reminder::running(u).is_some(),
            card_near: reminder::near_due(u),
        }
    }
}

/// Whether an update needs the UI thread, given what was posted last and when.
pub fn needs_post(u: &Update, look: &Look, last: Option<&(Look, u64)>) -> bool {
    match last {
        _ if u.event.is_some() || look.card_running => true,
        Some((prev, at)) => prev != look || u.now_ms.saturating_sub(*at) >= MIN,
        None => true,
    }
}

#[derive(Default)]
pub struct UiQueue(Mutex<Queue>);

#[derive(Default)]
struct Queue {
    items: VecDeque<(Update, TrayView)>,
    last: Option<(Look, u64)>,
}

pub fn post(app: &AppHandle, u: Update) {
    let look = Look::of(&u);
    let state = app.state::<UiQueue>();
    {
        let mut q = state.0.lock().unwrap_or_else(|e| e.into_inner());
        if !needs_post(&u, &look, q.last.as_ref()) {
            return;
        }
        let view = look.tray.clone();
        q.last = Some((look, u.now_ms));
        q.items.push_back((u, view));
        // A drain is already on its way and will take this one too.
        if q.items.len() > 1 {
            return;
        }
    }
    let h = app.clone();
    if app.run_on_main_thread(move || drain(&h)).is_err() {
        // No drain is coming (the app is closing): start empty so a later post can't wait
        // behind items nobody will take.
        state
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .items
            .clear();
    }
}

fn drain(app: &AppHandle) {
    let queue = app.state::<UiQueue>();
    loop {
        let next = queue
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .items
            .pop_front();
        let Some((u, view)) = next else { break };
        tray::apply(app, view, u.now_ms);
        reminder::apply(app, u);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduler::{Config, Event, State, SEC};

    fn update(state: State, active_ms: u64, now_ms: u64) -> Update {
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
    fn quiet_ticks_are_not_posted_but_changes_are() {
        let first = update(State::Counting, 30 * SEC, 1_000);
        let look = Look::of(&first);
        assert!(needs_post(&first, &look, None));
        let last = (look, first.now_ms);

        // Five seconds later the tray still reads "Next break in 20 min".
        let same = update(State::Counting, 35 * SEC, 6_000);
        assert!(!needs_post(&same, &Look::of(&same), Some(&last)));

        // A minute of work moves the tray.
        let moved = update(State::Counting, 90 * SEC, 61_000);
        assert!(needs_post(&moved, &Look::of(&moved), Some(&last)));

        // Paused all along: one post a minute still checks the taskbar colour.
        let paused = update(State::Paused { until: None }, 0, 1_000);
        let last = (Look::of(&paused), 1_000);
        let later = update(State::Paused { until: None }, 0, 40_000);
        assert!(!needs_post(&later, &Look::of(&later), Some(&last)));
        let minute = update(State::Paused { until: None }, 0, 61_000);
        assert!(needs_post(&minute, &Look::of(&minute), Some(&last)));
    }

    #[test]
    fn events_and_running_cards_are_always_posted() {
        let breaking = update(
            State::Breaking {
                remaining_ms: 10 * SEC,
                input_run_ms: 0,
                paused: false,
            },
            0,
            1_000,
        );
        let look = Look::of(&breaking);
        assert!(needs_post(&breaking, &look, Some(&(look.clone(), 1_000))));

        let mut shown = update(State::Counting, 0, 1_000);
        shown.event = Some(Event::Show);
        let look = Look::of(&shown);
        assert!(needs_post(&shown, &look, Some(&(look.clone(), 1_000))));
    }
}
