//! Turns the scheduler's state into what the tray shows: the icon, and one status line used
//! for both the tooltip and the top of the menu. Pure, so every wording is tested.

use crate::scheduler::{State, MIN};
use crate::tray_icon::{Icon, PROGRESS_STEPS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayView {
    pub icon: Icon,
    pub status: String,
    pub paused: bool,
}

/// "Until tomorrow" ends at this local hour, so a pause at 23:50 lasts the night.
pub const TOMORROW_HOUR: u64 = 5;

/// Milliseconds from `ms_since_midnight` (local) to the next 05:00. Before 05:00 that is the
/// same morning, which is still "tomorrow" to someone up late.
pub fn ms_until_tomorrow(ms_since_midnight: u64) -> u64 {
    const DAY: u64 = 24 * 60 * MIN;
    let target = TOMORROW_HOUR * 60 * MIN;
    let now = ms_since_midnight % DAY;
    if now < target {
        target - now
    } else {
        DAY - now + target
    }
}

/// "8 min", "1 h", "1 h 10 m": the same style as the dashboard (`src/lib/format.ts`).
fn duration(ms: u64) -> String {
    let mins = ms.div_ceil(MIN);
    match (mins / 60, mins % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} m"),
    }
}

pub fn view(state: State, active_ms: u64, interval_ms: u64, now_ms: u64) -> TrayView {
    let left = |ms: u64| ms.saturating_sub(now_ms);
    let (icon, status) = match state {
        State::Counting => {
            let step = (active_ms.min(interval_ms) * u64::from(PROGRESS_STEPS))
                .checked_div(interval_ms)
                .map_or(PROGRESS_STEPS, |s| s as u8);
            let next = interval_ms.saturating_sub(active_ms);
            (
                Icon::Progress(step),
                format!("Next break in {}", duration(next)),
            )
        }
        State::Idle => (
            Icon::Paused,
            format!("Next break in {}", duration(interval_ms)),
        ),
        State::Held { .. } => (Icon::Quiet, "Break held until fullscreen ends".into()),
        State::Breaking { .. } => (
            Icon::Progress(PROGRESS_STEPS),
            "Break: look about 20 feet away".into(),
        ),
        State::Snoozed { until } => (
            Icon::Progress(PROGRESS_STEPS),
            format!("Snoozed, next break in {}", duration(left(until))),
        ),
        State::Paused { until: None } => (Icon::Paused, "Paused until you resume".into()),
        State::Paused { until: Some(u) } if left(u) > 3 * 60 * MIN => {
            (Icon::Paused, "Paused until tomorrow".into())
        }
        State::Paused { until: Some(u) } => (
            Icon::Paused,
            format!("Paused, back in {}", duration(left(u))),
        ),
    };
    TrayView {
        icon,
        status,
        paused: matches!(state, State::Paused { .. }),
    }
}

/// Local time of day in milliseconds since midnight.
#[cfg(windows)]
pub fn local_ms_since_midnight() -> u64 {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: GetLocalTime fills the SYSTEMTIME it is given; it cannot fail.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    ((u64::from(t.wHour) * 60 + u64::from(t.wMinute)) * 60 + u64::from(t.wSecond)) * 1000
        + u64::from(t.wMilliseconds)
}

/// Outside Windows (development only) UTC is close enough.
#[cfg(not(windows))]
pub fn local_ms_since_midnight() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    ms % (24 * 60 * MIN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduler::SEC;

    const I: u64 = 20 * MIN;

    #[test]
    fn counting_shows_progress_and_minutes_left() {
        let v = view(State::Counting, 12 * MIN + 30 * SEC, I, 0);
        assert_eq!(v.icon, Icon::Progress(12));
        assert_eq!(v.status, "Next break in 8 min");
        assert!(!v.paused);
        assert_eq!(view(State::Counting, 0, I, 0).icon, Icon::Progress(0));
        assert_eq!(
            view(State::Counting, I + MIN, I, 0).icon,
            Icon::Progress(20)
        );
        assert_eq!(
            view(State::Counting, I - 1, I, 0).status,
            "Next break in 1 min"
        );
    }

    #[test]
    fn progress_follows_custom_intervals() {
        let v = view(State::Counting, 30 * MIN, 60 * MIN, 0);
        assert_eq!(v.icon, Icon::Progress(10));
        assert_eq!(v.status, "Next break in 30 min");
        assert_eq!(
            view(State::Counting, 0, 90 * MIN, 0).status,
            "Next break in 1 h 30 m"
        );
    }

    #[test]
    fn idle_looks_paused_and_shows_a_full_interval() {
        let v = view(State::Idle, 0, I, 0);
        assert_eq!(v.icon, Icon::Paused);
        assert_eq!(v.status, "Next break in 20 min");
        assert!(!v.paused);
    }

    #[test]
    fn held_breaking_and_snoozed() {
        let held = view(
            State::Held {
                quiet_ended_at: None,
            },
            I,
            I,
            0,
        );
        assert_eq!(held.icon, Icon::Quiet);
        assert_eq!(held.status, "Break held until fullscreen ends");

        let breaking = view(
            State::Breaking {
                remaining_ms: 20 * SEC,
                input_run_ms: 0,
                paused: false,
            },
            0,
            I,
            0,
        );
        assert_eq!(breaking.icon, Icon::Progress(20));

        let snoozed = view(State::Snoozed { until: 5 * MIN }, 0, I, MIN);
        assert_eq!(snoozed.status, "Snoozed, next break in 4 min");
    }

    #[test]
    fn paused_wording() {
        let v = view(State::Paused { until: None }, 0, I, 0);
        assert_eq!(v.status, "Paused until you resume");
        assert!(v.paused);
        assert_eq!(v.icon, Icon::Paused);

        let t = |left| view(State::Paused { until: Some(left) }, 0, I, 0).status;
        assert_eq!(t(30 * MIN), "Paused, back in 30 min");
        assert_eq!(t(60 * MIN), "Paused, back in 1 h");
        assert_eq!(t(3 * 60 * MIN), "Paused, back in 3 h");
        assert_eq!(t(8 * 60 * MIN), "Paused until tomorrow");
    }

    #[test]
    fn until_tomorrow_ends_at_five_in_the_morning() {
        let at = |h: u64, m: u64| (h * 60 + m) * MIN;
        assert_eq!(ms_until_tomorrow(at(23, 0)), at(6, 0));
        assert_eq!(ms_until_tomorrow(at(14, 30)), at(14, 30));
        assert_eq!(ms_until_tomorrow(at(5, 0)), at(24, 0));
        assert_eq!(ms_until_tomorrow(at(1, 0)), at(4, 0));
        assert_eq!(ms_until_tomorrow(0), at(5, 0));
    }

    #[test]
    fn local_time_is_within_a_day() {
        assert!(local_ms_since_midnight() < 24 * 60 * MIN);
    }
}
