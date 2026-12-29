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

/// The loudness for a volume setting, 0 to 100, as a factor on the samples. Squared, so each
/// step of the slider sounds like the same change: 50 is about 12 dB down, 35 about 18.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn gain(volume: u32) -> f32 {
    let v = volume.min(100) as f32 / 100.0;
    v * v
}

/// A copy of a cue's WAV with every sample scaled by `gain` (0 to 1).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn scaled(wav: &[u8], gain: f32) -> Vec<u8> {
    let mut out = wav.to_vec();
    let Some(data) = wav.windows(4).position(|c| c == b"data") else {
        return out;
    };
    let start = data + 8;
    let len = u32::from_le_bytes(wav[data + 4..start].try_into().unwrap_or([0; 4])) as usize;
    let end = (start + len).min(out.len());
    for c in out[start..end].chunks_exact_mut(2) {
        let s = i16::from_le_bytes([c[0], c[1]]) as f32 * gain;
        c.copy_from_slice(&(s.round() as i16).to_le_bytes());
    }
    out
}

/// Plays a cue at `volume` (0 to 100) without waiting for it; a newer cue cuts off an older
/// one. Windows' PlaySound has no volume of its own, so the clip is scaled first. False when
/// Windows could not play it (no working output device, say).
#[cfg(windows)]
pub fn play(cue: Cue, volume: u32) -> bool {
    use std::sync::Mutex;
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    /// The clip being played: Windows reads it while it plays, so it lives here.
    static PLAYING: Mutex<Vec<u8>> = Mutex::new(Vec::new());
    if volume == 0 {
        return true;
    }
    let mut buf = PLAYING.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: a null sound stops whatever is playing, so Windows is done with the old clip
    // before it is replaced. With SND_MEMORY the first argument points at a whole WAV image,
    // which stays in PLAYING, untouched, until the next call stops it the same way.
    unsafe {
        PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
        *buf = scaled(wav(cue), gain(volume));
        PlaySoundW(
            buf.as_ptr().cast(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        ) != 0
    }
}

#[cfg(not(windows))]
pub fn play(_cue: Cue, _volume: u32) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak(w: &[u8]) -> u16 {
        let data = w.windows(4).position(|c| c == b"data").unwrap();
        w[data + 8..]
            .chunks(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs())
            .max()
            .unwrap()
    }

    #[test]
    fn volume_scales_the_clip_and_keeps_it_a_wav() {
        let w = wav(Cue::Appear);
        let full = peak(w);
        let half = scaled(w, gain(50));
        assert_eq!(half.len(), w.len());
        assert_eq!(&half[..44], &w[..44], "the header is untouched");
        assert!((peak(&half) as f32 - full as f32 * 0.25).abs() < 2.0);
        assert_eq!(peak(&scaled(w, gain(100))), full);
        assert_eq!(peak(&scaled(w, gain(0))), 0);
        // The default is well under full: about 18 dB down.
        let db = 20.0 * gain(crate::settings::DEFAULT_VOLUME).log10();
        assert!((-19.0..-17.0).contains(&db), "{db}");
        assert_eq!(gain(250), 1.0, "past 100 is 100");
    }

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
