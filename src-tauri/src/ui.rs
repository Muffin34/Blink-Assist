//! Hands engine updates to the UI thread in order (SPEC.md 4, "UI thread rule").
//!
//! The engine calls [`post`] with its lock held, so the queue order is the order the state
//! changed. `post` never waits: it asks the UI thread to drain the queue. If a menu click runs
//! the drain straight away, any older tick still in the queue is applied first, so a stale
//! update can never land after a newer one.

use std::collections::VecDeque;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::engine::Update;
use crate::{reminder, tray};

#[derive(Default)]
pub struct UiQueue(Mutex<VecDeque<Update>>);

pub fn post(app: &AppHandle, u: Update) {
    app.state::<UiQueue>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push_back(u);
    let h = app.clone();
    let _ = app.run_on_main_thread(move || drain(&h));
}

fn drain(app: &AppHandle) {
    let queue = app.state::<UiQueue>();
    loop {
        let next = queue
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pop_front();
        let Some(u) = next else { break };
        tray::apply(app, u);
        reminder::apply(app, u);
    }
}
