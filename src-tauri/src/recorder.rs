//! Turns the engine's stream of updates into history rows (SPEC.md 6). Pure: it is given the
//! wall-clock time of each update and returns what to write, so it is tested without a
//! database.
//!
//! Disk writes stay rare (SPEC.md 7: under one a minute): a break is one row, and a stretch
//! of activity is inserted once, then its end is saved every 5 minutes and when it closes.

use crate::engine::Update;
use crate::scheduler::{Event, Outcome, State, MIN, SEC};

/// Input within this long counts as active screen time (SPEC.md 2).
pub const ACTIVE_MS: u64 = 60 * SEC;
/// A gap up to this long (one minute plus a tick) still joins the same stretch.
const JOIN_GAP_MS: u64 = ACTIVE_MS + 10 * SEC;
/// How often an open stretch's end is saved.
pub const FLUSH_MS: u64 = 5 * MIN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakOutcome {
    Taken,
    Snoozed,
    Skipped,
    Missed,
}

impl BreakOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            BreakOutcome::Taken => "taken",
            BreakOutcome::Snoozed => "snoozed",
            BreakOutcome::Skipped => "skipped",
            BreakOutcome::Missed => "missed",
        }
    }
}

/// One row of the `breaks` table. Times are unix milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakRow {
    pub due_at: u64,
    pub shown_at: Option<u64>,
    pub ended_at: u64,
    pub outcome: BreakOutcome,
    pub held_ms: u64,
    pub paused_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Write {
    Break(BreakRow),
    /// Insert a new active stretch.
    SpanStart {
        start: u64,
        end: u64,
    },
    /// Save the current stretch's end (it stays open unless a new one starts).
    SpanEnd {
        end: u64,
    },
}

#[derive(Debug, Clone, Copy)]
struct Pending {
    due_at: u64,
    shown_at: Option<u64>,
    held_ms: u64,
    paused_ms: u64,
}

#[derive(Debug, Clone, Copy)]
struct Span {
    end: u64,
    saved_end: u64,
}

#[derive(Debug, Default)]
pub struct Recorder {
    pending: Option<Pending>,
    span: Option<Span>,
    last: Option<(State, u64)>,
}

impl Recorder {
    /// The open stretch's latest end, which may be newer than the saved one.
    pub fn live_span_end(&self) -> Option<u64> {
        self.span.map(|s| s.end)
    }

    pub fn on_update(&mut self, u: &Update, wall: u64) -> Vec<Write> {
        let mut out = Vec::new();
        let (prev_state, prev_wall) = self.last.unwrap_or((u.state, wall));
        // Never credit more than a minute between two updates (sleep, a stalled process).
        let dt = wall.saturating_sub(prev_wall).min(ACTIVE_MS);
        self.last = Some((u.state, wall));

        self.track_break(u, prev_state, dt, wall, &mut out);
        // Watching a video counts as screen time, like input does.
        let idle = if u.watching { 0 } else { u.idle_ms };
        self.track_activity(idle, wall, &mut out);
        out
    }

    /// Saves the open stretch's end now, e.g. when the app quits.
    pub fn flush(&mut self) -> Vec<Write> {
        match self.span.as_mut() {
            Some(s) if s.end != s.saved_end => {
                s.saved_end = s.end;
                vec![Write::SpanEnd { end: s.end }]
            }
            _ => Vec::new(),
        }
    }

    fn track_break(&mut self, u: &Update, prev: State, dt: u64, wall: u64, out: &mut Vec<Write>) {
        // A break is due from the moment it is held or shown.
        if matches!(u.state, State::Held { .. } | State::Breaking { .. }) {
            let p = self.pending.get_or_insert(Pending {
                due_at: wall,
                shown_at: None,
                held_ms: 0,
                paused_ms: 0,
            });
            if matches!(prev, State::Held { .. }) && matches!(u.state, State::Held { .. }) {
                p.held_ms += dt;
            }
            if matches!(prev, State::Breaking { paused: true, .. })
                && matches!(u.state, State::Breaking { .. })
            {
                p.paused_ms += dt;
            }
        }

        match u.event {
            Some(Event::Show) => {
                if let Some(p) = self.pending.as_mut() {
                    p.shown_at.get_or_insert(wall);
                }
            }
            Some(Event::Hide(outcome)) => {
                let outcome = match outcome {
                    Outcome::Taken => BreakOutcome::Taken,
                    Outcome::Snoozed => BreakOutcome::Snoozed,
                    Outcome::Skipped => BreakOutcome::Skipped,
                    Outcome::Missed => BreakOutcome::Missed,
                    // Hidden by fullscreen (it is held and comes back) or by a pause (dropped
                    // below): not an outcome of its own.
                    Outcome::Interrupted => return self.drop_unless_due(u.state),
                };
                if let Some(p) = self.pending.take() {
                    out.push(Write::Break(BreakRow {
                        due_at: p.due_at,
                        shown_at: p.shown_at,
                        ended_at: wall,
                        outcome,
                        held_ms: p.held_ms,
                        paused_ms: p.paused_ms,
                    }));
                }
            }
            None => self.drop_unless_due(u.state),
        }
    }

    /// A due break that ends without an outcome (you walked away while it was held, or
    /// paused reminders) is not logged.
    fn drop_unless_due(&mut self, state: State) {
        if !matches!(state, State::Held { .. } | State::Breaking { .. }) {
            self.pending = None;
        }
    }

    fn track_activity(&mut self, idle_ms: u64, wall: u64, out: &mut Vec<Write>) {
        let active = idle_ms < ACTIVE_MS;
        match self.span.as_mut() {
            Some(s) if active && wall >= s.end && wall - s.end <= JOIN_GAP_MS => {
                s.end = wall;
                if s.end.saturating_sub(s.saved_end) >= FLUSH_MS {
                    s.saved_end = s.end;
                    out.push(Write::SpanEnd { end: s.end });
                }
            }
            Some(_) if active => {
                // Back after a gap, or the clock was set back: close the old stretch (its end
                // as it was) and start a new one.
                out.extend(self.flush());
                self.start_span(wall, out);
            }
            Some(s) if wall.saturating_sub(s.end) > JOIN_GAP_MS => {
                out.extend(self.flush());
                self.span = None;
            }
            Some(_) => {}
            None if active => self.start_span(wall, out),
            None => {}
        }
    }

    fn start_span(&mut self, wall: u64, out: &mut Vec<Write>) {
        self.span = Some(Span {
            end: wall,
            saved_end: wall,
        });
        out.push(Write::SpanStart {
            start: wall,
            end: wall,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduler::Config;

    const T0: u64 = 1_800_000_000_000;

    struct Feed {
        r: Recorder,
        wall: u64,
        out: Vec<Write>,
    }

    impl Feed {
        fn new() -> Self {
            Self {
                r: Recorder::default(),
                wall: T0,
                out: Vec::new(),
            }
        }
        fn at(&mut self, after_ms: u64, state: State, event: Option<Event>, idle_ms: u64) {
            self.wall += after_ms;
            let u = Update {
                event,
                state,
                active_ms: 0,
                config: Config::default(),
                now_ms: 0,
                idle_ms,
                watching: false,
                break_info: Default::default(),
            };
            self.out.extend(self.r.on_update(&u, self.wall));
        }
        fn breaks(&self) -> Vec<BreakRow> {
            self.out
                .iter()
                .filter_map(|w| match w {
                    Write::Break(b) => Some(*b),
                    _ => None,
                })
                .collect()
        }
        fn span_writes(&self) -> usize {
            self.out.len() - self.breaks().len()
        }
    }

    #[test]
    fn a_clock_set_back_keeps_the_stretch_and_starts_a_new_one() {
        let mut f = Feed::new();
        for _ in 0..(40 * MIN / (5 * SEC)) {
            f.at(5 * SEC, State::Counting, None, 0);
        }
        // The clock jumps back an hour while the user keeps working.
        f.wall -= 60 * MIN;
        f.at(0, State::Counting, None, 0);
        let ends: Vec<u64> = f
            .out
            .iter()
            .filter_map(|w| match w {
                Write::SpanEnd { end } => Some(*end),
                _ => None,
            })
            .collect();
        // The old stretch was saved with its full 40 minutes, then a new one started.
        assert_eq!(ends.last(), Some(&(T0 + 40 * MIN)));
        assert!(matches!(f.out.last(), Some(Write::SpanStart { .. })));
    }

    fn breaking(paused: bool) -> State {
        State::Breaking {
            remaining_ms: 20 * SEC,
            input_run_ms: 0,
            paused,
        }
    }

    #[test]
    fn a_taken_break_is_one_row() {
        let mut f = Feed::new();
        f.at(0, State::Counting, None, 0);
        f.at(5 * SEC, breaking(false), Some(Event::Show), 0);
        let shown = f.wall;
        f.at(
            20 * SEC,
            State::Counting,
            Some(Event::Hide(Outcome::Taken)),
            30 * SEC,
        );
        assert_eq!(
            f.breaks(),
            [BreakRow {
                due_at: shown,
                shown_at: Some(shown),
                ended_at: shown + 20 * SEC,
                outcome: BreakOutcome::Taken,
                held_ms: 0,
                paused_ms: 0,
            }]
        );
    }

    #[test]
    fn held_time_and_paused_time_are_recorded() {
        let mut f = Feed::new();
        let held = State::Held {
            quiet_ended_at: None,
        };
        f.at(0, State::Counting, None, 0);
        f.at(5 * SEC, held, None, 0);
        let due = f.wall;
        f.at(5 * SEC, held, None, 0);
        f.at(5 * SEC, held, None, 0);
        f.at(5 * SEC, breaking(false), Some(Event::Show), 0);
        f.at(250, breaking(true), None, 0);
        f.at(250, breaking(true), None, 0);
        f.at(250, breaking(false), None, 0);
        f.at(
            20 * SEC,
            State::Counting,
            Some(Event::Hide(Outcome::Taken)),
            0,
        );
        let b = f.breaks()[0];
        assert_eq!(b.due_at, due);
        assert_eq!(b.shown_at, Some(due + 15 * SEC));
        assert_eq!(b.held_ms, 10 * SEC);
        assert_eq!(b.paused_ms, 500);
    }

    #[test]
    fn snooze_then_take_is_two_rows() {
        let mut f = Feed::new();
        f.at(0, breaking(false), Some(Event::Show), 0);
        f.at(
            3 * SEC,
            State::Snoozed { until: 0 },
            Some(Event::Hide(Outcome::Snoozed)),
            0,
        );
        f.at(5 * MIN, breaking(false), Some(Event::Show), 0);
        f.at(
            20 * SEC,
            State::Counting,
            Some(Event::Hide(Outcome::Taken)),
            0,
        );
        let b = f.breaks();
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].outcome, BreakOutcome::Snoozed);
        assert_eq!(b[1].outcome, BreakOutcome::Taken);
        assert_eq!(b[1].due_at, T0 + 3 * SEC + 5 * MIN);
    }

    #[test]
    fn skipped_and_missed_are_logged() {
        let mut f = Feed::new();
        f.at(0, breaking(false), Some(Event::Show), 0);
        f.at(SEC, State::Counting, Some(Event::Hide(Outcome::Skipped)), 0);
        f.at(MIN, breaking(false), Some(Event::Show), 0);
        f.at(
            2 * MIN,
            State::Counting,
            Some(Event::Hide(Outcome::Missed)),
            0,
        );
        let o: Vec<_> = f.breaks().iter().map(|b| b.outcome).collect();
        assert_eq!(o, [BreakOutcome::Skipped, BreakOutcome::Missed]);
    }

    #[test]
    fn fullscreen_interrupting_a_card_keeps_the_same_break() {
        let mut f = Feed::new();
        let held = State::Held {
            quiet_ended_at: None,
        };
        f.at(0, breaking(false), Some(Event::Show), 0);
        let due = f.wall;
        f.at(SEC, held, Some(Event::Hide(Outcome::Interrupted)), 0);
        f.at(MIN, breaking(false), Some(Event::Show), 0);
        f.at(
            20 * SEC,
            State::Counting,
            Some(Event::Hide(Outcome::Taken)),
            0,
        );
        let b = f.breaks();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].due_at, due);
        assert_eq!(b[0].shown_at, Some(due));
    }

    #[test]
    fn pausing_or_walking_away_drops_the_break() {
        let mut f = Feed::new();
        f.at(0, breaking(false), Some(Event::Show), 0);
        f.at(
            SEC,
            State::Paused { until: None },
            Some(Event::Hide(Outcome::Interrupted)),
            0,
        );
        let held = State::Held {
            quiet_ended_at: None,
        };
        f.at(MIN, held, None, 0);
        f.at(5 * MIN, State::Idle, None, 5 * MIN);
        // A later break starts fresh.
        f.at(MIN, breaking(false), Some(Event::Show), 0);
        let due = f.wall;
        f.at(
            20 * SEC,
            State::Counting,
            Some(Event::Hide(Outcome::Taken)),
            0,
        );
        let b = f.breaks();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].due_at, due);
    }

    #[test]
    fn activity_is_one_stretch_saved_every_five_minutes() {
        let mut f = Feed::new();
        for _ in 0..(12 * 30) {
            f.at(5 * SEC, State::Counting, None, 0);
        }
        // 30 minutes of use: one insert and six saves, not 360 writes.
        assert_eq!(
            f.out[0],
            Write::SpanStart {
                start: T0 + 5 * SEC,
                end: T0 + 5 * SEC
            }
        );
        assert_eq!(f.span_writes(), 1 + 5);
        assert_eq!(f.r.live_span_end(), Some(T0 + 30 * MIN));
        assert_eq!(f.r.flush(), [Write::SpanEnd { end: T0 + 30 * MIN }]);
        assert!(f.r.flush().is_empty());
    }

    #[test]
    fn a_short_pause_joins_and_a_long_one_starts_a_new_stretch() {
        let mut f = Feed::new();
        f.at(0, State::Counting, None, 0);
        f.at(MIN, State::Counting, None, 0);
        // Reading for 50 s: idle 50 s is still "active".
        f.at(50 * SEC, State::Counting, None, 50 * SEC);
        assert_eq!(f.span_writes(), 1);
        // Away for 6 minutes: the stretch closes at its last active moment.
        let last_active = f.wall;
        for _ in 0..72 {
            f.at(5 * SEC, State::Idle, None, 6 * MIN);
        }
        assert_eq!(f.out.last(), Some(&Write::SpanEnd { end: last_active }));
        assert_eq!(f.r.live_span_end(), None);
        f.at(5 * SEC, State::Counting, None, 0);
        assert!(matches!(f.out.last(), Some(Write::SpanStart { .. })));
    }

    #[test]
    fn coming_back_after_sleep_starts_a_new_stretch() {
        let mut f = Feed::new();
        f.at(0, State::Counting, None, 0);
        f.at(MIN, State::Counting, None, 0);
        let before = f.wall;
        // No updates at all during sleep, then input again.
        f.at(2 * 60 * MIN, State::Counting, None, 0);
        let w = &f.out[f.out.len() - 2..];
        assert_eq!(w[0], Write::SpanEnd { end: before });
        assert!(matches!(w[1], Write::SpanStart { .. }));
    }
}
