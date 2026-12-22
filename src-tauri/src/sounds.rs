//! The reminder's sound cues (SPEC.md 5): short, quiet WAV clips built into the program and
//! played by Windows itself, so they cost nothing until they play and work even though the
//! card's web page never gets a click. Made from the owner's effects by
//! scripts/make_sounds.sh.

/// The moments that have a sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// The card appears: time to look away.
    Appear,
    /// The countdown starts after you stopped typing, if that was not at once.
    LookAway,
    /// The break is done: look back.
    LookBack,
    /// You snoozed or skipped: the card goes.
    Dismiss,
    /// Strict breaks: you moved, so the countdown starts over. Specs' little "uh-oh".
    Caught,
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn wav(cue: Cue) -> &'static [u8] {
    match cue {
        Cue::Appear => include_bytes!("../sounds/appear.wav"),
        Cue::LookAway => include_bytes!("../sounds/look-away.wav"),
        Cue::LookBack => include_bytes!("../sounds/look-back.wav"),
        Cue::Dismiss => include_bytes!("../sounds/dismiss.wav"),
        Cue::Caught => include_bytes!("../sounds/caught.wav"),
    }
}

/// Plays a cue without waiting for it; a newer cue cuts off an older one. False when Windows
/// could not play it (no working output device, say).
#[cfg(windows)]
pub fn play(cue: Cue) -> bool {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    let bytes = wav(cue);
    // SAFETY: with SND_MEMORY the first argument points at a whole WAV image. It is part of
    // the program image, so it outlasts the asynchronous playback.
    unsafe {
        PlaySoundW(
            bytes.as_ptr().cast(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        ) != 0
    }
}

#[cfg(not(windows))]
pub fn play(_cue: Cue) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plain PCM WAVs that Windows plays as they are: mono, 16-bit, short and quiet.
    #[test]
    fn every_cue_is_a_short_clear_wav() {
        for cue in [
            Cue::Appear,
            Cue::LookAway,
            Cue::LookBack,
            Cue::Dismiss,
            Cue::Caught,
        ] {
            let w = wav(cue);
            assert_eq!(&w[0..4], b"RIFF", "{cue:?}");
            assert_eq!(&w[8..16], b"WAVEfmt ", "{cue:?}");
            let fmt = u16::from_le_bytes([w[20], w[21]]);
            let channels = u16::from_le_bytes([w[22], w[23]]);
            let rate = u32::from_le_bytes(w[24..28].try_into().unwrap());
            let bits = u16::from_le_bytes([w[34], w[35]]);
            assert_eq!(
                (fmt, channels, bits),
                (1, 1, 16),
                "{cue:?}: PCM mono 16-bit"
            );
            let data = w.windows(4).position(|c| c == b"data").unwrap();
            let len = u32::from_le_bytes(w[data + 4..data + 8].try_into().unwrap()) as usize;
            let samples = &w[data + 8..data + 8 + len];
            assert!(len / 2 <= 2 * rate as usize, "{cue:?}: at most 2 s");
            let peak = samples
                .chunks(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs())
                .max()
                .unwrap();
            // -1 dBFS is about 29,200: clearly audible over other sound, never clipped.
            assert!(
                peak > 26_000 && peak < 32_000,
                "{cue:?}: clearly audible, not clipped ({peak})"
            );
        }
    }
}
