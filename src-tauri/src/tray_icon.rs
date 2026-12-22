//! Draws the tray icon (the storyboard's three designs) as 32x32 RGBA pixels. Inside the
//! ring sits Specs' face, two eyes that get sleepier as the next break comes due and close
//! while reminders are paused.
//!
//! Drawing in code instead of shipping 46 PNG frames keeps the binary smaller, and the icon
//! is only redrawn when it changes (once a minute at most), which takes microseconds.

/// The storyboard's 16-unit icon, drawn at 2x (Windows picks 32 px for 100-200 % scaling).
pub const SIZE: u32 = 32;
const SCALE: f32 = SIZE as f32 / 16.0;
const CENTER: f32 = 8.0 * SCALE;
const RADIUS: f32 = 6.0 * SCALE;
const STROKE: f32 = 2.2 * SCALE;
const DOT_RADIUS: f32 = 2.2 * SCALE;
/// Dashes of the paused ring: 2.4 units on, 2.4 off.
const DASH: f32 = 2.4 * SCALE;
/// Specs' eyes: centres, radius, and how thick a closed eye's line is.
const EYE_Y: f32 = 8.6 * SCALE;
const EYE_DX: f32 = 2.0 * SCALE;
const EYE_R: f32 = 1.15 * SCALE;
/// Wide awake, just before a break.
const EYE_R_WIDE: f32 = 1.5 * SCALE;
const LID_LINE: f32 = 0.5 * SCALE;
/// 4x4 samples per pixel for smooth edges.
const SAMPLES: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    /// Counting: the ring fills as the break nears. 0..=20 (minutes out of 20).
    Progress(u8),
    /// Paused, or idle because you stepped away: a dashed ring.
    Paused,
    /// A fullscreen app is open and the reminder is held: a ring with a dot.
    Quiet,
    /// Under a minute to the break: the ring is full and Specs wakes up, eyes wide, so the
    /// card never comes out of nowhere.
    Soon,
}

pub const PROGRESS_STEPS: u8 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rgb(u8, u8, u8);

struct Palette {
    ring: Rgb,
    faint: Rgb,
    accent: Rgb,
}

/// Colours from the storyboard. A dark taskbar uses the night palette.
fn palette(dark_taskbar: bool) -> Palette {
    if dark_taskbar {
        Palette {
            ring: Rgb(0x3B, 0x4C, 0x58),
            faint: Rgb(0x5E, 0x75, 0x84),
            accent: Rgb(0x8F, 0xB4, 0xCF),
        }
    } else {
        Palette {
            ring: Rgb(0xB4, 0xC4, 0xCE),
            faint: Rgb(0x9F, 0xB2, 0xBE),
            accent: Rgb(0x2F, 0x5B, 0x78),
        }
    }
}

/// Angle from 12 o'clock, clockwise, in 0..TAU.
fn clock_angle(dx: f32, dy: f32) -> f32 {
    let a = dx.atan2(-dy);
    if a < 0.0 {
        a + std::f32::consts::TAU
    } else {
        a
    }
}

fn on_ring(d: f32) -> bool {
    (d - RADIUS).abs() <= STROKE / 2.0
}

/// How far Specs' lids are down, 0 (wide awake) to 1 (asleep). Awake for the first half of
/// the wait, then drowsier until the break is due.
pub fn lids(icon: Icon) -> f32 {
    match icon {
        Icon::Progress(step) => {
            let half = PROGRESS_STEPS / 2;
            f32::from(step.min(PROGRESS_STEPS).saturating_sub(half)) / f32::from(half) * 0.85
        }
        Icon::Paused => 1.0,
        Icon::Quiet | Icon::Soon => 0.0,
    }
}

/// Whether a point is on one of Specs' eyes, with the lids `lid` of the way down.
fn on_eye(x: f32, y: f32, lid: f32, r: f32) -> bool {
    [CENTER - EYE_DX, CENTER + EYE_DX].iter().any(|&cx| {
        let (dx, dy) = (x - cx, y - EYE_Y);
        if lid >= 0.85 {
            // Closed: a short line across the eye.
            dx.abs() <= r && dy.abs() <= LID_LINE
        } else {
            (dx * dx + dy * dy).sqrt() <= r && y >= EYE_Y - r + 2.0 * r * lid
        }
    })
}

/// Which colour layer a sample point falls in, if any. Later layers paint over earlier ones.
fn sample(icon: Icon, x: f32, y: f32) -> Option<Layer> {
    let (dx, dy) = (x - CENTER, y - CENTER);
    let d = (dx * dx + dy * dy).sqrt();
    let r = if icon == Icon::Soon {
        EYE_R_WIDE
    } else {
        EYE_R
    };
    if icon != Icon::Quiet && on_eye(x, y, lids(icon), r) {
        return Some(Layer::Accent);
    }
    match icon {
        Icon::Soon => on_ring(d).then_some(Layer::Accent),
        Icon::Paused => {
            if !on_ring(d) {
                return None;
            }
            // SVG dashes start at 3 o'clock and run clockwise.
            let from_three = dy.atan2(dx).rem_euclid(std::f32::consts::TAU);
            ((from_three * RADIUS) % (2.0 * DASH) < DASH).then_some(Layer::Faint)
        }
        Icon::Quiet => {
            if d <= DOT_RADIUS {
                Some(Layer::Accent)
            } else {
                on_ring(d).then_some(Layer::Ring)
            }
        }
        Icon::Progress(step) => {
            let f = f32::from(step.min(PROGRESS_STEPS)) / f32::from(PROGRESS_STEPS);
            let sweep = f * std::f32::consts::TAU;
            if f > 0.0 {
                let in_arc = on_ring(d) && clock_angle(dx, dy) <= sweep;
                // Round caps at both ends of the arc.
                let near = |a: f32| {
                    let (px, py) = (CENTER + RADIUS * a.sin(), CENTER - RADIUS * a.cos());
                    ((x - px).powi(2) + (y - py).powi(2)).sqrt() <= STROKE / 2.0
                };
                if in_arc || near(0.0) || near(sweep) {
                    return Some(Layer::Accent);
                }
            }
            on_ring(d).then_some(Layer::Ring)
        }
    }
}

#[derive(Clone, Copy)]
enum Layer {
    Ring,
    Faint,
    Accent,
}

/// RGBA bytes, `SIZE * SIZE * 4` long, unpremultiplied.
pub fn render(icon: Icon, dark_taskbar: bool) -> Vec<u8> {
    let p = palette(dark_taskbar);
    let mut out = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let n = (SAMPLES * SAMPLES) as f32;
    for py in 0..SIZE {
        for px in 0..SIZE {
            let (mut r, mut g, mut b, mut hits) = (0.0f32, 0.0f32, 0.0f32, 0u32);
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let x = px as f32 + (sx as f32 + 0.5) / SAMPLES as f32;
                    let y = py as f32 + (sy as f32 + 0.5) / SAMPLES as f32;
                    if let Some(layer) = sample(icon, x, y) {
                        let c = match layer {
                            Layer::Ring => p.ring,
                            Layer::Faint => p.faint,
                            Layer::Accent => p.accent,
                        };
                        r += f32::from(c.0);
                        g += f32::from(c.1);
                        b += f32::from(c.2);
                        hits += 1;
                    }
                }
            }
            if hits == 0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let h = hits as f32;
                out.extend_from_slice(&[
                    (r / h).round() as u8,
                    (g / h).round() as u8,
                    (b / h).round() as u8,
                    (h / n * 255.0).round() as u8,
                ]);
            }
        }
    }
    out
}

/// Whether Windows draws the taskbar light (`SystemUsesLightTheme` = 1). Read from the
/// registry each time the tray is refreshed, so a theme change shows within seconds.
#[cfg(windows)]
pub fn taskbar_is_light() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

    let key: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
        .encode_utf16()
        .collect();
    let name: Vec<u16> = "SystemUsesLightTheme\0".encode_utf16().collect();
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: both strings are NUL-terminated UTF-16, and `value`/`size` describe a valid
    // 4-byte buffer for the DWORD being read.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        )
    };
    // Missing value: older Windows 10, whose taskbar is dark.
    status == 0 && value == 1
}

#[cfg(not(windows))]
pub fn taskbar_is_light() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(buf: &[u8], x: u32, y: u32) -> [u8; 4] {
        let i = ((y * SIZE + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    }

    const LIGHT_ACCENT: [u8; 3] = [0x2F, 0x5B, 0x78];
    const LIGHT_RING: [u8; 3] = [0xB4, 0xC4, 0xCE];

    // Points on the ring (radius 12 around 16,16), well inside the stroke.
    const TOP: (u32, u32) = (16, 4);
    const RIGHT: (u32, u32) = (27, 16);
    const BOTTOM: (u32, u32) = (16, 27);
    const LEFT: (u32, u32) = (4, 16);

    fn rgb(p: [u8; 4]) -> [u8; 3] {
        [p[0], p[1], p[2]]
    }

    #[test]
    fn has_the_right_size_and_a_clear_centre_and_corners() {
        let buf = render(Icon::Progress(5), false);
        assert_eq!(buf.len(), (SIZE * SIZE * 4) as usize);
        assert_eq!(pixel(&buf, 16, 16)[3], 0);
        assert_eq!(pixel(&buf, 0, 0)[3], 0);
        assert_eq!(pixel(&buf, 31, 31)[3], 0);
    }

    #[test]
    fn progress_fills_clockwise_from_the_top() {
        let quarter = render(Icon::Progress(5), false);
        assert_eq!(rgb(pixel(&quarter, RIGHT.0, RIGHT.1 - 3)), LIGHT_ACCENT);
        assert_eq!(rgb(pixel(&quarter, BOTTOM.0, BOTTOM.1)), LIGHT_RING);
        assert_eq!(rgb(pixel(&quarter, LEFT.0, LEFT.1)), LIGHT_RING);

        let half = render(Icon::Progress(10), false);
        assert_eq!(rgb(pixel(&half, RIGHT.0, RIGHT.1)), LIGHT_ACCENT);
        assert_eq!(rgb(pixel(&half, LEFT.0, LEFT.1)), LIGHT_RING);

        let full = render(Icon::Progress(20), false);
        for (x, y) in [TOP, RIGHT, BOTTOM, LEFT] {
            assert_eq!(rgb(pixel(&full, x, y)), LIGHT_ACCENT);
            assert_eq!(pixel(&full, x, y)[3], 255);
        }
    }

    #[test]
    fn zero_progress_is_just_the_track() {
        let buf = render(Icon::Progress(0), false);
        for (x, y) in [TOP, RIGHT, BOTTOM, LEFT] {
            assert_eq!(rgb(pixel(&buf, x, y)), LIGHT_RING);
        }
    }

    #[test]
    fn quiet_has_a_dot_in_the_middle() {
        let buf = render(Icon::Quiet, false);
        assert_eq!(pixel(&buf, 16, 16), [0x2F, 0x5B, 0x78, 255]);
        assert_eq!(rgb(pixel(&buf, TOP.0, TOP.1)), LIGHT_RING);
    }

    #[test]
    fn paused_ring_is_dashed() {
        let buf = render(Icon::Paused, false);
        let ring_pixels: Vec<u8> = (0..360)
            .step_by(3)
            .map(|deg| {
                let a = (deg as f32).to_radians();
                let x = (16.0 + 12.0 * a.cos()) as u32;
                let y = (16.0 + 12.0 * a.sin()) as u32;
                pixel(&buf, x, y)[3]
            })
            .collect();
        assert!(ring_pixels.iter().any(|&a| a > 200), "some dashes");
        assert!(ring_pixels.iter().any(|&a| a < 40), "some gaps");
        assert_eq!(pixel(&buf, 16, 16)[3], 0);
    }

    #[test]
    fn specs_gets_sleepier_as_the_break_comes_due() {
        // A point near the top of the left eye, and one at its middle.
        let (top, mid) = ((12, 15), (12, 17));
        let awake = render(Icon::Progress(0), false);
        assert_eq!(rgb(pixel(&awake, top.0, top.1)), LIGHT_ACCENT);
        assert_eq!(lids(Icon::Progress(10)), 0.0);
        assert!(lids(Icon::Progress(15)) > 0.3 && lids(Icon::Progress(15)) < 0.6);
        let sleepy = render(Icon::Progress(20), false);
        assert_eq!(pixel(&sleepy, top.0, top.1)[3], 0);
        assert!(pixel(&sleepy, mid.0, mid.1)[3] > 100);
        // Paused: eyes closed. (Quiet keeps its dot and has no face.)
        let paused = render(Icon::Paused, false);
        assert_eq!(pixel(&paused, top.0, top.1)[3], 0);
        assert!(pixel(&paused, mid.0, mid.1)[3] > 100);
        assert_eq!(lids(Icon::Quiet), 0.0);
    }

    #[test]
    fn specs_wakes_up_just_before_a_break() {
        let soon = render(Icon::Soon, false);
        let sleepy = render(Icon::Progress(20), false);
        // The top of the left eye is open again, and the eye is bigger than when awake.
        assert_eq!(rgb(pixel(&soon, 12, 15)), LIGHT_ACCENT);
        let edge = (11, 14);
        assert!(
            pixel(&soon, edge.0, edge.1)[3]
                > pixel(&render(Icon::Progress(0), false), edge.0, edge.1)[3]
        );
        assert_eq!(pixel(&sleepy, 12, 15)[3], 0);
        // The ring is full.
        assert_eq!(rgb(pixel(&soon, TOP.0, TOP.1)), LIGHT_ACCENT);
    }

    #[test]
    fn dark_taskbar_uses_the_night_colours() {
        let buf = render(Icon::Progress(20), true);
        assert_eq!(rgb(pixel(&buf, TOP.0, TOP.1)), [0x8F, 0xB4, 0xCF]);
    }

    #[test]
    fn edges_are_smoothed() {
        let buf = render(Icon::Progress(0), false);
        let partial = (0..SIZE)
            .flat_map(|y| (0..SIZE).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let a = pixel(&buf, x, y)[3];
                a > 0 && a < 255
            })
            .count();
        assert!(partial > 20);
    }
}
