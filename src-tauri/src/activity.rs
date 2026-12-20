//! What the scheduler is allowed to know about the PC: how long ago the last input was, and
//! whether Windows says the user is busy (fullscreen, game, presentation).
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
}

impl QuietState {
    /// Whether to hold reminders, given the user's "quiet during fullscreen" setting.
    pub fn is_quiet(self, respect_fullscreen: bool) -> bool {
        self != QuietState::None && respect_fullscreen
    }

    /// Maps a `QUERY_USER_NOTIFICATION_STATE` value. Unknown values never block reminders.
    /// `QUNS_QUIET_TIME` (6) is deliberately ignored: it is the first hour after a brand-new
    /// account signs in, not Do Not Disturb (see SPEC.md 2).
    pub fn from_quns(value: i32) -> Self {
        match value {
            2 => QuietState::Fullscreen,   // QUNS_BUSY
            3 => QuietState::Game,         // QUNS_RUNNING_D3D_FULL_SCREEN
            4 => QuietState::Presentation, // QUNS_PRESENTATION_MODE
            _ => QuietState::None,
        }
    }
}

/// Signs of whether you are at the screen when you are not typing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Presence {
    /// Something, a video, is keeping the screen awake: you are probably watching it.
    pub watching: bool,
    /// The PC is locked or the screen saver is on: you are away.
    pub gone: bool,
}

pub trait Probe: Send + 'static {
    /// Milliseconds since the last keyboard or mouse input anywhere in the session.
    fn idle_ms(&self) -> u64;
    fn quiet_state(&self) -> QuietState;
    /// Read every tick, so it must be cheap. Without a way to tell, neither.
    fn presence(&self) -> Presence {
        Presence::default()
    }
}

/// Milliseconds between two `GetTickCount` readings. The counter wraps every 49.7 days.
/// A last-input time slightly *ahead* of now (seen with injected input and some Remote
/// Desktop sessions) would wrap to about 49 days; it means "just now", so it reads as 0.
pub fn tick_delta(now: u32, last_input: u32) -> u64 {
    let d = now.wrapping_sub(last_input);
    if d > u32::MAX / 2 {
        0
    } else {
        u64::from(d)
    }
}

/// Monotonic milliseconds for the scheduler. On Windows this is `GetTickCount64`, the same
/// clock as the last-input time, and it keeps running through sleep, so waking up shows as a
/// gap and resets the count.
#[cfg(windows)]
pub fn now_ms() -> u64 {
    // SAFETY: no arguments, no preconditions.
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
}

#[cfg(not(windows))]
pub fn now_ms() -> u64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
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

    fn presence(&self) -> Presence {
        Presence {
            watching: crate::watching::is_watching(),
            gone: is_locked() || screen_saver_running(),
        }
    }
}

/// The lock screen (and the secure desktop) is not the desktop this session can open.
#[cfg(windows)]
fn is_locked() -> bool {
    use windows_sys::Win32::System::StationsAndDesktops::{CloseDesktop, OpenInputDesktop};
    // DESKTOP_SWITCHDESKTOP: the least access that tells whether the input desktop is ours.
    const DESKTOP_SWITCHDESKTOP: u32 = 0x0100;
    // SAFETY: plain call; a non-null handle is closed right away.
    unsafe {
        let d = OpenInputDesktop(0, 0, DESKTOP_SWITCHDESKTOP);
        if d.is_null() {
            return true;
        }
        CloseDesktop(d);
        false
    }
}

#[cfg(windows)]
fn screen_saver_running() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETSCREENSAVERRUNNING,
    };
    let mut on: i32 = 0;
    // SAFETY: `on` is a valid BOOL out pointer for this query.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENSAVERRUNNING,
            0,
            (&mut on as *mut i32).cast(),
            0,
        )
    };
    ok != 0 && on != 0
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
        assert_eq!(QuietState::from_quns(6), QuietState::None); // first hour of a new account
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
            assert!(s.is_quiet(true));
            assert!(!s.is_quiet(false));
        }
        assert!(!QuietState::None.is_quiet(true));
    }

    #[cfg(windows)]
    #[test]
    fn the_real_windows_calls_answer() {
        let probe = SystemProbe;
        // A CI machine has no user typing, so only check the calls work and stay sane.
        assert!(probe.idle_ms() < 365 * 24 * 60 * 60 * 1000);
        let _ = probe.quiet_state();
        assert!(now_ms() > 0);
    }

    #[test]
    fn tick_delta_survives_the_49_day_wrap() {
        assert_eq!(tick_delta(5_000, 2_000), 3_000);
        assert_eq!(tick_delta(1_000, u32::MAX - 999), 2_000);
    }

    #[test]
    fn last_input_slightly_in_the_future_reads_as_just_now() {
        assert_eq!(tick_delta(5_000, 5_001), 0);
        assert_eq!(tick_delta(5_000, 9_000), 0);
    }
}
