//! Whether you are watching something: no input, but a video keeps the screen awake.
//!
//! Video players and browsers ask Windows to keep the display on while a video
//! plays (a display power request). Windows folds every such request into one
//! system flag that any user can read, so a single cheap call tells us whether
//! something is holding the screen on. Music players do not ask for this, so
//! music alone never counts as watching. Any error reads as "not watching".

#[cfg(windows)]
pub fn is_watching() -> bool {
    use windows_sys::Win32::System::Power::{
        CallNtPowerInformation, SystemExecutionState, ES_DISPLAY_REQUIRED,
    };

    let mut state: u32 = 0;
    // SAFETY: the output buffer is a valid, writable u32 of the stated size and
    // no input buffer is passed.
    let status = unsafe {
        CallNtPowerInformation(
            SystemExecutionState,
            std::ptr::null(),
            0,
            (&mut state as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    };
    status == 0 && state & ES_DISPLAY_REQUIRED != 0
}
