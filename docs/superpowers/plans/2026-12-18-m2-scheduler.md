# M2: Scheduler and activity probe

**Goal:** the Rust core decides when a reminder is due, following SPEC.md section 2, and reads only the last-input time and the Windows "quiet" flag.

**Spec:** `SPEC.md` sections 2 (rules and state machine), 4 (one background thread), 8 (privacy).

## Pieces

| File | Responsibility |
|---|---|
| `src-tauri/src/scheduler.rs` | Pure state machine. No clock, no OS calls: every tick gets `now_ms`, `idle_ms` and `quiet`. Returns events (`Show`, `Hide(outcome)`). |
| `src-tauri/src/activity.rs` | `Probe` trait with `idle_ms()` and `quiet_state()`. Win32 version (`GetLastInputInfo`, `SHQueryUserNotificationState`); other platforms return "active, not quiet" so development builds run. `QuietState::is_quiet(fullscreen, dnd)` maps the Windows state to the user's settings. |
| `src-tauri/src/engine.rs` | One thread: tick, then sleep for `next_tick_ms()` (5 s while counting, 250 ms while a card is up). Shared state behind a `Mutex` for commands. |
| `src-tauri/src/commands.rs` | `get_today` reports `nextBreakInMinutes` from the engine. |

## Rules pinned by tests (fake clock)

- Idle to Counting on input within 60 s. Counting adds time only while input is under 60 s old.
- Counting to Idle after 5 min without input, which resets the clock. A long gap between ticks (sleep) also resets it.
- Due while quiet goes to Held. Held shows 10 s after quiet ends; quiet returning restarts that wait.
- Breaking: countdown pauses on input in the last second (when *pause on input* is on); reaching 0 is Taken; 2 min of continuous input is Missed; quiet during a card hides it and holds it.
- Snooze, skip, take a break now, pause (timed and until resumed), resume.
- `next_break_in_ms` for every state.

## Review focus

- A tick that arrives late (machine busy) must not count more than 60 s of activity.
- Changing settings mid-count keeps the time already counted.
- `GetLastInputInfo` tick counts wrap after 49.7 days: use wrapping subtraction.
- Lock screen: counts as idle through the 5-minute no-input rule (no session hooks in M2).
