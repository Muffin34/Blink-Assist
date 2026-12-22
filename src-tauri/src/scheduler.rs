//! The reminder state machine from SPEC.md section 2.
//!
//! Pure: it never reads a clock or the OS. Each tick is told the time, how long ago the last
//! input was, and whether Windows is in a quiet state, so every rule is testable with a fake
//! clock.

/// Timings in milliseconds. Defaults are the SPEC values; Settings can change them (M6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub interval_ms: u64,
    pub break_ms: u64,
    pub active_window_ms: u64,
    pub idle_reset_ms: u64,
    pub snooze_ms: u64,
    pub quiet_grace_ms: u64,
    pub missed_after_ms: u64,
    pub pause_on_input: bool,
    /// A longer stand-up break once this much screen time has built up; `None` for never.
    pub standup_every_ms: Option<u64>,
    /// How long the stand-up break lasts.
    pub standup_ms: u64,
    /// Count time watching a video (no input, but the screen kept awake) as screen time.
    pub count_watching: bool,
    /// Watching stops counting this long after the last real input: a video left looping
    /// overnight, or an app that always keeps the screen on, is not you watching.
    pub watch_limit_ms: u64,
    /// Strict breaks: after a short grace, any input starts an eye break's countdown again,
    /// and a card still up after `missed_after_ms` is missed. Stand-up breaks are not strict.
    pub strict: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            interval_ms: 20 * MIN,
            break_ms: 20 * SEC,
            active_window_ms: 60 * SEC,
            idle_reset_ms: 5 * MIN,
            snooze_ms: 5 * MIN,
            quiet_grace_ms: 10 * SEC,
            missed_after_ms: 2 * MIN,
            pause_on_input: true,
            standup_every_ms: None,
            standup_ms: 2 * MIN,
            count_watching: true,
            watch_limit_ms: 4 * 60 * MIN,
            strict: true,
        }
    }
}

pub const SEC: u64 = 1_000;
pub const MIN: u64 = 60 * SEC;

/// Input in the last second pauses the countdown (SPEC: "any input in the last second").
const COUNTDOWN_INPUT_MS: u64 = SEC;
/// Gaps between key presses shorter than this still count as "continuous input" for *missed*.
const CONTINUOUS_INPUT_MS: u64 = 5 * SEC;
/// Strict breaks forgive input this soon after the card appears: you were mid-word.
pub const STRICT_GRACE_MS: u64 = 5 * SEC;
/// Tick periods from SPEC section 4.
const TICK_COUNTING_MS: u64 = 5 * SEC;
const TICK_BREAKING_MS: u64 = 250;
/// The shortest sleep, so a clock that does not move can never make the thread spin.
const MIN_TICK_MS: u64 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Counting,
    /// Due while quiet. `quiet_ended_at` is set once the quiet state is over.
    Held {
        quiet_ended_at: Option<u64>,
    },
    /// The card is visible.
    Breaking {
        remaining_ms: u64,
        input_run_ms: u64,
        /// The countdown is held because of input in the last second.
        paused: bool,
    },
    Snoozed {
        until: u64,
    },
    /// `until: None` means until the user resumes.
    Paused {
        until: Option<u64>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Taken,
    Skipped,
    Missed,
    Snoozed,
    /// Hidden because a quiet state began or the user paused reminders. Not logged as a break.
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Show,
    Hide(Outcome),
}

/// What one tick sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sample {
    pub now_ms: u64,
    pub idle_ms: u64,
    pub quiet: bool,
    /// No input, but something (a video) is keeping the screen awake: you are watching.
    pub watching: bool,
    /// The PC is locked or the screen saver is on: you are certainly away.
    pub gone: bool,
}

/// The break on screen: a stand-up break or a plain one, and how long reminders were held
/// (fullscreen, a game) before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BreakInfo {
    pub standup: bool,
    pub held_ms: u64,
    /// Strict breaks: how many times input started the countdown again. One burst of input
    /// is one restart, however long it lasts.
    pub restarts: u32,
    /// The first card since you came back from being away (5 minutes or more).
    pub back: bool,
}

#[derive(Debug, Clone)]
pub struct Scheduler {
    config: Config,
    state: State,
    active_ms: u64,
    last_tick: Option<u64>,
    /// Whether the last tick saw input within the activity window. While you are away the
    /// count stands still, so there is nothing to wake early for.
    last_active: bool,
    /// Screen time since the last stand-up break, or since you were last away.
    since_standup_ms: u64,
    /// When the current hold (a break due during fullscreen) began.
    held_since: Option<u64>,
    /// The break on screen, or the last one.
    current: BreakInfo,
    /// When the card on screen appeared.
    shown_at: u64,
    /// Strict breaks: the last tick started the countdown again (input is still going).
    restarting: bool,
    /// You were away since the last card: the next one says hello again.
    was_away: bool,
}

impl Scheduler {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            state: State::Idle,
            active_ms: 0,
            last_tick: None,
            last_active: false,
            since_standup_ms: 0,
            held_since: None,
            current: BreakInfo::default(),
            shown_at: 0,
            restarting: false,
            was_away: false,
        }
    }

    /// The break on screen (or the last one shown).
    pub fn current_break(&self) -> BreakInfo {
        self.current
    }

    /// Screen time since the last stand-up break.
    pub fn since_standup_ms(&self) -> u64 {
        self.since_standup_ms
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn active_ms(&self) -> u64 {
        self.active_ms
    }

    pub fn config(&self) -> Config {
        self.config
    }

    /// New settings keep the time already counted; if it is now past due, the next tick acts.
    pub fn set_config(&mut self, config: Config) {
        self.config = config;
    }

    /// How long to sleep before the next tick. Every 5 s, or less when a card is due sooner,
    /// so it shows on time instead of up to one tick late, without any extra wake-ups.
    pub fn next_tick_ms(&self, now_ms: u64) -> u64 {
        let due_in = match self.state {
            State::Breaking { .. } => return TICK_BREAKING_MS,
            State::Counting if self.last_active || self.active_ms >= self.config.interval_ms => {
                self.config.interval_ms.saturating_sub(self.active_ms)
            }
            State::Snoozed { until } => until.saturating_sub(now_ms),
            State::Held {
                quiet_ended_at: Some(ended),
            } => (ended + self.config.quiet_grace_ms).saturating_sub(now_ms),
            _ => TICK_COUNTING_MS,
        };
        due_in.clamp(MIN_TICK_MS, TICK_COUNTING_MS)
    }

    /// Whether the next tick at `now_ms` could read Windows' quiet state: only when a break
    /// is held, showing, or could fall due. Asking Windows costs a call to Explorer, so the
    /// engine skips it the rest of the time (SPEC.md 7). Errs towards asking. `s.quiet` is
    /// not read.
    pub fn needs_quiet(&self, s: &Sample) -> bool {
        let c = self.config;
        let (now_ms, idle_ms) = (s.now_ms, self.idle(s));
        match self.state {
            State::Held { .. } | State::Breaking { .. } => true,
            State::Counting => {
                let dt = self.last_tick.map_or(0, |t| now_ms.saturating_sub(t));
                let gain = if idle_ms < c.active_window_ms {
                    dt.min(c.active_window_ms)
                } else {
                    0
                };
                self.active_ms + gain >= c.interval_ms
            }
            State::Snoozed { until } => now_ms >= until,
            State::Idle | State::Paused { .. } => false,
        }
    }

    /// Whether watching counts as being here right now: on in Settings, something keeps
    /// the screen on, the PC is not locked, and you touched it within the watch limit.
    pub fn counts_watching(&self, s: &Sample) -> bool {
        let c = self.config;
        c.count_watching && s.watching && !s.gone && s.idle_ms < c.watch_limit_ms
    }

    /// The idle time the rules go by: none while watching counts, as if you had just
    /// touched the mouse. Only the card's own countdown and the "missed" rule look at real
    /// input.
    fn idle(&self, s: &Sample) -> u64 {
        if self.counts_watching(s) {
            0
        } else {
            s.idle_ms
        }
    }

    /// Time until the card shows, or `None` while paused.
    pub fn next_break_in_ms(&self, now_ms: u64) -> Option<u64> {
        match self.state {
            State::Idle | State::Counting => {
                Some(self.config.interval_ms.saturating_sub(self.active_ms))
            }
            State::Held { .. } | State::Breaking { .. } => Some(0),
            State::Snoozed { until } => Some(until.saturating_sub(now_ms)),
            State::Paused { .. } => None,
        }
    }

    pub fn tick(&mut self, s: Sample) -> Option<Event> {
        let dt = self.last_tick.map_or(0, |t| s.now_ms.saturating_sub(t));
        self.last_tick = Some(s.now_ms);
        let c = self.config;
        let idle = self.idle(&s);
        self.last_active = idle < c.active_window_ms;
        // Locked, the screen saver, sleep, hibernate or a stalled process: you were away.
        let away = s.gone || idle >= c.idle_reset_ms || dt >= c.idle_reset_ms;
        let gain = if idle < c.active_window_ms {
            // A late tick never counts more than the activity window.
            dt.min(c.active_window_ms)
        } else {
            0
        };

        match self.state {
            State::Paused { until } => {
                if until.is_some_and(|u| s.now_ms >= u) {
                    self.reset_to_idle();
                }
                None
            }
            State::Idle => {
                if idle < c.active_window_ms && !away {
                    self.state = State::Counting;
                }
                None
            }
            State::Counting => {
                if away {
                    self.back_from_away();
                    return None;
                }
                self.active_ms += gain;
                self.since_standup_ms += gain;
                if self.active_ms >= c.interval_ms {
                    return self.due(s.quiet, s.now_ms);
                }
                None
            }
            State::Held { quiet_ended_at } => {
                if away {
                    self.back_from_away();
                    return None;
                }
                // Watching fullscreen is screen time too.
                self.since_standup_ms += gain;
                if s.quiet {
                    self.state = State::Held {
                        quiet_ended_at: None,
                    };
                    return None;
                }
                let ended = quiet_ended_at.unwrap_or(s.now_ms);
                if s.now_ms.saturating_sub(ended) >= c.quiet_grace_ms {
                    return Some(self.show(s.now_ms));
                }
                self.state = State::Held {
                    quiet_ended_at: Some(ended),
                };
                None
            }
            State::Snoozed { until } => {
                if away {
                    self.back_from_away();
                    return None;
                }
                if s.now_ms >= until {
                    return self.due(s.quiet, s.now_ms);
                }
                None
            }
            State::Breaking {
                remaining_ms,
                input_run_ms,
                ..
            } => {
                if s.quiet {
                    self.state = State::Held {
                        quiet_ended_at: None,
                    };
                    self.held_since = Some(s.now_ms);
                    return Some(Event::Hide(Outcome::Interrupted));
                }
                let input = s.idle_ms < COUNTDOWN_INPUT_MS;
                let strict = c.strict && !self.current.standup;
                // Strict: input after the grace (going by when it happened, not when this
                // tick saw it) starts the countdown again.
                let last_input = s.now_ms.saturating_sub(s.idle_ms);
                let restart = strict && input && last_input > self.shown_at + STRICT_GRACE_MS;
                if restart && !self.restarting {
                    self.current.restarts += 1;
                }
                self.restarting = restart;
                let paused = input && (restart || c.pause_on_input);
                let remaining = if restart {
                    c.break_ms
                } else if paused {
                    remaining_ms
                } else {
                    remaining_ms.saturating_sub(dt)
                };
                if remaining == 0 {
                    return Some(self.finish(Outcome::Taken));
                }
                let run = if s.idle_ms < CONTINUOUS_INPUT_MS {
                    input_run_ms + dt
                } else {
                    0
                };
                // Strict: two minutes after the card appeared, however the input was spread.
                let missed = if strict {
                    s.now_ms.saturating_sub(self.shown_at) >= c.missed_after_ms
                } else {
                    run >= c.missed_after_ms
                };
                if missed {
                    return Some(self.finish(Outcome::Missed));
                }
                self.state = State::Breaking {
                    remaining_ms: remaining,
                    input_run_ms: run,
                    paused,
                };
                None
            }
        }
    }

    pub fn snooze(&mut self, now_ms: u64) -> Option<Event> {
        if !matches!(self.state, State::Breaking { .. }) {
            return None;
        }
        self.state = State::Snoozed {
            until: now_ms + self.config.snooze_ms,
        };
        Some(Event::Hide(Outcome::Snoozed))
    }

    pub fn skip(&mut self) -> Option<Event> {
        if !matches!(self.state, State::Breaking { .. }) {
            return None;
        }
        Some(self.finish(Outcome::Skipped))
    }

    /// "Take a break now" from the app window. Ignored while paused or already breaking.
    /// Always a plain break: you asked for one.
    pub fn take_break_now(&mut self, now_ms: u64) -> Option<Event> {
        match self.state {
            State::Paused { .. } | State::Breaking { .. } => None,
            _ => {
                self.held_since = None;
                Some(self.begin(BreakInfo::default(), now_ms))
            }
        }
    }

    /// Pause until `until` (ms), or until resumed when `None`.
    pub fn pause(&mut self, until: Option<u64>) -> Option<Event> {
        let was_breaking = matches!(self.state, State::Breaking { .. });
        self.state = State::Paused { until };
        self.active_ms = 0;
        was_breaking.then_some(Event::Hide(Outcome::Interrupted))
    }

    pub fn resume(&mut self) {
        if matches!(self.state, State::Paused { .. }) {
            self.reset_to_idle();
        }
    }

    fn due(&mut self, quiet: bool, now_ms: u64) -> Option<Event> {
        if quiet {
            self.state = State::Held {
                quiet_ended_at: None,
            };
            self.held_since = Some(now_ms);
            None
        } else {
            Some(self.show(now_ms))
        }
    }

    /// A break falls due: a stand-up one once enough screen time has built up.
    fn show(&mut self, now_ms: u64) -> Event {
        let standup = self
            .config
            .standup_every_ms
            .is_some_and(|every| self.since_standup_ms >= every);
        let held_ms = self
            .held_since
            .take()
            .map_or(0, |since| now_ms.saturating_sub(since));
        self.begin(
            BreakInfo {
                standup,
                held_ms,
                ..BreakInfo::default()
            },
            now_ms,
        )
    }

    fn begin(&mut self, info: BreakInfo, now_ms: u64) -> Event {
        self.current = BreakInfo {
            back: std::mem::take(&mut self.was_away),
            ..info
        };
        self.shown_at = now_ms;
        self.restarting = false;
        self.state = State::Breaking {
            remaining_ms: if info.standup {
                self.config.standup_ms
            } else {
                self.config.break_ms
            },
            input_run_ms: 0,
            paused: false,
        };
        Event::Show
    }

    fn finish(&mut self, outcome: Outcome) -> Event {
        // A stand-up break done or turned down starts the two hours again; a missed one
        // comes back next time.
        if self.current.standup && matches!(outcome, Outcome::Taken | Outcome::Skipped) {
            self.since_standup_ms = 0;
        }
        self.state = State::Counting;
        self.active_ms = 0;
        Event::Hide(outcome)
    }

    fn reset_to_idle(&mut self) {
        self.state = State::Idle;
        self.active_ms = 0;
        // Away for a while is a real rest: the stand-up clock starts again too.
        self.since_standup_ms = 0;
        self.held_since = None;
    }

    /// You stepped away (not a pause you asked for): the next card says hello again.
    fn back_from_away(&mut self) {
        self.reset_to_idle();
        self.was_away = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake clock driving the scheduler in fixed steps.
    struct Sim {
        s: Scheduler,
        now: u64,
        last_input: u64,
        quiet: bool,
        watching: bool,
        gone: bool,
        events: Vec<Event>,
    }

    impl Sim {
        fn new() -> Self {
            Self::with(Config::default())
        }
        fn with(config: Config) -> Self {
            let mut sim = Self {
                s: Scheduler::new(config),
                now: 0,
                last_input: 0,
                quiet: false,
                watching: false,
                gone: false,
                events: Vec::new(),
            };
            sim.tick();
            sim
        }
        fn tick(&mut self) {
            let e = self.s.tick(Sample {
                now_ms: self.now,
                idle_ms: self.now - self.last_input,
                quiet: self.quiet,
                watching: self.watching,
                gone: self.gone,
            });
            self.events.extend(e);
        }
        /// Advance `ms` in ticks of `step`, typing at every step when `typing`.
        fn run(&mut self, ms: u64, step: u64, typing: bool) {
            let end = self.now + ms;
            while self.now < end {
                self.now = (self.now + step).min(end);
                if typing {
                    self.last_input = self.now;
                }
                self.tick();
            }
        }
        fn type_for(&mut self, ms: u64) {
            self.run(ms, 5 * SEC, true);
        }
        fn away_for(&mut self, ms: u64) {
            self.run(ms, 5 * SEC, false);
        }
        /// Count up to the moment the card shows.
        fn reach_break(&mut self) {
            self.type_for(20 * MIN);
            assert_eq!(self.events.pop(), Some(Event::Show));
            assert!(matches!(self.s.state(), State::Breaking { .. }));
        }
    }

    /// Strict breaks off: input only pauses the countdown.
    fn lenient() -> Config {
        Config {
            strict: false,
            ..Config::default()
        }
    }

    fn remaining(sim: &Sim) -> u64 {
        match sim.s.state() {
            State::Breaking { remaining_ms, .. } => remaining_ms,
            s => panic!("no card: {s:?}"),
        }
    }

    #[test]
    fn strict_input_in_the_first_five_seconds_only_pauses() {
        let mut sim = Sim::new();
        sim.reach_break();
        // Finishing a word as the card appears: held, not started again.
        sim.run(4 * SEC, 250, true);
        assert_eq!(remaining(&sim), 20 * SEC);
        assert_eq!(sim.s.current_break().restarts, 0);
        sim.run(22 * SEC, 250, false);
        assert_eq!(sim.events, [Event::Hide(Outcome::Taken)]);
    }

    #[test]
    fn strict_input_after_the_grace_starts_the_countdown_again() {
        let mut sim = Sim::new();
        sim.reach_break();
        sim.run(10 * SEC, 250, false);
        assert!(remaining(&sim) < 12 * SEC);
        // One nudge of the mouse.
        sim.last_input = sim.now;
        sim.run(250, 250, false);
        assert_eq!(remaining(&sim), 20 * SEC);
        assert_eq!(sim.s.current_break().restarts, 1);
        // A full 20 s of looking away from there.
        sim.run(20 * SEC + 750, 250, false);
        assert_eq!(sim.events, [Event::Hide(Outcome::Taken)]);
    }

    #[test]
    fn strict_continuous_input_holds_at_full_and_counts_once() {
        let mut sim = Sim::new();
        sim.reach_break();
        sim.run(6 * SEC, 250, false);
        sim.run(30 * SEC, 250, true);
        assert_eq!(remaining(&sim), 20 * SEC);
        assert_eq!(sim.s.current_break().restarts, 1);
        // Stop, then touch it again: a second restart.
        sim.run(5 * SEC, 250, false);
        sim.run(SEC, 250, true);
        assert_eq!(remaining(&sim), 20 * SEC);
        assert_eq!(sim.s.current_break().restarts, 2);
        assert!(sim.events.is_empty());
    }

    #[test]
    fn strict_card_is_missed_two_minutes_after_it_appeared() {
        let mut sim = Sim::new();
        sim.reach_break();
        let shown = sim.now;
        // Stop-start input that never lasts 5 s, so the lenient rule would never give up.
        while sim.events.is_empty() {
            sim.run(SEC, 250, true);
            sim.run(4 * SEC, 250, false);
            assert!(sim.now - shown <= 2 * MIN + 5 * SEC);
        }
        assert_eq!(sim.events, [Event::Hide(Outcome::Missed)]);
        assert_eq!(sim.now - shown, 2 * MIN);
    }

    #[test]
    fn strict_breaks_leave_the_standup_break_alone() {
        let mut sim = Sim::with(Config {
            standup_every_ms: Some(20 * MIN),
            ..Config::default()
        });
        sim.reach_break();
        assert!(sim.s.current_break().standup);
        sim.run(30 * SEC, 250, false);
        let before = remaining(&sim);
        sim.run(10 * SEC, 250, true);
        // Paused as before, not started again, and not missed after two minutes either.
        assert_eq!(remaining(&sim), before);
        assert_eq!(sim.s.current_break().restarts, 0);
        sim.run(before + SEC, 250, false);
        assert_eq!(sim.events, [Event::Hide(Outcome::Taken)]);
    }

    #[test]
    fn strict_grace_covers_the_shortcut_that_asked_for_the_break() {
        let mut sim = Sim::new();
        sim.type_for(MIN);
        sim.last_input = sim.now;
        sim.events.extend(sim.s.take_break_now(sim.now));
        assert_eq!(sim.events.pop(), Some(Event::Show));
        sim.run(SEC, 250, true);
        assert_eq!(sim.s.current_break().restarts, 0);
    }

    #[test]
    fn the_first_card_after_being_away_says_so_once() {
        let mut sim = Sim::new();
        sim.reach_break();
        assert!(
            !sim.s.current_break().back,
            "no time away before the first card"
        );
        sim.events.extend(sim.s.skip());
        sim.away_for(10 * MIN);
        sim.events.clear();
        sim.type_for(21 * MIN);
        assert!(sim.events.contains(&Event::Show));
        assert!(sim.s.current_break().back);
        sim.events.extend(sim.s.skip());
        sim.events.clear();
        sim.type_for(21 * MIN);
        assert!(sim.events.contains(&Event::Show));
        assert!(!sim.s.current_break().back);
        // A pause you asked for is not time away.
        sim.events.extend(sim.s.skip());
        sim.s.pause(None);
        sim.s.resume();
        sim.events.clear();
        sim.type_for(21 * MIN);
        assert!(sim.events.contains(&Event::Show));
        assert!(!sim.s.current_break().back);
    }

    #[test]
    fn a_new_card_starts_with_no_restarts() {
        let mut sim = Sim::new();
        sim.reach_break();
        sim.run(6 * SEC, 250, true);
        assert_eq!(sim.s.current_break().restarts, 1);
        sim.events.extend(sim.s.skip());
        sim.events.clear();
        sim.reach_break();
        assert_eq!(sim.s.current_break().restarts, 0);
    }

    fn standup_config() -> Config {
        Config {
            standup_every_ms: Some(120 * MIN),
            ..Config::default()
        }
    }

    /// Take the break on screen: hands off until it ends.
    fn take(sim: &mut Sim) {
        let ms = match sim.s.state() {
            State::Breaking { remaining_ms, .. } => remaining_ms,
            s => panic!("no card: {s:?}"),
        };
        // The first second after typing still holds the countdown.
        sim.run(ms + 2 * SEC, 250, false);
        assert!(
            sim.events.contains(&Event::Hide(Outcome::Taken)),
            "{:?}",
            sim.events
        );
        sim.events.clear();
    }

    #[test]
    fn a_standup_break_comes_after_two_hours_of_screen_time() {
        let mut sim = Sim::with(standup_config());
        for _ in 0..5 {
            sim.reach_break();
            assert!(!sim.s.current_break().standup);
            take(&mut sim);
        }
        // The sixth break, two hours in, is the long one.
        sim.reach_break();
        assert!(sim.s.current_break().standup);
        assert!(
            matches!(sim.s.state(), State::Breaking { remaining_ms, .. } if remaining_ms == 2 * MIN)
        );
        take(&mut sim);
        // Then the two hours start again.
        sim.reach_break();
        assert!(!sim.s.current_break().standup);
    }

    #[test]
    fn standup_breaks_are_off_unless_asked_for() {
        let mut sim = Sim::new();
        for _ in 0..7 {
            sim.reach_break();
            assert!(!sim.s.current_break().standup);
            take(&mut sim);
        }
    }

    #[test]
    fn a_skipped_standup_break_resets_but_a_snoozed_one_comes_back() {
        let mut sim = Sim::with(Config {
            standup_every_ms: Some(20 * MIN),
            ..Config::default()
        });
        sim.reach_break();
        assert!(sim.s.current_break().standup);
        sim.events.extend(sim.s.snooze(sim.now));
        sim.type_for(5 * MIN);
        assert_eq!(sim.events.pop(), Some(Event::Show));
        assert!(sim.s.current_break().standup, "a snooze keeps it");
        sim.events.extend(sim.s.skip());
        assert_eq!(sim.s.since_standup_ms(), 0);
    }

    #[test]
    fn being_away_counts_as_the_standup_too() {
        let mut sim = Sim::with(standup_config());
        sim.type_for(90 * MIN);
        sim.away_for(6 * MIN);
        assert_eq!(sim.s.since_standup_ms(), 0);
    }

    #[test]
    fn take_a_break_now_is_never_the_long_one() {
        let mut sim = Sim::with(Config {
            standup_every_ms: Some(MIN),
            ..Config::default()
        });
        sim.type_for(10 * MIN);
        sim.events.extend(sim.s.take_break_now(sim.now));
        assert!(!sim.s.current_break().standup);
    }

    #[test]
    fn watching_a_video_counts_as_screen_time() {
        let mut sim = Sim::new();
        sim.type_for(MIN);
        // A movie in a window: no input, but the screen is kept awake.
        sim.watching = true;
        sim.away_for(19 * MIN);
        assert_eq!(sim.events, [Event::Show]);
        // The card still counts down without input, so the break is taken.
        sim.events.clear();
        take(&mut sim);
    }

    #[test]
    fn watching_can_be_turned_off() {
        let mut sim = Sim::with(Config {
            count_watching: false,
            ..Config::default()
        });
        sim.type_for(MIN);
        sim.watching = true;
        sim.away_for(19 * MIN);
        assert!(sim.events.is_empty());
        assert_eq!(sim.s.state(), State::Idle);
    }

    #[test]
    fn input_still_pauses_the_card_while_watching() {
        let mut sim = Sim::new();
        sim.watching = true;
        sim.reach_break();
        sim.type_for(10 * SEC);
        assert!(matches!(
            sim.s.state(),
            State::Breaking { paused: true, .. }
        ));
    }

    #[test]
    fn a_fullscreen_movie_holds_the_break_and_says_how_long() {
        let mut sim = Sim::new();
        sim.type_for(19 * MIN);
        sim.quiet = true;
        sim.watching = true;
        // Two hours of fullscreen video with no input: not "away", just held.
        sim.away_for(2 * 60 * MIN);
        assert!(sim.events.is_empty());
        assert!(matches!(sim.s.state(), State::Held { .. }));
        sim.quiet = false;
        sim.watching = false;
        sim.type_for(15 * SEC);
        assert_eq!(sim.events, [Event::Show]);
        let held = sim.s.current_break().held_ms;
        assert!((119 * MIN..=121 * MIN).contains(&held), "{held}");
        // A plain break afterwards says nothing about holding.
        sim.events.clear();
        take(&mut sim);
        sim.reach_break();
        assert_eq!(sim.s.current_break().held_ms, 0);
    }

    #[test]
    fn locking_the_pc_counts_as_away_at_once() {
        let mut sim = Sim::new();
        sim.type_for(10 * MIN);
        sim.gone = true;
        sim.away_for(5 * SEC);
        assert_eq!(sim.s.state(), State::Idle);
        assert_eq!(sim.s.active_ms(), 0);
        // Even with a video keeping the screen awake behind the lock screen.
        sim.gone = false;
        sim.type_for(10 * MIN);
        sim.gone = true;
        sim.watching = true;
        sim.away_for(5 * SEC);
        assert_eq!(sim.s.state(), State::Idle);
    }

    #[test]
    fn starts_idle_and_counts_once_input_arrives() {
        let mut s = Scheduler::new(Config::default());
        assert_eq!(s.state(), State::Idle);
        s.tick(Sample {
            now_ms: 0,
            idle_ms: 10 * SEC,
            quiet: false,
            ..Sample::default()
        });
        assert_eq!(s.state(), State::Counting);
    }

    #[test]
    fn idle_stays_idle_without_recent_input() {
        let mut s = Scheduler::new(Config::default());
        s.tick(Sample {
            now_ms: 0,
            idle_ms: 2 * MIN,
            quiet: false,
            ..Sample::default()
        });
        assert_eq!(s.state(), State::Idle);
    }

    #[test]
    fn shows_after_twenty_active_minutes() {
        let mut sim = Sim::new();
        sim.type_for(20 * MIN - 5 * SEC);
        assert!(sim.events.is_empty());
        assert_eq!(sim.s.next_break_in_ms(sim.now), Some(5 * SEC));
        sim.type_for(5 * SEC);
        assert_eq!(sim.events, [Event::Show]);
    }

    #[test]
    fn counting_keeps_time_within_the_activity_window_only() {
        let mut sim = Sim::new();
        sim.type_for(MIN);
        // Reading without touching anything: the first 60 s still count, then the clock holds.
        sim.away_for(2 * MIN);
        assert_eq!(sim.s.state(), State::Counting);
        assert_eq!(sim.s.active_ms(), MIN + 55 * SEC);
    }

    #[test]
    fn five_minutes_without_input_resets_to_idle() {
        let mut sim = Sim::new();
        sim.type_for(10 * MIN);
        sim.away_for(5 * MIN);
        assert_eq!(sim.s.state(), State::Idle);
        assert_eq!(sim.s.active_ms(), 0);
        assert_eq!(sim.s.next_break_in_ms(sim.now), Some(20 * MIN));
    }

    #[test]
    fn a_long_gap_between_ticks_counts_as_away() {
        // Sleep or hibernate: the process stops, then wakes to a big jump in time.
        let mut sim = Sim::new();
        sim.type_for(10 * MIN);
        sim.now += 6 * MIN;
        sim.last_input = sim.now;
        sim.tick();
        assert_eq!(sim.s.state(), State::Idle);
        assert_eq!(sim.s.active_ms(), 0);
    }

    #[test]
    fn a_late_tick_counts_at_most_the_activity_window() {
        let mut sim = Sim::new();
        sim.now += 3 * MIN;
        sim.last_input = sim.now;
        sim.tick();
        assert_eq!(sim.s.active_ms(), MIN);
    }

    #[test]
    fn stopping_just_before_due_does_not_tick_fast() {
        let mut sim = Sim::new();
        let interval = sim.s.config().interval_ms;
        // Stop typing just under a minute before due: the last minute still counts, then
        // the count stands still a few seconds short.
        sim.run(interval - 58_000, 5_000, true);
        sim.run(120_000, 5_000, false);
        assert_eq!(sim.s.state, State::Counting);
        let left = interval - sim.s.active_ms;
        assert!(left > 0 && left < TICK_COUNTING_MS, "{left}");
        // Away: a plain 5 s sleep and no question to Windows, not a burst of short ticks.
        assert_eq!(sim.s.next_tick_ms(sim.now), TICK_COUNTING_MS);
        let idle = sim.now - sim.last_input;
        let at = |idle_ms, watching| Sample {
            now_ms: sim.now + 5_000,
            idle_ms,
            watching,
            ..Sample::default()
        };
        assert!(!sim.s.needs_quiet(&at(idle + 5_000, false)));
        // Back: the next tick may make it due, so it asks.
        assert!(sim.s.needs_quiet(&at(0, false)));
        // Watching a video counts as back too: a fullscreen movie must hold the break.
        assert!(sim.s.needs_quiet(&at(idle + 5_000, true)));
    }

    #[test]
    fn skipping_the_quiet_check_never_changes_what_happens() {
        // A long, varied walk: typing and away, quiet on and off, snoozes, skips and pauses,
        // ticks from 50 ms to 2 minutes apart. Wherever `needs_quiet` says no, a tick that
        // sees quiet and one that does not must end in the same state with the same event.
        let config = Config {
            interval_ms: 3 * MIN,
            ..Config::default()
        };
        let mut s = Scheduler::new(config);
        let (mut now, mut last_input, mut seed) = (0u64, 0u64, 7u64);
        let mut next = |n: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        let mut skipped = 0;
        for _ in 0..20_000 {
            now += [50, 250, 1_000, 5_000, 5_000, 30_000, 120_000][next(7) as usize];
            if next(3) > 0 {
                last_input = now;
            }
            match next(200) {
                0 => drop(s.snooze(now)),
                1 => drop(s.skip()),
                2 => drop(s.pause(Some(now + MIN))),
                3 => s.resume(),
                4 => s.set_config(Config {
                    interval_ms: [MIN, 3 * MIN, 10 * MIN][next(3) as usize],
                    ..config
                }),
                _ => {}
            }
            let quiet = next(4) == 0;
            let (watching, gone) = (next(3) == 0, next(20) == 0);
            let sample = |quiet| Sample {
                now_ms: now,
                idle_ms: now - last_input,
                quiet,
                watching,
                gone,
            };
            if !s.needs_quiet(&sample(false)) {
                skipped += 1;
                let mut other = s.clone();
                let a = s.tick(sample(false));
                let b = other.tick(sample(true));
                assert_eq!((a, s.state), (b, other.state), "at {now}");
            } else {
                s.tick(sample(quiet));
            }
        }
        assert!(skipped > 5_000, "the check is often skipped: {skipped}");
    }

    #[test]
    fn due_while_quiet_is_held_and_shows_ten_seconds_after_quiet_ends() {
        let mut sim = Sim::new();
        sim.quiet = true;
        sim.type_for(25 * MIN);
        assert!(sim.events.is_empty());
        assert_eq!(
            sim.s.state(),
            State::Held {
                quiet_ended_at: None
            }
        );
        assert_eq!(sim.s.next_break_in_ms(sim.now), Some(0));

        sim.quiet = false;
        sim.type_for(5 * SEC);
        assert!(sim.events.is_empty());
        sim.type_for(5 * SEC);
        assert!(sim.events.is_empty());
        sim.type_for(5 * SEC);
        assert_eq!(sim.events, [Event::Show]);
    }

    #[test]
    fn quiet_returning_during_the_wait_restarts_it() {
        let mut sim = Sim::new();
        sim.quiet = true;
        sim.type_for(20 * MIN);
        sim.quiet = false;
        sim.type_for(5 * SEC);
        sim.quiet = true;
        sim.type_for(5 * SEC);
        sim.quiet = false;
        sim.type_for(5 * SEC);
        assert!(sim.events.is_empty());
        sim.type_for(10 * SEC);
        assert_eq!(sim.events, [Event::Show]);
    }

    #[test]
    fn held_resets_when_the_user_walks_away() {
        let mut sim = Sim::new();
        sim.quiet = true;
        sim.type_for(20 * MIN);
        sim.away_for(5 * MIN);
        assert_eq!(sim.s.state(), State::Idle);
    }

    #[test]
    fn countdown_finishes_as_taken_when_looking_away() {
        let mut sim = Sim::new();
        sim.reach_break();
        // The keystroke from just before the card appeared holds the countdown for 750 ms.
        sim.run(20 * SEC + 500, 250, false);
        assert!(sim.events.is_empty());
        sim.run(250, 250, false);
        assert_eq!(sim.events, [Event::Hide(Outcome::Taken)]);
        assert_eq!(sim.s.state(), State::Counting);
        assert_eq!(sim.s.active_ms(), 0);
    }

    #[test]
    fn input_pauses_the_countdown() {
        let mut sim = Sim::with(lenient());
        sim.reach_break();
        sim.run(10 * SEC, 250, true);
        assert_eq!(
            sim.s.state(),
            State::Breaking {
                remaining_ms: 20 * SEC,
                input_run_ms: 10 * SEC,
                paused: true,
            }
        );
    }

    #[test]
    fn the_card_knows_when_the_countdown_resumes() {
        let mut sim = Sim::new();
        sim.reach_break();
        sim.run(SEC, 250, true);
        assert!(matches!(
            sim.s.state(),
            State::Breaking { paused: true, .. }
        ));
        sim.run(2 * SEC, 250, false);
        assert!(matches!(
            sim.s.state(),
            State::Breaking { paused: false, .. }
        ));
    }

    #[test]
    fn without_pause_on_input_the_countdown_keeps_going() {
        let mut sim = Sim::with(Config {
            pause_on_input: false,
            ..lenient()
        });
        sim.reach_break();
        sim.run(20 * SEC, 250, true);
        assert_eq!(sim.events, [Event::Hide(Outcome::Taken)]);
    }

    #[test]
    fn two_minutes_of_continuous_input_is_missed() {
        let mut sim = Sim::with(lenient());
        sim.reach_break();
        sim.run(2 * MIN - 250, 250, true);
        assert!(sim.events.is_empty());
        sim.run(250, 250, true);
        assert_eq!(sim.events, [Event::Hide(Outcome::Missed)]);
        assert_eq!(sim.s.state(), State::Counting);
    }

    #[test]
    fn a_pause_in_typing_restarts_the_missed_timer() {
        let mut sim = Sim::with(lenient());
        sim.reach_break();
        sim.run(MIN, 250, true);
        // Stop for 6 s: the countdown runs (14 s left) and the input run resets.
        sim.run(6 * SEC, 250, false);
        sim.run(MIN + 30 * SEC, 250, true);
        assert!(sim.events.is_empty());
        assert!(matches!(sim.s.state(), State::Breaking { .. }));
    }

    #[test]
    fn quiet_during_a_card_hides_it_and_holds() {
        let mut sim = Sim::new();
        sim.reach_break();
        sim.quiet = true;
        sim.run(250, 250, false);
        assert_eq!(sim.events, [Event::Hide(Outcome::Interrupted)]);
        assert_eq!(
            sim.s.state(),
            State::Held {
                quiet_ended_at: None
            }
        );
    }

    #[test]
    fn snooze_shows_again_after_five_minutes() {
        let mut sim = Sim::new();
        sim.reach_break();
        assert_eq!(sim.s.snooze(sim.now), Some(Event::Hide(Outcome::Snoozed)));
        assert_eq!(sim.s.next_break_in_ms(sim.now), Some(5 * MIN));
        sim.type_for(5 * MIN - 5 * SEC);
        assert!(sim.events.is_empty());
        sim.type_for(5 * SEC);
        assert_eq!(sim.events, [Event::Show]);
    }

    #[test]
    fn snooze_ending_while_quiet_is_held() {
        let mut sim = Sim::new();
        sim.reach_break();
        sim.s.snooze(sim.now);
        sim.quiet = true;
        sim.type_for(5 * MIN);
        assert_eq!(
            sim.s.state(),
            State::Held {
                quiet_ended_at: None
            }
        );
    }

    #[test]
    fn walking_away_while_snoozed_resets() {
        let mut sim = Sim::new();
        sim.reach_break();
        sim.s.snooze(sim.now);
        sim.away_for(5 * MIN);
        assert_eq!(sim.s.state(), State::Idle);
        assert!(sim.events.is_empty());
    }

    #[test]
    fn skip_starts_a_new_twenty_minutes() {
        let mut sim = Sim::new();
        sim.reach_break();
        assert_eq!(sim.s.skip(), Some(Event::Hide(Outcome::Skipped)));
        assert_eq!(sim.s.state(), State::Counting);
        assert_eq!(sim.s.next_break_in_ms(sim.now), Some(20 * MIN));
    }

    #[test]
    fn snooze_and_skip_do_nothing_without_a_card() {
        let mut sim = Sim::new();
        assert_eq!(sim.s.snooze(sim.now), None);
        assert_eq!(sim.s.skip(), None);
        assert_eq!(sim.s.state(), State::Counting);
    }

    #[test]
    fn take_a_break_now_shows_the_card() {
        let mut sim = Sim::new();
        sim.type_for(3 * MIN);
        assert_eq!(sim.s.take_break_now(sim.now), Some(Event::Show));
        assert_eq!(sim.s.take_break_now(sim.now), None);
        sim.s.pause(None);
        assert_eq!(sim.s.take_break_now(sim.now), None);
    }

    #[test]
    fn timed_pause_ignores_activity_then_restarts_from_zero() {
        let mut sim = Sim::new();
        sim.type_for(15 * MIN);
        assert_eq!(sim.s.pause(Some(sim.now + 30 * MIN)), None);
        assert_eq!(sim.s.next_break_in_ms(sim.now), None);
        sim.type_for(30 * MIN - 5 * SEC);
        assert!(matches!(sim.s.state(), State::Paused { .. }));
        assert!(sim.events.is_empty());
        sim.type_for(10 * SEC);
        assert_eq!(sim.s.state(), State::Counting);
        assert!(sim.s.active_ms() <= 5 * SEC);
    }

    #[test]
    fn pausing_during_a_card_hides_it() {
        let mut sim = Sim::new();
        sim.reach_break();
        assert_eq!(sim.s.pause(None), Some(Event::Hide(Outcome::Interrupted)));
    }

    #[test]
    fn pause_until_resumed_lasts_until_resume() {
        let mut sim = Sim::new();
        sim.s.pause(None);
        sim.type_for(3 * 60 * MIN);
        assert_eq!(sim.s.state(), State::Paused { until: None });
        sim.s.resume();
        assert_eq!(sim.s.state(), State::Idle);
        sim.type_for(5 * SEC);
        assert_eq!(sim.s.state(), State::Counting);
    }

    #[test]
    fn resume_does_nothing_unless_paused() {
        let mut sim = Sim::new();
        sim.type_for(3 * MIN);
        sim.s.resume();
        assert_eq!(sim.s.state(), State::Counting);
        assert_eq!(sim.s.active_ms(), 3 * MIN);
    }

    #[test]
    fn changing_settings_keeps_the_time_counted() {
        let mut sim = Sim::new();
        sim.type_for(15 * MIN);
        sim.s.set_config(Config {
            interval_ms: 10 * MIN,
            ..Config::default()
        });
        assert_eq!(sim.s.active_ms(), 15 * MIN);
        sim.type_for(5 * SEC);
        assert_eq!(sim.events, [Event::Show]);
    }

    #[test]
    fn ticks_fast_only_while_a_card_is_visible() {
        let mut sim = Sim::new();
        assert_eq!(sim.s.next_tick_ms(sim.now), 5 * SEC);
        sim.reach_break();
        assert_eq!(sim.s.next_tick_ms(sim.now), 250);
        sim.s.skip();
        assert_eq!(sim.s.next_tick_ms(sim.now), 5 * SEC);
    }

    #[test]
    fn the_last_tick_before_a_card_lands_on_time() {
        let mut sim = Sim::new();
        sim.type_for(20 * MIN - 1_200);
        assert_eq!(sim.s.next_tick_ms(sim.now), 1_200);
        // Sleeping exactly that long, with the user still typing, shows the card.
        sim.last_input = sim.now + 1_200;
        sim.now += 1_200;
        sim.tick();
        assert_eq!(sim.events, [Event::Show]);

        // A snooze ends on time too, and an idle scheduler never sleeps less than 50 ms.
        sim.s.snooze(sim.now);
        assert_eq!(sim.s.next_tick_ms(sim.now + 5 * MIN - 300), 300);
        assert_eq!(sim.s.next_tick_ms(sim.now + 6 * MIN), 50);
    }

    /// Ticks as the engine does: the quiet state is read only when `needs_quiet` asks.
    fn engine_tick(
        s: &mut Scheduler,
        now_ms: u64,
        idle_ms: u64,
        watching: bool,
        fullscreen: bool,
    ) -> Option<Event> {
        let mut sample = Sample {
            now_ms,
            idle_ms,
            watching,
            ..Sample::default()
        };
        sample.quiet = fullscreen && s.needs_quiet(&sample);
        s.tick(sample)
    }

    #[test]
    fn a_fullscreen_movie_never_flashes_the_card_through_the_quiet_check() {
        let mut s = Scheduler::new(Config::default());
        let stop = 18 * MIN;
        let mut events = vec![];
        let mut now = 0;
        while now < 50 * MIN {
            now += 5 * SEC;
            let typing = now <= stop;
            let idle = if typing { 0 } else { now - stop };
            events.extend(engine_tick(&mut s, now, idle, !typing, !typing));
        }
        assert!(events.is_empty(), "{events:?}");
        assert!(matches!(s.state, State::Held { .. }), "{:?}", s.state);
    }

    #[test]
    fn a_video_left_playing_stops_counting_after_the_watch_limit() {
        let mut s = Scheduler::new(Config::default());
        let limit = s.config().watch_limit_ms;
        engine_tick(&mut s, 5 * SEC, 0, false, false);
        let mut now = 5 * SEC;
        while now < limit + 10 * MIN {
            now += 5 * SEC;
            engine_tick(&mut s, now, now, true, false);
        }
        assert_eq!(s.state, State::Idle);
        // A locked PC is never watching, whatever keeps the screen on.
        let locked = Sample {
            now_ms: now,
            idle_ms: 0,
            watching: true,
            gone: true,
            ..Sample::default()
        };
        assert!(!s.counts_watching(&locked));
    }
}
