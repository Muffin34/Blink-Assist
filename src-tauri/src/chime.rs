//! The optional soft chime when a reminder card appears. It is a short two-note tone made
//! in memory once (no sound file shipped) and played by Windows itself, so it works even
//! though the card's web page never gets a click.

use std::sync::OnceLock;

// Played on Windows only; elsewhere the tone is still built by the tests.
#[cfg_attr(not(windows), allow(dead_code))]
const RATE: u32 = 22_050;

/// A mono 16-bit WAV: E5 then B5, each fading out, under a second long and quiet.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn wav() -> &'static [u8] {
    static WAV: OnceLock<Vec<u8>> = OnceLock::new();
    WAV.get_or_init(|| {
        let total = (RATE as f32 * 0.95) as usize;
        let mut samples = vec![0f32; total];
        for (freq, at) in [(659.25f32, 0.0f32), (987.77, 0.18)] {
            let start = (at * RATE as f32) as usize;
            for (i, s) in samples.iter_mut().enumerate().skip(start) {
                let t = (i - start) as f32 / RATE as f32;
                let attack = (t / 0.02).min(1.0);
                let decay = (-t * 6.5).exp();
                *s += (t * freq * std::f32::consts::TAU).sin() * attack * decay * 0.12;
            }
        }
        let data_len = (total * 2) as u32;
        let mut out = Vec::with_capacity(44 + total * 2);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&1u16.to_le_bytes()); // mono
        out.extend_from_slice(&RATE.to_le_bytes());
        out.extend_from_slice(&(RATE * 2).to_le_bytes()); // bytes per second
        out.extend_from_slice(&2u16.to_le_bytes()); // block align
        out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            out.extend_from_slice(&((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes());
        }
        out
    })
}

/// Plays the chime without waiting for it to finish.
#[cfg(windows)]
pub fn play() {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    let bytes = wav();
    // SAFETY: with SND_MEMORY the first argument points at a whole WAV image. It lives in
    // a static for the life of the program, so it outlasts the asynchronous playback.
    unsafe {
        PlaySoundW(
            bytes.as_ptr().cast(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
}

#[cfg(not(windows))]
pub fn play() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chime_is_a_short_quiet_wav() {
        let w = wav();
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        let data_len = u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize;
        assert_eq!(w.len(), 44 + data_len);
        assert!(data_len / 2 < RATE as usize, "under a second");
        let peak = w[44..]
            .chunks(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs())
            .max()
            .unwrap();
        assert!(peak > 1_000 && peak < 8_000, "audible but quiet: {peak}");
    }
}
