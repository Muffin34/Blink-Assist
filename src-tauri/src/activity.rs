//! What the scheduler is allowed to know about the PC: how long ago the last input was, and
//! whether Windows says the user is busy (fullscreen, game, presentation, Do Not Disturb).
//! No keystrokes, mouse positions, window titles or process names are ever read (SPEC.md 8).

/// Windows' own "can I interrupt the user?" answer, reduced to what Blink Assist cares about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietState {
    None,
    /// A fullscreen app or video.
    Fullscreen,
    /// An exclusive-mode (Direct3D) fullscreen game.
    Game,
    Presentation,
    DoNotDisturb,
}

impl QuietState {
    /// Whether to hold reminders, given the user's settings for fullscreen and Do Not Disturb.
    pub fn is_quiet(self, respect_fullscreen: bool, respect_dnd: bool) -> bool {
        match self {
            QuietState::None => false,
            QuietState::Fullscreen | QuietState::Game | QuietState::Presentation => {
                respect_fullscreen
            }
            QuietState::DoNotDisturb => respect_dnd,
        }
    }

    /// Maps a `QUERY_USER_NOTIFICATION_STATE` value. Unknown values never block reminders.
    pub fn from_quns(value: i32) -> Self {
        match value {
            2 => QuietState::Fullscreen,   // QUNS_BUSY
            3 => QuietState::Game,         // QUNS_RUNNING_D3D_FULL_SCREEN
            4 => QuietState::Presentation, // QUNS_PRESENTATION_MODE
            6 => QuietState::DoNotDisturb, // QUNS_QUIET_TIME
            _ => QuietState::None,
        }
    }
}

pub trait Probe: Send + 'static {
    /// Milliseconds since the last keyboard or mouse input anywhere in the session.
    fn idle_ms(&self) -> u64;
    fn quiet_state(&self) -> QuietState;
}

/// Milliseconds between two `GetTickCount` readings. The counter wraps every 49.7 days.
pub fn tick_delta(now: u32, last_input: u32) -> u64 {
    u64::from(now.wrapping_sub(last_input))
}

#[cfg(windows)]
pub struct SystemProbe;

#[cfg(windows)]
impl Probe for SystemProbe {
    fn idle_ms(&self) -> u64 {
        use windows_sys::Win32::System::SystemInformation::GetTickCount;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: `info` is a valid, correctly sized LASTINPUTINFO that outlives the call.
        let ok = unsafe { GetLastInputInfo(&mut info) } != 0;
        if !ok {
            // Treat a failed read as "just active" so reminders are never silently lost.
            return 0;
        }
        // SAFETY: no arguments, no preconditions.
        let now = unsafe { GetTickCount() };
        tick_delta(now, info.dwTime)
    }

    fn quiet_state(&self) -> QuietState {
        use windows_sys::Win32::UI::Shell::SHQueryUserNotificationState;

        let mut state = 0;
        // SAFETY: `state` is a valid out pointer for the duration of the call.
        let hr = unsafe { SHQueryUserNotificationState(&mut state) };
        if hr < 0 {
            return QuietState::None;
        }
        QuietState::from_quns(state)
    }
}

/// Outside Windows (development builds on Linux): always active, never quiet.
#[cfg(not(windows))]
pub struct SystemProbe;

#[cfg(not(windows))]
impl Probe for SystemProbe {
    fn idle_ms(&self) -> u64 {
        0
    }
    fn quiet_state(&self) -> QuietState {
        QuietState::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_windows_states() {
        assert_eq!(QuietState::from_quns(1), QuietState::None); // not present (locked)
        assert_eq!(QuietState::from_quns(2), QuietState::Fullscreen);
        assert_eq!(QuietState::from_quns(3), QuietState::Game);
        assert_eq!(QuietState::from_quns(4), QuietState::Presentation);
        assert_eq!(QuietState::from_quns(5), QuietState::None); // accepts notifications
        assert_eq!(QuietState::from_quns(6), QuietState::DoNotDisturb);
        assert_eq!(QuietState::from_quns(7), QuietState::None); // a Windows Store app
        assert_eq!(QuietState::from_quns(99), QuietState::None);
    }

    #[test]
    fn settings_decide_what_counts_as_quiet() {
        for s in [
            QuietState::Fullscreen,
            QuietState::Game,
            QuietState::Presentation,
        ] {
            assert!(s.is_quiet(true, false));
            assert!(!s.is_quiet(false, true));
        }
        assert!(QuietState::DoNotDisturb.is_quiet(false, true));
        assert!(!QuietState::DoNotDisturb.is_quiet(true, false));
        assert!(!QuietState::None.is_quiet(true, true));
    }

    #[cfg(windows)]
    #[test]
    fn the_real_windows_calls_answer() {
        let probe = SystemProbe;
        // A CI machine has no user typing, so only check the calls work and stay sane.
        assert!(probe.idle_ms() < 365 * 24 * 60 * 60 * 1000);
        let _ = probe.quiet_state();
    }

    #[test]
    fn tick_delta_survives_the_49_day_wrap() {
        assert_eq!(tick_delta(5_000, 2_000), 3_000);
        assert_eq!(tick_delta(1_000, u32::MAX - 999), 2_000);
    }
}
