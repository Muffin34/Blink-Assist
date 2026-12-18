//! Start with Windows: one value under the current user's Run key (SPEC.md 8).
//!
//! Written here rather than through a plugin so it can only ever touch HKEY_CURRENT_USER.
//! The plugin tried the machine-wide key first, so an app started once "as administrator"
//! could leave a machine-wide entry that the per-user uninstaller can't remove.

#![cfg_attr(not(windows), allow(dead_code))]

/// The value's name: the product name, the same one the uninstaller removes.
pub const NAME: &str = "Blink Assist";

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager's Startup tab records "Disabled" for a Run entry.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// Task Manager's "Enabled" marker.
const APPROVED_ON: [u8; 12] = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// The Run command: the quoted path and `--autostart`. `None` for a path a quoted command
/// line can't hold.
pub fn command_line(exe: &str) -> Option<String> {
    if exe.is_empty() || exe.contains(['"', '\0']) {
        return None;
    }
    Some(format!("\"{exe}\" --autostart"))
}

/// Whether Task Manager's marker means "enabled". Disabled entries carry the time they were
/// disabled in the last 8 bytes; enabled ones are zero there. Unreadable means enabled.
pub fn approved(marker: &[u8]) -> bool {
    marker.len() < 12 || marker[4..12].iter().all(|b| *b == 0)
}

#[cfg(windows)]
mod sys {
    use super::{approved, command_line, APPROVED, APPROVED_ON, NAME, RUN};
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteKeyValueW, RegGetValueW, RegOpenKeyExW, RegSetKeyValueW,
        RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_BINARY, REG_SZ,
        RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    pub fn set(on: bool) -> bool {
        let (run, approved_key, name) = (wide(RUN), wide(APPROVED), wide(NAME));
        if on {
            let Some(cmd) = std::env::current_exe()
                .ok()
                .and_then(|p| p.to_str().and_then(command_line))
            else {
                return false;
            };
            let cmd = wide(&cmd);
            // SAFETY: NUL-terminated UTF-16 strings; the data pointer and byte length
            // describe `cmd`, terminator included, as REG_SZ requires.
            let status = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    run.as_ptr(),
                    name.as_ptr(),
                    REG_SZ,
                    cmd.as_ptr().cast(),
                    (cmd.len() * 2) as u32,
                )
            };
            if status != ERROR_SUCCESS {
                return false;
            }
            // Clear a "Disabled" left by Task Manager, only if it keeps such records.
            let mut key: HKEY = std::ptr::null_mut();
            // SAFETY: valid strings and out pointer; the key is closed below.
            if unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    approved_key.as_ptr(),
                    0,
                    KEY_SET_VALUE,
                    &mut key,
                )
            } == ERROR_SUCCESS
            {
                // SAFETY: `key` is open; the data pointer and length describe APPROVED_ON.
                unsafe {
                    RegSetValueExW(
                        key,
                        name.as_ptr(),
                        0,
                        REG_BINARY,
                        APPROVED_ON.as_ptr(),
                        APPROVED_ON.len() as u32,
                    );
                    RegCloseKey(key);
                }
            }
        } else {
            // SAFETY: NUL-terminated UTF-16 strings. A missing value is not an error here.
            unsafe {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), name.as_ptr());
                RegDeleteKeyValueW(HKEY_CURRENT_USER, approved_key.as_ptr(), name.as_ptr());
            }
        }
        is_on() == on
    }

    pub fn is_on() -> bool {
        let (run, approved_key, name) = (wide(RUN), wide(APPROVED), wide(NAME));
        let mut size = 0u32;
        // SAFETY: a size-only query: no data buffer, `size` is a valid out pointer.
        let present = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                run.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut size,
            )
        } == ERROR_SUCCESS;
        if !present {
            return false;
        }
        let mut marker = [0u8; 12];
        let mut len = marker.len() as u32;
        // SAFETY: `marker`/`len` describe a valid 12-byte buffer.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                approved_key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_BINARY,
                std::ptr::null_mut(),
                marker.as_mut_ptr().cast(),
                &mut len,
            )
        };
        status != ERROR_SUCCESS || approved(&marker[..len as usize])
    }
}

/// Turns Start with Windows on or off. True when the registry now says what was asked.
#[cfg(windows)]
pub fn set(on: bool) -> bool {
    sys::set(on)
}

/// Whether Windows will start the app at sign-in.
#[cfg(windows)]
pub fn is_on() -> bool {
    sys::is_on()
}

#[cfg(not(windows))]
pub fn set(_on: bool) -> bool {
    false
}

#[cfg(not(windows))]
pub fn is_on() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_quotes_the_path_and_refuses_what_it_cannot_quote() {
        assert_eq!(
            command_line(r"C:\Users\A B\AppData\Local\Blink Assist\blink-assist.exe").as_deref(),
            Some(r#""C:\Users\A B\AppData\Local\Blink Assist\blink-assist.exe" --autostart"#)
        );
        assert_eq!(command_line(r#"C:\a"b.exe"#), None);
        assert_eq!(command_line("C:\\a\0b.exe"), None);
        assert_eq!(command_line(""), None);
    }

    #[test]
    fn task_manager_disabled_marker_means_off() {
        assert!(approved(&APPROVED_ON));
        assert!(approved(&[6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(!approved(&[
            3, 0, 0, 0, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 1
        ]));
        assert!(approved(&[]));
    }
}
